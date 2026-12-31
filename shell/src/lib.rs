//! Slint clients use a dedicated Wayland connection. IPC carries input,
//! metadata and media requests only.
pub use serde_json::{Value, json};
pub use slint;
use slint::{Image, SharedPixelBuffer};
use std::io::{self, Read, Write};
pub type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;
pub fn text<'a>(v: &'a Value, k: &str) -> &'a str {
    v[k].as_str().unwrap_or_default()
}
pub fn send(w: &mut impl Write, bytes: &[u8]) -> io::Result<()> {
    w.write_all(&(bytes.len() as u32).to_be_bytes())?;
    w.write_all(bytes)?;
    w.flush()
}
pub fn read(r: &mut impl Read, max: usize) -> io::Result<Vec<u8>> {
    let mut n = [0; 4];
    r.read_exact(&mut n)?;
    let n = u32::from_be_bytes(n) as usize;
    if n > max {
        return Err(io::ErrorKind::InvalidData.into());
    }
    let mut data = vec![0; n];
    r.read_exact(&mut data)?;
    Ok(data)
}
pub fn request(v: Value) -> io::Result<()> {
    send(&mut io::stdout().lock(), &serde_json::to_vec(&v)?)
}
pub fn input() -> Result<Value> {
    Ok(serde_json::from_slice(&read(
        &mut io::stdin().lock(),
        64 << 20,
    )?)?)
}
pub fn shift(n: usize, d: i32, len: usize) -> usize {
    n.saturating_add_signed(d as isize)
        .min(len.saturating_sub(1))
}
pub fn drive<T: slint::ComponentHandle + 'static>(
    ui: T,
    mut event: impl FnMut(&T, Value) -> Result<bool> + 'static,
) -> Result<()> {
    ui.window().set_fullscreen(true);
    if !event(&ui, Value::Null)? {
        return Ok(());
    }
    let weak = ui.as_weak();
    let timer = slint::Timer::default();
    timer.start(
        slint::TimerMode::Repeated,
        std::time::Duration::from_millis(12),
        move || {
            let mut p = libc::pollfd {
                fd: 0,
                events: libc::POLLIN,
                revents: 0,
            };
            // SAFETY: one valid pollfd, no blocking.
            if unsafe { libc::poll(&mut p, 1, 0) } <= 0 {
                return;
            }
            let Some(ui) = weak.upgrade() else { return };
            if !matches!(input().and_then(|key| event(&ui, key)), Ok(true)) {
                let _ = slint::quit_event_loop();
            }
        },
    );
    ui.run()?;
    Ok(())
}
pub fn poster(id: &str) -> Result<Image> {
    artwork(id, false)
}
pub fn artwork(id: &str, wide: bool) -> Result<Image> {
    if id.is_empty() {
        return Ok(Image::default());
    }
    request(json!({"op":if wide{"backdrop"}else{"cover"},"id":id}))?;
    let bytes = read(&mut io::stdin().lock(), 16 << 20)?;
    let Ok(mut decoder) = image::ImageReader::new(io::Cursor::new(bytes)).with_guessed_format()
    else {
        return Ok(Image::default());
    };
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(8192);
    limits.max_image_height = Some(8192);
    limits.max_alloc = Some(128 << 20);
    decoder.limits(limits);
    let Ok(img) = decoder.decode() else {
        return Ok(Image::default());
    };
    if wide {
        let img = img.thumbnail(1920, 1080).into_rgb8();
        return Ok(Image::from_rgb8(SharedPixelBuffer::clone_from_slice(
            img.as_raw(),
            img.width(),
            img.height(),
        )));
    }
    let mut img = img
        .resize_to_fill(360, 540, image::imageops::FilterType::Triangle)
        .into_rgba8();
    for (x, y, p) in img.enumerate_pixels_mut() {
        let dx = 24.0 - (x.min(359 - x) as f32 + 0.5);
        let dy = 24.0 - (y.min(539 - y) as f32 + 0.5);
        if dx > 0.0 && dy > 0.0 {
            p[3] = (255.0 * (24.5 - dx.hypot(dy)).clamp(0., 1.)) as u8
        }
    }
    Ok(Image::from_rgba8(SharedPixelBuffer::clone_from_slice(
        img.as_raw(),
        360,
        540,
    )))
}

/// Publish only field metadata. An ordinary ready response ends focus.
/// The next text event replaces the field; done invokes its submit action.
pub fn focus_field(label: &str, kind: &str, action: &str) -> io::Result<()> {
    request(json!({"op":"ready","field":{"label":label,"kind":kind,"action":action}}))
}
