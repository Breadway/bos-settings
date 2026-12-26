//! Which desktop is running, and how to talk to it. Knead answers on a socket
//! and notices saved files by itself. Hyprland is told through hyprctl.

use std::io::{BufRead, BufReader, Write};
use std::os::unix::net::UnixStream;
use std::path::PathBuf;
use std::process::Command;
use std::time::Duration;

use serde_json::{json, Map, Value};

fn socket() -> Option<PathBuf> {
    std::env::var_os("KNEAD_SOCKET")
        .filter(|path| !path.is_empty())
        .map(PathBuf::from)
}

pub fn is_knead() -> bool {
    socket().is_some()
}

fn connect() -> Result<UnixStream, String> {
    let path = socket().ok_or("Knead is not running")?;
    UnixStream::connect(path).map_err(|error| format!("Knead did not answer: {error}"))
}

/// Ask Knead one thing, and return what it says.
pub fn ask(request: &Value) -> Result<Value, String> {
    let mut stream = connect()?;
    let failed = |error: std::io::Error| format!("Knead did not answer: {error}");
    stream
        .set_read_timeout(Some(Duration::from_secs(3)))
        .map_err(failed)?;
    writeln!(stream, "{request}").map_err(failed)?;
    let mut line = String::new();
    BufReader::new(stream)
        .read_line(&mut line)
        .map_err(failed)?;
    answer(&line)
}

fn answer(line: &str) -> Result<Value, String> {
    let reply: Value = serde_json::from_str(line).map_err(|error| error.to_string())?;
    if reply["ok"] == true {
        Ok(reply["data"].clone())
    } else {
        let why = reply["error"].as_str();
        Err(why.unwrap_or("Knead refused").to_string())
    }
}

/// Calls `changed` whenever Knead's look changes, until Knead goes away.
pub fn follow_look(changed: impl Fn() + Send + 'static) {
    if !is_knead() {
        return;
    }
    std::thread::spawn(move || {
        let Ok(mut stream) = connect() else { return };
        if writeln!(stream, "{}", json!({ "request": "subscribe" })).is_err() {
            return;
        }
        for line in BufReader::new(stream).lines() {
            let Ok(line) = line else { return };
            let event: Value = serde_json::from_str(&line).unwrap_or_default();
            if event["event"] == "settings" {
                changed();
            }
        }
    });
}

/// Use what was just saved. Knead has already noticed.
pub fn reload() -> Result<(), String> {
    if is_knead() {
        return Ok(());
    }
    match Command::new("hyprctl").arg("reload").status() {
        Ok(status) if status.success() => Ok(()),
        Ok(_) => Err("Saved, but Hyprland refused the reload.".into()),
        Err(_) => Err("Saved. hyprctl is not available here, so nothing was reloaded.".into()),
    }
}

pub fn save_preferences(prefs: &crate::prefs::Preferences) -> Result<(), String> {
    crate::prefs::save_to(prefs, &crate::config::config_dir(), is_knead())?;
    let _ = reload();
    Ok(())
}

fn look_file() -> PathBuf {
    std::env::var_os("KNEAD_LUA_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| crate::config::config_dir().join("knead"))
        .join("look.json")
}

/// Change Knead's own look file, which wins over `settings.json`. With
/// `only_known`, settings that are not in it already are left out.
pub fn save_look(values: &Map<String, Value>, only_known: bool) -> Result<(), String> {
    let path = look_file();
    let text = std::fs::read_to_string(&path).unwrap_or_else(|_| "{}".into());
    let mut all: Map<String, Value> =
        serde_json::from_str(&text).map_err(|error| format!("{}: {error}", path.display()))?;
    if !merge(&mut all, values, only_known) {
        return Ok(());
    }
    let text = serde_json::to_string_pretty(&all).map_err(|error| error.to_string())?;
    crate::config::atomic_write(&path, &text).map_err(|error| error.to_string())
}

/// Returns false if nothing changed.
fn merge(all: &mut Map<String, Value>, values: &Map<String, Value>, only_known: bool) -> bool {
    let mut changed = false;
    for (key, value) in values {
        if (only_known && !all.contains_key(key)) || all.get(key) == Some(value) {
            continue;
        }
        all.insert(key.clone(), value.clone());
        changed = true;
    }
    changed
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn answers_and_refusals_are_told_apart() {
        assert_eq!(answer(r#"{"ok":true,"data":[1]}"#), Ok(json!([1])));
        assert_eq!(answer(r#"{"ok":true}"#), Ok(Value::Null));
        assert_eq!(
            answer(r#"{"ok":false,"error":"the screen is locked"}"#),
            Err("the screen is locked".into())
        );
        assert!(answer("nonsense").is_err());
    }

    #[test]
    fn only_settings_the_look_file_has_are_replaced() {
        let object = |value: Value| value.as_object().cloned().unwrap();
        let mut all = object(json!({ "active_border": "a", "wallpaper": "w" }));
        let new = object(json!({ "active_border": "b", "gaps_in": 4 }));
        assert!(merge(&mut all, &new, true));
        assert_eq!(
            Value::from(all.clone()),
            json!({ "active_border": "b", "wallpaper": "w" })
        );
        assert!(!merge(&mut all, &new, true));
        assert!(merge(&mut all, &new, false));
        assert_eq!(all["gaps_in"], 4);
    }
}
