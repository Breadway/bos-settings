//! breadbar/style.css: CSS overrides for the bar. No systemd unit (breadbar
//! is launched directly by hyprland.lua's exec-once); SIGHUP is its own
//! documented live-reload mechanism.
//!
//! The file has a fixed, hand-written structure (see the shipped template's
//! comments), so the common properties users actually tweak (font, bar
//! chrome, workspace indicator, spacing, tray/notification radii) are
//! exposed as a typed `BreadbarStyle` struct. `get`/`set_value` locate a
//! known `selector { ... }` block and rewrite just one declaration's value
//! inside it, leaving comments, ordering, and every unmodeled property
//! (font-weight, per-element opacities, notification padding, etc.)
//! untouched. Anything not modeled here stays reachable via the raw
//! `get`/`save_breadbar_css` pair, kept as an "Advanced" escape hatch.

use regex::{Captures, Regex};

use super::config;

fn css_path() -> std::path::PathBuf {
    config::config_dir().join("breadbar/style.css")
}

#[derive(serde::Serialize, serde::Deserialize)]
pub struct BreadbarStyle {
    pub font_family: String,
    pub font_size: u32,
    pub bar_border_radius: u32,
    pub bar_padding: u32,
    pub workspace_inactive_opacity: f64,
    pub workspace_font_size: u32,
    pub stat_gap: u32,
    pub tray_icon_size: u32,
    pub notification_border_radius: u32,
}

fn find_block(css: &str, selector: &str) -> Option<(usize, usize)> {
    let pat = format!(r"(?m)^\s*{}\s*\{{", regex::escape(selector));
    let re = Regex::new(&pat).ok()?;
    let m = re.find(css)?;
    let body_start = m.end();
    let body_end = body_start + css[body_start..].find('}')?;
    Some((body_start, body_end))
}

fn get_value(css: &str, selector: &str, property: &str) -> Option<String> {
    let (start, end) = find_block(css, selector)?;
    let body = &css[start..end];
    let re = Regex::new(&format!(
        r"(?m)^\s*{}\s*:\s*([^;]+);",
        regex::escape(property)
    ))
    .ok()?;
    Some(re.captures(body)?.get(1)?.as_str().trim().to_string())
}

fn set_value(css: &str, selector: &str, property: &str, new_value: &str) -> Option<String> {
    let (start, end) = find_block(css, selector)?;
    let body = &css[start..end];
    let re = Regex::new(&format!(
        r"(?m)(^\s*{}\s*:\s*)([^;]+)(;)",
        regex::escape(property)
    ))
    .ok()?;
    if !re.is_match(body) {
        return None;
    }
    let new_body = re
        .replace(body, |caps: &Captures| {
            format!("{}{}{}", &caps[1], new_value, &caps[3])
        })
        .into_owned();
    Some(format!("{}{}{}", &css[..start], new_body, &css[end..]))
}

fn strip_px(v: &str) -> u32 {
    v.trim().trim_end_matches("px").trim().parse().unwrap_or(0)
}

/// Font family is the one modeled property that must survive a fresh or
/// truncated style sheet: when no `*` block or declaration exists yet,
/// create one so a Font pick is not a silent no-op. Existing declarations
/// keep taking `set_value`'s byte-preserving rewrite path.
fn set_font_family(css: &str, value: &str) -> String {
    if let Some(updated) = set_value(css, "*", "font-family", value) {
        return updated;
    }
    if let Some((_, end)) = find_block(css, "*") {
        let before = &css[..end];
        let separator = if before.ends_with('\n') { "" } else { "\n" };
        return format!(
            "{before}{separator}  font-family: {value};\n{}",
            &css[end..]
        );
    }
    let separator = if css.is_empty() || css.ends_with('\n') {
        ""
    } else {
        "\n"
    };
    format!("{css}{separator}* {{\n  font-family: {value};\n}}\n")
}

#[tauri::command]
pub fn get_breadbar_css() -> String {
    std::fs::read_to_string(css_path()).unwrap_or_default()
}

/// Saves the CSS and sends breadbar SIGHUP to live-reload it. Returns
/// whether the reload signal was actually delivered (`false` just means
/// breadbar isn't running; the file is saved either way).
#[tauri::command]
pub fn save_breadbar_css(css: String) -> Result<bool, String> {
    config::atomic_write(&css_path(), &css).map_err(|e| e.to_string())?;
    reload_breadbar()
}

#[tauri::command]
pub fn get_breadbar_style() -> BreadbarStyle {
    let css = std::fs::read_to_string(css_path()).unwrap_or_default();
    BreadbarStyle {
        font_family: get_value(&css, "*", "font-family")
            .and_then(|v| {
                v.split(',')
                    .next()
                    .map(|s| s.trim().trim_matches(['\'', '"']).to_string())
            })
            .unwrap_or_else(|| "Varela Round".to_string()),
        font_size: get_value(&css, "*", "font-size")
            .map(|v| strip_px(&v))
            .unwrap_or(14),
        bar_border_radius: get_value(&css, "window.breadbar", "border-radius")
            .map(|v| strip_px(&v))
            .unwrap_or(0),
        bar_padding: get_value(&css, "window.breadbar", "padding")
            .map(|v| strip_px(&v))
            .unwrap_or(0),
        workspace_inactive_opacity: get_value(&css, ".workspace-btn", "opacity")
            .and_then(|v| v.trim().parse().ok())
            .unwrap_or(0.45),
        workspace_font_size: get_value(&css, ".workspace-btn", "font-size")
            .map(|v| strip_px(&v))
            .unwrap_or(20),
        stat_gap: get_value(&css, ".stat-pair", "margin-right")
            .map(|v| strip_px(&v))
            .unwrap_or(12),
        tray_icon_size: get_value(&css, ".tray-btn image", "-gtk-icon-size")
            .map(|v| strip_px(&v))
            .unwrap_or(16),
        notification_border_radius: get_value(
            &css,
            "window.breadbar-notification",
            "border-radius",
        )
        .map(|v| strip_px(&v))
        .unwrap_or(6),
    }
}

fn save_breadbar_style_to(path: &std::path::Path, style: &BreadbarStyle) -> Result<(), String> {
    let mut css = std::fs::read_to_string(path).unwrap_or_default();
    let px = |n: u32| format!("{n}px");

    let edits: [(&str, &str, String); 9] = [
        (
            "*",
            "font-family",
            format!("'{}', sans-serif", style.font_family),
        ),
        ("*", "font-size", px(style.font_size)),
        (
            "window.breadbar",
            "border-radius",
            px(style.bar_border_radius),
        ),
        ("window.breadbar", "padding", px(style.bar_padding)),
        (
            ".workspace-btn",
            "opacity",
            style.workspace_inactive_opacity.to_string(),
        ),
        (".workspace-btn", "font-size", px(style.workspace_font_size)),
        (".stat-pair", "margin-right", px(style.stat_gap)),
        (
            ".tray-btn image",
            "-gtk-icon-size",
            px(style.tray_icon_size),
        ),
        (
            "window.breadbar-notification",
            "border-radius",
            px(style.notification_border_radius),
        ),
    ];

    for (selector, property, value) in &edits {
        if *selector == "*" && *property == "font-family" {
            css = set_font_family(&css, value);
        } else if let Some(updated) = set_value(&css, selector, property, value) {
            css = updated;
        }
    }

    config::atomic_write(path, &css).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn save_breadbar_style(style: BreadbarStyle) -> Result<bool, String> {
    save_breadbar_style_to(&css_path(), &style)?;
    reload_breadbar()
}

fn reload_breadbar() -> Result<bool, String> {
    Ok(std::process::Command::new("pkill")
        .args(["-HUP", "-x", "breadbar"])
        .status()
        .map(|s| s.success())
        .unwrap_or(false))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_css_path(name: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "bos-settings-breadbar-{}-{name}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir.join("style.css")
    }

    fn style_with_font(font: &str) -> BreadbarStyle {
        BreadbarStyle {
            font_family: font.into(),
            font_size: 14,
            bar_border_radius: 0,
            bar_padding: 0,
            workspace_inactive_opacity: 0.45,
            workspace_font_size: 20,
            stat_gap: 12,
            tray_icon_size: 16,
            notification_border_radius: 6,
        }
    }

    #[test]
    fn save_creates_font_family_when_style_sheet_is_empty_or_lacks_block() {
        let path = temp_css_path("empty");
        std::fs::write(&path, "").unwrap();
        save_breadbar_style_to(&path, &style_with_font("Inter")).unwrap();
        let css = std::fs::read_to_string(&path).unwrap();
        assert_eq!(css, "* {\n  font-family: 'Inter', sans-serif;\n}\n");
        assert_eq!(
            get_value(&css, "*", "font-family").as_deref(),
            Some("'Inter', sans-serif")
        );
        let _ = std::fs::remove_dir_all(path.parent().unwrap());

        let path = temp_css_path("missing-block");
        let original = "/* keep */\nwindow.breadbar {\n  margin: 4px;\n}\n";
        std::fs::write(&path, original).unwrap();
        save_breadbar_style_to(&path, &style_with_font("Noto Sans")).unwrap();
        let css = std::fs::read_to_string(&path).unwrap();
        assert!(css.starts_with(original));
        assert!(css.contains("* {\n  font-family: 'Noto Sans', sans-serif;\n}\n"));
        assert_eq!(
            get_value(&css, "*", "font-family").as_deref(),
            Some("'Noto Sans', sans-serif")
        );
        let _ = std::fs::remove_dir_all(path.parent().unwrap());

        let path = temp_css_path("missing-declaration");
        let original = "* {\n    font-size: 14px;\n}\n";
        std::fs::write(&path, original).unwrap();
        save_breadbar_style_to(&path, &style_with_font("Inter")).unwrap();
        let css = std::fs::read_to_string(&path).unwrap();
        assert_eq!(
            css,
            "* {\n    font-size: 14px;\n  font-family: 'Inter', sans-serif;\n}\n"
        );
        let _ = std::fs::remove_dir_all(path.parent().unwrap());
    }

    #[test]
    fn save_rewrites_existing_font_family_without_changing_other_bytes() {
        let path = temp_css_path("existing-block");
        let original = "/* keep */\n* {\n    font-family: 'Varela Round', sans-serif;\n    font-size: 14px;\n    font-weight: 400;\n}\nwindow.breadbar {\n    margin: 4px;\n}\n";
        std::fs::write(&path, original).unwrap();
        save_breadbar_style_to(&path, &style_with_font("Inter")).unwrap();
        let css = std::fs::read_to_string(&path).unwrap();
        assert_eq!(
            css,
            original.replace("'Varela Round', sans-serif", "'Inter', sans-serif")
        );
        assert!(css.contains("font-weight: 400;"));
        assert!(css.contains("window.breadbar {\n    margin: 4px;\n}"));
        let _ = std::fs::remove_dir_all(path.parent().unwrap());
    }
}
