use crate::{
    App,
    library::{Item, allowed, plain, roots},
};
use axum::http::StatusCode as Code;
use serde::Deserialize;
use serde_json::{Value, json};
use socket2::{Domain, SockAddr, Socket, Type};
use std::{
    io::{Read, Write},
    path::Path,
    time::Duration,
};
type Result<T> = std::result::Result<T, Code>;
const FAIL: Code = Code::BAD_GATEWAY;
const BAD: Code = Code::CONFLICT;
#[derive(Deserialize, Default)]
#[serde(default, deny_unknown_fields)]
pub struct Command {
    pub action: String,
    pub path: String,
    pub id: String,
    pub ids: Vec<String>,
    pub text: String,
    pub session: String,
    pub focus: String,
    pub manual: bool,
    pub done: bool,
    pub value: Option<u8>,
}
fn packet(path: &str, bytes: &[u8]) -> std::io::Result<Value> {
    let mut socket = Socket::new(Domain::UNIX, Type::SEQPACKET, None)?;
    socket.set_read_timeout(Some(Duration::from_secs(3)))?;
    socket.set_write_timeout(Some(Duration::from_secs(3)))?;
    socket.connect(&SockAddr::unix(path)?)?;
    socket.write_all(bytes)?;
    let mut buf = vec![0u8; 128 << 10];
    let n = socket.read(&mut buf)?;
    Ok(serde_json::from_slice(&buf[..n])?)
}
fn seconds(t: &Value) -> u64 {
    let get = |k: &str| t[k].as_u64().unwrap_or(0);
    get("hours") * 3600 + get("minutes") * 60 + get("seconds")
}
impl App {
    pub async fn call(&self, name: &str, params: Value) -> Result<Value> {
        let path = self.socket.clone();
        let data = json!({"jsonrpc":"2.0","id":1,"method":name,"params":params}).to_string();
        if data.len() > 16384 {
            return Err(BAD);
        }
        let mut r = tokio::task::spawn_blocking(move || packet(&path, data.as_bytes()))
            .await
            .map_err(|_| FAIL)?
            .map_err(|_| FAIL)?;
        if name == "Input.SendText" && r["error"]["code"] == -32100 {
            return Err(Code::UNPROCESSABLE_ENTITY);
        }
        if r["id"] != 1 || r.get("result").is_none() {
            return Err(FAIL);
        }
        Ok(r["result"].take())
    }
    pub async fn status(&self) -> (Value, Option<i64>) {
        let mut s = json!({"status":"offline","duration":null,"position":null,"volume":null});
        let Ok(a) = self
            .call(
                "Application.GetProperties",
                json!({"properties":["volume"]}),
            )
            .await
        else {
            return (s, None);
        };
        s["volume"] = a["volume"].clone();
        s["status"] = json!("unknown");
        let Ok(p) = self.call("Player.GetActivePlayers", json!({})).await else {
            return (s, None);
        };
        let Some(id) = p[0]["playerid"].as_i64() else {
            s["status"] = json!("idle");
            return (s, None);
        };
        s["kind"] = p[0]["type"].clone();
        if let Ok(v) = self
            .call(
                "Player.GetItem",
                json!({"playerid":id,"properties":["file"]}),
            )
            .await
            && let Some(uri) = v["item"]["file"].as_str().filter(|s| !s.is_empty())
        {
            let lib = self.library.read().await;
            if let Some(e) = lib.items.iter().find(|e| e.uri == uri) {
                s["title"] = json!(e.title);
                s["id"] = json!(e.id);
                s["kind"] = json!(e.kind);
                if e.kind == "video" && !e.cover.is_empty() {
                    s["cover"] = json!(e.cover);
                }
                if e.kind == "live" {
                    drop(lib);
                    s["fullscreen"] = json!(
                        self.call("GUI.GetProperties", json!({"properties":["currentwindow"]}))
                            .await
                            .is_ok_and(|w| w["currentwindow"]["id"] == 12005)
                    );
                }
            }
        }
        if let Ok(v) = self
            .call(
                "Player.GetProperties",
                json!({"playerid":id,"properties":["speed","time","totaltime"]}),
            )
            .await
        {
            s["status"] = json!(if v["speed"] == 0 { "paused" } else { "playing" });
            let total = seconds(&v["totaltime"]);
            if s["kind"] != "live" && total > 0 {
                s["duration"] = json!(total);
                s["position"] = json!(seconds(&v["time"]))
            }
        }
        (s, Some(id))
    }
    async fn open(&self, mut e: Item) -> Result<()> {
        let mut size = e.external;
        if !e.guid.is_empty() {
            let api = self.library.read().await.tv.clone().ok_or(BAD)?;
            let (file, n) = api.resolve(&e.guid).await.map_err(|_| BAD)?;
            e.uri = file;
            size = Some(n)
        }
        if let Some(n) = size {
            if !allowed(&e.uri, n, &roots()) {
                return Err(BAD);
            }
        } else if e.kind != "live" && !plain(Path::new(&e.uri)) {
            return Err(BAD);
        }
        self.call("Player.Open", json!({"item":{"file":e.uri}}))
            .await?;
        if !e.guid.is_empty()
            && let Some(original) = self
                .library
                .write()
                .await
                .items
                .iter_mut()
                .find(|x| x.id == e.id)
        {
            original.uri = e.uri
        }
        Ok(())
    }
    pub async fn command(&self, q: Command) -> Result<()> {
        let _lock = self.commands.lock().await;
        let action = q.action.as_str();
        if action == "openPath" {
            if !allowed(&q.path, 0, &roots()) {
                return Err(BAD);
            }
            self.call("Player.Open", json!({"item":{"file":q.path}}))
                .await?;
            return Ok(());
        }
        let (method, args) = match action {
            "Up" | "Down" | "Left" | "Right" | "Home" | "Back" | "Select" => {
                self.call(&format!("Input.{action}"), json!({})).await?;
                return Ok(());
            }
            "text"
                if !crate::native::enabled()
                    && !q.text.is_empty()
                    && !q.text.contains('\0')
                    && q.text.chars().count() <= 2048 =>
            {
                ("Input.SendText", json!({"text":q.text,"done":q.done}))
            }
            "louder" | "quieter" => (
                "Application.SetVolume",
                json!({"volume":if action=="louder"{"increment"}else{"decrement"}}),
            ),
            "volume" if q.value.is_some_and(|v| v <= 100) => {
                ("Application.SetVolume", json!({"volume":q.value}))
            }
            "open" => {
                let e = self
                    .library
                    .read()
                    .await
                    .items
                    .iter()
                    .find(|x| x.id == q.id)
                    .cloned()
                    .ok_or(BAD)?;
                return self.open(e).await;
            }
            "queue" if (1..=24).contains(&q.ids.len()) => {
                let lib = self.library.read().await;
                let mut files = vec![];
                let mut kind = "";
                for id in q.ids {
                    let e = lib.items.iter().find(|x| x.id == id).ok_or(BAD)?;
                    if !matches!(e.kind.as_str(), "audio" | "picture")
                        || (!kind.is_empty() && kind != e.kind)
                        || !plain(Path::new(&e.uri))
                    {
                        return Err(BAD);
                    }
                    kind = &e.kind;
                    files.push(json!({"file":e.uri}))
                }
                let pid = if kind == "audio" { 0 } else { 2 };
                drop(lib);
                let add = json!({"playlistid":pid,"item":files});
                if add.to_string().len() > 16000 {
                    return Err(BAD);
                }
                self.call("Playlist.Clear", json!({"playlistid":pid}))
                    .await?;
                self.call("Playlist.Add", add).await?;
                (
                    "Player.Open",
                    json!({"item":{"playlistid":pid,"position":0},"options":{"shuffled":false}}),
                )
            }
            "toggle" | "stop" | "forward" | "rewind" | "prev" | "next" | "audio" | "subtitle" => {
                let (s, id) = self.status().await;
                let id = id.ok_or(BAD)?;
                match action {
                    "toggle" => ("Player.PlayPause", json!({"playerid":id})),
                    "stop" => ("Player.Stop", json!({"playerid":id})),
                    "audio" => (
                        "Player.SetAudioStream",
                        json!({"playerid":id,"stream":"next"}),
                    ),
                    "subtitle" => (
                        "Player.SetSubtitle",
                        json!({"playerid":id,"subtitle":"next","enable":true}),
                    ),
                    "forward" | "rewind" if s["kind"] != "live" => (
                        "Player.Seek",
                        json!({"playerid":id,"value":{"seconds":if action=="forward"{10}else{-10}}}),
                    ),
                    "next" | "prev" if crate::native::enabled() && s["kind"] == "live" => {
                        let next = crate::ipc::request(
                            "live",
                            json!({"op":"adjacent","id":s["id"],"reverse":action=="prev"}),
                        )
                        .await
                        .map_err(|_| BAD)?;
                        let e = self
                            .library
                            .read()
                            .await
                            .items
                            .iter()
                            .find(|e| e.kind == "live" && next == e.id)
                            .cloned()
                            .ok_or(BAD)?;
                        return self.open(e).await;
                    }
                    "next" | "prev" => {
                        let lib = self.library.read().await;
                        let channels: Vec<_> =
                            lib.items.iter().filter(|e| e.kind == "live").collect();
                        let i = channels.iter().position(|e| s["id"] == e.id).ok_or(BAD)?;
                        let n = channels.len();
                        let next =
                            channels[(i + if action == "next" { 1 } else { n - 1 }) % n].clone();
                        drop(lib);
                        return self.open(next).await;
                    }
                    _ => return Err(BAD),
                }
            }
            _ => return Err(BAD),
        };
        self.call(method, args).await?;
        Ok(())
    }
}
