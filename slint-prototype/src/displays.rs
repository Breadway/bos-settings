//! Display layout editing with a keep-or-revert guard.

use std::collections::HashSet;
use std::process::Command;
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Monitor {
    pub name: String,
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
    pub refresh: f64,
    pub scale: f64,
    pub transform: u32,
    pub vrr: u32,
    pub mirror_of: String,
    pub disabled: bool,
    pub available_modes: Vec<String>,
}

#[derive(Clone, Debug, Default)]
pub struct Pending {
    pub id: u64,
    pub seconds_left: u64,
}

struct Guard {
    next_id: u64,
    pending: Option<(u64, u64, Vec<Monitor>)>,
}

fn guard() -> &'static Mutex<Guard> {
    static GUARD: OnceLock<Mutex<Guard>> = OnceLock::new();
    GUARD.get_or_init(|| {
        Mutex::new(Guard {
            next_id: 1,
            pending: None,
        })
    })
}

// Screenshot and test fixture hook, mirroring the shape of
// `hyprctl monitors all -j` without touching a live compositor. It is compiled
// in debug builds only (the parity-capture workflow uses the debug binary);
// release builds contain no environment-variable read or fixture loader.
#[cfg(debug_assertions)]
fn fixture_path() -> Option<std::ffi::OsString> {
    std::env::var_os("BOS_SETTINGS_DISPLAY_FIXTURE").filter(|path| !path.is_empty())
}

#[cfg(debug_assertions)]
fn fixture_active() -> bool {
    fixture_path().is_some()
}

#[cfg(not(debug_assertions))]
fn fixture_active() -> bool {
    false
}

const FIXTURE_WRITE_REFUSAL: &str =
    "Display changes are disabled while a display fixture is active.";

fn refuse_fixture_write() -> Result<(), String> {
    if fixture_active() {
        Err(FIXTURE_WRITE_REFUSAL.into())
    } else {
        Ok(())
    }
}

pub fn load() -> Vec<Monitor> {
    #[cfg(debug_assertions)]
    if let Some(path) = fixture_path() {
        let Ok(text) = std::fs::read_to_string(path) else {
            return Vec::new();
        };
        let Ok(value) = serde_json::from_str::<serde_json::Value>(&text) else {
            return Vec::new();
        };
        return parse_monitors(&value);
    }
    if crate::desktop::is_knead() {
        let found = crate::desktop::ask(&serde_json::json!({ "request": "monitors" }));
        return parse_monitors(&found.unwrap_or_default());
    }
    let Some(text) = text("hyprctl", &["monitors", "all", "-j"]) else {
        return Vec::new();
    };
    let Ok(rows) = serde_json::from_str::<serde_json::Value>(&text) else {
        return Vec::new();
    };
    parse_monitors(&rows)
}

/// What people call a screen, instead of the name of its socket.
pub fn plain_name(output: &str) -> String {
    let (kind, number) = output.rsplit_once('-').unwrap_or((output, ""));
    let kind = match kind {
        "eDP" | "LVDS" | "DSI" => return "Built-in screen".into(),
        "HDMI-A" | "HDMI-B" => "HDMI",
        "DP" => "DisplayPort",
        "DVI-I" | "DVI-D" => "DVI",
        _ => return output.into(),
    };
    format!("{kind} {number}")
}

/// The enabled outputs, matching Svelte's get_live_monitors: disabled outputs
/// (only reported by `hyprctl monitors all`) are not part of the layout UI.
pub fn load_live() -> Vec<Monitor> {
    load().into_iter().filter(|m| !m.disabled).collect()
}

fn json_i32(v: &serde_json::Value, key: &str) -> Option<i32> {
    v.get(key)?
        .as_i64()
        .map(|n| n as i32)
        .or_else(|| v.get(key)?.as_f64().map(|n| n.round() as i32))
}

fn json_u32(v: &serde_json::Value, key: &str) -> Option<u32> {
    v.get(key)?
        .as_u64()
        .map(|n| n as u32)
        .or_else(|| v.get(key)?.as_f64().map(|n| n.round() as u32))
}

fn json_f64(v: &serde_json::Value, key: &str) -> Option<f64> {
    v.get(key)?
        .as_f64()
        .or_else(|| v.get(key)?.as_u64().map(|n| n as f64))
}

/// `vrr` is a bool on current Hyprland and an int on some builds; any truthy
/// value means adaptive sync is on, clamped to Hyprland's 0/1/2 range.
fn json_vrr(v: &serde_json::Value) -> u32 {
    match v.get("vrr") {
        Some(serde_json::Value::Bool(b)) => u32::from(*b),
        Some(serde_json::Value::Number(n)) => n.as_u64().unwrap_or(0).min(2) as u32,
        _ => 0,
    }
}

fn resolve_mirror(
    value: Option<&serde_json::Value>,
    ids: &std::collections::HashMap<String, String>,
) -> String {
    let raw = match value {
        Some(serde_json::Value::String(s)) => s.trim().to_string(),
        Some(serde_json::Value::Number(n)) => n.to_string(),
        _ => return String::new(),
    };
    if raw.is_empty() || raw == "none" || raw == "-1" {
        return String::new();
    }
    ids.get(&raw).cloned().unwrap_or(raw)
}

fn dedupe_modes(modes: impl IntoIterator<Item = String>) -> Vec<String> {
    let mut seen = HashSet::new();
    modes
        .into_iter()
        .filter(|mode| seen.insert(mode.clone()))
        .collect()
}

/// Turn `hyprctl monitors [all] -j` into the panel's monitors, using the same
/// parsing rules as src/src/commands/hyprland.rs so the two frontends see the
/// same names, refresh rates, mirror relationships and mode pickers.
pub(crate) fn parse_monitors(value: &serde_json::Value) -> Vec<Monitor> {
    let Some(monitors) = value.as_array() else {
        return Vec::new();
    };
    let ids: std::collections::HashMap<String, String> = monitors
        .iter()
        .filter_map(|m| {
            let id = m.get("id")?.as_i64()?;
            Some((id.to_string(), m.get("name")?.as_str()?.to_string()))
        })
        .collect();
    let mut names = HashSet::new();
    monitors
        .iter()
        .filter_map(|row| {
            let name = row.get("name")?.as_str()?.to_string();
            let width = json_u32(row, "width")?;
            let height = json_u32(row, "height")?;
            if !names.insert(name.clone()) {
                return None;
            }
            let refresh = json_f64(row, "refreshRate").unwrap_or(60.0);
            let available_modes = dedupe_modes(
                row.get("availableModes")
                    .and_then(|v| v.as_array())
                    .map(|modes| {
                        modes
                            .iter()
                            .filter_map(|mode| mode.as_str().map(str::to_string))
                            .collect::<Vec<_>>()
                    })
                    .unwrap_or_default(),
            );
            Some(Monitor {
                name,
                x: json_i32(row, "x").unwrap_or(0),
                y: json_i32(row, "y").unwrap_or(0),
                width,
                height,
                refresh,
                scale: json_f64(row, "scale").unwrap_or(1.0).max(0.1),
                transform: json_u32(row, "transform").unwrap_or(0),
                vrr: json_vrr(row),
                mirror_of: resolve_mirror(row.get("mirrorOf"), &ids),
                disabled: row
                    .get("disabled")
                    .and_then(|v| v.as_bool())
                    .unwrap_or(false),
                available_modes,
            })
        })
        .collect()
}

fn text(program: &str, args: &[&str]) -> Option<String> {
    let out = Command::new(program).args(args).output().ok()?;
    out.status
        .success()
        .then(|| String::from_utf8_lossy(&out.stdout).trim().to_string())
}

pub fn current_mode(monitor: &Monitor) -> String {
    format!(
        "{}x{}@{:.2}",
        monitor.width.max(1),
        monitor.height.max(1),
        if monitor.refresh > 1.0 {
            monitor.refresh
        } else {
            60.0
        }
    )
}

fn valid_name(name: &str) -> bool {
    !name.is_empty()
        && name
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '-' | '_' | '.'))
}

pub fn validate(layout: &[Monitor]) -> Result<(), String> {
    if layout.is_empty() {
        return Err("There are no displays to apply.".into());
    }
    let mut seen = HashSet::new();
    for monitor in layout {
        if !valid_name(&monitor.name) {
            return Err(format!("bad monitor name '{}'", monitor.name));
        }
        if !seen.insert(monitor.name.as_str()) {
            return Err(format!("{} is listed twice.", monitor.name));
        }
        if monitor.disabled {
            continue;
        }
        if monitor.width == 0 || monitor.height == 0 || !monitor.refresh.is_finite() {
            return Err(format!("{} has no usable resolution.", monitor.name));
        }
        if !monitor.scale.is_finite() || !(0.1..=10.0).contains(&monitor.scale) {
            return Err(format!("{} has an unusable scale.", monitor.name));
        }
        if monitor.transform > 7 || monitor.vrr > 2 {
            return Err(format!(
                "{} has an unusable rotation or sync value.",
                monitor.name
            ));
        }
    }
    if layout.iter().all(|monitor| monitor.disabled) {
        return Err("At least one display has to stay on.".into());
    }
    for monitor in layout
        .iter()
        .filter(|m| !m.disabled && !m.mirror_of.is_empty())
    {
        if !valid_name(&monitor.mirror_of) || monitor.mirror_of == monitor.name {
            return Err(format!(
                "{} cannot mirror {}.",
                monitor.name, monitor.mirror_of
            ));
        }
        match layout.iter().find(|other| other.name == monitor.mirror_of) {
            None => {
                return Err(format!(
                    "{} cannot mirror {}: that display is not connected.",
                    monitor.name, monitor.mirror_of
                ))
            }
            Some(source) if source.disabled => {
                return Err(format!(
                    "{} cannot mirror {}: that display is turned off.",
                    monitor.name, monitor.mirror_of
                ))
            }
            Some(_) => {}
        }
    }
    Ok(())
}

pub fn statement(monitor: &Monitor) -> Result<String, String> {
    if !valid_name(&monitor.name) {
        return Err(format!("bad monitor name '{}'", monitor.name));
    }
    if monitor.disabled {
        return Ok(format!(
            "hl.monitor({{ output = \"{}\", disabled = true }})",
            monitor.name
        ));
    }
    let mirror = if monitor.mirror_of.is_empty() {
        String::new()
    } else {
        if !valid_name(&monitor.mirror_of) {
            return Err(format!("bad monitor name '{}'", monitor.mirror_of));
        }
        format!(", mirror = \"{}\"", monitor.mirror_of)
    };
    let scale = if (monitor.scale - 1.0).abs() < 0.001 {
        "1".to_string()
    } else {
        format!("{:.2}", monitor.scale)
    };
    Ok(format!(
        "hl.monitor({{ output = \"{}\", mode = \"{}\", position = \"{}x{}\", scale = \"{}\", transform = {}, vrr = {}{} }})",
        monitor.name,
        current_mode(monitor),
        monitor.x,
        monitor.y,
        scale,
        monitor.transform.min(7),
        monitor.vrr.min(2),
        mirror
    ))
}

#[derive(Clone, Debug, PartialEq)]
pub struct MonitorRule {
    pub output: String,
    pub mode: String,
    pub position: String,
    pub scale: String,
    pub transform: Option<u32>,
    pub vrr: Option<u32>,
    pub mirror: Option<String>,
}

fn rules_path() -> std::path::PathBuf {
    crate::config::config_dir().join("hypr/monitors.json")
}

fn read_rule_objects() -> Vec<serde_json::Map<String, serde_json::Value>> {
    let Ok(text) = std::fs::read_to_string(rules_path()) else {
        return Vec::new();
    };
    let Ok(root) = serde_json::from_str::<serde_json::Value>(&text) else {
        return Vec::new();
    };
    root.get("monitors")
        .and_then(|value| value.as_array())
        .map(|rows| {
            rows.iter()
                .filter_map(|row| row.as_object().cloned())
                .filter(|row| row.get("output").is_some_and(serde_json::Value::is_string))
                .collect()
        })
        .unwrap_or_default()
}

fn rule_from_object(object: &serde_json::Map<String, serde_json::Value>) -> Option<MonitorRule> {
    let output = object.get("output")?.as_str()?.to_string();
    let scale = match object.get("scale") {
        Some(serde_json::Value::String(text)) => text.clone(),
        Some(serde_json::Value::Number(number)) => number.to_string(),
        _ => "auto".into(),
    };
    Some(MonitorRule {
        output,
        mode: object
            .get("mode")
            .and_then(|value| value.as_str())
            .unwrap_or("preferred")
            .into(),
        position: object
            .get("position")
            .and_then(|value| value.as_str())
            .unwrap_or("auto")
            .into(),
        scale,
        transform: object
            .get("transform")
            .and_then(|value| value.as_u64())
            .map(|value| value as u32),
        vrr: object
            .get("vrr")
            .and_then(|value| value.as_u64())
            .map(|value| value as u32),
        mirror: object
            .get("mirror")
            .and_then(|value| value.as_str())
            .map(str::to_string),
    })
}

pub fn get_monitor_rules() -> Vec<MonitorRule> {
    let rules: Vec<MonitorRule> = read_rule_objects()
        .iter()
        .filter_map(rule_from_object)
        .collect();
    if rules.is_empty() {
        vec![MonitorRule {
            output: String::new(),
            mode: "preferred".into(),
            position: "auto".into(),
            scale: "auto".into(),
            transform: None,
            vrr: None,
            mirror: None,
        }]
    } else {
        rules
    }
}

pub fn save_monitor_rules(rules: &[MonitorRule]) -> Result<(), String> {
    let objects: Vec<serde_json::Value> = rules
        .iter()
        .map(|rule| {
            let mut object = serde_json::Map::new();
            object.insert("output".into(), rule.output.clone().into());
            object.insert("mode".into(), rule.mode.clone().into());
            object.insert("position".into(), rule.position.clone().into());
            object.insert("scale".into(), rule.scale.clone().into());
            if let Some(transform) = rule.transform {
                object.insert("transform".into(), transform.into());
            }
            if let Some(vrr) = rule.vrr {
                object.insert("vrr".into(), vrr.into());
            }
            if let Some(mirror) = &rule.mirror {
                object.insert("mirror".into(), mirror.clone().into());
            }
            serde_json::Value::Object(object)
        })
        .collect();
    let root = serde_json::json!({ "monitors": objects });
    crate::config::atomic_write(
        &rules_path(),
        &serde_json::to_string_pretty(&root).map_err(|error| error.to_string())?,
    )
    .map_err(|error| error.to_string())?;
    crate::util::hypr_reload();
    Ok(())
}

/// A screen has to be set up before the ones that mirror it.
fn sources_first(layout: &[Monitor]) -> Vec<&Monitor> {
    let mut ordered: Vec<&Monitor> = layout.iter().collect();
    ordered.sort_by_key(|monitor| !monitor.mirror_of.is_empty());
    ordered
}

/// Put the layout into the saved rules. Rules for screens that are not here,
/// and keys this app does not know, stay as they are. A rule for every screen
/// (`output = ""`) goes first, so that the others win.
fn merge_rules(
    mut rules: Vec<serde_json::Map<String, serde_json::Value>>,
    layout: &[Monitor],
) -> Vec<serde_json::Map<String, serde_json::Value>> {
    for monitor in layout {
        let known = |rule: &serde_json::Map<String, serde_json::Value>| {
            rule["output"].as_str() == Some(monitor.name.as_str())
        };
        let index = rules.iter().position(known).unwrap_or_else(|| {
            let mut rule = serde_json::Map::new();
            rule.insert("output".into(), monitor.name.clone().into());
            rules.push(rule);
            rules.len() - 1
        });
        let rule = &mut rules[index];
        if monitor.disabled {
            rule.insert("disabled".into(), true.into());
            continue;
        }
        rule.remove("disabled");
        rule.insert("mode".into(), current_mode(monitor).into());
        let position = format!("{}x{}", monitor.x, monitor.y);
        rule.insert("position".into(), position.into());
        let scale = format!("{:.2}", monitor.scale);
        let scale = scale.trim_end_matches('0').trim_end_matches('.');
        rule.insert("scale".into(), scale.into());
        rule.insert("transform".into(), monitor.transform.min(7).into());
        // hyprctl only says on or off, not "only in fullscreen".
        let saved = rule.get("vrr").and_then(serde_json::Value::as_u64);
        let vrr = if monitor.vrr > 0 && saved == Some(2) {
            2
        } else {
            monitor.vrr.min(2)
        };
        rule.insert("vrr".into(), vrr.into());
        if monitor.mirror_of.is_empty() {
            rule.remove("mirror");
        } else {
            rule.insert("mirror".into(), monitor.mirror_of.clone().into());
        }
    }
    rules.sort_by_key(|rule| rule["output"] != "");
    rules
}

fn save_rules(layout: &[Monitor]) -> Result<(), String> {
    let path = rules_path();
    if let Ok(text) = std::fs::read_to_string(&path) {
        serde_json::from_str::<serde_json::Value>(&text)
            .map_err(|error| format!("{} has a mistake in it: {error}", path.display()))?;
    }
    let root = serde_json::json!({ "monitors": merge_rules(read_rule_objects(), layout) });
    let text = serde_json::to_string_pretty(&root).map_err(|error| error.to_string())?;
    crate::config::atomic_write(&path, &text).map_err(|error| error.to_string())
}

const OVERRIDES: &str = "bos-settings-display-overrides.lua";

/// Knead does not say how a screen is turned or synced, because it cannot do
/// either yet. What was saved for Hyprland must not be lost over that.
fn with_saved(
    mut layout: Vec<Monitor>,
    rules: &[serde_json::Map<String, serde_json::Value>],
) -> Vec<Monitor> {
    if crate::desktop::is_knead() {
        keep_unknown(&mut layout, rules);
    }
    layout
}

fn keep_unknown(layout: &mut [Monitor], rules: &[serde_json::Map<String, serde_json::Value>]) {
    for monitor in layout {
        let known = |rule: &&serde_json::Map<String, serde_json::Value>| {
            rule["output"].as_str() == Some(monitor.name.as_str())
        };
        let Some(rule) = rules.iter().find(known) else {
            continue;
        };
        let number = |key: &str| rule.get(key).and_then(serde_json::Value::as_u64);
        monitor.transform = number("transform").unwrap_or(0).min(7) as u32;
        monitor.vrr = number("vrr").unwrap_or(0).min(2) as u32;
    }
}

/// Use the layout at the next login too, in either desktop.
fn persist(layout: &[Monitor]) -> Result<(), String> {
    validate(layout)?;
    let layout = &with_saved(layout.to_vec(), &read_rule_objects());
    // Hyprland reads its own file last, so that has to agree even when the
    // change was made in Knead. Without Hyprland there is nothing to tell.
    let hyprland = crate::config::config_dir().join("hypr/hyprland.lua");
    if !crate::desktop::is_knead() || hyprland.exists() {
        let mut lua = String::from("-- Managed by BOS Settings.\n");
        for monitor in sources_first(layout).iter().filter(|m| !m.disabled) {
            lua += &(statement(monitor)? + "\n");
        }
        crate::prefs::include_lua(OVERRIDES, &lua)?;
    }
    save_rules(layout)
}

pub fn write_layout(layout: &[Monitor]) -> Result<(), String> {
    refuse_fixture_write()?;
    validate(layout)?;
    if crate::desktop::is_knead() {
        // Knead uses the file as soon as it is saved.
        return save_rules(&with_saved(layout.to_vec(), &read_rule_objects()));
    }
    for monitor in sources_first(layout) {
        let code = statement(monitor)?;
        let out = Command::new("hyprctl")
            .args(["eval", &code])
            .output()
            .map_err(|error| error.to_string())?;
        let answer = format!(
            "{}{}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        );
        if !out.status.success() || !answer.to_ascii_lowercase().contains("ok") {
            return Err(format!(
                "{} was not applied: {}",
                monitor.name,
                answer.trim()
            ));
        }
    }
    Ok(())
}

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_millis() as u64)
        .unwrap_or(0)
}

pub fn apply(layout: Vec<Monitor>, seconds: u64) -> Result<u64, String> {
    refuse_fixture_write()?;
    let seconds = seconds.clamp(5, 60);
    let previous = load();
    let mut state = guard().lock().unwrap_or_else(|e| e.into_inner());
    if let Some((old_id, _, old_layout)) = state.pending.take() {
        let _ = old_id;
        let _ = write_layout(&old_layout);
    }
    let id = state.next_id;
    state.next_id += 1;
    let deadline = now_ms() + seconds.saturating_mul(1000);
    let record = crate::display_rescue::record_path();
    if let Some(path) = &record {
        let _ = crate::display_rescue::write_record(
            path,
            &crate::display_rescue::Record {
                id,
                pid: std::process::id(),
                deadline_ms: deadline,
                before: previous.clone(),
            },
        );
    }
    if let Err(error) = write_layout(&layout) {
        if let Some(path) = &record {
            crate::display_rescue::clear_record(path, id);
        }
        return Err(error);
    }
    state.pending = Some((id, deadline, previous));
    drop(state);
    let _ = crate::display_rescue::spawn_watchdog(id);
    std::thread::spawn(move || loop {
        std::thread::sleep(Duration::from_millis(500));
        let mut state = guard().lock().unwrap_or_else(|e| e.into_inner());
        let Some((pending_id, deadline, previous)) = state.pending.clone() else {
            return;
        };
        if pending_id != id {
            return;
        }
        if now_ms() >= deadline {
            state.pending = None;
            drop(state);
            let _ = write_layout(&previous);
            if let Some(path) = crate::display_rescue::record_path() {
                crate::display_rescue::clear_record(&path, id);
            }
            return;
        }
    });
    Ok(id)
}

pub fn keep(id: u64) -> Result<(), String> {
    refuse_fixture_write()?;
    let mut state = guard().lock().unwrap_or_else(|e| e.into_inner());
    match &state.pending {
        Some((pending, _, _)) if *pending == id => {
            state.pending = None;
            if let Some(path) = crate::display_rescue::record_path() {
                crate::display_rescue::clear_record(&path, id);
            }
            drop(state);
            persist(&load_live()).map_err(|error| {
                format!("The layout is in use but could not be saved for next login: {error}")
            })
        }
        _ => Err("That display change is no longer waiting.".into()),
    }
}

pub fn revert(id: u64) -> Result<(), String> {
    refuse_fixture_write()?;
    let mut state = guard().lock().unwrap_or_else(|e| e.into_inner());
    match state.pending.take() {
        Some((pending, _, previous)) if pending == id => {
            drop(state);
            if let Some(path) = crate::display_rescue::record_path() {
                crate::display_rescue::clear_record(&path, id);
            }
            write_layout(&previous)
        }
        _ => Err("That display change is no longer waiting.".into()),
    }
}

/// Called on exit: a layout nobody confirmed is put back before the
/// window goes away.
pub fn revert_on_exit() {
    if fixture_active() {
        return;
    }
    let mut state = guard().lock().unwrap_or_else(|e| e.into_inner());
    if let Some((id, _, previous)) = state.pending.take() {
        drop(state);
        let _ = write_layout(&previous);
        if let Some(path) = crate::display_rescue::record_path() {
            crate::display_rescue::clear_record(&path, id);
        }
    }
}

pub fn status() -> Pending {
    let state = guard().lock().unwrap_or_else(|e| e.into_inner());
    state
        .pending
        .as_ref()
        .map(|(id, deadline, _)| Pending {
            id: *id,
            seconds_left: deadline.saturating_sub(now_ms()).div_ceil(1000),
        })
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn monitor(name: &str) -> Monitor {
        Monitor {
            name: name.into(),
            x: 0,
            y: 0,
            width: 1920,
            height: 1080,
            refresh: 60.0,
            scale: 1.0,
            transform: 0,
            vrr: 0,
            mirror_of: String::new(),
            disabled: false,
            available_modes: vec!["1920x1080@60.00".into()],
        }
    }

    #[test]
    fn a_change_in_knead_keeps_how_a_screen_is_turned() {
        let rule = serde_json::json!({ "output": "DVI-I-1", "transform": 1, "vrr": 2 });
        let rules = [rule.as_object().cloned().unwrap()];
        let mut layout = [monitor("DVI-I-1"), monitor("eDP-1")];
        layout[0].scale = 1.25;
        keep_unknown(&mut layout, &rules);
        assert_eq!((layout[0].transform, layout[0].vrr), (1, 2));
        assert_eq!((layout[0].scale, layout[1].transform), (1.25, 0));
    }

    #[test]
    fn saving_a_layout_keeps_what_it_does_not_know() {
        let rule = |value: serde_json::Value| value.as_object().cloned().unwrap();
        let rules = vec![
            rule(serde_json::json!({ "output": "DP-9", "mode": "800x600@60" })),
            rule(serde_json::json!({ "output": "eDP-1", "vrr": 2, "bitdepth": 10, "mirror": "x" })),
            rule(serde_json::json!({ "output": "", "mode": "preferred" })),
        ];
        let mut screen = monitor("eDP-1");
        (screen.scale, screen.vrr) = (1.25, 1);
        let mut beside = monitor("HDMI-A-1");
        beside.mirror_of = "eDP-1".into();
        let made = merge_rules(rules, &[screen, beside]);
        assert_eq!(made[0]["output"], "");
        assert_eq!(made[1]["mode"], "800x600@60");
        assert_eq!(made[2]["scale"], "1.25");
        assert_eq!(
            (&made[2]["vrr"], &made[2]["bitdepth"]),
            (&2.into(), &10.into())
        );
        assert!(!made[2].contains_key("mirror"));
        assert_eq!(
            (&made[3]["mirror"], &made[3]["scale"]),
            (&"eDP-1".into(), &"1".into())
        );
    }

    #[test]
    fn statement_uses_the_lua_api() {
        let text = statement(&monitor("eDP-1")).unwrap();
        assert!(text.starts_with("hl.monitor("));
        assert!(text.contains("mode = \"1920x1080@60.00\""));
        assert!(text.contains("position = \"0x0\""));
    }

    #[test]
    fn invalid_layouts_are_rejected() {
        assert!(validate(&[]).is_err());
        let mut only = monitor("eDP-1");
        only.disabled = true;
        assert!(validate(&[only]).is_err());
        let mut bad = monitor("eDP-1");
        bad.mirror_of = "HDMI-A-1".into();
        assert!(validate(&[bad]).is_err());
    }

    #[test]
    fn parse_monitors_matches_the_svelte_get_live_monitors_rules() {
        let value = serde_json::json!([
            {
                "id": 0, "name": "eDP-1", "x": 0, "y": 0,
                "width": 1920, "height": 1080, "refreshRate": 60.0,
                "scale": 1.0, "transform": 0, "vrr": false, "mirrorOf": "none",
                "disabled": false,
                "availableModes": ["1920x1080@60.00Hz", "1280x720@60.00Hz", "1920x1080@60.00Hz"]
            },
            {
                "id": 1, "name": "HDMI-A-1", "x": 1920, "y": 0,
                "width": 2560, "height": 1440, "refreshRate": 59.94,
                "scale": 1.0, "transform": 0, "vrr": true, "mirrorOf": 0,
                "disabled": false,
                "availableModes": ["2560x1440@59.94Hz"]
            },
            {
                "id": 2, "name": "DP-1", "x": 0, "y": 0,
                "width": 1280, "height": 720, "refreshRate": 60.0,
                "vrr": 2, "disabled": true, "availableModes": []
            }
        ]);
        let parsed = parse_monitors(&value);
        assert_eq!(parsed.len(), 3);
        assert_eq!(
            parsed[0].available_modes,
            ["1920x1080@60.00Hz", "1280x720@60.00Hz"]
        );
        assert_eq!(parsed[0].vrr, 0);
        assert_eq!(parsed[1].mirror_of, "eDP-1");
        assert_eq!(parsed[1].vrr, 1);
        assert_eq!(parsed[2].vrr, 2);
        assert!(parsed[2].disabled);
        assert_eq!(
            load_live_from(&value)
                .into_iter()
                .map(|m| m.name)
                .collect::<Vec<_>>(),
            ["eDP-1", "HDMI-A-1"]
        );
    }

    // Same filter as load_live without reading the environment or hyprctl.
    fn load_live_from(value: &serde_json::Value) -> Vec<Monitor> {
        parse_monitors(value)
            .into_iter()
            .filter(|m| !m.disabled)
            .collect()
    }

    #[test]
    fn scale_and_mirror_render() {
        let mut left = monitor("eDP-1");
        left.scale = 1.5;
        left.x = 0;
        let mut right = monitor("HDMI-A-1");
        right.mirror_of = "eDP-1".into();
        let text = statement(&left).unwrap();
        assert!(text.contains("scale = \"1.50\""));
        let mirror = statement(&right).unwrap();
        assert!(mirror.contains("mirror = \"eDP-1\""));
    }

    #[test]
    fn fixture_is_debug_only_and_refuses_every_write_path() {
        use std::sync::Mutex;
        static ENV_LOCK: Mutex<()> = Mutex::new(());
        struct RestoreEnv(Option<std::ffi::OsString>);
        impl Drop for RestoreEnv {
            fn drop(&mut self) {
                match &self.0 {
                    Some(value) => std::env::set_var("BOS_SETTINGS_DISPLAY_FIXTURE", value),
                    None => std::env::remove_var("BOS_SETTINGS_DISPLAY_FIXTURE"),
                }
            }
        }
        let _guard = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let path = std::env::temp_dir().join(format!(
            "bos-settings-slint-display-fixture-{}.json",
            std::process::id()
        ));
        std::fs::write(
            &path,
            r#"[{
                "id": 0, "name": "FIXTURE-1", "x": 0, "y": 0,
                "width": 1920, "height": 1080, "refreshRate": 60.0,
                "scale": 1.0, "transform": 0, "vrr": false, "mirrorOf": "none",
                "disabled": false, "availableModes": ["1920x1080@60.00Hz"]
            }]"#,
        )
        .unwrap();
        let _restore = RestoreEnv(std::env::var_os("BOS_SETTINGS_DISPLAY_FIXTURE"));
        std::env::set_var("BOS_SETTINGS_DISPLAY_FIXTURE", &path);

        assert!(fixture_active());
        assert_eq!(load()[0].name, "FIXTURE-1");
        assert_eq!(load_live()[0].name, "FIXTURE-1");
        assert_eq!(
            apply(vec![monitor("eDP-1")], 5),
            Err(FIXTURE_WRITE_REFUSAL.to_string())
        );
        assert_eq!(
            status().id,
            0,
            "refused apply must not create pending state"
        );
        assert_eq!(keep(1), Err(FIXTURE_WRITE_REFUSAL.to_string()));
        assert_eq!(revert(1), Err(FIXTURE_WRITE_REFUSAL.to_string()));
        assert_eq!(
            write_layout(&[monitor("eDP-1")]),
            Err(FIXTURE_WRITE_REFUSAL.to_string())
        );
        let rescue = crate::display_rescue::Record {
            id: 1,
            pid: std::process::id(),
            deadline_ms: 0,
            before: vec![monitor("eDP-1")],
        };
        assert_eq!(
            crate::display_rescue::restore(&rescue),
            Err(FIXTURE_WRITE_REFUSAL.to_string())
        );
        revert_on_exit();

        std::env::remove_var("BOS_SETTINGS_DISPLAY_FIXTURE");
        assert!(!fixture_active());
        assert_eq!(
            write_layout(&[]),
            Err("There are no displays to apply.".to_string())
        );
        assert_eq!(
            keep(1),
            Err("That display change is no longer waiting.".to_string())
        );
        assert_eq!(
            revert(1),
            Err("That display change is no longer waiting.".to_string())
        );
        let empty = crate::display_rescue::Record {
            before: Vec::new(),
            ..rescue
        };
        assert_eq!(
            crate::display_rescue::restore(&empty),
            Err("There are no displays to apply.".to_string())
        );
        let _ = std::fs::remove_file(path);
    }
}
