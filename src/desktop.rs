//! Which desktop is running, and how to talk to it. Knead answers on a socket
//! and notices saved files by itself. Hyprland is told through hyprctl.

use std::io::{BufRead, BufReader, Write};
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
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

/// Calls `changed` whenever Knead's look or themes change, until Knead goes away.
pub fn follow_look(changed: impl Fn() + Send + 'static) {
    let Some(path) = socket() else { return };
    follow_at(&path, changed);
}

fn follow_at(path: &std::path::Path, changed: impl Fn() + Send + 'static) {
    let path = path.to_path_buf();
    std::thread::spawn(move || {
        let Ok(mut stream) = UnixStream::connect(path) else {
            return;
        };
        if writeln!(stream, "{}", json!({ "request": "subscribe" })).is_err() {
            return;
        }
        for line in BufReader::new(stream).lines() {
            let Ok(line) = line else { return };
            let event: Value = serde_json::from_str(&line).unwrap_or_default();
            if matches!(event["event"].as_str(), Some("settings" | "themes")) {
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

pub fn knead_dir() -> PathBuf {
    std::env::var_os("KNEAD_LUA_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| crate::config::config_dir().join("knead"))
}

fn look_file() -> PathBuf {
    knead_dir().join("look.json")
}

/// Change Knead's own look file, which wins over `settings.json`. With
/// `only_known`, settings that are not in it already are left out.
pub fn save_look(values: &Map<String, Value>, only_known: bool) -> Result<(), String> {
    save_look_at(&look_file(), values, only_known)
}

fn save_look_at(
    path: &std::path::Path,
    values: &Map<String, Value>,
    only_known: bool,
) -> Result<(), String> {
    let text = std::fs::read_to_string(path).unwrap_or_else(|_| "{}".into());
    let mut all: Map<String, Value> =
        serde_json::from_str(&text).map_err(|error| format!("{}: {error}", path.display()))?;
    if !merge(&mut all, values, only_known) {
        return Ok(());
    }
    let text = serde_json::to_string_pretty(&all).map_err(|error| error.to_string())?;
    crate::config::atomic_write(path, &text).map_err(|error| error.to_string())
}

/// Choose a Knead theme in `look.json`, keeping every other key. An empty
/// name means no theme.
/// Write the chosen theme into a Knead config directory's look file.
pub fn set_theme_in(dir: &Path, name: &str) -> Result<(), String> {
    let mut values = Map::new();
    values.insert("theme".into(), Value::String(name.into()));
    save_look_at(&dir.join("look.json"), &values, false)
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

    #[test]
    fn choosing_a_theme_keeps_the_rest_of_the_look_file() {
        let dir = std::env::temp_dir().join(format!("bset-208-look-{}", std::process::id()));
        let path = dir.join("look.json");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(
            &path,
            r##"{"theme":"old","gaps_in":6,"parts":{"bar":"/tmp/b.json"}}"##,
        )
        .unwrap();
        let mut values = Map::new();
        values.insert("theme".into(), json!("new"));
        save_look_at(&path, &values, false).unwrap();
        let after: Value = serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
        assert_eq!(after["theme"], "new");
        assert_eq!(after["gaps_in"], 6);
        assert_eq!(after["parts"]["bar"], "/tmp/b.json");
        values.insert("theme".into(), json!(""));
        save_look_at(&path, &values, false).unwrap();
        let after: Value = serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
        assert_eq!(after["theme"], "");
        assert_eq!(after["gaps_in"], 6);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn follow_look_reacts_to_settings_and_theme_events() {
        use std::io::BufRead;
        let dir = std::env::temp_dir().join(format!("bset-208-follow-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("knead.sock");
        let listener = std::os::unix::net::UnixListener::bind(&path).unwrap();
        let (seen, changes) = std::sync::mpsc::channel();
        follow_at(&path, move || {
            let _ = seen.send(());
        });
        let (mut server, _) = listener.accept().unwrap();
        let mut request = String::new();
        std::io::BufReader::new(server.try_clone().unwrap())
            .read_line(&mut request)
            .unwrap();
        assert_eq!(request.trim(), r#"{"request":"subscribe"}"#);
        use std::io::Write;
        writeln!(server, r#"{{"event":"unrelated"}}"#).unwrap();
        writeln!(server, r#"{{"event":"themes"}}"#).unwrap();
        writeln!(server, r#"{{"event":"settings"}}"#).unwrap();
        server.flush().unwrap();
        changes.recv_timeout(Duration::from_secs(2)).unwrap();
        changes.recv_timeout(Duration::from_secs(2)).unwrap();
        assert!(changes.recv_timeout(Duration::from_millis(100)).is_err());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
