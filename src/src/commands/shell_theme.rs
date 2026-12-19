//! `~/.config/bread/shell.toml`: the `active = "<id>"` key selects the
//! **shell theme**: breadbar/breadbox chrome, layout, and animation style
//! (`liquid-motion`, `glass-workbench`, `spotlight`). This is a
//! single global selector; per-monitor differences come from the wallpaper
//! and its extracted palette, not from the shell theme.
//!
//! `bread_theme::shell::list()` enumerates every discoverable theme (user
//! config → system dir → compiled-in builtins). Setting `active` is a
//! non-destructive `toml_edit` write.
//!
//! A running breadbar watches `shell.toml` (`bread_theme::shell::watch()`)
//! and, on an `active` change, re-execs itself so the full theme applies:
//! geometry and widget structure, not just CSS tokens. breadbox re-reads
//! the theme on each launcher open. So a plain write here is normally
//! enough; `restart_shell_apps` stays as a manual fallback (an old breadbar
//! without self-restart, or a failed re-exec).

use serde::Serialize;

use super::config;

fn shell_toml_path() -> std::path::PathBuf {
    config::config_dir().join("bread/shell.toml")
}

/// Default when `shell.toml` is missing or has no `active`; matches
/// `bread_theme::shell`'s own hardcoded fallback.
const DEFAULT_THEME_ID: &str = "liquid-motion";

/// Preview swatches for one standard (builtin) shell theme, resolved from
/// bread-theme's declarative registry at runtime: the loaded
/// `ShellTheme`'s `[tokens]` / `[launcher]` / window spec, with palette
/// token names (`accent`, `green`, `fg`, ...) resolved against the live
/// session palette via `bread_theme::css_custom_properties`. No per-theme
/// hex is hard-coded here or in the frontend: change a builtin's
/// `theme.toml` and its preview follows.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct PreviewTokens {
    /// Panel base hex: `@bg` for dark themes, `@on-bg` for a `light` theme
    /// (the same swap `bread_theme::shell::style::subst_pairs` makes).
    bar_bg: String,
    /// `[tokens] bg_alpha`: bar translucency.
    bar_alpha: f64,
    /// `[launcher] panel_alpha`: launcher panel translucency over `bar_bg`.
    panel_alpha: f64,
    /// Resolved `accent_from` hex (the active workspace fill).
    accent: String,
    /// Resolved `accent_to` hex (the Trail gradient end).
    accent_to: String,
    /// Selected-row hex: resolved `accent_from`, tinted at `selected_alpha`.
    selected: String,
    /// `[launcher] selection_alpha`.
    selected_alpha: f64,
    /// Ink on the panel base: `@on-bg` for dark themes, `@bg` for light.
    fg: String,
    /// Ink hex for the bar border, tinted at `line_alpha`.
    line: String,
    /// Bar border alpha: 0.08 full / 0.07 flush-bottom / 0.10 segmented,
    /// mirroring `style::subst_pairs`' window chrome.
    line_alpha: f64,
    /// `[tokens] radius_bar` px (999 = pill; the UI clamps to preview size).
    radius_bar: i64,
    /// `[launcher] radius` px.
    radius_panel: i64,
    /// `[launcher] row_radius` px.
    radius_row: i64,
    /// `[tokens] bar_border`: `full` | `bottom` | `segmented`.
    bar_border: String,
    /// True when the bar window anchors only to the top edge (spotlight's
    /// content-hugging pill) instead of spanning left+right.
    bar_centered: bool,
    /// `[tokens] light`.
    light: bool,
}

/// Builtins removed upstream whose deletion has not landed in the pinned
/// bread-theme tag yet (`src/Cargo.toml` stays on a release tag). While the
/// pinned crate still lists them at `source == Builtin` they are neither
/// listed nor previewed here; a user theme reusing the id is unaffected
/// (the filter only applies to builtin summaries). Once the removal lands
/// in a tagged bread-theme this guard is a no-op and can go.
fn is_removed_builtin(id: &str) -> bool {
    matches!(id, "loaf" | "daylight")
}

/// Palette token name -> hex, from bread-theme's own web output
/// (`css_custom_properties`: the `:root { --name: hex; }` view of the same
/// `color_pairs` list GTK uses).
fn palette_hex_by_name(
    palette: &bread_theme::Palette,
) -> std::collections::HashMap<String, String> {
    bread_theme::css_custom_properties(palette)
        .lines()
        .filter_map(|line| {
            let line = line.trim().trim_end_matches(';');
            let (name, value) = line.strip_prefix("--").and_then(|s| s.split_once(':'))?;
            Some((name.trim().to_string(), value.trim().to_string()))
        })
        .collect()
}

fn preview_tokens_for(
    theme: &bread_theme::shell::ShellTheme,
    by_name: &std::collections::HashMap<String, String>,
) -> PreviewTokens {
    let resolve = |name: &str| -> String {
        by_name
            .get(name)
            .cloned()
            .unwrap_or_else(|| name.to_string())
    };
    let t = theme.tokens();
    let l = theme.launcher();
    // Same panel/ink swap as bread_theme::shell::style::subst_pairs: a
    // light theme swaps which of @bg/@on-bg plays surface vs ink.
    let (panel_name, ink_name) = if t.light() {
        ("on-bg", "bg")
    } else {
        ("bg", "on-bg")
    };
    let line_alpha = match t.bar_border() {
        bread_theme::shell::BarBorder::Bottom => 0.07,
        bread_theme::shell::BarBorder::Segmented => 0.10,
        bread_theme::shell::BarBorder::Full => 0.08,
    };
    let anchors = &theme.window().anchors;
    let spans_edges = anchors.iter().any(|a| a == "left") && anchors.iter().any(|a| a == "right");
    PreviewTokens {
        bar_bg: resolve(panel_name),
        bar_alpha: t.bg_alpha(),
        panel_alpha: l.panel_alpha,
        accent: resolve(&t.accent_from()),
        accent_to: resolve(&t.accent_to()),
        selected: resolve(&t.accent_from()),
        selected_alpha: l.selection_alpha,
        fg: resolve(ink_name),
        line: resolve(ink_name),
        line_alpha,
        radius_bar: t.radius_bar(),
        radius_panel: l.radius as i64,
        radius_row: l.row_radius as i64,
        bar_border: t.bar_border().as_str().to_string(),
        bar_centered: !spans_edges,
        light: t.light(),
    }
}

/// Token preview for a summary, or `None` to keep the existing generic
/// preview: custom/user/system themes (including a user's own
/// `spotlight-varela`) and removed builtins never route through here.
fn preview_for(id: &str, source: bread_theme::shell::ThemeSource) -> Option<PreviewTokens> {
    if source != bread_theme::shell::ThemeSource::Builtin || is_removed_builtin(id) {
        return None;
    }
    let theme = bread_theme::shell::load_named(id).ok()?;
    let by_name = palette_hex_by_name(&bread_theme::load_palette());
    Some(preview_tokens_for(&theme, &by_name))
}

#[derive(Serialize)]
pub struct ShellThemeInfo {
    id: String,
    name: String,
    /// `"builtin"`, `"system"`, or `"user"`, for a source badge in the picker.
    source: String,
    /// Token-derived preview swatches for builtin themes; `None` keeps the
    /// existing hand-drawn preview (custom themes only now).
    preview: Option<PreviewTokens>,
}

#[tauri::command]
pub fn list_shell_themes() -> Vec<ShellThemeInfo> {
    bread_theme::shell::list()
        .into_iter()
        .filter(|t| {
            !(t.source == bread_theme::shell::ThemeSource::Builtin && is_removed_builtin(&t.id))
        })
        .map(|t| {
            let preview = preview_for(&t.id, t.source);
            ShellThemeInfo {
                id: t.id,
                name: t.name,
                source: match t.source {
                    bread_theme::shell::ThemeSource::User => "user",
                    bread_theme::shell::ThemeSource::System => "system",
                    bread_theme::shell::ThemeSource::Builtin => "builtin",
                }
                .to_string(),
                preview,
            }
        })
        .collect()
}

#[tauri::command]
pub fn get_active_shell_theme() -> String {
    let doc = config::load_doc(&shell_toml_path());
    doc.get("active")
        .and_then(|i| i.as_str())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .unwrap_or_else(|| DEFAULT_THEME_ID.to_string())
}

/// Writes `active = "<id>"` into `shell.toml`, preserving any other keys and
/// comments. Rejects an id that isn't a discoverable theme; a typo would
/// silently fall breadbar/breadbox back to the builtin with no error.
#[tauri::command]
pub fn set_active_shell_theme(id: String) -> Result<(), String> {
    if !bread_theme::shell::list().iter().any(|t| t.id == id) {
        return Err(format!("no shell theme with id '{id}'"));
    }
    let path = shell_toml_path();
    let mut doc = config::load_doc(&path);
    doc["active"] = toml_edit::value(id);
    config::save_doc(&path, &doc).map_err(|e| e.to_string())
}

/// Restart breadbar and breadbox so a shell-theme change takes full effect:
/// breadbar's live watch handles colours/tokens but not window geometry
/// (anchors, exclusive zone), and breadbox has no watch at all. Detached so
/// the new processes outlive this settings process. Best-effort; a missing
/// binary or a compositor without them running is not an error.
#[tauri::command]
pub fn restart_shell_apps() -> Result<(), String> {
    for app in ["breadbar", "breadbox"] {
        let _ = std::process::Command::new("pkill")
            .args(["-x", app])
            .status();
    }
    std::thread::sleep(std::time::Duration::from_millis(250));
    spawn_detached("breadbar", &[]);
    // Matches `~/.config/hypr/autostart.json`: breadbox runs as a command
    // bus (`breadbox listen`); the launcher window is spawned on demand.
    spawn_detached("breadbox", &["listen"]);
    Ok(())
}

fn spawn_detached(prog: &str, args: &[&str]) {
    use std::process::{Command, Stdio};
    // `setsid -f` forks the target into its own session and exits at once;
    // the target is reparented to init, so it never becomes a zombie of
    // this settings process. `.status()` reaps `setsid` itself (it returns
    // immediately) so that doesn't linger either; a plain `.spawn()` here
    // leaves a `<defunct>` entry behind for every restart.
    let _ = Command::new("setsid")
        .arg("-f")
        .arg(prog)
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status();
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    /// `set`-style write must not drop sibling keys or comments in shell.toml.
    #[test]
    fn writing_active_preserves_other_content() {
        let dir = std::env::temp_dir().join(format!("bos-shelltoml-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("shell.toml");
        let mut f = std::fs::File::create(&path).unwrap();
        write!(
            f,
            "# my shell config\nactive = \"spotlight\"\n\n[experimental]\nfoo = true\n"
        )
        .unwrap();

        let mut doc = config::load_doc(&path);
        doc["active"] = toml_edit::value("daylight");
        config::save_doc(&path, &doc).unwrap();

        let out = std::fs::read_to_string(&path).unwrap();
        assert!(out.contains("active = \"daylight\""));
        assert!(out.contains("# my shell config"));
        assert!(out.contains("[experimental]"));
        assert!(out.contains("foo = true"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    fn builtin_preview(id: &str) -> (PreviewTokens, bread_theme::Palette) {
        // One palette snapshot for derivation and expectations alike: the
        // live palette is read from disk, so re-reading it per assertion
        // would race any concurrent palette write.
        let palette = bread_theme::load_palette();
        let by_name = palette_hex_by_name(&palette);
        let theme = bread_theme::shell::load_named(id)
            .unwrap_or_else(|e| panic!("builtin '{id}' must resolve: {e:#}"));
        (preview_tokens_for(&theme, &by_name), palette)
    }

    fn assert_hex(value: &str) {
        assert!(
            value.starts_with('#')
                && value.len() == 7
                && value[1..].chars().all(|c| c.is_ascii_hexdigit()),
            "expected a #rrggbb hex from the palette, got: {value}"
        );
    }

    /// Token derivation fixture: the three standard builtins resolve from
    /// bread-theme's registry with distinct, theme-owned values (no
    /// hand-drawn constants in bos-settings to drift from `theme.toml`).
    #[test]
    fn builtin_previews_are_resolved_from_bread_theme_tokens() {
        let (lm, palette) = builtin_preview("liquid-motion");
        let (gw, _) = builtin_preview("glass-workbench");
        let (spot, _) = builtin_preview("spotlight");

        for tokens in [&lm, &gw, &spot] {
            assert_hex(&tokens.bar_bg);
            assert_hex(&tokens.accent);
            assert_hex(&tokens.accent_to);
            assert_hex(&tokens.selected);
            assert_hex(&tokens.fg);
            assert!(tokens.bar_alpha > 0.0 && tokens.bar_alpha <= 1.0);
            assert!(tokens.panel_alpha > 0.0 && tokens.panel_alpha <= 1.0);
            assert!(tokens.selected_alpha > 0.0 && tokens.selected_alpha <= 1.0);
            assert!(!tokens.light, "no standard builtin is a light theme");
        }

        // Geometry follows [tokens] / [launcher] / [bar.window].
        assert_eq!(lm.radius_bar, 16);
        assert_eq!(gw.radius_bar, 0);
        assert_eq!(spot.radius_bar, 999);
        assert_eq!(lm.bar_border, "full");
        assert_eq!(gw.bar_border, "bottom");
        assert!(!lm.bar_centered && !gw.bar_centered && spot.bar_centered);
        assert_eq!(lm.radius_panel, 20);
        assert_eq!(gw.radius_panel, 10);
        assert_eq!((lm.bar_alpha, spot.bar_alpha), (0.72, 0.8));
        assert_eq!((lm.panel_alpha, gw.panel_alpha), (0.93, 0.95));
        assert_eq!((lm.selected_alpha, gw.selected_alpha), (0.22, 0.28));

        // Accents follow accent_from palette roles against the live
        // palette: liquid-motion tracks @accent, glass-workbench @green,
        // spotlight the fixed @fg (its white selected element).
        assert_eq!(lm.accent, palette.color4);
        assert_eq!(gw.accent, palette.color2);
        assert_eq!(spot.accent, palette.foreground);
        assert_eq!(spot.selected, palette.foreground);
        assert_ne!(lm.accent, gw.accent);
        assert_ne!(lm.accent, spot.accent);
        assert_ne!(gw.accent, spot.accent);
        assert_eq!(lm.fg, bread_theme::ink_on(&palette.background));
    }

    /// Custom themes keep their existing preview (`preview: None`) however
    /// they extend a builtin: `spotlight-varela` extends spotlight but is a
    /// user theme, so it must not route through the token path. Removed
    /// builtins get neither a listing nor a preview.
    #[test]
    fn custom_and_removed_themes_get_no_token_preview() {
        for source in [
            bread_theme::shell::ThemeSource::User,
            bread_theme::shell::ThemeSource::System,
        ] {
            assert!(preview_for("spotlight", source).is_none());
            assert!(preview_for("spotlight-varela", source).is_none());
            assert!(preview_for("liquid-motion", source).is_none());
        }
        for id in ["loaf", "daylight"] {
            assert!(
                preview_for(id, bread_theme::shell::ThemeSource::Builtin).is_none(),
                "'{id}' must stay unpreviewed until the bread-theme removal lands"
            );
            assert!(
                !list_shell_themes().iter().any(|t| t.id == id),
                "'{id}' must not be listed while the pinned bread-theme still ships it"
            );
        }
        let listed = listed_ids();
        for id in ["liquid-motion", "glass-workbench", "spotlight"] {
            assert!(listed.iter().any(|t| t == id), "'{id}' must stay listed");
        }
    }

    fn listed_ids() -> Vec<String> {
        list_shell_themes().into_iter().map(|t| t.id).collect()
    }
}
