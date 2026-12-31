use serde_json::{Value, json};
use std::{fs, path::Path};
pub fn settings(path: &Path, d: &Value) -> Result<Value, &'static str> {
    let epg = path.with_extension("xml");
    if let Some(raw) = d["xml"].as_str() {
        if raw.len() > 1024 * 1024 || raw.contains("<!DOCTYPE") {
            return Err("invalid");
        }
        let doc = roxmltree::Document::parse(raw).map_err(|_| "invalid")?;
        if !doc.root_element().has_tag_name("tv") {
            return Err("invalid");
        }
        let tmp = epg.with_extension("tmp");
        fs::write(&tmp, raw)
            .and_then(|_| fs::rename(tmp, &epg))
            .map_err(|_| "disk")?;
    }
    let mut rows = vec![];
    if let Ok(data) = fs::read_to_string(epg) {
        let xml = roxmltree::Document::parse(&data).map_err(|_| "invalid")?;
        let channels: std::collections::HashMap<_, _> = xml
            .descendants()
            .filter(|n| n.has_tag_name("channel"))
            .filter_map(|n| {
                Some((
                    n.attribute("id")?,
                    n.children()
                        .find(|v| v.has_tag_name("display-name"))?
                        .text()?,
                ))
            })
            .collect();
        for p in xml
            .descendants()
            .filter(|n| n.has_tag_name("programme"))
            .take(5000)
        {
            let id = p.attribute("channel").unwrap_or_default();
            let title = p
                .children()
                .find(|v| v.has_tag_name("title"))
                .and_then(|v| v.text())
                .unwrap_or_default();
            rows.push(json!([
                channels.get(id).copied().unwrap_or(id),
                p.attribute("start"),
                title
            ]));
        }
    }
    Ok(json!({"subscribed":path.with_extension("url").is_file(),"programs":rows}))
}
pub async fn subscription(path: &Path, url: &Value) -> Result<(String, String), &'static str> {
    let raw = url.as_str().ok_or("invalid")?.trim();
    let raw = if raw.is_empty() {
        fs::read_to_string(path.with_extension("url")).map_err(|_| "invalid")?
    } else {
        raw.into()
    };
    let u = reqwest::Url::parse(&raw).map_err(|_| "invalid")?;
    if u.scheme() != "https" || !u.has_host() || !u.username().is_empty() || u.password().is_some()
    {
        return Err("invalid");
    }
    let mut res = reqwest::Client::builder()
        .redirect(reqwest::redirect::Policy::none())
        .timeout(std::time::Duration::from_secs(8))
        .build()
        .map_err(|_| "invalid")?
        .get(u)
        .send()
        .await
        .map_err(|_| "invalid")?;
    if !res.status().is_success() {
        return Err("invalid");
    }
    let mut bytes = vec![];
    while let Some(b) = res.chunk().await.map_err(|_| "invalid")? {
        if bytes.len() + b.len() > 1024 * 1024 {
            return Err("invalid");
        }
        bytes.extend_from_slice(&b);
    }
    Ok((String::from_utf8(bytes).map_err(|_| "invalid")?, raw))
}
