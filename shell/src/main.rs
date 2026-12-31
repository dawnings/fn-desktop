use slint::{
    ComponentHandle, Image, SharedPixelBuffer,
    platform::{self, software_renderer::MinimalSoftwareWindow},
};
use std::{rc::Rc, time::Duration};
slint::slint! { export { Home, Tile } from "src/home.slint"; }
struct Preview(Rc<MinimalSoftwareWindow>);
impl platform::Platform for Preview {
    fn create_window_adapter(
        &self,
    ) -> Result<Rc<dyn platform::WindowAdapter>, slint::PlatformError> {
        Ok(self.0.clone())
    }
}
fn texture(bytes: &[u8]) -> Image {
    let img = image::load_from_memory(bytes).unwrap().into_rgba8();
    Image::from_rgba8(SharedPixelBuffer::clone_from_slice(
        img.as_raw(),
        img.width(),
        img.height(),
    ))
}
fn tick(ui: &Home) {
    // SAFETY: localtime_r writes to a private tm and retains neither pointer.
    let t = unsafe {
        let mut value = std::mem::zeroed();
        let now = libc::time(std::ptr::null_mut());
        libc::localtime_r(&now, &mut value);
        value
    };
    ui.set_clock(format!("{:02}:{:02}", t.tm_hour, t.tm_min).into());
    ui.set_date(
        format!(
            "{}月{}日   星期{}",
            t.tm_mon + 1,
            t.tm_mday,
            ["日", "一", "二", "三", "四", "五", "六"][t.tm_wday as usize]
        )
        .into(),
    );
}
fn viewport(pos: usize, first: usize, len: usize, step: i32) -> (usize, usize) {
    let pos = pos
        .saturating_add_signed(step as isize)
        .min(len.saturating_sub(1));
    (pos, first.min(pos).max(pos.saturating_sub(4)))
}
mod host;
fn tiles(apps: &[serde_json::Value]) -> Vec<Tile> {
    let mut icons = std::collections::HashMap::new();
    apps.iter()
        .map(|a| {
            let (icon, tint): (&[u8], u32) = match a["id"].as_str() {
                Some("film") => (include_bytes!("../../kodi/ui/mark.png"), 0x7255aaff),
                Some("live") => (include_bytes!("../../kodi/ui/live.png"), 0x8049e0cb),
                Some("stream") => (include_bytes!("../../kodi/ui/play.png"), 0x807b58ed),
                Some("arcade") => (include_bytes!("../../kodi/ui/extension.png"), 0x80ea548a),
                Some("files") => (include_bytes!("../../kodi/ui/files.png"), 0x90f7aa52),
                Some("settings") => (include_bytes!("../../kodi/ui/settings.png"), 0x80b4bfe3),
                _ => (include_bytes!("../../kodi/ui/extension.png"), 0x80a2bcff),
            };
            Tile {
                title: a["name"].as_str().unwrap().into(),
                icon: icons.entry(tint).or_insert_with(|| texture(icon)).clone(),
                tint: slint::Color::from_argb_encoded(tint),
            }
        })
        .collect()
}
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let output = std::env::args().nth(1);
    let window = MinimalSoftwareWindow::new(Default::default());
    if output.is_some() {
        platform::set_platform(Box::new(Preview(window.clone())))?;
    }
    let ui = Home::new()?;
    if let Ok(font) = std::env::var("FN_FONT") {
        ui.set_font_name(font.into())
    } else if cfg!(target_os = "macos") {
        ui.set_font_name("Hiragino Sans GB".into())
    }
    ui.set_solid(std::env::var_os("FN_SOLID").is_some());
    let native = std::env::var_os("FN_NATIVE").is_some() && output.is_none();
    if native {
        ui.set_wallpaper(texture(&host::initial()?));
    } else if !ui.get_solid() {
        let path = std::env::var_os("FN_WALLPAPER").unwrap_or_else(|| {
            concat!(
                env!("CARGO_MANIFEST_DIR"),
                "/../recovery-016/staged/images/wallpapers/coast-blue-hour.png"
            )
            .into()
        });
        ui.set_wallpaper(texture(
            &std::fs::read(path)
                .unwrap_or_else(|_| include_bytes!("../../kodi/ui/dusk.png").to_vec()),
        ));
    }
    let snapshot = match std::env::var_os("FN_APP_SNAPSHOT") {
        Some(path) => std::fs::read_to_string(path)?,
        None => include_str!("../../kodi/apps.json").to_owned(),
    };
    let apps: Vec<serde_json::Value> = serde_json::from_str(&snapshot)?;
    if apps.iter().any(|a| {
        a["id"].as_str().is_none_or(str::is_empty) || a["name"].as_str().is_none_or(str::is_empty)
    }) {
        return Err("invalid application snapshot".into());
    }
    let selected = std::env::var("FN_SELECTED")
        .ok()
        .and_then(|id| apps.iter().position(|a| a["id"] == id))
        .unwrap_or_default();
    ui.set_selected(selected as i32);
    let tiles = tiles(&apps);
    ui.set_count(tiles.len() as i32);
    let weak = ui.as_weak();
    ui.on_nav(move |step| {
        let Some(ui) = weak.upgrade() else { return };
        if step == 0 && !tiles.is_empty() {
            ui.set_message("预览模式 · 尚未连接应用启动端".into());
            return;
        }
        ui.set_message("".into());
        let (pos, first) = viewport(
            ui.get_selected() as _,
            ui.get_first() as _,
            tiles.len(),
            if step == -99 { 0 } else { step },
        );
        ui.set_selected(pos as _);
        ui.set_first(first as _);
        ui.set_tiles(
            Rc::new(slint::VecModel::from(
                tiles[first..(first + 5).min(tiles.len())].to_vec(),
            ))
            .into(),
        );
    });
    ui.invoke_nav(-99);
    tick(&ui);
    if let Some(path) = output {
        ui.show()?;
        window.set_size(slint::PhysicalSize::new(1920, 1080));
        platform::update_timers_and_animations();
        let mut pixels = vec![slint::Rgb8Pixel::default(); 1920 * 1080];
        assert!(window.draw_if_needed(|r| {
            r.render(&mut pixels, 1920);
        }));
        let bytes: Vec<_> = pixels.into_iter().flat_map(|p| [p.r, p.g, p.b]).collect();
        image::save_buffer(path, &bytes, 1920, 1080, image::ColorType::Rgb8)?;
    } else {
        let timer = slint::Timer::default();
        let weak = ui.as_weak();
        timer.start(
            slint::TimerMode::Repeated,
            Duration::from_secs(1),
            move || {
                if let Some(ui) = weak.upgrade() {
                    tick(&ui)
                }
            },
        );
        ui.window().set_fullscreen(true);
        if native {
            host::run(&ui)?;
            ui.show()?;
            slint::run_event_loop_until_quit()?
        } else {
            ui.run()?
        }
    }
    Ok(())
}
#[test]
fn scrolling() {
    assert_eq!(viewport(4, 0, 1000, 1), (5, 1));
    assert_eq!(viewport(995, 995, 1000, -1), (994, 994));
    assert_eq!(viewport(0, 0, 0, -1), (0, 0));
}
