//! Colours for the prototype, taken from the same place the shipping app
//! gets them.
//!
//! `bread-theme` writes `$XDG_RUNTIME_DIR/bread/theme.css` with the GTK
//! `@define-color` names. The settings window's accent is that file's
//! `accent` (the wallpaper's color4), not a colour baked into the app.
//! The per-monitor palette JSON only carries the raw pywal slots and does
//! not name an accent, which is why reading it left the window teal.

use std::path::PathBuf;

#[derive(Clone, Copy)]
pub struct Rgba {
    pub r: u8,
    pub g: u8,
    pub b: u8,
}

#[derive(Clone, Copy)]
pub struct Palette {
    pub bg: Rgba,
    pub surface: Rgba,
    pub fg: Rgba,
    pub accent: Rgba,
    pub on_accent: Rgba,
    pub red: Rgba,
    pub amber: Rgba,
}

const RED: Rgba = Rgba {
    r: 0xe0,
    g: 0x73,
    b: 0x6a,
};
const AMBER: Rgba = Rgba {
    r: 0xe2,
    g: 0xb9,
    b: 0x5b,
};

/// How much things have to stand out from what is behind them.
const TEXT: f32 = 4.5;
const SHAPES: f32 = 3.0;

fn brightness(color: Rgba) -> f32 {
    let part = |v: u8| {
        let v = f32::from(v) / 255.0;
        if v <= 0.04 {
            v / 12.92
        } else {
            ((v + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * part(color.r) + 0.7152 * part(color.g) + 0.0722 * part(color.b)
}

fn contrast(a: Rgba, b: Rgba) -> f32 {
    let (a, b) = (brightness(a), brightness(b));
    (a.max(b) + 0.05) / (a.min(b) + 0.05)
}

/// The colour, moved towards the text colour until it can be seen on all of
/// what `behind` says it is shown on.
fn readable(color: Rgba, fg: Rgba, least: f32, behind: impl Fn(Rgba) -> [Rgba; 2]) -> Rgba {
    (0..=20)
        .map(|step| mix(color, fg, step as f32 / 20.0))
        .find(|made| behind(*made).iter().all(|b| contrast(*made, *b) >= least))
        .unwrap_or(fg)
}

/// Whatever the wallpaper made of the colours, everything can be read.
fn adapt(bg: Rgba, surface: Rgba, fg: Rgba, accent: Rgba, on_accent: Option<Rgba>) -> Palette {
    let accent = readable(accent, fg, SHAPES, |made| [bg, mix(bg, made, 0.16)]);
    let (dark, light) = (
        Rgba { r: 4, g: 25, b: 26 },
        Rgba {
            r: 255,
            g: 255,
            b: 255,
        },
    );
    let best = if contrast(dark, accent) >= contrast(light, accent) {
        dark
    } else {
        light
    };
    let on_accent = on_accent.filter(|color| contrast(*color, accent) >= TEXT);
    let raised = mix(bg, accent, 0.16);
    Palette {
        bg,
        surface,
        fg,
        accent,
        on_accent: on_accent.unwrap_or(best),
        red: readable(RED, fg, TEXT, |_| [bg, raised]),
        amber: readable(AMBER, fg, TEXT, |_| [bg, raised]),
    }
}

/// Knead's own colours, which follow its wallpaper and can be light.
fn from_knead(look: &serde_json::Value) -> Option<Palette> {
    let named = |name: &str| parse_hex(look[name].as_str()?.strip_prefix("rgba(")?);
    let (bg, fg) = (named("panel_colour")?, named("text_colour")?);
    Some(adapt(bg, bg, fg, named("active_border")?, None))
}

pub fn load() -> Option<Palette> {
    if crate::desktop::is_knead() {
        let look = crate::desktop::ask(&serde_json::json!({ "request": "settings" }));
        if let Some(palette) = look.ok().as_ref().and_then(from_knead) {
            return Some(palette);
        }
    }
    let css = runtime_dir()
        .and_then(|dir| std::fs::read_to_string(dir.join("bread/theme.css")).ok())
        .unwrap_or_else(|| DEFAULT_CSS.into());
    Some(adapt(
        color(&css, "bg")?,
        color(&css, "surface").or_else(|| color(&css, "color0"))?,
        color(&css, "fg").or_else(|| color(&css, "foreground"))?,
        color(&css, "accent")?,
        color(&css, "on-accent"),
    ))
}

// Same fresh-install palette as bread-theme when no wallpaper palette exists.
const DEFAULT_CSS: &str = "@define-color bg #0c0c0c;\n\
@define-color fg #e8e8e8;\n\
@define-color surface #1a1a1a;\n\
@define-color accent #eab672;\n\
@define-color on-accent #04191a;\n\
@define-color red #b98749;";

pub fn stamp() -> Option<std::time::SystemTime> {
    std::fs::metadata(runtime_dir()?.join("bread/theme.css"))
        .ok()
        .and_then(|meta| meta.modified().ok())
}

fn palette_stamp() -> Option<std::time::SystemTime> {
    std::fs::metadata(bread_theme::palette_cache_path())
        .and_then(|meta| meta.modified())
        .ok()
}

/// The mtimes the old 1s poll compared: theme.css and the palette cache.
fn stamps() -> (Option<std::time::SystemTime>, Option<std::time::SystemTime>) {
    (stamp(), palette_stamp())
}

fn theme_dirs() -> Vec<PathBuf> {
    let mut dirs: Vec<PathBuf> = Vec::new();
    if let Some(dir) = runtime_dir() {
        dirs.push(dir.join("bread"));
    }
    if let Some(parent) = bread_theme::palette_cache_path().parent() {
        let parent = parent.to_path_buf();
        if !dirs.contains(&parent) {
            dirs.push(parent);
        }
    }
    dirs
}

/// Calls `notify` whenever the theme files change, replacing the old 1s
/// mtime poll (one idle wakeup per second, forever). The shipping app
/// watches the same files with the notify crate (inotify under the hood);
/// here the watcher thread blocks on a raw inotify fd instead: `libc` is
/// already linked transitively, so this costs no new binary code. Writes
/// are atomic replaces in a watched parent directory, so dir events are
/// what matters. If inotify or a directory is unavailable the thread falls
/// back to the previous 1s stamp poll, so behaviour never regresses.
pub fn watch_changes<F>(notify: F)
where
    F: Fn() + Send + Sync + 'static,
{
    std::thread::spawn(move || {
        let mut current = stamps();
        let check =
            |current: &mut (Option<std::time::SystemTime>, Option<std::time::SystemTime>)| {
                let next = stamps();
                if next != *current {
                    *current = next;
                    notify();
                }
            };
        match inotify_file() {
            Some(mut file) => loop {
                use std::io::Read;
                let mut buf = [0u8; 4096];
                match file.read(&mut buf) {
                    Ok(_) => check(&mut current),
                    Err(error) if error.kind() == std::io::ErrorKind::Interrupted => {}
                    Err(_) => break,
                }
            },
            None => loop {
                std::thread::sleep(std::time::Duration::from_secs(1));
                check(&mut current);
            },
        }
    });
}

fn inotify_file() -> Option<std::fs::File> {
    use std::os::unix::io::FromRawFd;
    let fd = unsafe { libc::inotify_init1(libc::IN_CLOEXEC) };
    if fd < 0 {
        return None;
    }
    // SAFETY: fd is a fresh inotify instance owned by this function; the
    // File closes it on drop, including the watch-failure paths below.
    let file = unsafe { std::fs::File::from_raw_fd(fd) };
    let mask = libc::IN_CLOSE_WRITE
        | libc::IN_MODIFY
        | libc::IN_MOVED_TO
        | libc::IN_CREATE
        | libc::IN_DELETE
        | libc::IN_ATTRIB;
    for dir in theme_dirs() {
        let path = std::ffi::CString::new(dir.as_os_str().as_encoded_bytes()).ok()?;
        let wd = unsafe { libc::inotify_add_watch(fd, path.as_ptr(), mask) };
        if wd < 0 {
            return None;
        }
    }
    Some(file)
}

fn runtime_dir() -> Option<PathBuf> {
    std::env::var_os("XDG_RUNTIME_DIR").map(PathBuf::from)
}

fn color(css: &str, name: &str) -> Option<Rgba> {
    let needle = format!("@define-color {name} ");
    let line = css.lines().find(|l| l.trim_start().starts_with(&needle))?;
    let hex = line.split_whitespace().nth(2)?.trim_end_matches(';');
    parse_hex(hex)
}

fn parse_hex(text: &str) -> Option<Rgba> {
    let hex = text.trim().trim_start_matches('#');
    if hex.len() < 6 {
        return None;
    }
    Some(Rgba {
        r: u8::from_str_radix(&hex[0..2], 16).ok()?,
        g: u8::from_str_radix(&hex[2..4], 16).ok()?,
        b: u8::from_str_radix(&hex[4..6], 16).ok()?,
    })
}

/// A 40x40 circular avatar tile matching Users.svelte:164 `.av`:
/// 135deg linear gradient from the live accent to #6f5fd0, with a 20px
/// radius alpha mask. Generated as an Image because the software renderer
/// draws gradient Rectangle fills without border-radius.
pub fn avatar_image(accent: Rgba) -> slint::Image {
    const SIZE: u32 = 40;
    let pixels = avatar_pixels(accent, SIZE);
    let buffer =
        slint::SharedPixelBuffer::<slint::Rgba8Pixel>::clone_from_slice(&pixels, SIZE, SIZE);
    slint::Image::from_rgba8_premultiplied(buffer)
}

fn avatar_pixels(accent: Rgba, size: u32) -> Vec<u8> {
    let end = Rgba {
        r: 0x6f,
        g: 0x5f,
        b: 0xd0,
    };
    let mut pixels = vec![0u8; (size * size * 4) as usize];
    let radius = size as f32 / 2.0;
    const SAMPLES: u32 = 4;
    for y in 0..size {
        for x in 0..size {
            let mut red = 0.0f32;
            let mut green = 0.0f32;
            let mut blue = 0.0f32;
            let mut inside = 0u32;
            for sy in 0..SAMPLES {
                for sx in 0..SAMPLES {
                    let px = x as f32 + (sx as f32 + 0.5) / SAMPLES as f32;
                    let py = y as f32 + (sy as f32 + 0.5) / SAMPLES as f32;
                    let dx = px - radius;
                    let dy = py - radius;
                    if dx * dx + dy * dy <= radius * radius {
                        // CSS 135deg on a square: top-left 0 -> bottom-right 1.
                        let t = ((px + py) / (2.0 * size as f32)).clamp(0.0, 1.0);
                        red += accent.r as f32 + (end.r as f32 - accent.r as f32) * t;
                        green += accent.g as f32 + (end.g as f32 - accent.g as f32) * t;
                        blue += accent.b as f32 + (end.b as f32 - accent.b as f32) * t;
                        inside += 1;
                    }
                }
            }
            if inside == 0 {
                continue;
            }
            let cover = inside as f32 / (SAMPLES * SAMPLES) as f32;
            let count = inside as f32;
            let index = ((y * size + x) * 4) as usize;
            // Slint expects premultiplied RGBA for from_rgba8_premultiplied.
            pixels[index] = ((red / count) * cover).round().clamp(0.0, 255.0) as u8;
            pixels[index + 1] = ((green / count) * cover).round().clamp(0.0, 255.0) as u8;
            pixels[index + 2] = ((blue / count) * cover).round().clamp(0.0, 255.0) as u8;
            pixels[index + 3] = (cover * 255.0).round() as u8;
        }
    }
    pixels
}

pub fn mix(a: Rgba, b: Rgba, t: f32) -> Rgba {
    let m = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round() as u8;
    Rgba {
        r: m(a.r, b.r),
        g: m(a.g, b.g),
        b: m(a.b, b.b),
    }
}

pub fn solid(color: Rgba) -> slint::Color {
    slint::Color::from_rgb_u8(color.r, color.g, color.b)
}

pub fn with_alpha(color: Rgba, alpha: f32) -> slint::Color {
    // Round instead of truncating: 0.55 * 255 = 140.25 is fine either way,
    // but 0.18 * 255 = 45.9 must not become 45 or the tints read a shade dim.
    slint::Color::from_argb_u8((alpha * 255.0).round() as u8, color.r, color.g, color.b)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_accent_not_a_raw_slot() {
        let css = "@define-color color4 #624f64;\n@define-color accent #ce9c65;\n@define-color bg #11111b;\n@define-color fg #e9ecef;\n@define-color surface #17191c;\n";
        assert_eq!(color(css, "accent").unwrap().r, 0xce);
        assert_eq!(color(css, "bg").unwrap().b, 0x1b);
    }

    #[test]
    fn everything_can_be_read_whatever_the_wallpaper() {
        let hex = |text| parse_hex(text).unwrap();
        for (bg, fg) in [
            ("0c0c0c", "e8e8e8"),
            ("efe9dc", "201a12"),
            ("e4edf2", "10181c"),
        ] {
            let (bg, fg) = (hex(bg), hex(fg));
            for n in 0..216u32 {
                let part = |v: u32| (v % 6 * 51) as u8;
                let accent = Rgba {
                    r: part(n),
                    g: part(n / 6),
                    b: part(n / 36),
                };
                let made = adapt(bg, bg, fg, accent, Some(hex("11111b")));
                let raised = mix(bg, made.accent, 0.16);
                assert!(contrast(made.accent, bg) >= SHAPES, "{n}");
                assert!(contrast(made.on_accent, made.accent) >= 4.0, "{n}");
                for warning in [made.red, made.amber] {
                    assert!(contrast(warning, raised) >= TEXT, "{n}");
                }
            }
        }
    }

    #[test]
    fn knead_colours_are_read() {
        let look = serde_json::json!({
            "panel_colour": "rgba(efe9dcff)", "text_colour": "rgba(201a12ff)",
            "active_border": "rgba(8a5a10ff)",
        });
        let palette = from_knead(&look).unwrap();
        assert_eq!(
            (palette.bg.r, palette.fg.r, palette.accent.r),
            (0xef, 0x20, 0x8a)
        );
        assert!(from_knead(&serde_json::Value::Null).is_none());
    }

    #[test]
    fn avatar_image_is_a_circular_accent_gradient() {
        let accent = Rgba {
            r: 0xea,
            g: 0xb6,
            b: 0x72,
        };
        let pixels = avatar_pixels(accent, 40);
        let px = |x: usize, y: usize| {
            let i = (y * 40 + x) * 4;
            [pixels[i], pixels[i + 1], pixels[i + 2], pixels[i + 3]]
        };
        // Circle mask: transparent corners, opaque interior.
        assert_eq!(px(0, 0)[3], 0);
        assert_eq!(px(39, 0)[3], 0);
        assert_eq!(px(0, 39)[3], 0);
        assert_eq!(px(39, 39)[3], 0);
        assert_eq!(px(8, 8)[3], 255);
        // 135deg runs from the accent (warm) top-left to #6f5fd0 bottom-right.
        let near_start = px(8, 8);
        let near_end = px(31, 31);
        assert!(near_start[0] > near_end[0]);
        assert!(near_start[2] < near_end[2]);
        assert_eq!(px(20, 20)[3], 255);
        // Pixel 20's centre is at 20.5, so t = 41/80: a slightly past the
        // sRGB midpoint of accent #eab672 and #6f5fd0.
        let mid = px(20, 20);
        assert!((i32::from(mid[0]) - 171).abs() <= 1, "{mid:?}");
        assert!((i32::from(mid[1]) - 137).abs() <= 1, "{mid:?}");
        assert!((i32::from(mid[2]) - 162).abs() <= 1, "{mid:?}");
    }
}
