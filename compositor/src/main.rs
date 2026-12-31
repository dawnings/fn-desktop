//! Nested compositor. Protocol plumbing adapted from Smithay minimal.rs (see LICENSE-Smithay).
mod input;
use smithay::backend::input::{Event, KeyState};
use smithay::backend::renderer::utils::with_renderer_surface_state;
use smithay::reexports::wayland_server::Resource;
use smithay::reexports::{wayland_protocols, wayland_server, winit as windowing};
use smithay::{
    delegate_output,
    output::{Mode, Output, PhysicalProperties, Subpixel},
    utils::SERIAL_COUNTER,
    wayland::output::OutputHandler,
};
use std::{
    env, fs, io,
    os::unix::net::{UnixDatagram, UnixListener},
    path::PathBuf,
    time::{Duration, Instant},
};
use std::{os::unix::io::OwnedFd, sync::Arc};

use smithay::{
    backend::{
        input::{InputEvent, KeyboardKeyEvent},
        renderer::{
            Color32F, Frame, Renderer,
            element::{
                Kind,
                surface::{WaylandSurfaceRenderElement, render_elements_from_surface_tree},
            },
            gles::GlesRenderer,
            utils::{draw_render_elements, on_commit_buffer_handler},
        },
        winit::{self, WinitEvent},
    },
    delegate_compositor, delegate_data_device, delegate_seat, delegate_shm, delegate_xdg_shell,
    input::{Seat, SeatHandler, SeatState, keyboard::FilterResult},
    reexports::wayland_server::{Display, protocol::wl_seat},
    utils::{Rectangle, Serial, Transform},
    wayland::{
        buffer::BufferHandler,
        compositor::{
            CompositorClientState, CompositorHandler, CompositorState, SurfaceAttributes,
            TraversalAction, with_surface_tree_downward,
        },
        selection::{
            SelectionHandler,
            data_device::{
                ClientDndGrabHandler, DataDeviceHandler, DataDeviceState, ServerDndGrabHandler,
            },
        },
        shell::xdg::{
            PopupSurface, PositionerState, ToplevelSurface, XdgShellHandler, XdgShellState,
        },
        shm::{ShmHandler, ShmState},
    },
};
use wayland_protocols::xdg::shell::server::xdg_toplevel;
use wayland_server::{
    Client,
    backend::{ClientData, ClientId, DisconnectReason},
    protocol::{
        wl_buffer,
        wl_surface::{self, WlSurface},
    },
};
use windowing::platform::pump_events::PumpStatus;

impl BufferHandler for App {
    fn buffer_destroyed(&mut self, _buffer: &wl_buffer::WlBuffer) {}
}

impl XdgShellHandler for App {
    fn xdg_shell_state(&mut self) -> &mut XdgShellState {
        &mut self.xdg_shell_state
    }

    fn new_toplevel(&mut self, surface: ToplevelSurface) {
        surface.with_pending_state(|state| {
            state.size = Some(self.size.into());
            state.states.set(xdg_toplevel::State::Fullscreen);
            state.states.set(xdg_toplevel::State::Activated);
        });
        surface.send_configure();
    }

    fn new_popup(&mut self, _surface: PopupSurface, _positioner: PositionerState) {
        // Handle popup creation here
    }

    fn grab(&mut self, _surface: PopupSurface, _seat: wl_seat::WlSeat, _serial: Serial) {
        // Handle popup grab here
    }

    fn reposition_request(
        &mut self,
        _surface: PopupSurface,
        _positioner: PositionerState,
        _token: u32,
    ) {
        // Handle popup reposition here
    }
}

impl SelectionHandler for App {
    type SelectionUserData = ();
}

impl DataDeviceHandler for App {
    fn data_device_state(&self) -> &DataDeviceState {
        &self.data_device_state
    }
}

impl ClientDndGrabHandler for App {}
impl ServerDndGrabHandler for App {
    fn send(&mut self, _mime_type: String, _fd: OwnedFd, _seat: Seat<Self>) {}
}

impl CompositorHandler for App {
    fn compositor_state(&mut self) -> &mut CompositorState {
        &mut self.compositor_state
    }

    fn client_compositor_state<'a>(&self, client: &'a Client) -> &'a CompositorClientState {
        &client.get_data::<ClientState>().unwrap().compositor_state
    }

    fn commit(&mut self, surface: &WlSurface) {
        on_commit_buffer_handler::<Self>(surface);
        self.dirty |= slot(surface) == self.visible;
    }
}

impl ShmHandler for App {
    fn shm_state(&self) -> &ShmState {
        &self.shm_state
    }
}

impl SeatHandler for App {
    type KeyboardFocus = WlSurface;
    type PointerFocus = WlSurface;
    type TouchFocus = WlSurface;

    fn seat_state(&mut self) -> &mut SeatState<Self> {
        &mut self.seat_state
    }

    fn focus_changed(&mut self, _seat: &Seat<Self>, _focused: Option<&WlSurface>) {}
    fn cursor_image(
        &mut self,
        _seat: &Seat<Self>,
        _image: smithay::input::pointer::CursorImageStatus,
    ) {
    }
}

struct App {
    fields: input::Fields,
    compositor_state: CompositorState,
    xdg_shell_state: XdgShellState,
    shm_state: ShmState,
    seat_state: SeatState<Self>,
    data_device_state: DataDeviceState,

    seat: Seat<Self>,
    size: (i32, i32),
    visible: Option<Slot>,
    dirty: bool,
}

pub fn send_frames_surface_tree(surface: &wl_surface::WlSurface, time: u32) {
    with_surface_tree_downward(
        surface,
        (),
        |_, _, &()| TraversalAction::DoChildren(()),
        |_surf, states, &()| {
            // the surface may not have any user_data if it is a subsurface and has not
            // yet been commited
            for callback in states
                .cached_state
                .get::<SurfaceAttributes>()
                .current()
                .frame_callbacks
                .drain(..)
            {
                callback.done(time);
            }
        },
        |_, _, &()| true,
    );
}

struct ClientState {
    slot: Slot,
    compositor_state: CompositorClientState,
}
impl ClientData for ClientState {
    fn initialized(&self, _client_id: ClientId) {}

    fn disconnected(&self, _client_id: ClientId, _reason: DisconnectReason) {}
}

// Macros used to delegate protocol handling to types in the app state.
delegate_xdg_shell!(App);
delegate_compositor!(App);
delegate_shm!(App);
delegate_seat!(App);
delegate_data_device!(App);

impl OutputHandler for App {}
delegate_output!(App);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Slot {
    Home,
    Player,
    App(u64, Policy),
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Policy {
    Fullscreen,
    Exclusive,
    Lease,
}
impl Policy {
    fn overlays(self) -> bool {
        self == Self::Fullscreen
    }
}
fn slot(s: &WlSurface) -> Option<Slot> {
    Some(s.client()?.get_data::<ClientState>()?.slot)
}
fn mode(size: (i32, i32)) -> Mode {
    Mode {
        size: size.into(),
        refresh: 60000,
    }
}
fn bind(dir: &std::path::Path, name: &str) -> io::Result<UnixListener> {
    let p = dir.join(name);
    if p.exists() {
        fs::remove_file(&p)?;
    }
    let s = UnixListener::bind(p)?;
    s.set_nonblocking(true)?;
    Ok(s)
}
fn main() -> Result<(), Box<dyn std::error::Error>> {
    if unsafe { libc::geteuid() } == 0 {
        return Err("requires unprivileged account".into());
    }
    let dir = PathBuf::from(env::var("FN_DISPLAY_DIR")?);
    let mut display: Display<App> = Display::new()?;
    let dh = display.handle();
    let mut seat_state = SeatState::new();
    let seat = seat_state.new_wl_seat(&dh, "fn-seat");
    input::register(&dh);
    let mut state = App {
        fields: Default::default(),
        compositor_state: CompositorState::new::<App>(&dh),
        xdg_shell_state: XdgShellState::new::<App>(&dh),
        shm_state: ShmState::new::<App>(&dh, vec![]),
        seat_state,
        data_device_state: DataDeviceState::new::<App>(&dh),
        seat,
        size: (1920, 1080),
        visible: None,
        dirty: true,
    };
    let keyboard = state.seat.add_keyboard(Default::default(), 400, 24)?;
    let output = Output::new(
        "FN-1".into(),
        PhysicalProperties {
            size: (0, 0).into(),
            subpixel: Subpixel::Unknown,
            make: "fn-desktop".into(),
            model: "nested".into(),
        },
    );
    output.create_global::<App>(&dh);
    let attr = windowing::window::Window::default_attributes()
        .with_title("肥牛桌面")
        .with_decorations(false)
        .with_inner_size(windowing::dpi::PhysicalSize::new(1920, 1080))
        .with_fullscreen(Some(windowing::window::Fullscreen::Borderless(None)));
    let (mut backend, mut events) = winit::init_from_attributes::<GlesRenderer>(attr)?;
    let mut listeners = vec![];
    for name in [
        "desktop",
        "kodi",
        "fullscreen",
        "exclusive",
        "lease",
        "fullscreen-native",
        "exclusive-native",
        "lease-native",
    ] {
        listeners.push((name, bind(&dir, name)?));
    }
    let cp = dir.join("control");
    if cp.exists() {
        fs::remove_file(&cp)?;
    }
    let control = UnixDatagram::bind(cp)?;
    control.set_nonblocking(true)?;
    let mut app = None;
    let mut native_input = false;
    let mut deadline = None;
    let mut serial = 0u64;
    let mut player = false;
    let mut policy = Policy::Fullscreen;
    let mut focus: Option<WlSurface> = None;
    let mut hud: Option<(u8, Instant)> = None;
    let start = Instant::now();
    let mut initial = true;
    loop {
        let mut closed = false;
        let status = events.dispatch_new_events(|ev| match ev {
            WinitEvent::CloseRequested => closed = true,
            WinitEvent::Redraw | WinitEvent::Resized { .. } => state.dirty = true,
            WinitEvent::Input(InputEvent::Keyboard { event }) => {
                let k = u32::from(event.key_code());
                let action = match k {
                    110 => Some("Home"),
                    9 if app.is_some() || player => Some("Back"),
                    111 => Some("Up"),
                    116 => Some("Down"),
                    113 => Some("Left"),
                    114 => Some("Right"),
                    36 => Some("Select"),
                    _ => None,
                };
                if let Some(key) = action.filter(|key| {
                    *key == "Home"
                        || app.is_some() && !native_input && !player
                        || *key == "Back" && player
                }) {
                    if event.state() == KeyState::Pressed {
                        let _ = control.send_to(
                            key.as_bytes(),
                            dir.parent().unwrap().join("shell.sock.keys"),
                        );
                    }
                } else {
                    keyboard.input::<(), _>(
                        &mut state,
                        event.key_code(),
                        event.state(),
                        SERIAL_COUNTER.next_serial(),
                        event.time_msec(),
                        |_, _, _| FilterResult::Forward,
                    );
                }
            }
            _ => {}
        });
        if closed || matches!(status, PumpStatus::Exit(_)) {
            break;
        }
        let size = backend.window_size();
        if size.w < 1 || size.h < 1 {
            std::thread::sleep(Duration::from_millis(20));
            continue;
        }
        if initial || state.size != (size.w, size.h) {
            state.size = (size.w, size.h);
            initial = false;
            output.change_current_state(
                Some(mode(state.size)),
                Some(Transform::Normal),
                None,
                Some((0, 0).into()),
            );
            output.set_preferred(mode(state.size));
            for top in state.xdg_shell_state.toplevel_surfaces() {
                top.with_pending_state(|s| s.size = Some(state.size.into()));
                top.send_configure();
            }
            fs::write(dir.join("size"), format!("{} {}", size.w, size.h))?;
            eprintln!(
                "Smithay nested {}x{} · direct scanout unavailable",
                size.w, size.h
            );
        }
        let mut msg = [0; 32768];
        let mut queries = vec![];
        while let Ok((n, from)) = control.recv_from(&mut msg) {
            if msg[0] == b'{'
                && let Ok(v) = serde_json::from_slice::<serde_json::Value>(&msg[..n])
            {
                if v["op"] == "field" {
                    state.fields.sdk(v["field"].clone())
                } else if let Some(path) = from.as_pathname() {
                    queries.push((path.to_owned(), v))
                }
                continue;
            }
            let cmd = std::str::from_utf8(&msg[..n]).unwrap_or("");
            if cmd.starts_with("volume=") {
                eprintln!("volume overlay={} mode={policy:?}", policy.overlays());
            }
            match cmd {
                "player" => player = true,
                "resume" => player = false,
                "home" => {
                    state.fields.sdk(serde_json::Value::Null);
                    deadline = None;
                    app = None;
                    policy = Policy::Fullscreen;
                    hud = None;
                }
                _ if policy.overlays() => {
                    if let Some(volume) = cmd
                        .strip_prefix("volume=")
                        .and_then(|s| s.parse::<u8>().ok())
                    {
                        hud = Some((
                            volume.min(100),
                            Instant::now() + Duration::from_millis(1500),
                        ));
                    }
                }
                _ => {}
            }
            state.dirty = true;
        }
        for (name, sock) in &listeners {
            while let Ok((stream, _)) = sock.accept() {
                let role = match *name {
                    "desktop" => Slot::Home,
                    "kodi" => Slot::Player,
                    _ => {
                        serial += 1;
                        native_input = name.ends_with("-native");
                        policy = match name.trim_end_matches("-native") {
                            "exclusive" => Policy::Exclusive,
                            "lease" => Policy::Lease,
                            _ => Policy::Fullscreen,
                        };
                        let slot = Slot::App(serial, policy);
                        app = Some(slot);
                        deadline = Some(Instant::now() + Duration::from_secs(12));
                        hud = None;
                        slot
                    }
                };

                display.handle().insert_client(
                    stream,
                    Arc::new(ClientState {
                        slot: role,
                        compositor_state: Default::default(),
                    }),
                )?;
                eprintln!("client {role:?} connected");
                state.dirty = true;
            }
        }
        display.dispatch_clients(&mut state)?;
        if hud.is_some_and(|(_, end)| Instant::now() >= end) {
            hud = None;
            state.dirty = true;
        }
        let find = |target| {
            state
                .xdg_shell_state
                .toplevel_surfaces()
                .iter()
                .map(|top| top.wl_surface())
                .find(|s| {
                    slot(s) == Some(target)
                        && with_renderer_surface_state(s, |rs| rs.buffer().is_some())
                            .unwrap_or(false)
                })
                .cloned()
        };
        let target = if player {
            Slot::Player
        } else {
            app.unwrap_or(Slot::Home)
        };
        let front = find(target);
        if !player && app.is_some() {
            if front.is_some() {
                deadline = None
            } else if deadline.is_some_and(|when| Instant::now() >= when) {
                eprintln!("first frame timeout {target:?}");
                let _ = control.send_to(b"Home", dir.parent().unwrap().join("shell.sock.keys"));
                deadline = None;
            }
        }
        let current = front.or_else(|| find(Slot::Home));
        if current != focus {
            if let Some(old) = &focus {
                output.leave(old);
            }
            if let Some(now) = &current {
                output.enter(now);
            }
            keyboard.set_focus(&mut state, current.clone(), SERIAL_COUNTER.next_serial());
            eprintln!("focus {:?}", current.as_ref().and_then(slot));
            state.fields.focus(current.clone());
            state.visible = current.as_ref().and_then(slot);
            focus = current.clone();
            state.dirty = true;
        }
        for (path, q) in queries {
            let out = input::Fields::handle(
                &mut state,
                native_input,
                if player { None } else { app },
                &q,
                &control,
                &dir,
            );
            let _ = control.send_to(out.to_string().as_bytes(), path);
        }
        if state.dirty {
            let damage = Rectangle::from_size(size);
            {
                let (renderer, mut fb) = backend.bind()?;
                let elements = current
                    .iter()
                    .flat_map(|surf| {
                        render_elements_from_surface_tree(
                            renderer,
                            surf,
                            (0, 0),
                            1.,
                            1.,
                            Kind::Unspecified,
                        )
                    })
                    .collect::<Vec<WaylandSurfaceRenderElement<GlesRenderer>>>();
                let mut frame = renderer.render(&mut fb, size, Transform::Flipped180)?;
                frame.clear(Color32F::new(0.01, 0.02, 0.04, 1.), &[damage])?;
                draw_render_elements(&mut frame, 1., &elements, &[damage])?;
                if let Some((v, _)) = hud.filter(|_| policy.overlays()) {
                    let width = size.w / 4;
                    let x = (size.w - width) / 2;
                    let y = size.h * 9 / 10;
                    let mut rect = |x, y, w, h, c| {
                        let area = Rectangle::new((x, y).into(), (w, h).into());
                        frame.draw_solid(area, &[Rectangle::from_size(area.size)], c)
                    };
                    // Rounded track and background in physical output coordinates.
                    let unit = (size.h / 180).max(2);
                    let mut pill=|x,y,w,h,c| -> Result<(),smithay::backend::renderer::gles::GlesError>{
                        let r=h/2;
                        for row in 0..h {
                            let dy=(row as f32 +0.5-r as f32).abs();
                            let inset=r-((r*r) as f32-dy*dy).sqrt().round() as i32;
                            if w>2*inset {rect(x+inset,y+row,w-2*inset,1,c)?;}
                        }
                        Ok(())
                    };
                    pill(
                        x - 6 * unit,
                        y - 6 * unit,
                        width + 12 * unit,
                        14 * unit,
                        Color32F::new(0.035, 0.06, 0.1, 0.94),
                    )?;
                    pill(x, y, width, 2 * unit, Color32F::new(0.2, 0.28, 0.4, 1.))?;
                    if v > 0 {
                        pill(
                            x,
                            y,
                            (width * i32::from(v) / 100).max(2 * unit),
                            2 * unit,
                            Color32F::new(0.5, 0.82, 1., 1.),
                        )?;
                    }
                }
                let _ = frame.finish()?;
            }
            display.flush_clients()?;
            backend.submit(Some(&[damage]))?;
            state.dirty = false;
        }
        for top in state.xdg_shell_state.toplevel_surfaces() {
            let s = top.wl_surface();
            if current.as_ref() == Some(s) || slot(s) == Some(Slot::Player) {
                send_frames_surface_tree(s, start.elapsed().as_millis() as u32)
            }
        }
        display.flush_clients()?;
        std::thread::sleep(Duration::from_millis(4));
    }
    Ok(())
}
#[test]
fn overlay_policy() {
    assert!(Policy::Fullscreen.overlays());
    assert!(!Policy::Exclusive.overlays());
    assert!(!Policy::Lease.overlays());
}
