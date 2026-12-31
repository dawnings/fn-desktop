use super::*;
use fn_shell::{Result as Fallible, Value, json, read, send, shift, text};
use std::{
    env, fs,
    os::unix::net::{UnixDatagram, UnixStream},
    sync::mpsc,
    time::Instant,
};
fn rpc(q: Value) -> Fallible<Vec<u8>> {
    let mut s = UnixStream::connect(env::var("FN_NATIVE")?)?;
    s.set_read_timeout(Some(Duration::from_secs(62)))?;
    send(&mut s, &serde_json::to_vec(&q)?)?;
    Ok(read(&mut s, 64 << 20)?)
}
fn call(q: Value) -> Fallible<Value> {
    Ok(serde_json::from_slice(&rpc(q)?)?)
}
#[cfg(target_os = "linux")]
fn provider(name: &str, mode: &str, native: bool) -> Fallible<UnixStream> {
    use std::os::{fd::AsRawFd, linux::net::SocketAddrExt};
    let socket = std::os::unix::net::SocketAddr::from_abstract_name(
        format!("fn-desktop.v1.{name}").as_bytes(),
    )?;
    let mut s = UnixStream::connect_addr(&socket)?;
    let mut peer = libc::ucred {
        pid: 0,
        uid: 0,
        gid: 0,
    };
    let mut size = std::mem::size_of_val(&peer) as libc::socklen_t;
    // SAFETY: peer points to a writable ucred and the socket is live.
    let status = unsafe {
        libc::getsockopt(
            s.as_raw_fd(),
            libc::SOL_SOCKET,
            libc::SO_PEERCRED,
            (&mut peer as *mut libc::ucred).cast(),
            &mut size,
        )
    };
    let user = env::var(format!("FN_{}_USER", name.to_uppercase()))
        .unwrap_or_else(|_| format!("fn-desktop-{name}"));
    if status != 0
        || peer.uid == 0
        || !fs::read_to_string("/etc/passwd")?.lines().any(|l| {
            let mut p = l.split(':');
            p.next() == Some(&user) && p.nth(1).and_then(|n| n.parse().ok()) == Some(peer.uid)
        })
    {
        return Err("untrusted provider".into());
    }
    s.set_read_timeout(Some(Duration::from_secs(15)))?;
    s.set_write_timeout(Some(Duration::from_secs(5)))?;
    let dir = std::path::PathBuf::from(env::var("FN_DISPLAY_DIR")?);
    let size = fs::read_to_string(dir.join("size"))?;
    let mut dimensions = size
        .split_whitespace()
        .map(|s| s.parse::<f64>().unwrap_or(0.));
    let scale = (dimensions.next().unwrap_or(1920.) / 1920.)
        .min(dimensions.next().unwrap_or(1080.) / 1080.);
    if !matches!(mode, "fullscreen" | "exclusive" | "lease") {
        return Err("unknown display mode".into());
    }
    let wl = UnixStream::connect(if native {
        dir.join(format!("{mode}-native"))
    } else {
        dir.join(mode)
    })?;
    send(
        &mut s,
        &serde_json::to_vec(
            &json!({"op":"wayland","version":2,"scale":scale,"nativeInput":native}),
        )?,
    )?;
    transfer(&s, &wl)?;
    Ok(s)
}
#[cfg(target_os = "linux")]
fn transfer(s: &UnixStream, wl: &UnixStream) -> Fallible<()> {
    use rustix::net::{SendAncillaryBuffer, SendAncillaryMessage, SendFlags, sendmsg};
    use std::{io::IoSlice, os::fd::AsFd};
    let mut space = [std::mem::MaybeUninit::uninit(); rustix::cmsg_space!(ScmRights(1))];
    let mut control = SendAncillaryBuffer::new(&mut space);
    let fds = [wl.as_fd()];
    if !control.push(SendAncillaryMessage::ScmRights(&fds))
        || sendmsg(s, &[IoSlice::new(b"W")], &mut control, SendFlags::NOSIGNAL)? != 1
    {
        return Err("Wayland FD not delivered".into());
    }
    Ok(())
}
#[cfg(not(target_os = "linux"))]
fn provider(_: &str, _: &str, _: bool) -> Fallible<UnixStream> {
    Err("requires Linux".into())
}
fn update(ui: &slint::Weak<Home>, f: impl FnOnce(Home) + Send + 'static) {
    let _ = ui.upgrade_in_event_loop(f);
}
fn display(command: &str) {
    if let Some(dir) = env::var_os("FN_DISPLAY_DIR") {
        let _ = UnixDatagram::unbound().and_then(|sock| {
            sock.set_nonblocking(true)?;
            sock.send_to(
                command.as_bytes(),
                std::path::Path::new(&dir).join("control"),
            )
        });
    }
}
impl Drop for Session {
    fn drop(&mut self) {
        if self.stream.is_some() {
            display("home")
        }
    }
}
fn clear(ui: Home) {
    ui.set_panel("".into());

    ui.set_message("".into());
}
struct Session {
    app: String,
    items: Vec<Value>,
    stream: Option<UnixStream>,
    pos: usize,
    mode: String,
    field: String,
    native: bool,
    waiting: bool,
    pending: Option<(std::path::PathBuf, Instant)>,
    started: Instant,
}
impl Session {
    fn new(app: String, mode: &str, native: bool) -> Fallible<Self> {
        let items = if app == "film" {
            Vec::new()
        } else if app == "settings" {
            ["海岸蓝调", "日落沙丘", "晨雾森林", "深色纹理", "远山落日"]
                .iter()
                .map(|v| json!({"title":v}))
                .collect()
        } else {
            serde_json::from_value(call(json!({"op":"catalog","app":app}))?)?
        };
        let stream = if !matches!(app.as_str(), "files" | "settings") {
            let mut socket = provider(&app, mode, native)?;
            if !native {
                send(&mut socket, &serde_json::to_vec(&items)?)?;
            }
            Some(socket)
        } else {
            None
        };
        Ok(Self {
            app,
            items,
            stream,
            pos: 0,
            mode: mode.to_owned(),
            field: String::new(),
            native,
            waiting: false,
            pending: None,
            started: Instant::now(),
        })
    }
    fn key(&mut self, key: Value, ui: &slint::Weak<Home>) -> Fallible<bool> {
        if self.native {
            let _ = &self.mode;
            update(ui, |u| u.set_message("".into()));
            return Ok(key != "Back");
        }
        let mut target = None;
        if let Some(s) = &mut self.stream {
            if !key.is_null() {
                send(s, &serde_json::to_vec(&key)?)?
            }
            self.waiting = false;
            for _ in 0..24 {
                let q: Value = serde_json::from_slice(&read(s, 32768)?)?;
                match text(&q, "op") {
                    #[cfg(target_os = "linux")]
                    "handoff"
                        if key == "Select"
                            && matches!(
                                self.mode.as_str(),
                                "fullscreen" | "exclusive" | "lease"
                            ) =>
                    {
                        let dir = std::path::PathBuf::from(env::var("FN_DISPLAY_DIR")?);
                        let wl = UnixStream::connect(dir.join(format!("{}-native", self.mode)))?;
                        transfer(s, &wl)?;
                        self.native = true;
                        self.field.clear();
                        display(r#"{"op":"field","field":null}"#);
                        return Ok(true);
                    }
                    "filmAuth" if self.app == "film" => {
                        let result = call(q.clone())?;
                        send(s, &serde_json::to_vec(&result)?)?;
                    }
                    op @ ("libraries" | "shelf" | "description" | "season")
                        if self.app == "film" =>
                    {
                        let result = call(q.clone())?;
                        if let Some(rows) = result["items"].as_array() {
                            if op == "shelf" {
                                self.items.clear();
                                self.pending = None;
                            } else if op == "season" {
                                self.items.retain(|v| {
                                    v["episode"].as_u64().unwrap_or(0) == 0
                                        && v["isEpisode"] != true
                                });
                            }
                            self.items.extend(rows.iter().cloned().map(|mut v| {
                                v["isEpisode"] = json!(op == "season");
                                v
                            }));
                        }
                        send(s, &serde_json::to_vec(&result)?)?;
                    }
                    "backdrop"
                        if self.app == "film" && self.items.iter().any(|v| v["id"] == q["id"]) =>
                    {
                        let id = text(&q, "id");
                        if id.len() != 64 || !id.bytes().all(|b| b.is_ascii_hexdigit()) {
                            return Err("invalid artwork id".into());
                        }
                        let file =
                            std::path::PathBuf::from(format!("{}.art", env::var("FN_CATALOG")?))
                                .join(format!("{id}.jpg"));
                        self.pending = None;
                        if file.metadata().is_ok_and(|m| m.len() <= 16 << 20) {
                            send(s, &fs::read(file).unwrap_or_default())?;
                        } else {
                            if call(json!({"op":"prefetch","id":id}))? == true {
                                self.pending = Some((file, Instant::now()));
                            }
                            send(s, &[])?;
                        }
                    }
                    "cover"
                        if self.app == "film"
                            && self.items.iter().any(|v| v["cover"] == q["id"]) =>
                    {
                        let bytes = rpc(json!({"op":"cover","id":q["id"]}))?;
                        send(s, &bytes)?;
                    }
                    "play" if key == "Select" && self.items.iter().any(|v| v["id"] == q["id"]) => {
                        target = Some(q["id"].clone());
                        self.waiting = true;
                        self.started = Instant::now();
                        break;
                    }
                    "ready" => {
                        self.field.clear();
                        let f = &q["field"];
                        let field = if let Some(label) =
                            f["label"].as_str().filter(|v| v.len() <= 96)
                            && matches!(
                                text(f, "kind"),
                                "password"
                                    | "code"
                                    | "text"
                                    | "username"
                                    | "search"
                                    | "email"
                                    | "number"
                            ) {
                            use std::sync::atomic::{AtomicU64, Ordering};
                            static SEQ: AtomicU64 = AtomicU64::new(1);
                            self.field = format!(
                                "{}-{}",
                                std::process::id(),
                                SEQ.fetch_add(1, Ordering::Relaxed)
                            );
                            json!({"label":label,"kind":f["kind"],"target":self.field,"action":text(f,"action").chars().take(16).collect::<String>()})
                        } else {
                            Value::Null
                        };
                        display(&json!({"op":"field","field":field}).to_string());
                        update(ui, |u| u.set_message("".into()));
                        return Ok(true);
                    }
                    "empty" => {
                        update(ui, |u| {
                            clear(u.clone_strong());
                            u.set_message("请在管理页登录肥牛影视，或检查媒体库权限".into())
                        });
                        return Ok(false);
                    }
                    "exit" => {
                        update(ui, clear);
                        return Ok(false);
                    }
                    _ => return Err("invalid surface operation".into()),
                }
            }
            if target.is_none() {
                return Err("too many requests".into());
            }
        } else {
            let settings = self.app == "settings";
            match key.as_str().unwrap_or_default() {
                "Back" => {
                    update(ui, clear);
                    return Ok(false);
                }
                "Up" => self.pos = shift(self.pos, -1, self.items.len()),
                "Down" => self.pos = shift(self.pos, 1, self.items.len()),
                "Select" if settings => {
                    let index = self.pos;
                    fs::write(
                        std::path::Path::new(&env::var("TRIM_PKGVAR")?).join("wallpaper"),
                        index.to_string(),
                    )?;
                    let bytes = wallpaper(index)?;
                    update(ui, move |u| {
                        u.set_wallpaper(texture(&bytes));
                        clear(u)
                    });
                    return Ok(false);
                }
                "Select" if !self.items.is_empty() => {
                    target = Some(self.items[self.pos]["id"].clone())
                }
                _ => {}
            }
            let offset = self.pos / 6 * 6;
            let cursor = (self.pos - offset) as i32;
            let mut rows: Vec<_> = self
                .items
                .iter()
                .skip(offset)
                .take(6)
                .map(|v| text(v, "title").to_string())
                .collect();
            if rows.is_empty() {
                rows.push("暂无共享视频".into())
            }
            update(ui, move |u| {
                u.set_message("".into());
                u.set_panel(
                    if settings {
                        "桌面壁纸"
                    } else {
                        "肥牛文件管理器"
                    }
                    .into(),
                );
                u.set_rows(
                    Rc::new(slint::VecModel::from(
                        rows.into_iter().map(Into::into).collect::<Vec<_>>(),
                    ))
                    .into(),
                );
                u.set_cursor(cursor);
            });
        }
        if let Some(id) = target {
            update(ui, |u| u.set_message("正在打开…".into()));
            if call(json!({"op":"open","app":self.app,"id":id}))? != true {
                if self.waiting {
                    self.key(json!({"resume":id}), ui)?;
                }
                update(ui, |u| {
                    u.set_message("无法打开，请检查本机文件和目录授权".into())
                });
            }
        }
        Ok(true)
    }
}
fn wallpaper(n: usize) -> Fallible<Vec<u8>> {
    let path = std::path::PathBuf::from(env::var("TRIM_APPDEST")?).join("wallpapers");
    let name = [
        "coast-blue-hour",
        "dunes-sunset",
        "forest-morning",
        "texture-charcoal",
        "dusk",
    ]
    .get(n)
    .copied()
    .unwrap_or("coast-blue-hour");
    Ok(fs::read(path.join(format!("{name}.png")))?)
}
pub fn initial() -> Fallible<Vec<u8>> {
    let n = fs::read_to_string(std::path::Path::new(&env::var("TRIM_PKGVAR")?).join("wallpaper"))
        .unwrap_or_default()
        .trim()
        .parse()
        .unwrap_or(0);
    wallpaper(n)
}
pub fn run(ui: &Home) -> Fallible<()> {
    let path = format!("{}.keys", env::var("FN_NATIVE")?);
    if std::path::Path::new(&path).exists() {
        fs::remove_file(&path)?
    }
    let keys = UnixDatagram::bind(path)?;
    keys.set_nonblocking(true)?;
    let (tx, rx) = mpsc::sync_channel(12);
    ui.on_nav(move |n| {
        let _ = tx.try_send(n);
    });
    let weak = ui.as_weak();
    std::thread::spawn(move || {
        let mut session: Option<Session> = None;
        let mut apps: Vec<Value> = vec![];
        let mut pos = 0usize;
        let mut first = 0usize;
        let mut poll = Instant::now();
        let mut refresh = Instant::now();
        let mut playing = false;
        let mut last = Value::Null;
        let mut volume = None;
        loop {
            let mut buf = [0; 32768];
            let key = if let Ok(len) = keys.recv(&mut buf) {
                String::from_utf8_lossy(&buf[..len]).to_string()
            } else {
                match rx.recv_timeout(Duration::from_millis(35)) {
                    Ok(n) if n >= 100 => {
                        pos = (first + (n - 100) as usize).min(apps.len().saturating_sub(1));
                        "Select"
                    }
                    Ok(n) => match n {
                        -1 => "Left",
                        1 => "Right",
                        10 => "Down",
                        -10 => "Up",
                        -99 => "Back",
                        -100 => "Home",
                        _ => "Select",
                    },
                    Err(mpsc::RecvTimeoutError::Disconnected) => break,
                    _ => "",
                }
                .to_string()
            };
            let result = (|| -> Fallible<()> {
                if Instant::now() >= poll {
                    poll = Instant::now() + Duration::from_millis(500);
                    let state = call(json!({"op":"state"}))?;
                    if let Some(value) = state["volume"].as_u64()
                        && volume.replace(value).is_some_and(|v| v != value)
                    {
                        display(&format!("volume={value}"));
                    }
                    let active = matches!(text(&state, "status"), "playing" | "paused");
                    if active {
                        last = state["id"].clone();
                    }
                    if active && !playing {
                        if session.as_ref().is_some_and(|s| !s.field.is_empty()) {
                            session = None;
                        }
                        playing = true;
                        update(&weak, |u| {
                            u.set_message("".into());
                            display("player");
                        });
                    }
                    if playing && matches!(text(&state, "status"), "idle" | "offline") {
                        playing = false;
                        if let Some(s) = &mut session
                            && s.waiting
                        {
                            s.key(json!({"resume":last}), &weak)?;
                        }
                        display("resume");
                    }
                }
                if let Some(stream) = session.as_ref().and_then(|s| s.stream.as_ref()) {
                    use std::os::fd::AsRawFd;
                    let mut fd = libc::pollfd {
                        fd: stream.as_raw_fd(),
                        events: 0,
                        revents: 0,
                    };
                    // SAFETY: the borrowed stream outlives this nonblocking check.
                    if unsafe { libc::poll(&mut fd, 1, 0) } > 0
                        && fd.revents & (libc::POLLERR | libc::POLLHUP) != 0
                    {
                        session = None;
                        update(&weak, clear);
                    }
                }
                if playing {
                    if key == "Back" || key == "Home" {
                        if key == "Home" {
                            session = None;
                            update(&weak, clear)
                        }
                        call(json!({"op":"stop"}))?;
                    }
                    return Ok(());
                }
                let mut redraw = false;
                if Instant::now() >= refresh || key == "Refresh" {
                    refresh = Instant::now() + Duration::from_secs(5);
                    let next: Vec<Value> = serde_json::from_value(call(json!({"op":"apps"}))?)?;
                    if apps != next || key == "Refresh" {
                        let old = apps.get(pos).map(|a| a["id"].clone());
                        pos = next
                            .iter()
                            .position(|a| Some(&a["id"]) == old.as_ref())
                            .unwrap_or(0);
                        apps = next;
                        redraw = true;
                        if session.is_some() {
                            session = None;
                            update(&weak, clear)
                        }
                    }
                }
                if key == "Home" {
                    session = None;
                    update(&weak, clear);
                    return Ok(());
                }
                if key.starts_with('{') {
                    let q: Value = serde_json::from_str(&key)?;
                    if let Some(s) = &mut session
                        && !s.waiting
                        && !s.field.is_empty()
                        && q["op"] == "text"
                        && q["target"] == s.field
                    {
                        s.field.clear();
                        display(r#"{"op":"field","field":null}"#);
                        if !s.key(q, &weak)? {
                            session = None;
                        }
                    }
                    return Ok(());
                }
                if let Some(s) = &mut session {
                    if s.waiting && s.started.elapsed() > Duration::from_secs(12) {
                        s.key(json!({"resume":null}), &weak)?;
                        update(&weak, |u| u.set_message("播放器未确认打开，请重试".into()));
                        return Ok(());
                    }
                    if key.is_empty()
                        && !s.waiting
                        && let Some((file, start)) = &s.pending
                    {
                        if file.exists() {
                            s.pending = None;
                            s.key(json!("Artwork"), &weak)?;
                        } else if start.elapsed() > Duration::from_secs(10) {
                            s.pending = None;
                        }
                    }
                    if key.is_empty() || s.waiting {
                        return Ok(());
                    }
                    if !s.key(json!(key), &weak)? {
                        session = None
                    }
                } else if !apps.is_empty() {
                    if matches!(key.as_str(), "Left" | "Right") {
                        pos = shift(pos, if key == "Left" { -1 } else { 1 }, apps.len());
                        redraw = true;
                    }
                    if key == "Select" {
                        let name = text(&apps[pos], "id").to_owned();

                        update(&weak, |u| u.set_message("正在打开…".into()));
                        let mut s = Session::new(
                            name,
                            text(&apps[pos], "mode"),
                            apps[pos]["nativeInput"] == true,
                        )?;
                        if s.key(Value::Null, &weak)? {
                            session = Some(s);
                        }
                        redraw = true;
                    }
                }
                if redraw {
                    first = viewport(pos, first, apps.len(), 0).1;
                    let snapshot = apps.clone();
                    update(&weak, move |u| {
                        let tiles = tiles(&snapshot[first..(first + 5).min(snapshot.len())]);
                        u.set_count(snapshot.len() as _);
                        u.set_first(first as _);
                        u.set_selected(pos as _);
                        u.set_tiles(Rc::new(slint::VecModel::from(tiles)).into());
                    });
                }
                Ok(())
            })();
            if let Err(e) = result {
                eprintln!("shell: {e}");
                session = None;
                display("home");
                update(&weak, |u| {
                    clear(u.clone_strong());
                    u.set_message("应用暂不可用，请返回重试".into());
                    let _ = u.show();
                });
            }
        }
    });
    Ok(())
}
