//! Shared Appearance preview model for the Tauri and Slint frontends.

use bread_theme::shell::{self, BarBorder, LauncherMode, ThemeSource, Width, WindowOrientation};
use serde::Serialize;
use std::collections::HashMap;

#[derive(Debug, Clone, Serialize)]
pub struct PreviewTokens {
    pub bar_bg: String,
    pub panel_bg: String,
    pub wash: String,
    pub bar_alpha: f64,
    pub panel_alpha: f64,
    pub accent: String,
    pub accent_to: String,
    pub selected: String,
    pub selected_alpha: f64,
    pub fg: String,
    pub bar_ink: String,
    pub line_alpha: f64,
    pub bar_radius: f64,
    pub panel_radius: f64,
    pub search_radius: f64,
    pub row_radius: f64,
    pub row_inset: f64,
    pub bar_border: String,
    pub bar_height: f64,
    pub bar_width: f64,
    pub bar_x: f64,
    pub bar_y: f64,
    pub bar_offset_x: f64,
    pub bar_offset_y: f64,
    pub bar_trim: f64,
    pub vertical: bool,
    pub panel_width: f64,
    pub panel_top: f64,
    pub launcher_rule: String,
    pub stage: bool,
}

#[derive(Serialize)]
pub struct ThemeInfo {
    pub id: String,
    pub name: String,
    pub source: &'static str,
    pub preview: Option<PreviewTokens>,
}

pub fn list() -> Vec<ThemeInfo> {
    // A single session palette snapshot for the whole comparison, the same
    // bread cache -> wal cache -> defaults path used by the shell globally.
    let palette = bread_theme::load_palette();
    let colors = palette_colors(&palette);
    shell::list()
        .into_iter()
        .filter(|t| {
            !(t.source == ThemeSource::Builtin && matches!(t.id.as_str(), "loaf" | "daylight"))
        })
        .map(|t| ThemeInfo {
            preview: shell::load_named(&t.id)
                .ok()
                .and_then(|theme| preview(&theme, &colors)),
            id: t.id,
            name: t.name,
            source: match t.source {
                ThemeSource::User => "user",
                ThemeSource::System => "system",
                ThemeSource::Builtin => "builtin",
            },
        })
        .collect()
}

fn palette_colors(palette: &bread_theme::Palette) -> HashMap<String, String> {
    bread_theme::css_custom_properties(palette)
        .lines()
        .filter_map(|line| {
            let (name, value) = line.trim().strip_prefix("--")?.split_once(':')?;
            Some((name.into(), value.trim_end_matches(';').trim().into()))
        })
        .collect()
}

fn hex(value: &str) -> bool {
    value.len() == 7 && value.starts_with('#') && value[1..].bytes().all(|b| b.is_ascii_hexdigit())
}

fn preview(theme: &shell::ShellTheme, colors: &HashMap<String, String>) -> Option<PreviewTokens> {
    let resolve = |name: &str| {
        // An unresolved role must not turn into silently black UI chrome.
        let value = colors.get(name).map(String::as_str).unwrap_or(name);
        hex(value).then(|| value.to_owned())
    };
    let t = theme.tokens();
    let l = theme.launcher();
    let w = theme.window();
    let anchored = |edge: &str| w.anchors.iter().any(|a| a == edge);
    let (top, bottom, left, right) = (
        anchored("top"),
        anchored("bottom"),
        anchored("left"),
        anchored("right"),
    );
    let vertical = w.orientation() == WindowOrientation::Vertical;
    let spans = left && right && w.width == Width::Fill;
    // The card is a readable thumbnail, not a uniform-scale desktop. Keep
    // edge anchors exact, while exaggerating small insets and chrome sizes.
    let inset = |px: i32| (f64::from(px) * 0.45).clamp(0.0, 18.0);
    let bar_width = match w.width {
        _ if vertical || spans => 1.0,
        Width::Fill => 0.56, // natural/content width, not a manifest pixel width
        Width::Px(px) => (f64::from(px) / 950.0).clamp(0.25, 0.96),
    };
    let bar_height = match w.width {
        Width::Px(px) if vertical => px,
        _ => w.height,
    };
    let horizontal_inset = if spans {
        inset(w.margin.left) + inset(w.margin.right)
    } else {
        0.0
    };
    let bar_x = if left {
        0.0
    } else if right {
        1.0
    } else {
        0.5
    };
    let bar_y = if bottom && !top { 1.0 } else { 0.0 };
    let bar_offset_x = if left {
        inset(w.margin.left)
    } else if right {
        -inset(w.margin.right)
    } else {
        0.0
    };
    let bar_offset_y = if bar_y == 1.0 {
        -inset(w.margin.bottom)
    } else if top {
        inset(w.margin.top)
    } else {
        0.0
    };
    let bar_height = (f64::from(bar_height) * 0.36).clamp(9.0, 22.0);
    let radius = |px: i64| (px as f64 * 0.44).clamp(0.0, 18.0);
    let (base, ink) = if t.light() {
        ("on-bg", "bg")
    } else {
        ("bg", "on-bg")
    };
    // Same routing as breadbar's open_request_goes_to_stage. The spotlight
    // dashboard is a stage, not the old embedded capsule. Keep its bright
    // selected glyph and tinted row (base.css .stage-row.sel).
    let slots = theme.slots();
    let stage = l.mode == LauncherMode::Embedded
        && ![&slots.left, &slots.centre, &slots.right, &slots.drawer]
            .iter()
            .any(|slot| slot.iter().any(|module| module == "launcher_entry"));
    let (panel_top, panel_width) = if stage {
        // The embedded launcher top is dormant in stage mode. Leave a real
        // gap below the bar, and use the declared search width as the inset.
        (9.0, l.search_width)
    } else {
        // Same plain-pixel format and 120px fallback as breadbox.
        let displacement = f64::from(
            l.top
                .trim()
                .trim_end_matches("px")
                .parse::<i32>()
                .unwrap_or(120),
        ) * 0.10;
        (displacement.clamp(5.0, 19.0), l.width)
    };
    let accent = t.accent_from();
    Some(PreviewTokens {
        bar_bg: resolve(base)?,
        // The launcher and stage stay dark even when bar chrome is light.
        panel_bg: resolve("bg")?,
        wash: resolve(if t.light() { base } else { "surface" })?,
        bar_alpha: t.bg_alpha().clamp(0.0, 1.0),
        panel_alpha: l.panel_alpha.clamp(0.0, 1.0),
        accent: resolve(&accent)?,
        accent_to: resolve(&t.accent_to())?,
        selected: resolve(if stage { "fg" } else { &accent })?,
        selected_alpha: if stage {
            0.09
        } else {
            l.selection_alpha.clamp(0.0, 1.0)
        },
        fg: resolve("on-bg")?,
        bar_ink: resolve(ink)?,
        line_alpha: match t.bar_border() {
            BarBorder::Bottom => 0.07,
            BarBorder::Segmented => 0.10,
            BarBorder::Full => 0.08,
        },
        bar_radius: radius(t.radius_bar()).min(bar_height / 2.0),
        panel_radius: radius(i64::from(l.radius)),
        search_radius: radius(i64::from(l.search_radius)).min(7.0),
        row_radius: radius(i64::from(l.row_radius)).min(6.0),
        row_inset: (4.0 + f64::from(l.row_inset) * 0.44).clamp(4.0, 16.0),
        bar_border: t.bar_border().as_str().into(),
        bar_height,
        bar_width,
        bar_x,
        bar_y,
        bar_offset_x,
        bar_offset_y,
        bar_trim: horizontal_inset,
        vertical,
        panel_width: (f64::from(panel_width) / 850.0).clamp(0.48, 0.85),
        panel_top: if !vertical && bar_y == 0.0 {
            bar_offset_y + bar_height
        } else {
            0.0
        } + panel_top,
        launcher_rule: l.rule.clone(),
        stage,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{fs, path::PathBuf, process::Command};

    struct Fixture(PathBuf);

    impl Drop for Fixture {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn discovery_palette_and_fallback() {
        // Shell discovery and the palette reader use XDG environment variables.
        // A child process isolates them from concurrent tests in both crates.
        const CHILD: &str = "BOS_SETTINGS_PR183_PREVIEW_TEST";
        if std::env::var_os(CHILD).is_some() {
            let entries = list();
            assert!(!entries
                .iter()
                .any(|t| matches!(t.id.as_str(), "loaf" | "daylight") && t.source == "builtin"));
            let theme = |id: &str| entries.iter().find(|t| t.id == id).unwrap();
            let preview = |id: &str| theme(id).preview.as_ref().unwrap();
            let lm = preview("liquid-motion");
            let gw = preview("glass-workbench");
            let spot = preview("spotlight");
            assert_eq!(
                (&*lm.accent, &*gw.accent, &*spot.accent),
                ("#be854b", "#65a089", "#e8e8e8")
            );
            assert_eq!(lm.accent_to, "#779ca0");
            assert_eq!(
                (lm.bar_alpha, gw.bar_alpha, spot.bar_alpha),
                (0.72, 0.72, 0.8)
            );
            assert_eq!((lm.panel_alpha, gw.panel_alpha), (0.93, 0.95));
            assert_eq!(
                (lm.selected_alpha, gw.selected_alpha, spot.selected_alpha),
                (0.22, 0.28, 0.09)
            );
            assert!(lm.bar_offset_x > 0.0 && lm.bar_offset_y > 0.0 && lm.bar_radius > 0.0);
            assert_eq!(
                (gw.bar_x, gw.bar_offset_y, gw.bar_trim, gw.bar_radius),
                (0.0, 0.0, 0.0, 0.0)
            );
            assert_eq!(gw.bar_width, 1.0);
            assert_eq!(gw.bar_border, "bottom");
            assert_eq!(spot.bar_x, 0.5);
            assert_eq!(spot.bar_radius, spot.bar_height / 2.0);
            assert!(spot.stage && spot.bar_width < 1.0);
            assert!(lm.panel_radius > gw.panel_radius && lm.panel_top > gw.panel_top);

            assert_eq!(theme("pr183-varela").source, "user");
            assert_eq!(theme("pr183-varela").name, "Spotlight (Varela Round)");
            let custom = preview("pr183-varela");
            assert_eq!(custom.bar_x, spot.bar_x);
            assert_eq!(custom.accent, spot.accent);
            assert_eq!(custom.bar_alpha, 0.62);
            assert!(custom.bar_offset_y > spot.bar_offset_y);
            assert!(custom.stage && custom.panel_width > spot.panel_width);
            assert!(theme("pr183-incomplete").preview.is_none());
            assert!(theme("pr183-bad-role").preview.is_none());
            return;
        }

        let dir = Fixture(
            std::env::temp_dir().join(format!("bos-settings-pr183-preview-{}", std::process::id())),
        );
        let cfg = dir.0.join("config");
        let cache = dir.0.join("cache");
        for (id, manifest) in [
            ("pr183-varela", r#"
name = "Spotlight (Varela Round)"
extends = "spotlight"
[tokens]
font_family = "Varela Round"
bg_alpha = 0.62
[bar.window]
margin = { top = 14 }
[launcher]
search_width = 580
"#),
            ("pr183-incomplete", "name = 'Incomplete'\nextends = 'pr183-missing-parent'\n"),
            ("pr183-bad-role", "name = 'Unresolvable role'\nextends = 'spotlight'\n[tokens]\naccent_from = 'pr183-unknown'\n"),
        ] {
            let path = cfg.join("bread/themes").join(id);
            fs::create_dir_all(&path).unwrap();
            fs::write(path.join("theme.toml"), manifest).unwrap();
        }
        fs::create_dir_all(cache.join("bread")).unwrap();
        fs::write(
            cache.join("bread/palette.json"),
            r##"{"color2":"#65a089","color4":"#be854b","color6":"#779ca0"}"##,
        )
        .unwrap();
        let output = Command::new(std::env::current_exe().unwrap())
            .args([
                "--nocapture",
                "shell_preview::tests::discovery_palette_and_fallback",
            ])
            .env(CHILD, "1")
            .env("XDG_CONFIG_HOME", cfg)
            .env("XDG_CACHE_HOME", cache)
            .output()
            .unwrap();
        assert!(
            output.status.success() && String::from_utf8_lossy(&output.stdout).contains("1 passed"),
            "fixture subprocess:\n{}\n{}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        );
    }
}
