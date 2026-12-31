use crate::library::Item;
use serde_json::json;
use std::{collections::HashSet, env, fmt::Write, fs, io, path::Path};
pub fn esc(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('$', "＄")
        .replace('[', "［")
        .replace(']', "］")
        .chars()
        .filter(|c| !c.is_control() || *c == '\n')
        .collect()
}
fn poster(e: &Item, fallback: &str) -> String {
    if e.poster.is_empty() {
        fallback.into()
    } else {
        esc(&e.poster)
    }
}
pub fn film(items: &[Item]) -> (String, String) {
    let mut libs = String::new();
    let mut rows = String::new();
    let mut detail = String::new();
    let mut groups: Vec<&str> = vec![];
    let mut all = HashSet::new();
    let mut representatives = std::collections::HashMap::new();
    let mut tabs = String::new();
    let mut positions = std::collections::HashMap::new();
    let mut counts = std::collections::HashMap::new();
    for e in items.iter().filter(|e| !e.season.is_empty()) {
        counts
            .entry(&e.season)
            .or_insert_with(Vec::new)
            .push(e.episode);
    }
    for e in items.iter().filter(|x| x.kind == "video") {
        let key = if e.season.is_empty() {
            &e.id
        } else {
            &e.season
        };
        let name = esc(if e.season.is_empty() {
            &e.title
        } else {
            &e.group
        });
        let pic = poster(e, "DefaultVideo.png");
        let synopsis = e.plot.trim();
        let synopsis = if synopsis.starts_with("Packed by Bilibili XCoder") {
            ""
        } else {
            synopsis
        };
        let plot = esc(&synopsis.split_whitespace().collect::<Vec<_>>().join(" "));
        let meta = esc(&format!(
            "{}   {}   {}",
            e.year,
            if e.season.is_empty() { &e.group } else { "" },
            e.details
        ));
        let score_text = if e.rating.is_empty() {
            String::new()
        } else {
            format!("{} 分", esc(&e.rating))
        };
        let score = esc(&e.rating);
        let library = esc(&e.library);
        let play = if e.season.is_empty() {
            "播放原片".into()
        } else {
            esc(&e.title)
        };
        let id = &e.id;
        let artid = representatives.entry(key).or_insert(id);
        let year = esc(&e.year);
        let count = counts.get(&e.season).map_or(0, Vec::len);
        let sub = if count > 0 {
            format!("共 {count} 集")
        } else {
            year.clone()
        };
        let format_tag = esc(e
            .details
            .split_whitespace()
            .find(|w| {
                matches!(
                    w.to_lowercase().as_str(),
                    "4k" | "8k" | "1080p" | "720p" | "2160p"
                )
            })
            .unwrap_or(""));
        let short = esc(&synopsis
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
            .chars()
            .take(64)
            .collect::<String>());
        let kind = if count == 0 { "movie" } else { "season" };
        let selector = crate::library::hash(key);
        let mut visible = format!("String.IsEqual(Window(Home).Property(fnselection),{selector})");
        let number = e.episode;
        // Kodi treats bare numeric property strings as localization IDs.
        let cell = format!("\u{200b}{number:02}");
        let prefix = format!("第 {number} 集");
        let title = e
            .title
            .strip_prefix(&format!("{prefix}  "))
            .unwrap_or(&e.title)
            .trim();
        let episode = esc(if title.is_empty() || title == prefix {
            "未命名"
        } else {
            title
        });
        if count > 0 {
            const SIZE: usize = 30;
            let pos = positions.entry(key).or_insert(0usize);
            let batch = *pos / SIZE;
            if *pos % SIZE == 0 {
                let last = counts[key][(*pos + SIZE).min(count) - 1];
                let label = if number == last {
                    format!("第 {number} 集")
                } else {
                    format!("{number:02} – {last:02}")
                };
                write!(tabs,r#"<item><visible>{visible}</visible><label>{label}</label><property name="batch">b{batch}</property><onclick>SetFocus(9400,0,absolute)</onclick></item>"#).unwrap();
            }
            *pos += 1;
            let prop = "Container(9410).ListItem.Property(batch)";
            write!(visible, " + [String.IsEqual({prop},b{batch})").unwrap();
            if batch == 0 {
                write!(visible, " | String.IsEmpty({prop})").unwrap();
            }
            visible.push(']');
        }
        write!(detail,r#"<item><visible>{visible}</visible><property name="score">{score}</property><property name="facts">{meta}</property><property name="num">{cell}</property><property name="epname">{episode}</property><label>{play}</label><label2>{score_text}    {meta}</label2><thumb>{pic}</thumb><property name="artid">{artid}</property><property name="subtitle">{sub}</property><property name="quality">{format_tag}</property><property name="short">{short}</property><property name="fnkind">{kind}</property><property name="title">{name}</property><property name="library">{library}</property><property name="plot">{plot}</property><onclick>FnPlay({id})</onclick></item>"#).unwrap();
        if !all.insert(key) {
            continue;
        }
        let i = groups
            .iter()
            .position(|x| *x == e.library)
            .unwrap_or_else(|| {
                groups.push(&e.library);
                groups.len() - 1
            });

        write!(rows,r#"<item><visible>String.IsEqual(Container(9200).ListItem.Property(category),g{i})</visible><label>{name}</label><label2>{score_text}    {meta}</label2><thumb>{pic}</thumb><property name="facts">{meta}</property><property name="artid">{artid}</property><property name="subtitle">{sub}</property><property name="quality">{format_tag}</property><property name="short">{short}</property><property name="score">{score}</property><property name="plot">{plot}</property><onclick>SetProperty(fnselection,{selector},home)</onclick><onclick>ActivateWindow(11204)</onclick></item>"#).unwrap()
    }
    for (i, name) in groups.iter().enumerate() {
        write!(
            libs,
            r#"<item><label>{}</label><property name="category">g{i}</property>"#,
            esc(name)
        )
        .unwrap();
        libs.push_str("<onclick>SetFocus(9300)</onclick></item>")
    }
    if libs.is_empty() {
        libs.push_str("<item><label>请在管理页设置中连接肥牛影视</label><onclick>ActivateWindow(Home)</onclick></item>")
    }
    let (head, tail) = include_str!("../kodi/Film.xml")
        .split_once("@LIBRARIES@")
        .unwrap();
    (
        format!("{head}{libs}{}", tail.replace("@FILMS@", &rows)),
        include_str!("../kodi/Detail.xml")
            .replace("@TABS@", &tabs)
            .replace("@ROWS@", &detail),
    )
}
fn save(p: &Path, s: &str) -> io::Result<()> {
    let tmp = p.with_extension("new");
    fs::write(&tmp, s)?;
    fs::rename(tmp, p)
}
pub fn publish(items: &[Item]) -> io::Result<()> {
    let Ok(dir) = env::var("FN_SKIN_XML") else {
        return Ok(());
    };
    let dir = Path::new(&dir);
    let mut data = String::new();
    for e in items {
        writeln!(data, "{} {}", e.id, json!({"file":"","resolve":true})).unwrap()
    }
    let (home, detail) = film(items);
    for (id, title, kind, color, icon) in [
        (
            "1200",
            "肥牛文件管理器",
            "files",
            "FF2362C0",
            "DefaultFolder.png",
        ),
        ("1203", "肥牛直播", "live", "FF118A84", "DefaultTVShows.png"),
    ] {
        let mut rows = String::new();
        for (index, e) in items
            .iter()
            .filter(|e| {
                if kind == "files" {
                    matches!(e.kind.as_str(), "video" | "audio")
                        && e.guid.is_empty()
                        && e.external.is_none()
                        && Path::new(&e.uri).is_absolute()
                } else {
                    e.kind == kind
                }
            })
            .enumerate()
        {
            if kind == "live" {
                write!(rows,r#"<item><label>{}</label><label2>{}</label2><property name="channel">&#8203;{:03}</property><property name="help">确定播放    手机遥控上下换台</property><onclick>FnPlay({})</onclick></item>"#,esc(&e.title),esc(&e.group),index+1,e.id).unwrap();
                continue;
            }
            write!(rows,"<item><label>{}</label><label2>{}   {}   {}</label2><thumb>{}</thumb><property name=\"summary\">{}</property><onclick>FnPlay({})</onclick></item>",esc(&e.title),esc(&e.artist),esc(&e.year),esc(&e.group),poster(e,icon),esc(&e.plot),e.id).unwrap()
        }
        if rows.is_empty() && kind == "files" {
            rows.push_str("<item><label>暂无共享视频或音乐</label><label2>请在应用中心授权共享目录后重启桌面</label2><onclick>Back</onclick></item>")
        } else if rows.is_empty() && kind == "live" {
            rows.push_str("<item><label>暂无频道</label><label2>在管理页导入 M3U</label2><onclick>Back</onclick></item>")
        } else if rows.is_empty() {
            rows.push_str("<item><label>暂无内容</label><onclick>Back</onclick></item>")
        }
        let xml = if kind == "live" {
            include_str!("../kodi/Live.xml")
        } else {
            include_str!("../kodi/Media.xml")
        }
        .replace("@ID@", id)
        .replace("@TITLE@", title)
        .replace("@COLOR@", color)
        .replace("@ROWS@", &rows);
        save(&dir.join(format!("Custom_{id}_Fn.xml")), &xml)?
    }
    save(&dir.join("Custom_1204_Fn.xml"), &detail)?;
    save(&dir.join("Custom_1201_Fn.xml"), &home)?;
    save(Path::new(&env::var("FN_CATALOG").unwrap()), &data)
}
