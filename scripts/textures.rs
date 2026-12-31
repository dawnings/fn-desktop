//! Native skin texture primitives, rendered at 1080p scale.
use std::fs::File;
fn render(name: &str, w: u32, h: u32, pixel: impl Fn(f32, f32) -> [u8; 4]) {
    let mut data = Vec::new();
    for y in 0..h {
        for x in 0..w {
            data.extend(pixel(x as f32 + 0.5, y as f32 + 0.5));
        }
    }
    let mut enc = png::Encoder::new(File::create(format!("kodi/ui/{name}.png")).unwrap(), w, h);
    enc.set_color(png::ColorType::Rgba);
    enc.set_depth(png::BitDepth::Eight);
    enc.write_header().unwrap().write_image_data(&data).unwrap();
}
fn smooth(x: f32) -> f32 {
    let v = x.clamp(0., 1.);
    v * v * (3. - 2. * v)
}
fn main() {
    for (name, w, h, r) in [
        ("poster", 254, 381, 16.),
        ("rim", 268, 395, 22.),
        ("pill", 184, 64, 32.),
        ("badge", 68, 38, 9.),
        ("row", 682, 96, 22.),
        ("tile", 160, 160, 40.),
        ("track", 830, 88, 16.),
        ("play", 310, 88, 44.),
    ] {
        render(name, w, h, |x, y| {
            let dx = (x - w as f32 / 2.).abs() - w as f32 / 2. + r;
            let dy = (y - h as f32 / 2.).abs() - h as f32 / 2. + r;
            let d = dx.max(0.).hypot(dy.max(0.)) + dx.max(dy).min(0.) - r;
            [255, 255, 255, (255. * (0.5 - d).clamp(0., 1.)) as u8]
        });
    }
    // Painted ridgelines and a low sun. Only the build tool evaluates the terrain.
    render("dusk", 1920, 1080, |px, py| {
        let x = px / 1920.;
        let y = py / 1080.;
        let r = (px - 1400.).hypot(py - 384.);
        let light = (-r / 270.).exp();
        let sun = smooth((68. - r) / 2.);
        let mut color = [0.; 3];
        for (i, v) in color.iter_mut().enumerate() {
            let top = [19., 35., 77.][i];
            let dawn = [240., 149., 142.][i];
            *v = top + (dawn - top) * smooth(y * 1.9) + light * [145., 103., 42.][i];
            *v += sun * ([255., 248., 216.][i] - *v);
        }
        for (j, hue) in [
            [157., 112., 146.],
            [103., 85., 139.],
            [69., 66., 120.],
            [38., 48., 94.],
            [19., 31., 63.],
            [9., 18., 39.],
        ]
        .iter()
        .enumerate()
        {
            let k = j as f32;
            let mut ridge = 0.46 + k * 0.067
                - 0.057 * (x * 9. + k * 1.6).cos()
                - 0.07 * (x * 5.5 + k * 2.1).sin();
            for freq in [23., 47., 101., 225., 397., 933.] {
                ridge +=
                    (x * freq + 2.4 * k + 2. * (x * freq * 0.7 + k).cos()).sin() * 0.293 / freq;
            }
            let d = y - ridge;
            let alpha = smooth(d * 800. + 0.5);
            for (i, v) in color.iter_mut().enumerate() {
                let mist = (d * 6.).clamp(0., 1.) * (5. - k) * 5.;
                *v += alpha * (hue[i] + mist + light * (5. - k) * 17. - *v);
            }
        }
        let dim = 1. - 0.55 * smooth((0.62 - x) / 0.6) - 0.23 * smooth((y - 0.7) / 0.3);
        color = color.map(|v| v * dim);
        [color[0] as u8, color[1] as u8, color[2] as u8, 255]
    });
    for (name, base) in [
        ("files", [246, 147, 19]),
        ("music", [238, 48, 101]),
        ("live", [0, 166, 158]),
        ("settings", [89, 104, 134]),
        ("extension", [104, 85, 226]),
    ] {
        render(name, 160, 160, |x, y| {
            let u = x - 80.;
            let v = y - 80.;
            let radius = u.hypot(v);
            let edge = 40. - (u.abs() - 40.).max(0.).hypot((v.abs() - 40.).max(0.));
            let ink = match name {
                "files" => {
                    (u.abs() - 36.)
                        .max(0.)
                        .hypot(((v - 5.).abs() - 22.).max(0.))
                        < 10.
                        || (u + 21.).abs() < 23. && (-36. ..-11.).contains(&v)
                }
                "music" => {
                    (u + 28.).hypot(v - 30.) < 15.
                        || (u - 18.).hypot(v - 21.) < 15.
                        || (v + u * 0.2 > -39.
                            && (v + u * 0.2 < -24. && (-24. ..33.).contains(&u)
                                || ((u + 18.).abs() < 6. || (u - 27.).abs() < 6.)
                                    && v + u * 0.2 < 26.))
                }
                "live" => {
                    let d = (u.abs() - 35.).max(0.).hypot((v.abs() - 22.).max(0.));
                    (5. ..14.).contains(&d)
                        || (v - 45.).abs() < 4. && u.abs() < 20.
                        || u >= -10. && v.abs() < 13. - 0.61 * u
                }
                "settings" => {
                    (radius - 31.).abs() < 6.
                        || radius < 11.
                        || radius < 45. && radius > 30. && (u.atan2(v) * 4.).sin().abs() < 0.52
                }
                _ => (u.abs() - 21.).hypot(v.abs() - 21.) < 16.,
            };
            if ink {
                return [255; 4];
            }
            let [r, g, b] = base.map(|a| (a as f32 + 43. - y * 0.33) as u8);
            [r, g, b, (255. * (edge + 0.5).clamp(0., 1.)) as u8]
        });
    }
    render("rail", 960, 540, |x, y| {
        let a = 1.
            - smooth((x - 368.) / 278.)
                * (1. - 0.94 * smooth((y - 230.) / 269.))
                * (1. - 0.42 * smooth((103. - y) / 103.));
        [10, 15, 24, (a * 255.) as u8]
    });
    render("veil", 960, 540, |x, y| {
        let alpha = 1.
            - smooth((x - 230.) / 422.)
                * (1. - 0.8 * smooth((y - 160.) / 202.))
                * (0.96 - 0.59 * smooth((120. - y) / 120.));
        [12, 15, 22, (255. * alpha) as u8]
    });
    render("fade", 32, 540, |_, y| {
        [12, 15, 22, (255. * smooth((y - 215.) / 164.)) as u8]
    });
    render("shade", 960, 540, |x, y| {
        [
            12,
            15,
            22,
            (255.
                * (1.
                    - 0.97
                        * smooth((x - 275.) / 400.)
                        * (1. - smooth((y - 272.) / 268.))
                        * (1. - 0.55 * smooth((85. - y) / 85.)))) as u8,
        ]
    });
    render("triangle", 52, 60, |x, y| {
        [
            255,
            255,
            255,
            (255. * (30. - (y - 30.).abs() - x * 0.577).clamp(0., 1.)) as u8,
        ]
    });
    render("mark", 96, 96, |x, y| {
        let d = ((x - 48.).abs() - 23.)
            .max(0.)
            .hypot(((y - 48.).abs() - 23.).max(0.))
            - 24.;
        let edge = (0.5 - d).clamp(0., 1.);
        if x >= 35. && (y - 48.).abs() < 24. - (x - 35.) * 0.62 {
            [255; 4]
        } else {
            [30, (176. - y * 0.98) as u8, 255, (edge * 255.) as u8]
        }
    });
}
