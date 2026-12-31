//! Called only on the peer-checked application endpoint, never by the admin control API.
use super::*;
pub async fn open(app: Shared, q: Value) -> Result<Value, &'static str> {
    if q["op"] != "media.open" {
        return Err("invalid");
    }
    let uid = q["uid"]
        .as_u64()
        .and_then(|u| u32::try_from(u).ok())
        .ok_or("invalid")?;
    let raw = q["paths"]
        .as_array()
        .filter(|v| (1..=500).contains(&v.len()))
        .ok_or("invalid")?;
    let mut paths = Vec::new();
    let mut kind = "";
    for v in raw {
        let path = v.as_str().filter(|s| s.len() <= 4096).ok_or("invalid")?;
        let k = library::kind(Path::new(path));
        if !matches!(k, "video" | "audio" | "picture")
            || (!kind.is_empty() && kind != k)
            || !path.starts_with('/')
            || path.contains(['\0', '\r', '\n', '|'])
        {
            return Err("invalid");
        }
        kind = k;
        if !paths.contains(&path) {
            paths.push(path)
        }
    }
    for batch in paths.chunks(32) {
        if !user_can_read_batch(uid, batch).await {
            return Err("denied");
        }
    }
    let _guard = app.commands.lock().await;
    let roots = library::roots();
    for (i, p) in paths.iter().enumerate() {
        if !library::readable_media(p, 0, &roots) {
            return Ok(json!({"permission":i}));
        }
    }
    let pid = match kind {
        "video" => 1,
        "audio" => 0,
        _ => 2,
    };
    if paths.len() == 1 && q["playlist"] != true && pid != 2 {
        app.call("Player.Open", json!({"item":{"file":paths[0]}}))
            .await
            .map_err(|_| "unavailable")?;
    } else {
        let pl = json!({"playlistid":pid});
        app.call("Playlist.Clear", pl.clone())
            .await
            .map_err(|_| "unavailable")?;
        let result = async {
            let mut group = vec![];
            let mut size = 0;
            for p in &paths {
                let item = json!({"file":p});
                let len = item.to_string().len();
                if len > 15000 {
                    return Err("invalid");
                }
                if size + len > 15000 || group.len() == 24 {
                    app.call("Playlist.Add", json!({"playlistid":pid,"item":group}))
                        .await
                        .map_err(|_| "unavailable")?;
                    group.clear();
                    size = 0;
                }
                group.push(item);
                size += len;
            }
            app.call("Playlist.Add", json!({"playlistid":pid,"item":group}))
                .await
                .map_err(|_| "unavailable")?;
            app.call(
                "Player.Open",
                json!({"item":{"playlistid":pid,"position":0},"options":{"shuffled":false}}),
            )
            .await
            .map_err(|_| "unavailable")?;
            Ok(())
        }
        .await;
        if result.is_err() {
            let _ = app.call("Playlist.Clear", pl).await;
            result?;
        }
    }
    Ok(json!({"accepted":paths.len()}))
}
