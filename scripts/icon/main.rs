//! Reproduce the two packaged icons. Optional output directory defaults to fnos.
use std::{env, fs::File, path::PathBuf};
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let out = PathBuf::from(env::args_os().nth(1).unwrap_or_else(|| "fnos".into()));
    for (size, name) in [(64, "ICON.PNG"), (256, "ICON_256.PNG")] {
        let mut pixels = Vec::new();
        for y in 0..size {
            for x in 0..size {
                let coord = |v: u32| v as f64 * 64.0 / size as f64 - 32.0;
                let (a, b) = (coord(x), coord(y));
                let d = (a.abs() - 16.0)
                    .max(0.0)
                    .hypot(((b + 3.0).abs() - 10.0).max(0.0));
                let pixel = if (a.abs() - 18.0).max(0.0).hypot((b.abs() - 18.0).max(0.0)) > 14.0 {
                    [0; 4]
                } else if (2.0..5.0).contains(&d)
                    || a.abs() < 10.0 && b > 15.0 && b < 18.0
                    || (-4.0..8.0).contains(&a) && (b + 3.0).abs() < (8.0 - a) * 0.64
                {
                    [255; 4]
                } else {
                    [28, (112.0 - 1.4 * b) as u8, 235, 255]
                };
                pixels.extend_from_slice(&pixel)
            }
        }
        let mut encoder = png::Encoder::new(File::create(out.join(name))?, size, size);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        encoder.write_header()?.write_image_data(&pixels)?;
    }
    Ok(())
}
