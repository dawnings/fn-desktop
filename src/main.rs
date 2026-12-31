mod apps;
mod ipc;
mod library;
mod media_open;
mod native;
mod player;
mod skin;
mod tv;

use axum::{
    Json, Router,
    body::Body,
    extract::{DefaultBodyLimit, Path as Param, Request, State},
    http::{HeaderMap, Method, StatusCode as Code},
    middleware::{self, Next},
    response::{IntoResponse, Redirect, Response},
    routing::{get, post},
};
use base64::{Engine, engine::general_purpose::STANDARD};
use library::Item;

use serde::Deserialize;
use serde_json::{Value, json};
use std::{
    collections::HashMap,
    env, fs,
    os::unix::fs::PermissionsExt,
    path::{Path, PathBuf},
    sync::Arc,
    time::{Duration, Instant},
};
use subtle::ConstantTimeEq;
use tokio::{
    net::{TcpListener, UnixDatagram, UnixListener},
    sync::{Mutex, RwLock},
};
use tv::{Sign, Tv};

struct Library {
    items: Vec<Item>,
    tv: Option<Tv>,
    owner: String,
}
struct App {
    registry: RwLock<Vec<apps::DesktopApp>>,
    active_base: RwLock<Vec<Item>>,
    socket: String,
    origin: RwLock<String>,
    library: RwLock<Library>,
    commands: Mutex<()>,
    sessions: Mutex<HashMap<String, (Instant, Arc<String>)>>,
    sync: Arc<Mutex<()>>,
    progress: RwLock<Value>,
    base: Vec<Item>,
    cache: PathBuf,
}
type Shared = Arc<App>;
const PREFIX: &str = "/app/fn-desktop";
fn one<'a>(h: &'a HeaderMap, name: &str) -> Option<&'a str> {
    let mut all = h.get_all(name).iter();
    let first = all.next()?.to_str().ok()?;
    if all.next().is_some() || first.trim().is_empty() {
        None
    } else {
        Some(first)
    }
}
fn admin(h: &HeaderMap) -> bool {
    one(h, "x-trim-userid").is_some() && matches!(one(h, "x-trim-isadmin"), Some("1" | "true"))
}
async fn guard(State(dev): State<Option<String>>, mut req: Request, next: Next) -> Response {
    if req.uri().path() == PREFIX {
        let target = match req.uri().query() {
            Some(q) => format!("/app/fn-desktop/?{q}"),
            None => "/app/fn-desktop/".to_owned(),
        };
        return Redirect::temporary(&target).into_response();
    }
    if let Some(password) = dev {
        let expected = format!("Basic {}", STANDARD.encode(format!("admin:{password}")));
        if !bool::from(
            one(req.headers(), "authorization")
                .unwrap_or("")
                .as_bytes()
                .ct_eq(expected.as_bytes()),
        ) {
            return (
                Code::UNAUTHORIZED,
                [("WWW-Authenticate", "Basic realm=\"fn-desktop\"")],
            )
                .into_response();
        }
        req.headers_mut()
            .insert("x-trim-userid", "preview".parse().unwrap());
    } else if !admin(req.headers()) {
        return Code::FORBIDDEN.into_response();
    }
    if req.method() == Method::POST
        && (one(req.headers(), "x-fn-desktop") != Some("1")
            || one(req.headers(), "content-type") != Some("application/json"))
    {
        return Code::FORBIDDEN.into_response();
    }
    let mut res = next.run(req).await;
    for (key, value) in [
        ("cache-control", "no-store"),
        ("x-content-type-options", "nosniff"),
        (
            "content-security-policy",
            "default-src 'self'; object-src 'none'; frame-ancestors 'self'; base-uri 'none'",
        ),
    ] {
        res.headers_mut().insert(key, value.parse().unwrap());
    }
    res
}
#[derive(Deserialize, Default)]
#[serde(default, deny_unknown_fields)]
struct Access {
    origin: String,
    code: String,
    username: String,
    password: String,
    sign: Option<Sign>,
    action: String,
}
fn sign_file() -> Sign {
    env::var("TRIM_PKGETC")
        .ok()
        .and_then(|d| fs::read(Path::new(&d).join("tv-sign.json")).ok())
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or_default()
}
impl App {
    async fn connect(self: &Arc<Self>, uid: String, q: Access) -> tv::Result<Value> {
        let lock = self.sync.clone().try_lock_owned().map_err(|_| "busy")?;
        let origin = self.origin.read().await.clone();
        if origin.is_empty() {
            return Err("unconfigured");
        }
        if q.origin != origin && (q.action == "login" || !q.code.is_empty() || q.sign.is_some()) {
            return Err("changed");
        }
        let jar = {
            let mut sessions = self.sessions.lock().await;
            sessions.retain(|_, v| v.0.elapsed() < Duration::from_secs(900));
            sessions
                .entry(uid.clone())
                .or_insert_with(|| {
                    (
                        Instant::now(),
                        Arc::new(library::hash(&format!(
                            "{uid}:{:?}",
                            std::time::SystemTime::now()
                        ))),
                    )
                })
                .1
                .clone()
        };
        if q.action == "probe" || q.action.is_empty() {
            let sign = q.sign.unwrap_or_else(sign_file);
            let configured = !sign.extra.is_empty() && !sign.prefix.is_empty();
            let api = Tv::new(origin, jar, sign)?;
            match api.probe(&q.code).await {
                Err("signature") if !configured => return Err("setup"),
                Err("access") if !q.code.is_empty() => return Err("denied"),
                Err(e) => return Err(e),
                _ => (),
            }
            return Ok(json!({"state":if configured{"reachable"}else{"setup"}}));
        }
        if q.action == "logout" {
            self.sessions.lock().await.clear();
            let _ = ipc::request("film", json!({"op":"logout"})).await;
            self.publish(self.active_base.read().await.clone(), None, String::new())
                .await?;
            *self.progress.write().await = json!({"state":"idle"});
            return Ok(json!({"state":"idle"}));
        }
        let api = match q.action.as_str() {
            "sync" => {
                let lib = self.library.read().await;
                if lib.owner != uid {
                    return Err("login");
                }
                lib.tv.clone().ok_or("login")?
            }
            "login" if !q.username.is_empty() && !q.password.is_empty() => {
                let sign = q.sign.unwrap_or_else(sign_file);
                if sign.prefix.is_empty() || sign.extra.is_empty() {
                    return Err("setup");
                }
                let mut api = Tv::new(origin, jar, sign)?;
                api.probe(&q.code).await?;
                api.login(&q.username, &q.password).await?;
                api
            }
            _ => return Err("login"),
        };
        if native::enabled() {
            if uid == "tv-local" {
                let _guard = self.commands.lock().await;
                *self.library.write().await = Library {
                    items: self.active_base.read().await.clone(),
                    tv: Some(api),
                    owner: uid,
                };
            } else {
                self.publish(self.active_base.read().await.clone(), Some(api), uid)
                    .await?;
            }
            let result = json!({"state":"ready","onDemand":true});
            *self.progress.write().await = result.clone();
            return Ok(result);
        }
        *self.progress.write().await = json!({"state":"listing"});
        let app = self.clone();
        // Move the exclusive sync guard into the job, including the final skin swap.

        tokio::spawn(async move {
            let _lock = lock;
            let result = tokio::time::timeout(Duration::from_secs(600), app.refresh(api, uid))
                .await
                .unwrap_or(Err("timeout"));
            *app.progress.write().await = result.unwrap_or_else(|state| json!({"state":state}));
        });
        Ok(json!({"state":"listing"}))
    }
    async fn refresh(&self, api: Tv, uid: String) -> tv::Result<Value> {
        let mut items = api.list().await?;
        let count = items.len();
        let episodes = items.iter().filter(|e| !e.season.is_empty()).count();
        *self.progress.write().await = json!({"state":"posters","count":count});
        let covers = api.posters(&self.cache, &mut items).await;
        // Keep seasons together, with illustrated cards first inside each library.
        items.sort_by_key(|item| item.poster.is_empty());
        items.extend(self.active_base.read().await.clone());
        let updated = self.publish(items, Some(api), uid).await?;
        Ok(
            json!({"state":"ready","count":count,"movies":count-episodes,"episodes":episodes,"covers":covers,"updated":updated}),
        )
    }
    async fn publish(&self, items: Vec<Item>, tv: Option<Tv>, owner: String) -> tv::Result<bool> {
        let _guard = self.commands.lock().await;

        if native::enabled() {
            *self.library.write().await = Library { items, tv, owner };
            native::key("Refresh");
            return Ok(true);
        }
        let items = tokio::task::spawn_blocking(move || skin::publish(&items).map(|_| items))
            .await
            .map_err(|_| "disk")?
            .map_err(|_| "disk")?;
        *self.library.write().await = Library { items, tv, owner };
        Ok(self.call("Fn.Refresh", json!({})).await.is_ok())
    }
}
async fn access(State(app): State<Shared>, h: HeaderMap, Json(q): Json<Access>) -> Json<Value> {
    Json(
        app.connect(h["x-trim-userid"].to_str().unwrap().into(), q)
            .await
            .unwrap_or_else(|state| json!({"state":state})),
    )
}
async fn get_origin(State(app): State<Shared>) -> Json<Value> {
    Json(json!({"origin":app.origin.read().await.clone()}))
}
#[derive(Deserialize)]
struct Switch {
    origin: String,
    previous: String,
}
async fn switch(State(app): State<Shared>, Json(q): Json<Switch>) -> Result<Json<Value>, Code> {
    let next = tv::normalize(&q.origin).map_err(|_| Code::BAD_REQUEST)?;
    let _lock = app.sync.try_lock().map_err(|_| Code::CONFLICT)?;
    let mut current = app.origin.write().await;
    if q.previous != *current {
        return Err(Code::CONFLICT);
    }
    if next != *current {
        if let Ok(dir) = env::var("TRIM_PKGETC") {
            let file = Path::new(&dir).join("tv-origin");
            let tmp = file.with_extension("new");
            fs::write(&tmp, &next)
                .and_then(|_| fs::rename(tmp, file))
                .map_err(|_| Code::INTERNAL_SERVER_ERROR)?;
        }
        app.sessions.lock().await.clear();
        let _ = ipc::request("film", json!({"op":"logout"})).await;
        *current = next.clone();
        *app.progress.write().await = json!({"state":"idle"});
        app.publish(app.active_base.read().await.clone(), None, String::new())
            .await
            .map_err(|_| Code::INTERNAL_SERVER_ERROR)?;
    }
    Ok(Json(json!({"origin":next})))
}
async fn devices() -> Json<Value> {
    fn entries(dir: &str) -> Option<Vec<String>> {
        let mut names = fs::read_dir(dir)
            .ok()?
            .filter_map(Result::ok)
            .filter_map(|e| e.file_name().into_string().ok())
            .collect::<Vec<_>>();
        names.sort();
        Some(names)
    }
    let bluetooth = entries("/sys/class/bluetooth").map(|names| {
        names
            .into_iter()
            .filter(|n| {
                n.strip_prefix("hci")
                    .is_some_and(|i| !i.is_empty() && i.bytes().all(|b| b.is_ascii_digit()))
            })
            .collect::<Vec<_>>()
    });
    let network = entries("/sys/class/net").map(|names| {
        names
            .into_iter()
            .filter(|n| n != "lo")
            .map(|name| {
                let state = fs::read_to_string(
                    PathBuf::from("/sys/class/net")
                        .join(&name)
                        .join("operstate"),
                )
                .ok();
                json!({"name":name,"state":state.as_deref().map(str::trim)})
            })
            .collect::<Vec<_>>()
    });
    Json(json!({"bluetooth":bluetooth,"network":network}))
}
async fn display(State(app): State<Shared>) -> Json<Value> {
    let labels = app.call("Fn.Display", json!({})).await.unwrap_or_default();
    let fps = labels["Player.Process(videofps)"]
        .as_str()
        .and_then(controller::output_policy::measured_fps);
    let mut outputs = vec![];
    if let Ok(drm) = fs::read_dir("/sys/class/drm") {
        for entry in drm.flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            if !name.starts_with("card") || !(name.contains("-HDMI-") || name.contains("-DP-")) {
                continue;
            }
            let read = |file: &str| {
                fs::read_to_string(entry.path().join(file))
                    .unwrap_or_default()
                    .trim()
                    .to_owned()
            };
            outputs.push(json!({"name":name,"status":read("status"),"enabled":read("enabled")}));
        }
    }
    Json(json!({
        "outputs":outputs,"resolution":labels["System.ScreenResolution"],
        "supported":labels["System.SupportedHDRTypes"],"source":labels["VideoPlayer.HdrType"],
        "sourceFps":fps,"decoder":labels["Player.Process(videodecoder)"],"outputHdr":null
    }))
}
async fn directories() -> Json<Vec<Value>> {
    let selected = library::roots();
    Json(library::grants().iter().map(|p|json!({"id":library::hash(p.to_str().unwrap()),"name":p.display().to_string(),"selected":selected.contains(p)})).collect())
}
async fn save_directories(
    State(app): State<Shared>,
    Json(ids): Json<Vec<String>>,
) -> Result<Json<Value>, Code> {
    let _lock = app.commands.lock().await;
    let file = library::root_file().ok_or(Code::CONFLICT)?;
    let allowed = library::grants();
    let mut selected = Vec::new();
    for id in ids {
        let path = allowed
            .iter()
            .find(|p| library::hash(p.to_str().unwrap()) == id)
            .ok_or(Code::BAD_REQUEST)?;
        selected.push(path.to_str().unwrap())
    }
    let temp = file.with_extension("new");
    fs::write(&temp, selected.join(":"))
        .and_then(|_| fs::rename(temp, file))
        .map_err(|_| Code::INTERNAL_SERVER_ERROR)?;
    Ok(Json(json!({"count":selected.len()})))
}
async fn cover(State(app): State<Shared>, Param(id): Param<String>) -> Result<Response, Code> {
    let lib = app.library.read().await;
    let e = lib
        .items
        .iter()
        .find(|e| e.kind == "picture" && e.id == id || !e.cover.is_empty() && e.cover == id)
        .ok_or(Code::NOT_FOUND)?;
    let file = PathBuf::from(if e.kind == "picture" {
        &e.uri
    } else {
        &e.poster
    });
    drop(lib);
    if !library::plain(&file) {
        return Err(Code::NOT_FOUND);
    }
    let raw = tokio::fs::read(file).await.map_err(|_| Code::NOT_FOUND)?;
    let mime = if raw.starts_with(b"\x89PNG") {
        "image/png"
    } else if raw.starts_with(b"RIFF") {
        "image/webp"
    } else {
        "image/jpeg"
    };
    Ok(([("content-type", mime)], Body::from(raw)).into_response())
}
fn readable(v: &Value, path: &str) -> bool {
    v["code"] == 0
        && v["data"].as_array().is_some_and(|rows| {
            rows.iter()
                .any(|e| e["path"] == path && e["readable"] == true)
        })
}
async fn user_can_read(uid: u32, path: &str) -> bool {
    user_can_read_batch(uid, &[path]).await
}
async fn user_can_read_batch(uid: u32, paths: &[&str]) -> bool {
    let Ok(token) = env::var("TRIM_API_TOKEN") else {
        return false;
    };
    let socket = env::var("FN_ACL_SOCKET")
        .unwrap_or_else(|_| "/var/run/trim_open_gateway_apiscope.socket".into());
    let Ok(client) = reqwest::Client::builder()
        .no_proxy()
        .unix_socket(PathBuf::from(socket))
        .redirect(reqwest::redirect::Policy::none())
        .timeout(Duration::from_secs(3))
        .build()
    else {
        return false;
    };
    let payload = json!({"reqId":"open-path","req":"trim.file.checkUserACL","appName":"fn-desktop","data":{"uid":uid,"path":paths}});
    let Ok(res) = client
        .post("http://localhost/api/v1/trimapp")
        .bearer_auth(token)
        .json(&payload)
        .send()
        .await
    else {
        return false;
    };
    res.status().is_success()
        && res
            .json::<Value>()
            .await
            .is_ok_and(|v| paths.iter().all(|path| readable(&v, path)))
}

async fn control(State(app): State<Shared>, headers: HeaderMap, body: axum::body::Bytes) -> Code {
    let Ok(cmd) = serde_json::from_slice::<player::Command>(&body) else {
        return Code::BAD_REQUEST;
    };
    if native::enabled() && cmd.action == "text" {
        if cmd.text.len() > 4000
            || cmd.text.contains('\0')
            || cmd.focus.is_empty()
            || cmd.session.is_empty()
        {
            return Code::UNPROCESSABLE_ENTITY;
        }
        let q = json!({"op":"text","text":cmd.text,"session":cmd.session,"focus":cmd.focus,"done":cmd.done,"manual":cmd.manual});
        return if native::input(q).await == true {
            Code::ACCEPTED
        } else {
            Code::UNPROCESSABLE_ENTITY
        };
    }
    if native::enabled()
        && matches!(
            cmd.action.as_str(),
            "Left" | "Right" | "Up" | "Down" | "Back" | "Home" | "Select"
        )
    {
        if native::key(&cmd.action) {
            return Code::ACCEPTED;
        }
        return Code::SERVICE_UNAVAILABLE;
    }
    if cmd.action == "openPath" {
        let Some(uid) = one(&headers, "x-trim-userid").and_then(|s| s.parse::<u32>().ok()) else {
            return Code::FORBIDDEN;
        };
        if !library::allowed(&cmd.path, 0, &library::roots())
            || !user_can_read(uid, &cmd.path).await
        {
            return Code::FORBIDDEN;
        }
    }
    app.command(cmd).await.err().unwrap_or(Code::ACCEPTED)
}
#[derive(Deserialize, Default)]
#[serde(default)]
struct Browse {
    kind: String,
    q: String,
    page: usize,
}
fn page_of(items: &[Item], query: Browse) -> Value {
    const SIZE: usize = 24;
    let needle = query.q.trim().to_lowercase();
    let mut covers = Vec::new();
    let mut channels = 0;
    let mut hits = Vec::new();
    for item in items {
        if item.kind == "live" {
            channels += 1
        }
        if query.kind == "summary" {
            if covers.len() < 5 && !item.cover.is_empty() && !covers.contains(&&item.cover) {
                covers.push(&item.cover)
            }
            continue;
        }
        let visible = match query.kind.as_str() {
            "files" => item.kind != "live",
            "audio" | "live" | "picture" => item.kind == query.kind,
            _ => false,
        };
        if visible
            && (needle.is_empty()
                || [&item.title, &item.group, &item.artist, &item.library]
                    .iter()
                    .any(|s| s.to_lowercase().contains(&needle)))
        {
            hits.push(item)
        }
    }
    let pages = hits.len().div_ceil(SIZE).max(1);
    let page = query.page.clamp(1, pages);
    let rows = hits
        .iter()
        .skip((page - 1) * SIZE)
        .take(SIZE)
        .map(|e| json!({"id":e.id,"title":e.title,"group":e.group,"artist":e.artist,"kind":e.kind}))
        .collect::<Vec<_>>();
    json!({"channels":channels,"count":items.len(),"covers":covers,"total":hits.len(),"page":page,"pages":pages,"rows":rows})
}

async fn live_items(q: Value) -> Result<Vec<Item>, Code> {
    let answer = ipc::request("live", q).await.map_err(|e| {
        if e == "invalid" {
            Code::BAD_REQUEST
        } else {
            Code::SERVICE_UNAVAILABLE
        }
    })?;
    let mut items = Vec::new();
    let mut seen = std::collections::HashSet::new();
    for row in answer.as_array().ok_or(Code::BAD_GATEWAY)? {
        let Some(uri) = row[2].as_str() else { continue };
        if uri.contains(['\r', '\n', '|', '\\', ' '])
            || !seen.insert(uri)
            || !reqwest::Url::parse(uri).is_ok_and(|u| {
                matches!(u.scheme(), "http" | "https")
                    && u.has_host()
                    && u.username().is_empty()
                    && u.password().is_none()
            })
        {
            continue;
        }
        let mut e = library::new("live", row[0].as_str().unwrap_or("频道"), uri);
        e.group = row[1].as_str().unwrap_or_default().into();
        items.push(e);
    }
    Ok(items)
}
async fn import_live(State(app): State<Shared>, Json(q): Json<Value>) -> Result<Json<Value>, Code> {
    let _lock = app.sync.try_lock().map_err(|_| Code::CONFLICT)?;
    let items = if let Some(url) = q["subscription"].as_str().filter(|s| s.len() <= 4096) {
        live_items(json!({"op":"subscribe","url":url})).await?
    } else {
        let m3u = q["m3u"]
            .as_str()
            .filter(|v| v.len() <= 1024 * 1024)
            .ok_or(Code::BAD_REQUEST)?;
        live_items(json!({"op":"replace","m3u":m3u})).await?
    };
    let count = items.len();
    app.replace_channels(items).await?;
    Ok(Json(json!({"count":count})))
}
impl App {
    async fn replace_channels(&self, mut channels: Vec<Item>) -> Result<(), Code> {
        let mut base = self.base.clone();
        base.retain(|e| e.kind != "live");
        if self.registry.read().await.iter().any(|a| a.id == "live") {
            for e in self.base.iter().filter(|e| e.kind == "live") {
                if !channels.iter().any(|c| c.id == e.id) {
                    channels.push(e.clone())
                }
            }
        }
        base.extend(channels);
        *self.active_base.write().await = base.clone();
        let lib = self.library.read().await;
        let (tv, owner) = (lib.tv.clone(), lib.owner.clone());
        let mut items = lib
            .items
            .iter()
            .filter(|e| !e.guid.is_empty())
            .cloned()
            .collect::<Vec<_>>();
        drop(lib);
        items.extend(base);
        self.publish(items, tv, owner)
            .await
            .map_err(|_| Code::INTERNAL_SERVER_ERROR)?;
        Ok(())
    }
}
async fn discover() -> std::io::Result<Vec<apps::DesktopApp>> {
    let (film, live) = tokio::join!(
        ipc::request("film", json!({"op":"ping"})),
        ipc::request("live", json!({"op":"ping"}))
    );
    let mut apps = apps::load()?;
    apps.retain(|a| match a.id.as_str() {
        "film" => film.is_ok(),
        "live" => live.is_ok(),
        "music" => false,
        _ => true,
    });
    if native::enabled() {
        for id in apps::installed_providers() {
            if apps.iter().any(|a| a.id == id) {
                continue;
            }
            if let Ok(Ok(v)) = tokio::time::timeout(
                Duration::from_millis(500),
                ipc::request(&id, json!({"op":"registration"})),
            )
            .await
                && let Ok(a) = serde_json::from_value::<apps::DesktopApp>(v)
                && a.id == id
                && apps::valid(&a, &apps)
            {
                apps.push(a)
            }
        }
    }
    Ok(apps)
}
async fn monitor(app: Shared) {
    loop {
        tokio::time::sleep(Duration::from_secs(5)).await;
        let Ok(next) = discover().await else { continue };
        if *app.registry.read().await == next {
            continue;
        }
        let Ok(_guard) = app.sync.try_lock() else {
            continue;
        };
        let film = next.iter().any(|a| a.id == "film");
        let live = next.iter().any(|a| a.id == "live");
        let channels = if live {
            let Ok(v) = live_items(json!({"op":"get"})).await else {
                continue;
            };
            v
        } else {
            Vec::new()
        };
        if !film {
            app.sessions.lock().await.clear();
            *app.progress.write().await = json!({"state":"idle"});
            let mut lib = app.library.write().await;
            lib.items.retain(|e| e.guid.is_empty());
            lib.tv = None;
            lib.owner.clear();
        }
        if !native::enabled() && apps::install(&next).is_err() {
            continue;
        }
        let previous = std::mem::replace(&mut *app.registry.write().await, next);
        if app.replace_channels(channels).await.is_err() {
            *app.registry.write().await = previous
        }
    }
}

fn router(app: Shared, dev: Option<String>) -> Router {
    let routes = Router::new()
        .route(
            "/api/input",
            get(|| async { Json(native::input(json!({"op":"focus"})).await) }),
        )
        .route(
            "/",
            get(|| async { axum::response::Html(include_str!("../web/index.html")) }),
        )
        .route(
            "/app.js",
            get(|| async {
                (
                    [("content-type", "text/javascript; charset=utf-8")],
                    concat!(
                        include_str!("../web/app.js"),
                        "\n;\n",
                        include_str!("../web/glass.js")
                    ),
                )
            }),
        )
        .route(
            "/style.css",
            get(|| async {
                (
                    [("content-type", "text/css; charset=utf-8")],
                    concat!(
                        include_str!("../web/glass.css"),
                        "\n",
                        include_str!("../web/style.css")
                    ),
                )
            }),
        )
        .route(
            "/api/browse",
            get(
                |State(a): State<Shared>,
                 axum::extract::Query(query): axum::extract::Query<Browse>| async move {
                    Json(page_of(&a.library.read().await.items, query))
                },
            ),
        )
        .route(
            "/api/media",
            get(
                |State(a): State<Shared>| async move { Json(a.library.read().await.items.clone()) },
            ),
        )
        .route(
            "/api/state",
            get(|State(a): State<Shared>| async move { Json(a.status().await.0) }),
        )
        .route(
            "/api/film-status",
            get(|State(a): State<Shared>| async move { Json(a.progress.read().await.clone()) }),
        )
        .route("/api/film-roots", get(directories).post(save_directories))
        .route("/api/film-origin", get(get_origin).post(switch))
        .route(
            "/api/apps",
            get(|State(a): State<Shared>| async move { Json(a.registry.read().await.clone()) }),
        )
        .route("/api/display", get(display))
        .route("/api/devices", get(devices))
        .route(
            "/wallpaper.png",
            get(|| async {
                (
                    [("content-type", "image/png")],
                    include_bytes!("../kodi/ui/dusk.png").as_slice(),
                )
            }),
        )
        .route(
            "/api/live",
            post(import_live).layer(DefaultBodyLimit::max(2 << 20)),
        )
        .route("/api/film-access", post(access))
        .route("/api/control", post(control))
        .route("/api/cover/{id}", get(cover))
        .with_state(app);
    Router::new()
        .merge(routes.clone())
        .nest(PREFIX, routes)
        .route(
            "/app/fn-desktop/",
            get(|| async { axum::response::Html(include_str!("../web/index.html")) }),
        )
        .layer(DefaultBodyLimit::max(16384))
        .layer(middleware::from_fn_with_state(dev, guard))
}
async fn selections(app: Shared, sock: UnixDatagram) {
    let mut buf = [0; 66];
    let jobs = Arc::new(tokio::sync::Semaphore::new(3));
    while let Ok(n) = sock.recv(&mut buf).await {
        if n == 65 && buf[0] == b'@' && buf[1..n].iter().all(u8::is_ascii_hexdigit) {
            let key = String::from_utf8_lossy(&buf[1..n]);
            let lib = app.library.read().await;
            if let (Some(api), Some(e), Ok(permit)) = (
                lib.tv.clone(),
                lib.items
                    .iter()
                    .find(|e| !e.guid.is_empty() && e.id == key)
                    .cloned(),
                jobs.clone().try_acquire_owned(),
            ) {
                let dir = app.cache.clone();
                tokio::spawn(async move {
                    let _permit = permit;
                    let _ = api.artwork(&dir, &e).await;
                });
            }
            continue;
        }
        if n != 64 || !buf[..n].iter().all(u8::is_ascii_hexdigit) {
            continue;
        }
        let id = String::from_utf8_lossy(&buf[..n]).to_string();
        if app
            .command(player::Command {
                action: "open".into(),
                id,
                ..Default::default()
            })
            .await
            .is_err()
        {
            let _ = app.call("Fn.Unavailable", json!({})).await;
        }
    }
}
#[tokio::main]
async fn main() -> std::io::Result<()> {
    let args: Vec<_> = env::args().collect();
    let arg = |key: &str, other: &str| {
        args.windows(2)
            .find(|a| a[0] == key)
            .map(|a| a[1].clone())
            .unwrap_or_else(|| other.to_owned())
    };
    let dev = args.iter().any(|a| a == "-dev");
    if !dev && unsafe { libc::geteuid() } == 0 {
        return Err(std::io::Error::other("请以应用用户运行"));
    }
    let base = library::local(&arg("-media", ""))?;
    let registry = if dev {
        apps::load()?
    } else {
        discover().await?
    };
    let mut items = base.clone();
    if registry.iter().any(|a| a.id == "live") {
        let extra = live_items(json!({"op":"get"})).await.unwrap_or_default();
        for e in extra {
            if !items.iter().any(|x| x.id == e.id) {
                items.push(e)
            }
        }
    } else {
        items.retain(|e| e.kind != "live");
    }
    if !native::enabled() {
        apps::install(&registry)?;
        skin::publish(&items)?;
    }
    let app = Arc::new(App {
        origin: RwLock::new(tv::origin().unwrap_or_default()),
        registry: RwLock::new(registry),
        socket: arg("-player", "player.sock"),
        commands: Mutex::new(()),
        sessions: Mutex::new(HashMap::new()),
        sync: Arc::new(Mutex::new(())),
        progress: RwLock::new(json!({"state":"idle"})),
        base,
        active_base: RwLock::new(items.clone()),
        library: RwLock::new(Library {
            items,
            tv: None,
            owner: String::new(),
        }),
        cache: PathBuf::from(env::var("TRIM_PKGVAR").unwrap_or_else(|_| "private".into()))
            .join("posters"),
    });
    if native::enabled() {
        native::serve(app.clone()).await?;
        let target = app.clone();
        tokio::spawn(async move {
            if ipc::serve("desktop", move |q| media_open::open(target.clone(), q))
                .await
                .is_err()
            {
                eprintln!("media.open unavailable")
            }
        });
    } else if let Ok(path) = env::var("FN_CATALOG") {
        let name = format!("{path}.sock");
        if let Err(e) = fs::remove_file(&name)
            && e.kind() != std::io::ErrorKind::NotFound
        {
            return Err(e);
        }
        let socket = UnixDatagram::bind(name)?;
        tokio::spawn(selections(app.clone(), socket));
    }
    if dev {
        let pw = env::var("FN_DEV_PASSWORD").unwrap_or_default();
        assert!(pw.len() >= 12);
        axum::serve(
            TcpListener::bind("127.0.0.1:18776").await?,
            router(app, Some(pw)),
        )
        .await
    } else {
        tokio::spawn(monitor(app.clone()));
        let path = arg("-socket", "app.sock");
        let listener = UnixListener::bind(&path)?;
        fs::set_permissions(path, fs::Permissions::from_mode(0o600))?;
        axum::serve(listener, router(app, None)).await
    }
}

#[cfg(test)]
mod tests;
