//! Registration selects a fixed provider and presentation policy, never a command.
#[derive(Clone, Default, Deserialize, Serialize, PartialEq, Debug)]
#[serde(rename_all = "lowercase")]
pub enum DisplayMode {
    #[default]
    Fullscreen,
    Exclusive,
    Lease,
}
use serde::{Deserialize, Serialize};
use std::{env, fmt::Write, fs, io, path::PathBuf};
#[derive(Clone, Deserialize, Serialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct DesktopApp {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub window: u32,
    #[serde(default)]
    pub mode: DisplayMode,
    #[serde(default, rename = "nativeInput")]
    pub native_input: bool,
    #[serde(default)]
    pub management: bool,
}
pub fn load() -> io::Result<Vec<DesktopApp>> {
    let mut apps: Vec<DesktopApp> = serde_json::from_str(include_str!("../kodi/apps.json"))?;
    let Ok(dir) = env::var("TRIM_PKGETC") else {
        return Ok(apps);
    };
    let dir = PathBuf::from(dir).join("apps.d");
    if !dir.is_dir() {
        return Ok(apps);
    }
    let mut files = fs::read_dir(dir)?
        .filter_map(Result::ok)
        .map(|f| f.path())
        .collect::<Vec<_>>();
    files.sort();
    for p in files {
        if p.extension().is_none_or(|e| e != "json")
            || !crate::library::plain(&p)
            || p.metadata()?.len() > 4096
        {
            continue;
        }
        if let Ok(a) = serde_json::from_slice::<DesktopApp>(&fs::read(p)?) {
            if crate::native::enabled() && matches!(a.id.as_str(), "film" | "live") && a.window == 0
            {
                if let Some(entry) = apps.iter_mut().find(|x| x.id == a.id) {
                    entry.mode = a.mode;
                }
            } else if valid(&a, &apps) {
                apps.push(a)
            }
        }
    }
    Ok(apps)
}
pub(crate) fn valid(a: &DesktopApp, apps: &[DesktopApp]) -> bool {
    (if crate::native::enabled() {
        a.window == 0
    } else {
        (11205..=11999).contains(&a.window)
    }) && !matches!(a.id.as_str(), "" | "desktop" | "." | "..")
        && a.id.len() <= 64
        && a.id
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || b".-_".contains(&c))
        && !a.name.trim().is_empty()
        && a.name.chars().count() <= 20
        && !apps
            .iter()
            .any(|x| x.id == a.id || a.window != 0 && x.window == a.window)
}
pub fn install(apps: &[DesktopApp]) -> io::Result<()> {
    let Ok(dir) = env::var("FN_SKIN_XML") else {
        return Ok(());
    };
    let home = PathBuf::from(dir).join("Home.xml");
    let template = PathBuf::from(env::var("TRIM_APPDEST").unwrap_or_default())
        .join("share/kodi/addons/skin.estuary/xml/Home.xml");
    let raw = fs::read_to_string(template)
        .unwrap_or_else(|_| include_str!("../kodi/Home.xml").to_owned());
    let mut rows = String::new();
    for app in apps {
        let icon = match app.id.as_str() {
            "film" => "mark",
            "music" | "live" | "files" | "settings" => &app.id,
            _ => "extension",
        };
        let hint = match app.id.as_str() {
            "film" => "浏览媒体库，选择电影和剧集",
            "music" => "播放共享目录中的音乐",
            "live" => "浏览频道，收看电视直播",
            "files" => "浏览本机共享的视频和音乐",
            "settings" => "调整 Kodi 播放与系统选项",
            _ => "打开桌面应用",
        };
        write!(
            rows,
            "<item><label2>{hint}</label2><thumb>special://skin/fnui/{icon}.png</thumb><label>{}</label><onclick>ActivateWindow({})</onclick></item>",
            crate::skin::esc(&app.name),
            app.window
        )
        .unwrap();
    }
    let tmp = home.with_extension("new");
    fs::write(&tmp, raw.replace("@APPS@", &rows))?;
    fs::rename(tmp, home)
}
#[test]
fn registrations_are_native_only() {
    let app = DesktopApp {
        id: "example".into(),
        name: "示例".into(),
        window: 11205,
        mode: DisplayMode::default(),
        native_input: false,
        management: false,
    };
    assert!(valid(&app, &[]));
    assert!(!valid(&app, std::slice::from_ref(&app)));
    assert!(!valid(
        &DesktopApp {
            window: 11204,
            ..app
        },
        &[]
    ));
}

#[test]
fn reject_unknown_policy() {
    for mode in ["fullscreen", "exclusive", "lease"] {
        let a: DesktopApp =
            serde_json::from_value(serde_json::json!({"id":"sample","name":"Sample","mode":mode}))
                .unwrap();
        assert_eq!(serde_json::to_value(a).unwrap()["mode"], mode);
    }
    assert!(serde_json::from_str::<DesktopApp>(r#"{"id":"x","name":"x","mode":"raw"}"#).is_err());
}

// Only app accounts are candidates. A matching UID and registration are
// checked by IPC before a tile is shown. Test accounts may use FN_*_USER.
pub fn installed_providers() -> Vec<String> {
    let accounts = fs::read_to_string("/etc/passwd").unwrap_or_default();
    let mut names = accounts
        .lines()
        .filter_map(|l| {
            l.split(':')
                .next()?
                .strip_prefix("fn-desktop-")
                .map(str::to_owned)
        })
        .collect::<Vec<_>>();
    names.extend(env::vars_os().filter_map(|(key, _)| {
        Some(
            key.to_str()?
                .strip_prefix("FN_")?
                .strip_suffix("_USER")?
                .to_ascii_lowercase(),
        )
    }));
    names.retain(|s| {
        !matches!(s.as_str(), "" | "open" | "desktop")
            && s.len() <= 64
            && s.bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
    });
    names.sort_unstable_by(|a, b| b.cmp(a));
    names.dedup();
    names
}
