//! Startup-page app icon resolution and decoding.
//!
//! The old Startup page stores its rows in `autostart.json` (Knead's folder, else hypr) as
//! command/label/enabled records. They have no `Icon=` field of their own, so
//! an entry's icon comes from the desktop entry it names (`gtk-launch
//! app.desktop`) or an XDG autostart `.desktop` file whose `Exec=` matches the
//! command. The desktop entry's `Icon=` is either an absolute path or a themed
//! icon name resolved through the user's GTK icon theme, its Inherits chain
//! and hicolor. Finally a generic executable/document themed icon is tried,
//! and the UI falls back to a built-in glyph if even that is missing.

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::process::Command;

/// Existing lucide path in `icons.rs` used when no icon file resolves. The
/// tile still draws this glyph, so it never renders blank.
pub const FALLBACK_GLYPH: &str = "window";

/// Themed generic app/document icons tried when an entry has no usable Icon=.
const GENERIC_ICON_NAMES: [&str; 4] = [
    "application-x-executable",
    "application-x-desktop",
    "application-default-icon",
    "text-x-generic",
];

/// Candidate directories used when a theme has no readable index.theme.
const FALLBACK_THEME_DIRS: [&str; 13] = [
    "48x48/apps",
    "48x48/mimetypes",
    "48x48/legacy",
    "scalable/apps",
    "scalable/mimetypes",
    "64x64/apps",
    "32x32/apps",
    "24x24/apps",
    "22x22/apps",
    "16x16/apps",
    "apps/48",
    "apps/32",
    "mimetypes/48",
];

#[derive(Clone, Debug)]
pub struct IconSources {
    pub applications_dirs: Vec<PathBuf>,
    pub autostart_dirs: Vec<PathBuf>,
    pub icon_roots: Vec<PathBuf>,
    pub pixmap_dirs: Vec<PathBuf>,
    pub theme: String,
}

impl IconSources {
    pub fn system() -> Self {
        let home = std::env::var_os("HOME")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("/"));
        let config = std::env::var_os("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .unwrap_or_else(|| home.join(".config"));
        Self {
            applications_dirs: vec![
                PathBuf::from("/usr/share/applications"),
                PathBuf::from("/usr/local/share/applications"),
                home.join(".local/share/applications"),
            ],
            autostart_dirs: vec![
                config.join("autostart"),
                PathBuf::from("/etc/xdg/autostart"),
            ],
            icon_roots: vec![
                home.join(".icons"),
                home.join(".local/share/icons"),
                PathBuf::from("/usr/share/icons"),
            ],
            pixmap_dirs: vec![PathBuf::from("/usr/share/pixmaps")],
            theme: configured_icon_theme(&config),
        }
    }
}

fn configured_icon_theme(config: &Path) -> String {
    if let Some(theme) = ["GTK_ICON_THEME", "GTK_THEME"]
        .iter()
        .find_map(|key| std::env::var(key).ok())
        .map(|value| {
            value
                .split(':')
                .next()
                .unwrap_or("")
                .trim()
                .trim_matches(|c| c == '\'' || c == '"')
                .to_string()
        })
        .filter(|value| !value.is_empty())
    {
        return theme;
    }
    if let Some(theme) = gsettings_icon_theme() {
        return theme;
    }
    for folder in ["gtk-3.0", "gtk-4.0"] {
        if let Some(theme) = settings_ini_icon_theme(&config.join(folder).join("settings.ini")) {
            return theme;
        }
    }
    String::new()
}

fn gsettings_icon_theme() -> Option<String> {
    let output = Command::new("gsettings")
        .args(["get", "org.gnome.desktop.interface", "icon-theme"])
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    let raw = String::from_utf8_lossy(&output.stdout);
    let theme = raw.trim().trim_matches(|c| c == '\'' || c == '"');
    (!theme.is_empty()).then(|| theme.to_string())
}

fn settings_ini_icon_theme(path: &Path) -> Option<String> {
    let text = std::fs::read_to_string(path).ok()?;
    let mut in_settings = false;
    for line in text.lines().map(str::trim) {
        if line.starts_with('[') {
            in_settings = line.eq_ignore_ascii_case("[Settings]");
            continue;
        }
        if !in_settings {
            continue;
        }
        if let Some((key, value)) = line.split_once('=') {
            if key.trim().eq_ignore_ascii_case("gtk-icon-theme-name") {
                let value = value.trim().trim_matches(|c| c == '\'' || c == '"');
                if !value.is_empty() {
                    return Some(value.to_string());
                }
            }
        }
    }
    None
}

/// Resolved icon lookup built once per Startup page load.
pub struct IconResolver {
    sources: IconSources,
    /// Candidate icon directories in lookup order, already sorted so 48px
    /// png/svg comes first, then scalable, then nearby sizes.
    dirs: Vec<PathBuf>,
    pixmap_dirs: Vec<PathBuf>,
}

impl IconResolver {
    pub fn system() -> Self {
        Self::new(IconSources::system())
    }

    pub fn new(sources: IconSources) -> Self {
        let chain = theme_chain(&sources.theme, &sources.icon_roots);
        let mut dirs = Vec::new();
        for theme in &chain {
            for root in &sources.icon_roots {
                let theme_dir = root.join(theme);
                if !theme_dir.is_dir() {
                    continue;
                }
                dirs.extend(theme_directories(&theme_dir));
            }
        }
        Self {
            pixmap_dirs: sources.pixmap_dirs.clone(),
            sources,
            dirs,
        }
    }

    /// Resolve the image file for one Startup row command. `None` means the
    /// UI must draw the built-in fallback glyph.
    pub fn resolve_command(&self, command: &str) -> Option<PathBuf> {
        if let Some(icon) = self.desktop_icon_for_command(command) {
            if let Some(path) = self.resolve_icon_value(&icon) {
                return Some(path);
            }
        }
        self.generic_icon()
    }

    /// Resolve an `Icon=` value: an existing absolute path or a themed name.
    pub fn resolve_icon_value(&self, value: &str) -> Option<PathBuf> {
        let value = value.trim().trim_matches(|c| c == '\'' || c == '"');
        if value.is_empty() {
            return None;
        }
        if value.starts_with('/') {
            let path = PathBuf::from(value);
            return path.is_file().then_some(path);
        }
        if !valid_themed_name(value) {
            return None;
        }
        self.find_named(value)
    }

    pub fn generic_icon(&self) -> Option<PathBuf> {
        for name in GENERIC_ICON_NAMES {
            if let Some(path) = self.find_named(name) {
                return Some(path);
            }
        }
        None
    }

    fn find_named(&self, name: &str) -> Option<PathBuf> {
        for dir in &self.dirs {
            for ext in ["png", "svg", "svgz"] {
                let candidate = dir.join(format!("{name}.{ext}"));
                if candidate.is_file() {
                    return Some(candidate);
                }
            }
        }
        for dir in &self.pixmap_dirs {
            for ext in ["png", "svg", "svgz"] {
                let candidate = dir.join(format!("{name}.{ext}"));
                if candidate.is_file() {
                    return Some(candidate);
                }
            }
        }
        None
    }

    fn desktop_icon_for_command(&self, command: &str) -> Option<String> {
        let tokens = split_command(command);
        let mut gtk_target = None;
        if tokens.first().map(String::as_str) == Some("gtk-launch") {
            if let Some(id) = tokens.get(1) {
                if valid_desktop_id(id) {
                    gtk_target = Some(id.clone());
                }
            }
        }
        if let Some(id) = &gtk_target {
            for dir in &self.sources.applications_dirs {
                let path = dir.join(id);
                if let Ok(text) = std::fs::read_to_string(&path) {
                    return parse_desktop_entry(&text).icon;
                }
            }
            for dir in &self.sources.autostart_dirs {
                let path = dir.join(id);
                if let Ok(text) = std::fs::read_to_string(&path) {
                    return parse_desktop_entry(&text).icon;
                }
            }
        }
        for dir in &self.sources.autostart_dirs {
            let Ok(entries) = std::fs::read_dir(dir) else {
                continue;
            };
            let mut paths: Vec<PathBuf> = entries
                .flatten()
                .map(|entry| entry.path())
                .filter(|path| path.extension().and_then(|ext| ext.to_str()) == Some("desktop"))
                .collect();
            paths.sort();
            for path in paths {
                let Ok(text) = std::fs::read_to_string(&path) else {
                    continue;
                };
                let fields = parse_desktop_entry(&text);
                if let Some(exec) = fields.exec.as_deref() {
                    if commands_match(command, exec) {
                        return fields.icon;
                    }
                }
            }
        }
        None
    }
}

fn valid_themed_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 255
        && !name.contains('/')
        && !name.contains('\\')
        && !name.contains("..")
        && !name.contains('\0')
}

fn valid_desktop_id(id: &str) -> bool {
    !id.is_empty()
        && !id.contains('/')
        && !id.contains('\\')
        && !id.contains("..")
        && !id.contains('\0')
}

#[derive(Default)]
struct DesktopFields {
    icon: Option<String>,
    exec: Option<String>,
}

fn parse_desktop_entry(text: &str) -> DesktopFields {
    let mut fields = DesktopFields::default();
    let mut in_entry = false;
    for line in text.lines().map(str::trim) {
        if line.starts_with('[') {
            in_entry = line.eq_ignore_ascii_case("[Desktop Entry]");
            continue;
        }
        if !in_entry || line.is_empty() || line.starts_with('#') {
            continue;
        }
        if let Some(value) = line.strip_prefix("Icon=") {
            if fields.icon.is_none() && !value.trim().is_empty() {
                fields.icon = Some(value.trim().to_string());
            }
        } else if let Some(value) = line.strip_prefix("Exec=") {
            if fields.exec.is_none() && !value.trim().is_empty() {
                fields.exec = Some(value.trim().to_string());
            }
        }
    }
    fields
}

fn split_command(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut current = String::new();
    let mut quote: Option<char> = None;
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        match quote {
            Some(q) => {
                if c == q {
                    quote = None;
                } else if c == '\\' && q == '"' {
                    if let Some(next) = chars.next() {
                        current.push(next);
                    }
                } else {
                    current.push(c);
                }
            }
            None => {
                if c == '\'' || c == '"' {
                    quote = Some(c);
                } else if c.is_whitespace() {
                    if !current.is_empty() {
                        out.push(std::mem::take(&mut current));
                    }
                } else {
                    current.push(c);
                }
            }
        }
    }
    if !current.is_empty() {
        out.push(current);
    }
    out
}

fn command_tokens(text: &str) -> Vec<String> {
    split_command(text)
        .into_iter()
        .filter(|token| {
            !(token.starts_with('%')
                && token.len() == 2
                && "fFuUdDnNickvm".contains(token.chars().nth(1).unwrap_or(' ')))
        })
        .collect()
}

fn commands_match(command: &str, exec: &str) -> bool {
    let a = command_tokens(command);
    let b = command_tokens(exec);
    if a.is_empty() || b.is_empty() {
        return false;
    }
    if a == b {
        return true;
    }
    let first = |token: &str| {
        Path::new(token)
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or(token)
            .to_string()
    };
    first(&a[0]) == first(&b[0]) && a[1..] == b[1..]
}

fn theme_chain(requested: &str, roots: &[PathBuf]) -> Vec<String> {
    let mut chain = Vec::new();
    let mut seen = HashSet::new();
    fn visit(theme: &str, roots: &[PathBuf], chain: &mut Vec<String>, seen: &mut HashSet<String>) {
        let theme = theme.trim();
        if theme.is_empty() || !seen.insert(theme.to_string()) {
            return;
        }
        chain.push(theme.to_string());
        for root in roots {
            let index = root.join(theme).join("index.theme");
            let Ok(text) = std::fs::read_to_string(index) else {
                continue;
            };
            for line in text.lines().map(str::trim) {
                if let Some(value) = line.strip_prefix("Inherits=") {
                    for parent in value.split(',').map(str::trim).filter(|p| !p.is_empty()) {
                        visit(parent, roots, chain, seen);
                    }
                    return;
                }
            }
            return;
        }
    }
    visit(requested, roots, &mut chain, &mut seen);
    if !seen.contains("hicolor") {
        chain.push("hicolor".into());
    }
    chain
}

fn theme_directories(theme_dir: &Path) -> Vec<PathBuf> {
    let mut names = Vec::new();
    if let Ok(text) = std::fs::read_to_string(theme_dir.join("index.theme")) {
        for line in text.lines().map(str::trim) {
            for key in ["Directories=", "ScaledDirectories="] {
                if let Some(value) = line.strip_prefix(key) {
                    for part in value.split(',').map(str::trim).filter(|p| !p.is_empty()) {
                        if !part.contains("..") && !part.starts_with('/') {
                            names.push(part.to_string());
                        }
                    }
                }
            }
        }
    }
    for fallback in FALLBACK_THEME_DIRS {
        names.push(fallback.to_string());
    }
    let mut seen = HashSet::new();
    names.retain(|name| seen.insert(name.clone()));
    names.sort_by_key(|name| directory_score(name));
    names
        .into_iter()
        .map(|name| theme_dir.join(name))
        .filter(|path| path.is_dir())
        .collect()
}

fn directory_score(relative: &str) -> (u32, u32) {
    let lower = relative.to_ascii_lowercase();
    let mut size = None;
    for segment in lower.split('/') {
        let multiplier = if segment.contains("@2x") {
            2
        } else if segment.contains("@3x") {
            3
        } else {
            1
        };
        let base = segment.split('@').next().unwrap_or(segment);
        if let Some((w, h)) = base.split_once('x') {
            if w == h {
                if let Ok(n) = w.parse::<u32>() {
                    size = Some(n * multiplier);
                    break;
                }
            }
        } else if let Ok(n) = base.parse::<u32>() {
            size = Some(n * multiplier);
            break;
        }
    }
    let tier = if lower.contains("scalable") {
        1
    } else if let Some(size) = size {
        if size == 48 {
            0
        } else {
            2 + size.abs_diff(48)
        }
    } else {
        1000
    };
    let context = if lower
        .split('/')
        .any(|part| part == "apps" || part == "legacy")
    {
        0
    } else if lower.contains("mimetypes") {
        1
    } else if lower.contains("places") {
        2
    } else {
        3
    };
    (tier, context)
}

// ---- Icon image decoding -------------------------------------------------

pub struct IconPixels {
    pub pixels: Vec<u8>,
    pub width: u32,
    pub height: u32,
    pub premultiplied: bool,
}

/// Decode PNG/WebP/JPEG/etc. via the image crate and SVG via resvg, bounded
/// to `max` pixels on the longest side. The UI scales the result into the
/// 20px tile content box.
pub fn decode_icon(path: &Path, max: u32) -> Option<IconPixels> {
    let bytes = std::fs::read(path).ok()?;
    if is_svg_path(path) || looks_like_svg(&bytes) {
        if let Some(pixels) = decode_svg(&bytes, max) {
            return Some(pixels);
        }
    }
    let image = image::load_from_memory(&bytes).ok()?;
    let image = if image.width() > max || image.height() > max {
        image.thumbnail(max, max)
    } else {
        image
    };
    let rgba = image.to_rgba8();
    Some(IconPixels {
        width: rgba.width(),
        height: rgba.height(),
        pixels: rgba.into_raw(),
        premultiplied: false,
    })
}

fn is_svg_path(path: &Path) -> bool {
    matches!(
        path.extension()
            .and_then(|ext| ext.to_str())
            .map(|ext| ext.to_ascii_lowercase())
            .as_deref(),
        Some("svg") | Some("svgz")
    )
}

fn looks_like_svg(bytes: &[u8]) -> bool {
    let prefix = bytes
        .iter()
        .copied()
        .skip_while(u8::is_ascii_whitespace)
        .take(16)
        .collect::<Vec<u8>>();
    prefix.starts_with(b"<svg") || prefix.starts_with(b"<?xml")
}

fn decode_svg(bytes: &[u8], max: u32) -> Option<IconPixels> {
    let tree = resvg::usvg::Tree::from_data(bytes, &resvg::usvg::Options::default()).ok()?;
    let size = tree.size();
    let width = size.width().max(1.0);
    let height = size.height().max(1.0);
    let scale = (max as f32 / width).min(max as f32 / height);
    let target_w = ((width * scale).round() as u32).clamp(1, max.max(1));
    let target_h = ((height * scale).round() as u32).clamp(1, max.max(1));
    let mut pixmap = resvg::tiny_skia::Pixmap::new(target_w, target_h)?;
    resvg::render(
        &tree,
        resvg::tiny_skia::Transform::from_scale(scale, scale),
        &mut pixmap.as_mut(),
    );
    Some(IconPixels {
        pixels: pixmap.data().to_vec(),
        width: target_w,
        height: target_h,
        // tiny_skia pixmaps are premultiplied RGBA8.
        premultiplied: true,
    })
}

pub fn load_icon_image(path: &Path, max: u32) -> Option<slint::Image> {
    let icon = decode_icon(path, max)?;
    let buffer = slint::SharedPixelBuffer::<slint::Rgba8Pixel>::clone_from_slice(
        &icon.pixels,
        icon.width,
        icon.height,
    );
    Some(if icon.premultiplied {
        slint::Image::from_rgba8_premultiplied(buffer)
    } else {
        slint::Image::from_rgba8(buffer)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    static NEXT: AtomicUsize = AtomicUsize::new(0);

    fn temp_root(name: &str) -> PathBuf {
        let root = std::env::temp_dir().join(format!(
            "bos-settings-startup-{name}-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        root
    }

    fn write(root: &Path, relative: &str, content: &str) -> PathBuf {
        let path = root.join(relative);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, content).unwrap();
        path
    }

    fn fixture_sources(
        apps: Vec<PathBuf>,
        autostart: Vec<PathBuf>,
        icons: Vec<PathBuf>,
        pixmaps: Vec<PathBuf>,
        theme: &str,
    ) -> IconSources {
        IconSources {
            applications_dirs: apps,
            autostart_dirs: autostart,
            icon_roots: icons,
            pixmap_dirs: pixmaps,
            theme: theme.into(),
        }
    }

    #[test]
    fn resolves_themed_absolute_missing_and_bogus_icons() {
        let root = temp_root("resolve");
        let icons = root.join("icons");
        let theme = write(
            &icons,
            "test-theme/48x48/apps/themed-app.svg",
            "<svg xmlns=\"http://www.w3.org/2000/svg\"/>",
        );
        write(
            &icons,
            "test-theme/48x48/mimetypes/application-x-executable.svg",
            "<svg xmlns=\"http://www.w3.org/2000/svg\"/>",
        );
        write(&icons, "test-theme/48x48/apps/pref.png", "png");
        write(&icons, "test-theme/16x16/apps/pref.svg", "<svg/>");
        write(&icons, "test-theme/scalable/apps/pref.svg", "<svg/>");
        write(&icons, "test-theme/index.theme", "[Icon Theme]\nName=Test\nInherits=base-theme\nDirectories=48x48/apps,48x48/mimetypes,16x16/apps,scalable/apps\n");
        let base = write(&icons, "base-theme/48x48/apps/base-app.svg", "<svg/>");
        write(
            &icons,
            "base-theme/index.theme",
            "[Icon Theme]\nName=Base\nDirectories=48x48/apps\n",
        );
        let pixmap = write(&root.join("pixmaps"), "pixmap-only.png", "png");
        let abs_icon = write(&root, "abs/icon.png", "png");
        let apps = root.join("applications");
        write(
            &apps,
            "themed.desktop",
            "[Desktop Entry]\nName=Themed\nExec=themed-bin\nIcon=themed-app\n",
        );
        write(
            &apps,
            "abs.desktop",
            &format!(
                "[Desktop Entry]\nName=Abs\nExec=abs-bin\nIcon={}\n",
                abs_icon.display()
            ),
        );
        write(
            &apps,
            "missing.desktop",
            "[Desktop Entry]\nName=Missing\nExec=missing-bin\n",
        );
        write(
            &apps,
            "bogus.desktop",
            "[Desktop Entry]\nName=Bogus\nExec=bogus-bin\nIcon=definitely-not-a-real-icon-name\n",
        );
        write(
            &apps,
            "invalid-abs.desktop",
            &format!(
                "[Desktop Entry]\nName=Bad\nExec=bad-bin\nIcon={}/missing.png\n",
                root.display()
            ),
        );
        write(
            &apps,
            "base.desktop",
            "[Desktop Entry]\nName=Base\nExec=base-bin\nIcon=base-app\n",
        );
        write(
            &apps,
            "pixmap.desktop",
            "[Desktop Entry]\nName=Pix\nExec=pix-bin\nIcon=pixmap-only\n",
        );
        write(
            &apps,
            "pref.desktop",
            "[Desktop Entry]\nName=Pref\nExec=pref-bin\nIcon=pref\n",
        );
        let autostart = root.join("autostart");
        write(
            &autostart,
            "xdg-auto.desktop",
            "[Desktop Entry]\nName=Xdg\nExec=/usr/bin/xdg-tool --flag %U\nIcon=themed-app\n",
        );
        let sources = fixture_sources(
            vec![apps],
            vec![autostart],
            vec![icons.clone()],
            vec![root.join("pixmaps")],
            "test-theme",
        );
        let resolver = IconResolver::new(sources);
        let generic = icons.join("test-theme/48x48/mimetypes/application-x-executable.svg");

        assert_eq!(
            resolver.resolve_command("gtk-launch themed.desktop"),
            Some(theme.clone())
        );
        assert_eq!(
            resolver.resolve_command("gtk-launch abs.desktop"),
            Some(abs_icon)
        );
        assert_eq!(
            resolver.resolve_command("gtk-launch missing.desktop"),
            Some(generic.clone())
        );
        assert_eq!(
            resolver.resolve_command("gtk-launch bogus.desktop"),
            Some(generic.clone())
        );
        assert_eq!(
            resolver.resolve_command("gtk-launch invalid-abs.desktop"),
            Some(generic.clone())
        );
        assert_eq!(
            resolver.resolve_command("gtk-launch base.desktop"),
            Some(base)
        );
        assert_eq!(
            resolver.resolve_command("gtk-launch pixmap.desktop"),
            Some(pixmap)
        );
        assert_eq!(
            resolver.resolve_command("xdg-tool --flag"),
            Some(theme.clone())
        );
        assert_eq!(
            resolver.resolve_command("no-such-command --x"),
            Some(generic)
        );
        assert_eq!(
            resolver.resolve_command("gtk-launch pref.desktop"),
            Some(icons.join("test-theme/48x48/apps/pref.png"))
        );
        // A resolver with no generic icon leaves the built-in glyph fallback.
        let empty = temp_root("empty");
        let no_generic = IconResolver::new(fixture_sources(
            vec![root.join("applications")],
            vec![root.join("autostart")],
            vec![empty.join("icons")],
            vec![empty.join("pixmaps")],
            "test-theme",
        ));
        assert_eq!(
            no_generic.resolve_command("gtk-launch missing.desktop"),
            None
        );
        assert_eq!(no_generic.resolve_command("gtk-launch bogus.desktop"), None);
        let _ = std::fs::remove_dir_all(&root);
        let _ = std::fs::remove_dir_all(&empty);
    }

    #[test]
    fn theme_name_parsers_match_gsettings_and_settings_ini() {
        let root = temp_root("settings");
        let ini = write(
            &root,
            "settings.ini",
            "[Settings]\ngtk-theme-name=Adwaita-dark\ngtk-icon-theme-name=Papirus-Dark\n",
        );
        assert_eq!(
            settings_ini_icon_theme(&ini).as_deref(),
            Some("Papirus-Dark")
        );
        write(&root, "missing.ini", "[Settings]\ngtk-theme-name=Adwaita\n");
        assert_eq!(settings_ini_icon_theme(&root.join("missing.ini")), None);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn decodes_svg_and_png_icons_to_rgba() {
        let root = temp_root("decode");
        let svg = write(
            &root,
            "icon.svg",
            "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"48\" height=\"48\"><rect width=\"48\" height=\"48\" fill=\"#ff0000\"/></svg>",
        );
        let decoded = decode_icon(&svg, 48).unwrap();
        assert_eq!((decoded.width, decoded.height), (48, 48));
        assert!(decoded.premultiplied);
        assert_eq!(decoded.pixels.len(), 48 * 48 * 4);
        assert!(decoded.pixels[0] > 200);
        let image = load_icon_image(&svg, 48);
        assert!(image.is_some());

        let png = root.join("icon.png");
        let mut rgba = image::RgbaImage::new(3, 2);
        for pixel in rgba.pixels_mut() {
            *pixel = image::Rgba([10, 20, 30, 255]);
        }
        rgba.save(&png).unwrap();
        let decoded = decode_icon(&png, 48).unwrap();
        assert_eq!((decoded.width, decoded.height), (3, 2));
        assert!(!decoded.premultiplied);
        assert_eq!(&decoded.pixels[0..4], &[10, 20, 30, 255]);
        let _ = std::fs::remove_dir_all(&root);
    }
}
