use crate::{ipc, library::*};
use base64::{Engine, engine::general_purpose::STANDARD};
use reqwest::Url;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    collections::{HashMap, HashSet},
    env, fs,
    path::{Path, PathBuf},
    sync::Arc,
};
pub type Result<T> = std::result::Result<T, &'static str>;
#[derive(Clone, Default, Deserialize, Serialize)]
pub struct Sign {
    pub prefix: String,
    pub extra: String,
}
#[derive(Clone)]
pub struct Tv {
    origin: String,
    session: Arc<String>,
    sign: Sign,
    account: String,
}
pub fn origin() -> Result<String> {
    let input = env::var("FN_TV_ORIGIN").unwrap_or_else(|_| "http://127.0.0.1:5666".into());
    normalize(&input)
}
pub fn normalize(input: &str) -> Result<String> {
    if input.trim().contains(['\\', '\n', '\r', '\t']) {
        return Err("unconfigured");
    }
    let url = Url::parse(input.trim()).map_err(|_| "unconfigured")?;
    if !(url.scheme() == "https" || url.scheme() == "http" && url.host_str() == Some("127.0.0.1"))
        || !url.username().is_empty()
        || url.password().is_some()
        || url.query().is_some()
        || url.fragment().is_some()
        || !matches!(url.path(), "/" | "/v" | "/v/")
    {
        return Err("unconfigured");
    }
    Ok(url.origin().ascii_serialization())
}
impl Tv {
    pub fn new(origin: String, session: Arc<String>, sign: Sign) -> Result<Self> {
        Ok(Self {
            origin,
            session,
            sign,
            account: String::new(),
        })
    }
    pub(crate) async fn request(&self, op: &str, args: Value) -> Result<Value> {
        ipc::request(
            "film",
            json!({"op":op,"session":self.session.as_str(),"account":self.account,"args":args}),
        )
        .await
    }
    pub async fn probe(&self, code: &str) -> Result<()> {
        self.request(
            "probe",
            json!({"origin":self.origin,"sign":self.sign,"code":code}),
        )
        .await?;
        Ok(())
    }
    pub async fn login(&mut self, user: &str, password: &str) -> Result<()> {
        self.account = self
            .request("login", json!({"user":user,"password":password}))
            .await?
            .as_str()
            .ok_or("login")?
            .to_owned();
        self.sign = Sign::default();
        Ok(())
    }
    pub async fn list(&self) -> Result<Vec<Item>> {
        let rows = self.request("list", Value::Null).await?;
        Self::decode_rows(&rows)
    }
    pub fn same_session(&self, other: &Self) -> bool {
        self.account == other.account && !self.account.is_empty()
    }
    pub fn decode_rows(rows: &Value) -> Result<Vec<Item>> {
        rows.as_array()
            .ok_or("api")?
            .iter()
            .map(|r| {
                let mut e: Item = serde_json::from_value(r[0].clone()).map_err(|_| "api")?;
                e.guid = r[1].as_str().ok_or("api")?.to_owned();
                e.id = hash(&format!("video\0tv:{}", e.guid));
                e.kind = "video".into();
                e.season = r[2].as_str().unwrap_or_default().into();
                e.episode = r[3].as_u64().unwrap_or_default();
                e.poster = r[4].as_str().unwrap_or_default().into();
                Ok(e)
            })
            .collect()
    }
    pub async fn resolve(&self, key: &str) -> Result<(String, u64)> {
        serde_json::from_value(self.request("resolve", json!(key)).await?).map_err(|_| "original")
    }
    async fn cover(&self, dir: &Path, p: &str) -> Result<String> {
        if !p.starts_with('/')
            || p.contains(['?', '#', '%', '\\', '|'])
            || p.split('/').any(|s| s == "." || s == "..")
        {
            return Err("poster");
        }
        let file = dir.join(format!("{}.jpg", hash(&format!("{}{p}", self.origin))));
        if !plain(&file) {
            let image = self.request("image", json!(p)).await?;
            let data = STANDARD
                .decode(image.as_str().ok_or("poster")?)
                .map_err(|_| "poster")?;
            if !(data.starts_with(&[255, 216, 255])
                || data.starts_with(b"\x89PNG")
                || data.get(8..12) == Some(b"WEBP"))
            {
                return Err("poster");
            }
            let tmp = file.with_extension("part");
            fs::write(&tmp, data)
                .and_then(|_| fs::rename(tmp, &file))
                .map_err(|_| "disk")?;
        }
        Ok(file.display().to_string())
    }
    pub async fn posters(&self, dir: &Path, entries: &mut [Item]) -> usize {
        if fs::create_dir_all(dir).is_err() {
            return 0;
        }
        let mut jobs = tokio::task::JoinSet::new();
        let mut files = HashMap::new();
        let mut keys = HashSet::new();
        let mut series = HashMap::new();
        for e in entries.iter_mut() {
            if !e.season.is_empty() {
                e.poster = series
                    .entry(e.season.clone())
                    .or_insert_with(|| e.poster.clone())
                    .clone()
            }
            if e.poster.is_empty() || !keys.insert(e.poster.clone()) {
                continue;
            }
            let (api, dir, p) = (self.clone(), dir.to_owned(), e.poster.clone());
            jobs.spawn(async move {
                let file = api.cover(&dir, &p).await.unwrap_or_default();
                (p, file)
            });
            if jobs.len() >= 4
                && let Some(Ok((p, file))) = jobs.join_next().await
            {
                files.insert(p, file);
            }
        }
        while let Some(Ok((p, file))) = jobs.join_next().await {
            files.insert(p, file);
        }
        for e in entries {
            e.poster = files.get(&e.poster).cloned().unwrap_or_default();
            if !e.poster.is_empty() {
                e.cover = hash(&e.poster)
            }
        }
        files.values().filter(|s| !s.is_empty()).count()
    }
    pub async fn artwork(&self, dir: &Path, e: &Item) -> Result<()> {
        let path = self.request("art", json!(e.guid)).await?;
        let p = path.as_str().ok_or("missing")?;
        let src = self.cover(dir, p).await?;
        let dst = PathBuf::from(format!(
            "{}.art",
            env::var("FN_CATALOG").map_err(|_| "disk")?
        ));
        fs::create_dir_all(&dst).map_err(|_| "disk")?;
        let tmp = dst.join(format!("{}.part", e.id));
        fs::copy(src, &tmp)
            .and_then(|_| fs::rename(tmp, dst.join(format!("{}.jpg", e.id))))
            .map_err(|_| "disk")?;
        Ok(())
    }
}
