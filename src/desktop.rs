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

fn follow_at(path: &Path, changed: impl Fn() + Send + 'static) {
    let path = path.to_path_buf();
    std::thread::spawn(move || {
        let Ok(mut stream) = UnixStream::connect(&path) else {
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

/// Write the chosen theme into a Knead config directory's look file.
pub fn set_theme_in(dir: &Path, name: &str) -> Result<(), String> {
    let mut values = Map::new();
    values.insert("theme".into(), Value::String(name.into()));
    save_look_at(&dir.join("look.json"), &values, false)?;
    if is_knead() {
        let _ = reload();
    }
    Ok(())
}

fn read_look_at(path: &std::path::Path) -> Map<String, Value> {
    let text = std::fs::read_to_string(path).unwrap_or_else(|_| "{}".into());
    serde_json::from_str(&text).unwrap_or_default()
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

/// Change Knead's own look file, which wins over `settings.json`. With
/// `only_known`, settings that are not in it already are left out.
pub fn save_look(values: &Map<String, Value>, only_known: bool) -> Result<(), String> {
    save_look_at(&look_file(), values, only_known)
}

pub const BAR_POSITIONS: [&str; 4] = ["top", "bottom", "left", "right"];

/// Each switch in Settings and the look keys it hides. Knead treats the
/// four theme widget positions as breadd's widgets.
pub const BAR_ITEMS: [(&str, &str, &[&str]); 11] = [
    ("workspaces", "Workspaces", &["workspaces"]),
    ("search", "Search", &["search"]),
    ("media", "Media", &["media"]),
    ("clock", "Clock", &["clock"]),
    ("automations", "Automations", &["automations"]),
    ("system", "System stats", &["system"]),
    ("bluetooth", "Bluetooth", &["bluetooth"]),
    ("wifi", "Wi-Fi", &["wifi"]),
    ("battery", "Battery", &["battery"]),
    ("control", "Control panel", &["control"]),
    (
        "widgets",
        "Breadd's widgets",
        &[
            "right_of_workspaces",
            "left_of_clock",
            "right_of_clock",
            "left_of_stats",
        ],
    ),
];

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BarSettings {
    pub position: String,
    pub hidden: Vec<String>,
}

impl BarSettings {
    pub fn item_shown(&self, id: &str) -> bool {
        let Some(names) = bar_item_names(id) else {
            return true;
        };
        !names
            .iter()
            .any(|name| self.hidden.iter().any(|key| key == name))
    }
}

pub fn position_index(position: &str) -> usize {
    BAR_POSITIONS
        .iter()
        .position(|side| *side == position)
        .unwrap_or(0)
}

pub fn position_name(index: usize) -> &'static str {
    BAR_POSITIONS.get(index).copied().unwrap_or("top")
}

pub fn bar_item_names(id: &str) -> Option<&'static [&'static str]> {
    BAR_ITEMS
        .iter()
        .find(|(item, _, _)| *item == id)
        .map(|(_, _, names)| *names)
}

pub fn bar_settings_from(look: &Value) -> BarSettings {
    let position = look["bar_position"]
        .as_str()
        .filter(|side| BAR_POSITIONS.contains(side))
        .unwrap_or("top")
        .to_string();
    let hidden = look["bar_hidden"]
        .as_array()
        .map(|items| {
            items
                .iter()
                .filter_map(|item| item.as_str().map(str::to_string))
                .collect()
        })
        .unwrap_or_default();
    BarSettings { position, hidden }
}

/// The effective look, from Knead when it is running and from the file
/// otherwise. Reading the file keeps the page working before Knead answers.
/// The file fallback also keeps tests and offline checks independent of a
/// running desktop.
fn effective_look() -> Value {
    if is_knead() {
        if let Ok(data) = ask(&json!({ "request": "settings" })) {
            return data;
        }
    }
    Value::Object(read_look_at(&look_file()))
}

pub fn load_bar() -> BarSettings {
    bar_settings_from(&effective_look())
}

fn update_bar_position(values: &mut Map<String, Value>, position: &str) -> Result<(), String> {
    if !BAR_POSITIONS.contains(&position) {
        return Err(format!("Unknown bar position: {position}"));
    }
    values.insert("bar_position".into(), Value::String(position.to_string()));
    Ok(())
}

pub fn update_bar_item(hidden: &mut Vec<String>, id: &str, shown: bool) -> Result<(), String> {
    let names = bar_item_names(id).ok_or_else(|| format!("Unknown bar item: {id}"))?;
    if shown {
        hidden.retain(|key| !names.contains(&key.as_str()));
    } else {
        for name in names {
            if !hidden.iter().any(|key| key == name) {
                hidden.push((*name).to_string());
            }
        }
    }
    Ok(())
}

pub fn save_bar_position(position: &str) -> Result<(), String> {
    let mut values = Map::new();
    update_bar_position(&mut values, position)?;
    save_look(&values, false)?;
    let _ = reload();
    Ok(())
}

pub fn save_bar_item(id: &str, shown: bool) -> Result<(), String> {
    let path = look_file();
    let saved = read_look_at(&path);
    let mut hidden = if saved.contains_key("bar_hidden") {
        bar_settings_from(&Value::Object(saved)).hidden
    } else {
        load_bar().hidden
    };
    update_bar_item(&mut hidden, id, shown)?;
    let mut values = Map::new();
    values.insert("bar_hidden".into(), json!(hidden));
    save_look(&values, false)?;
    let _ = reload();
    Ok(())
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
    fn bar_settings_read_effective_position_and_hidden_items() {
        let bar = bar_settings_from(&json!({
            "bar_position": "left",
            "bar_hidden": ["clock", "shelf"]
        }));
        assert_eq!(bar.position, "left");
        assert!(!bar.item_shown("clock"));
        assert!(bar.item_shown("workspaces"));
        assert_eq!(position_index(&bar.position), 2);
        assert_eq!(position_name(3), "right");

        let defaults = bar_settings_from(&json!({ "bar_position": "sideways" }));
        assert_eq!(defaults.position, "top");
        assert_eq!(position_index("missing"), 0);
    }

    #[test]
    fn bar_items_keep_unknown_hidden_entries_and_group_widgets() {
        let mut hidden = vec!["shelf".to_string(), "clock".to_string()];
        update_bar_item(&mut hidden, "clock", true).unwrap();
        assert_eq!(hidden, vec!["shelf"]);

        update_bar_item(&mut hidden, "widgets", false).unwrap();
        assert_eq!(
            hidden,
            vec![
                "shelf",
                "right_of_workspaces",
                "left_of_clock",
                "right_of_clock",
                "left_of_stats"
            ]
        );
        let bar = BarSettings {
            position: "top".into(),
            hidden: hidden.clone(),
        };
        assert!(!bar.item_shown("widgets"));

        update_bar_item(&mut hidden, "widgets", true).unwrap();
        assert_eq!(hidden, vec!["shelf"]);
        assert!(update_bar_item(&mut hidden, "nope", false).is_err());
    }

    #[test]
    fn bar_position_must_be_one_of_the_four_sides() {
        let mut values = Map::new();
        assert!(update_bar_position(&mut values, "bottom").is_ok());
        assert_eq!(values["bar_position"], "bottom");
        assert!(update_bar_position(&mut values, "middle").is_err());
    }

    #[test]
    fn saving_look_keeps_other_fields_intact() {
        let dir = std::env::temp_dir().join(format!(
            "bos-settings-look-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("look.json");
        std::fs::write(&path, r##"{"theme": "paper", "bar_color": "#abcdef"}"##).unwrap();
        let mut values = Map::new();
        values.insert("bar_position".into(), json!("right"));
        save_look_at(&path, &values, false).unwrap();
        values.clear();
        values.insert("bar_hidden".into(), json!(["clock"]));
        save_look_at(&path, &values, false).unwrap();
        let saved = read_look_at(&path);
        assert_eq!(
            Value::Object(saved),
            json!({
                "theme": "paper",
                "bar_color": "#abcdef",
                "bar_position": "right",
                "bar_hidden": ["clock"]
            })
        );
        std::fs::remove_dir_all(&dir).unwrap();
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
        set_theme_in(&dir, "new").unwrap();
        let after: Value = serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
        assert_eq!(after["theme"], "new");
        assert_eq!(after["gaps_in"], 6);
        assert_eq!(after["parts"]["bar"], "/tmp/b.json");
        set_theme_in(&dir, "").unwrap();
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
