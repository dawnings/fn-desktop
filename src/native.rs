//! Private, same-uid channel for the native shell. Never export provider
//! credentials, streaming URLs, artwork paths or filesystem paths to apps.
use super::*;
use std::io;
use tokio::io::{AsyncReadExt, AsyncWriteExt};

pub fn enabled() -> bool {
    std::env::var_os("FN_NATIVE").is_some()
}
fn eligible(e: &Item, app: &str) -> bool {
    match app {
        "film" => e.kind == "video" && !e.guid.is_empty(),
        "live" => e.kind == "live",
        "files" => e.kind == "video" && e.guid.is_empty() && e.external.is_none(),
        _ => false,
    }
}
async fn film_page(app: &Shared, q: &Value) -> tv::Result<Value> {
    let api = app.library.read().await.tv.clone().ok_or("login")?;
    let op = q["op"].as_str().ok_or("api")?;
    let data = api.request(op, q.clone()).await?;
    if matches!(op, "libraries" | "description") {
        return Ok(data);
    }
    let mut page = Tv::decode_rows(&data["rows"])?;
    if op == "shelf" {
        api.posters(&app.cache, &mut page).await;
    }
    let rows = page
        .iter()
        .map(|e| {
            let mut v = json!(e);
            if !e.season.is_empty() {
                v["season"] = json!(true);
                v["episode"] = json!(e.episode);
            }
            v
        })
        .collect::<Vec<_>>();
    let mut lib = app.library.write().await;
    if !lib
        .tv
        .as_ref()
        .is_some_and(|current| current.same_session(&api))
    {
        return Err("login");
    }
    lib.items.retain(|e| {
        !eligible(e, "film") || (op == "season" && (e.season.is_empty() || e.season == e.guid))
    });
    lib.items.extend(page);
    Ok(json!({"total":data["total"],"items":rows}))
}
async fn respond(app: &Shared, q: Value) -> Value {
    let name = q["app"].as_str().unwrap_or_default();
    let id = q["id"].as_str().unwrap_or_default();
    match q["op"].as_str() {
        Some("filmAuth") => {
            let origin = app.origin.read().await.clone();
            let mut result = {
                let request = Access {
                    origin: q["origin"].as_str().unwrap_or(&origin).into(),
                    code: library::text(&q, "code").into(),
                    action: library::text(&q, "action").into(),
                    username: library::text(&q, "username").into(),
                    password: library::text(&q, "password").into(),
                    sign: None,
                };
                if !matches!(request.action.as_str(), "probe" | "login") {
                    return Value::Null;
                }
                app.connect("tv-local".into(), request)
                    .await
                    .unwrap_or_else(|state| json!({"state":state}))
            };
            result["origin"] = json!(origin);
            result
        }
        Some("apps") => json!(*app.registry.read().await),
        Some("libraries" | "shelf" | "season" | "description") => film_page(app, &q)
            .await
            .unwrap_or_else(|err| json!({"error":err})),
        Some("catalog") if name == "film" => Value::Null,
        Some("catalog") => {
            let lib = app.library.read().await;
            Value::Array(
                lib.items
                    .iter()
                    .filter(|e| eligible(e, name))
                    .map(|e| {
                        let mut row = json!(e);
                        if !e.season.is_empty() {
                            row["season"] = json!(library::hash(&e.season));
                            row["episode"] = json!(e.episode)
                        }
                        row
                    })
                    .collect(),
            )
        }
        Some("prefetch") => {
            static JOBS: tokio::sync::Semaphore = tokio::sync::Semaphore::const_new(2);
            let lib = app.library.read().await;
            if let Some(item) = lib
                .items
                .iter()
                .find(|e| eligible(e, "film") && e.id == id)
                .cloned()
                && let Some(api) = lib.tv.clone()
                && let Ok(permit) = JOBS.try_acquire()
            {
                let dir = app.cache.clone();
                tokio::spawn(async move {
                    let _permit = permit;
                    let _ = api.artwork(&dir, &item).await;
                });
                return json!(true);
            }
            json!(false)
        }
        Some("open") => {
            if !app
                .library
                .read()
                .await
                .items
                .iter()
                .any(|e| e.id == id && eligible(e, name))
            {
                return json!(false);
            }
            json!(
                app.command(player::Command {
                    action: "open".into(),
                    id: id.into(),
                    ..Default::default()
                })
                .await
                .is_ok()
            )
        }
        Some("state") => app.status().await.0,
        Some("stop") => json!(
            app.command(player::Command {
                action: "stop".into(),
                ..Default::default()
            })
            .await
            .is_ok()
        ),
        _ => Value::Null,
    }
}
pub async fn serve(app: Shared) -> io::Result<()> {
    let path = env::var("FN_NATIVE").unwrap();
    if Path::new(&path).exists() {
        fs::remove_file(&path)?
    }
    let listener = UnixListener::bind(path)?;
    tokio::spawn(async move {
        while let Ok((mut stream, _)) = listener.accept().await {
            if !stream
                .peer_cred()
                .is_ok_and(|cred| cred.uid() == unsafe { libc::geteuid() })
            {
                continue;
            }
            let app = app.clone();
            tokio::spawn(async move {
                let _ = tokio::time::timeout(Duration::from_secs(65), async {
                    let size = stream.read_u32().await?;
                    if size > 32768 {
                        return Ok::<_, io::Error>(());
                    }
                    let mut buf = vec![0; size as usize];
                    stream.read_exact(&mut buf).await?;
                    let q: Value = serde_json::from_slice(&buf)?;
                    let data = if q["op"] == "cover" {
                        let lib = app.library.read().await;
                        let path = lib
                            .items
                            .iter()
                            .find(|e| {
                                eligible(e, "film") && !e.cover.is_empty() && q["id"] == e.cover
                            })
                            .map(|e| e.poster.clone());
                        drop(lib);
                        if let Some(p) = path
                            && Path::new(&p).starts_with(&app.cache)
                            && library::plain(Path::new(&p))
                            && fs::metadata(&p)?.len() <= 16 << 20
                        {
                            tokio::fs::read(p).await.unwrap_or_default()
                        } else {
                            vec![]
                        }
                    } else {
                        serde_json::to_vec(&respond(&app, q).await)?
                    };
                    stream.write_u32(data.len() as u32).await?;
                    stream.write_all(&data).await
                })
                .await;
            });
        }
    });
    Ok(())
}
pub fn key(key: &str) -> bool {
    if !enabled() {
        return false;
    }
    let path = format!("{}.keys", env::var("FN_NATIVE").unwrap());
    std::os::unix::net::UnixDatagram::unbound()
        .and_then(|s| {
            s.set_nonblocking(true)?;
            s.send_to(key.as_bytes(), path)
        })
        .is_ok()
}

// Separate control channel. No fallback to the player when the seat is unavailable.
pub async fn input(q: Value) -> Value {
    use std::sync::atomic::{AtomicU64, Ordering};
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let Some(dir) = env::var_os("FN_DISPLAY_DIR").map(PathBuf::from) else {
        return Value::Null;
    };
    let file = dir.join(format!(
        "i{}-{}",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    ));
    let Ok(sock) = UnixDatagram::bind(&file) else {
        return Value::Null;
    };
    struct Cleanup(PathBuf);
    impl Drop for Cleanup {
        fn drop(&mut self) {
            let _ = fs::remove_file(&self.0);
        }
    }
    let _cleanup = Cleanup(file);
    let mut buf = [0u8; 2048];
    if sock.connect(dir.join("control")).is_ok()
        && sock.send(q.to_string().as_bytes()).await.is_ok()
        && let Ok(Ok(n)) =
            tokio::time::timeout(Duration::from_millis(800), sock.recv(&mut buf)).await
    {
        return serde_json::from_slice(&buf[..n]).unwrap_or_default();
    }
    Value::Null
}
