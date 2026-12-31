use super::*;
use library::*;
use std::os::unix::fs::symlink;

#[test]
fn admin_headers_must_be_unique() {
    let mut h = HeaderMap::new();
    assert!(!admin(&h));
    h.insert("x-trim-userid", "42".parse().unwrap());
    h.insert("x-trim-isadmin", "true".parse().unwrap());
    assert!(admin(&h));
    h.append("x-trim-userid", "43".parse().unwrap());
    assert!(!admin(&h));
    assert!(
        serde_json::from_str::<player::Command>(r#"{"action":"open","url":"file:///etc/passwd"}"#)
            .is_err()
    );
}

#[test]
fn original_requires_matching_grant_and_file() {
    let root = env::temp_dir()
        .canonicalize()
        .unwrap()
        .join(format!("fn-test-{}", std::process::id()));
    fs::create_dir(&root).unwrap();
    let file = root.join("film.iso");
    let link = root.join("link.iso");
    fs::write(&file, b"test").unwrap();
    symlink(&file, &link).unwrap();
    let p = file.to_str().unwrap();
    let grants = std::slice::from_ref(&root);
    assert!(allowed(p, 4, grants));
    assert!(!allowed(p, 4, &[]));
    assert!(!allowed(p, 4, &["/".into()]));
    assert!(!allowed(p, 5, grants));
    assert!(!allowed(link.to_str().unwrap(), 4, grants));
    assert!(!allowed(
        &format!("{}/./film.iso", root.display()),
        4,
        grants
    ));
    assert!(!allowed("https://example.org/test.iso", 4, grants));
    let mut data =
        json!({"code":0,"data":{"file_stream":{"guid":"media","path":p,"size":4,"can_play":1}}});
    assert_eq!(original(&data, "media"), Some((p, 4)));
    assert_eq!(original(&data, "other"), None);
    data["data"]["file_stream"]["can_play"] = json!(0);
    assert_eq!(original(&data, "media"), None);
    fs::remove_file(link).unwrap();
    fs::remove_file(file).unwrap();
    fs::remove_dir(root).unwrap();
}
#[test]
fn kodi_xml_groups_seasons_without_exposing_paths() {
    let mut a = new("video", "A & B <title>", "/secret/path.mkv");
    a.group = "季 & 剧".into();
    a.season = "season1".into();
    a.plot = "$INFO[bad]".into();
    let mut b = a.clone();
    b.title = "第二集".into();
    b.id = hash("2");
    let items = vec![a, b];
    let (home, detail) = skin::film(&items);
    assert_eq!(home.matches("ActivateWindow(11204)").count(), 1);
    assert_eq!(detail.matches("FnPlay(").count(), 2);
    for xml in [home, detail] {
        assert!(!xml.contains("$INFO[bad]"));
        assert!(!xml.contains("/secret"));
        roxmltree::Document::parse(&xml).unwrap();
    }
    assert!(!serde_json::to_string(&items).unwrap().contains("/secret"));
}

#[test]
fn server_addresses() {
    assert_eq!(
        tv::normalize("https://nas.example.com/v/").unwrap(),
        "https://nas.example.com"
    );
    assert_eq!(
        tv::normalize("http://127.0.0.1:5666/v").unwrap(),
        "http://127.0.0.1:5666"
    );
    for bad in [
        "http://nas.example.com",
        "https://user:pw@nas.example.com",
        "https://nas.example.com/v?token=x",
        "https://nas.example.com/other",
        "file:///tmp/x",
    ] {
        assert!(tv::normalize(bad).is_err());
    }
}

#[test]
fn large_catalog_navigation() {
    let items: Vec<_> = (1..=716)
        .map(|i| Item {
            id: hash(&i.to_string()),
            title: format!("长剧 {i}"),
            episode: i + 5,
            kind: "video".into(),
            season: "s1".into(),
            uri: "/private/movie".into(),
            ..Default::default()
        })
        .collect();
    let result = page_of(
        &items,
        Browse {
            kind: "files".into(),
            q: "长剧".into(),
            page: usize::MAX,
        },
    );
    assert_eq!(result["page"], 30);
    assert_eq!(result["rows"].as_array().unwrap().len(), 20);
    assert!(!result.to_string().contains("/private/"));
    let (_, xml) = skin::film(&items);
    let doc = roxmltree::Document::parse(&xml).unwrap();
    assert_eq!(
        doc.descendants()
            .filter(|n| n.attribute("name") == Some("batch"))
            .count(),
        24
    );
    assert!(xml.contains("<label>696 – 721</label>"));
    assert_eq!(xml.matches("FnPlay(").count(), 716);
}
#[test]
fn open_path_checks_exact_file_acl() {
    let path = "/vol1/media/file.mp4";
    let v = json!({"code":0,"data":[{"path":path,"readable":true}]});
    assert!(readable(&v, path));
    assert!(!readable(&v, "/vol1/media/other.mp4"));
    assert!(!readable(&json!({"code":1,"data":v["data"]}), path));
    assert!(!readable(
        &json!({"code":0,"data":[{"path":path,"readable":false}]}),
        path
    ));
}

#[test]
fn file_association_and_controller_agree() {
    let ui: Value = serde_json::from_str(include_str!("../fnos/app/ui/config")).unwrap();
    assert!(ui[".url"].get("fn-desktop.play").is_none());
    let config: Value = serde_json::from_str(include_str!("../opener/app/ui/config")).unwrap();
    let entries = config[".url"].as_object().unwrap();
    assert_eq!(entries.len(), 3);
    for (id, entry) in entries {
        assert_eq!(entry["allUsers"], true);
        assert_eq!(entry["noDisplay"], true);
        assert_eq!(entry["microApp"], true);
        let kind = match id.as_str() {
            "fn-desktop-open.video" => "video",
            "fn-desktop-open.audio" => "audio",
            "fn-desktop-open.image" => "picture",
            _ => panic!("unexpected entry"),
        };
        for ext in entry["fileTypes"].as_array().unwrap() {
            assert_eq!(
                library::kind(Path::new(&format!("sample.{}", ext.as_str().unwrap()))),
                kind
            );
        }
    }
    let play = &entries["fn-desktop-open.video"];
    assert_eq!(play["noDisplay"], true);
    let root = std::env::temp_dir()
        .canonicalize()
        .unwrap()
        .join(format!("desktop-entry-{}", std::process::id()));
    fs::create_dir(&root).unwrap();
    for ext in play["fileTypes"].as_array().unwrap() {
        let path = root.join(format!("中文 测试.{}", ext.as_str().unwrap()));
        fs::write(&path, b"video").unwrap();
        assert!(allowed(
            path.to_str().unwrap(),
            0,
            std::slice::from_ref(&root)
        ));
        fs::remove_file(path).unwrap();
    }
    fs::remove_dir(root).unwrap();
}

#[test]
fn channel_metadata_and_private_urls() {
    let mut items = Vec::new();
    channels(
        "#EXTM3U\n#EXTINF:-1 group-title=\"体育\",频道 A\nhttps://example.org/test.ts?opaque=123\nfile:///tmp/a\nhttp://user:pw@localhost/live\nhttps://example.org/list|bad",
        &mut items,
    );
    assert_eq!(items.len(), 1);
    assert_eq!((&*items[0].title, &*items[0].group), ("频道 A", "体育"));
    let data = page_of(
        &items,
        Browse {
            kind: "live".into(),
            q: "体育".into(),
            ..Default::default()
        },
    );
    assert_eq!(data["total"], 1);
    assert!(!data.to_string().contains("opaque"));
}
