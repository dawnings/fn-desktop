#[path = "../../providers/live/admin.rs"]
mod admin;
#[path = "../../sdk/admin/gateway.rs"]
mod gateway;
#[path = "../ipc.rs"]
mod ipc;
#[allow(dead_code)]
#[path = "../library.rs"]
mod library;
use serde_json::{Value, json};
use std::{env, fs, path::PathBuf, sync::Arc};
#[tokio::main]
async fn main() -> std::io::Result<()> {
    let path = PathBuf::from(env::var_os("TRIM_PKGVAR").ok_or(std::io::ErrorKind::NotFound)?)
        .join("channels.m3u");
    let lock = Arc::new(tokio::sync::Mutex::new(()));
    let run = move |q: Value| {
        let path = path.clone();
        let lock = lock.clone();
        async move {
            let _guard = lock.lock().await;
            let op = library::text(&q, "op");
            if op == "admin.settings" {
                return admin::settings(&path, &q["data"]);
            }
            let mut url = None;
            let data = match op {
                "subscribe" => {
                    let (data, source) = admin::subscription(&path, &q["url"]).await?;
                    url = Some(source);
                    data
                }
                "get" | "adjacent" => match fs::read_to_string(&path) {
                    Ok(s) => s,
                    Err(e) if e.kind() == std::io::ErrorKind::NotFound => String::new(),
                    _ => return Err("disk"),
                },
                "replace" => q["m3u"].as_str().ok_or("invalid")?.to_owned(),
                _ => return Err("invalid"),
            };
            if data.len() > 1024 * 1024 {
                return Err("invalid");
            }
            let mut items = Vec::new();
            library::channels(&data, &mut items);
            if op == "adjacent" {
                let mut seen = std::collections::HashSet::new();
                items.retain(|e| seen.insert(e.id.clone()));
                let n = items.len();
                let index = items.iter().position(|e| q["id"] == e.id).ok_or("item")?;
                let delta = if q["reverse"] == true { n - 1 } else { 1 };
                return Ok(json!(items[(index + delta) % n].id));
            }
            if matches!(op, "replace" | "subscribe") {
                if items.is_empty() || items.len() > 5000 {
                    return Err("invalid");
                }
                if let Some(u) = url {
                    fs::write(path.with_extension("url"), u).map_err(|_| "disk")?
                }
                let tmp = path.with_extension("new");
                fs::write(&tmp, &data)
                    .and_then(|_| fs::rename(tmp, &path))
                    .map_err(|_| "disk")?;
            }
            Ok(Value::Array(
                items
                    .into_iter()
                    .map(|e| json!([e.title, e.group, e.uri]))
                    .collect(),
            ))
        }
    };
    tokio::select! {v=ipc::serve("live",run.clone())=>v,v=gateway::serve("live","肥牛直播",include_str!("../../providers/live/admin.js"),run)=>v}
}
