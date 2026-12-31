use serde::Serialize;
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::{
    env, fs,
    path::{Path, PathBuf},
};
use walkdir::WalkDir;

#[derive(Clone, Default, Serialize, serde::Deserialize)]
pub struct Item {
    pub id: String,
    pub title: String,
    pub kind: String,
    pub group: String,
    pub library: String,
    pub year: String,
    pub plot: String,
    pub rating: String,
    pub details: String,
    pub artist: String,
    pub cover: String,
    #[serde(skip)]
    pub uri: String,
    #[serde(skip)]
    pub guid: String,
    #[serde(skip)]
    #[allow(dead_code)] // Read only by the film provider.
    pub show_id: String,
    #[serde(skip)]
    pub poster: String,
    #[serde(skip)]
    pub season: String,
    #[serde(skip)]
    pub episode: u64,
    #[serde(skip)]
    pub external: Option<u64>,
}
pub fn hash(s: &str) -> String {
    format!("{:x}", Sha256::digest(s.as_bytes()))
}
pub fn text<'a>(v: &'a Value, k: &str) -> &'a str {
    v[k].as_str().unwrap_or_default()
}
pub fn new(kind: &str, title: &str, uri: &str) -> Item {
    Item {
        id: hash(&format!("{kind}\0{uri}")),
        title: title.into(),
        kind: kind.into(),
        uri: uri.into(),
        ..Default::default()
    }
}
pub fn kind(p: &Path) -> &'static str {
    match p
        .extension()
        .and_then(|x| x.to_str())
        .unwrap_or("")
        .to_lowercase()
        .as_str()
    {
        "mp4" | "mkv" | "mov" | "avi" | "ts" | "m2ts" | "webm" | "iso" | "m4v" | "mts" | "mpg"
        | "mpeg" | "vob" | "flv" | "wmv" | "mxf" | "3gp" | "ogv" | "asf" => "video",
        "mp3" | "flac" | "aac" | "m4a" | "wav" | "ogg" | "opus" => "audio",
        "png" | "jpg" | "jpeg" | "webp" => "picture",
        "m3u" | "m3u8" => "list",
        _ => "",
    }
}
pub fn plain(p: &Path) -> bool {
    p.is_absolute()
        && p.canonicalize()
            .is_ok_and(|x| x.as_os_str() == p.as_os_str())
        && p.is_file()
}
pub fn allowed(file: &str, size: u64, roots: &[PathBuf]) -> bool {
    kind(Path::new(file)) == "video" && readable_media(file, size, roots)
}
pub fn readable_media(file: &str, size: u64, roots: &[PathBuf]) -> bool {
    let p = Path::new(file);
    !file.contains(['|', '\r', '\n', '\0'])
        && matches!(kind(p), "video" | "audio" | "picture")
        && roots
            .iter()
            .any(|r| r.is_absolute() && r.parent().is_some() && p.starts_with(r))
        && plain(p)
        && fs::File::open(p)
            .and_then(|f| f.metadata())
            .is_ok_and(|m| size == 0 || m.len() == size)
}
pub fn grants() -> Vec<PathBuf> {
    let raw = env::var_os("TRIM_DATA_ACCESSIBLE_PATHS").unwrap_or_default();
    env::split_paths(&raw)
        .filter(|p| {
            p.is_absolute()
                && p.parent().is_some()
                && p.is_dir()
                && p.to_str().is_some_and(|v| !v.contains(['\n', '\r']))
                && p.canonicalize()
                    .is_ok_and(|v| v.as_os_str() == p.as_os_str())
        })
        .collect()
}
pub fn root_file() -> Option<PathBuf> {
    env::var_os("TRIM_PKGETC").map(|p| PathBuf::from(p).join("shared-roots"))
}
pub fn roots() -> Vec<PathBuf> {
    let raw = match root_file() {
        Some(file) => fs::read_to_string(file).unwrap_or_default(),
        None => env::var("FN_SHARED_ROOTS").unwrap_or_default(),
    };
    let available = grants();
    env::split_paths(raw.trim_end_matches(['\r', '\n']))
        .filter(|r| available.contains(r))
        .collect()
}
pub fn original<'a>(v: &'a Value, media: &str) -> Option<(&'a str, u64)> {
    let f = &v["data"]["file_stream"];
    if media.is_empty()
        || v["code"] != 0
        || f["guid"] != media
        || f["can_play"] != 1
        || !(f["play_error"].is_null() || f["play_error"] == "")
    {
        return None;
    }
    Some((f["path"].as_str()?, f["size"].as_u64()?))
}
pub fn metadata(e: &mut Item, f: &Value) {
    e.plot = text(f, "overview").into();
    e.year = text(f, "release_date").chars().take(4).collect();
    e.rating = match &f["vote_average"] {
        Value::String(s) => s.clone(),
        Value::Number(n) => n.to_string(),
        _ => String::new(),
    };
    e.rating = e
        .rating
        .parse::<f64>()
        .ok()
        .filter(|n| *n > 0.0 && *n <= 10.0)
        .map(|n| format!("{n:.1}"))
        .unwrap_or_default();
    let mut tags = vec![];
    if let Some(n) = f["runtime"].as_u64().filter(|n| *n > 0) {
        tags.push(format!("{n} 分钟"))
    }
    for key in ["resolutions", "color_range_type", "audio_type"] {
        if let Some(a) = f["media_stream"][key].as_array() {
            tags.extend(a.iter().filter_map(Value::as_str).map(String::from))
        }
    }
    e.details = tags.join("   ");
}
fn import(v: &Value, roots: &[PathBuf]) -> Option<Item> {
    let f = &v["item"];
    let (file, size) = if let Some(file) = f["local_path"].as_str() {
        if !v["stream"].is_null() {
            return None;
        }
        (
            file,
            if f["local_size"].is_null() {
                0
            } else {
                f["local_size"].as_u64()?
            },
        )
    } else {
        original(&v["stream"], text(v, "media_guid"))?
    };
    if !allowed(file, size, roots) {
        return None;
    }
    let mut e = new("video", text(f, "title"), file);
    e.external = Some(size);
    e.library = text(f, "ancestor_name").into();
    if e.library.is_empty() {
        e.library = "电影".into()
    }
    metadata(&mut e, f);
    Some(e)
}
fn read(p: &Path, max: u64) -> Option<String> {
    if !plain(p) || p.metadata().ok()?.len() > max {
        return None;
    }
    fs::read_to_string(p).ok()
}
pub fn channels(data: &str, out: &mut Vec<Item>) {
    let (mut title, mut group) = ("", "");
    for line in data.trim_start_matches('\u{feff}').lines().map(str::trim) {
        if line.starts_with("#EXTINF:") {
            title = line.split_once(',').map_or("", |x| x.1.trim());
            group = line
                .split_once("group-title=\"")
                .and_then(|x| x.1.split_once('"'))
                .map_or("", |x| x.0);
        } else if !line.is_empty() && !line.starts_with('#') {
            if !line.contains(['|', ' ', '\\'])
                && reqwest::Url::parse(line).is_ok_and(|u| {
                    matches!(u.scheme(), "http" | "https")
                        && u.has_host()
                        && u.username().is_empty()
                        && u.password().is_none()
                })
            {
                let mut e = new("live", if title.is_empty() { "频道" } else { title }, line);
                e.group = group.into();
                out.push(e)
            }
            (title, group) = ("", "");
        }
    }
}
fn sidecars(e: &mut Item, p: &Path) {
    let dir = p.parent().unwrap();
    let music = e.kind == "audio";
    for nfo in [
        p.with_extension("nfo"),
        dir.join(if music { "album.nfo" } else { "movie.nfo" }),
    ] {
        let Some(raw) = read(&nfo, 1 << 20) else {
            continue;
        };
        let Ok(doc) = roxmltree::Document::parse(&raw) else {
            continue;
        };
        let get = |key: &str| {
            doc.root_element()
                .children()
                .find(|n| n.has_tag_name(key))
                .and_then(|n| n.text())
                .unwrap_or("")
                .to_owned()
        };
        let title = get("title");
        if music && nfo != p.with_extension("nfo") {
            e.group = title
        } else if !title.is_empty() {
            e.title = title
        }
        if !music {
            e.group = get("genre")
        } else if !get("album").is_empty() {
            e.group = get("album")
        }
        e.artist = get("artist");
        e.plot = get("plot");
        e.rating = get("rating");
        e.year = get("year");
        e.details = get("country");
        if !get("runtime").is_empty() {
            e.details = format!("{} 分钟   {}", get("runtime"), e.details)
        }
        break;
    }
    let stem = p.with_extension("");
    for base in [
        format!("{}-poster", stem.display()),
        stem.display().to_string(),
        dir.join(if music { "cover" } else { "poster" })
            .display()
            .to_string(),
        dir.join("folder").display().to_string(),
    ] {
        for ext in ["jpg", "jpeg", "png", "webp"] {
            let file = format!("{base}.{ext}");
            if plain(Path::new(&file)) {
                e.cover = new("picture", "", &file).id;
                e.poster = file;
                return;
            }
        }
    }
}
pub fn local(root: &str) -> std::io::Result<Vec<Item>> {
    let mut out = vec![];
    if !root.is_empty() {
        let root = Path::new(root).canonicalize()?;
        for file in WalkDir::new(&root)
            .sort_by_file_name()
            .into_iter()
            .filter_entry(|f| !f.file_name().to_string_lossy().starts_with('.'))
        {
            let file = file?;
            if !file.file_type().is_file() {
                continue;
            }
            let p = file.path();
            let Some(uri) = p.to_str() else { continue };
            if uri.contains(['|', '\r', '\n']) {
                continue;
            }
            let k = kind(p);
            if k.is_empty() {
                continue;
            }
            if k == "list" {
                if let Some(data) = read(p, 8 << 20) {
                    channels(&data, &mut out)
                }
                continue;
            }
            let name = p.strip_prefix(&root).unwrap().to_string_lossy();
            let mut e = new(k, &name, uri);
            if k == "video" {
                e.library = name.split_once('/').map_or("电影", |x| x.0).into()
            }
            if k != "picture" {
                sidecars(&mut e, p)
            }
            out.push(e)
        }
    }
    if let Ok(path) = env::var("FN_FILMS")
        && let Some(raw) = read(Path::new(&path), 32 << 20)
        && let Ok(records) = serde_json::from_str::<Vec<Value>>(&raw)
    {
        let roots = roots();
        for v in records {
            if let Some(e) = import(&v, &roots) {
                out.retain(|old| old.id != e.id);
                out.push(e)
            }
        }
    }
    Ok(out)
}
