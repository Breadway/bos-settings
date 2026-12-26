//! Read and edit both shipped flat shortcuts and named-layout configurations.
use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::sync::Mutex;

use serde_json::{json, Value};

use crate::pagedata::{button, group, row, Block, Row};

static QUERY: Mutex<String> = Mutex::new(String::new());
static CATEGORY: Mutex<String> = Mutex::new(String::new());
static CONFLICT: Mutex<Option<Conflict>> = Mutex::new(None);
// Bind signatures whose Options disclosure is expanded. Collapsed is the
// default, matching the shipping app's closed <details> per bind.
static OPTIONS_OPEN: Mutex<Vec<String>> = Mutex::new(Vec::new());

fn options_open(id: &str) -> bool {
    OPTIONS_OPEN.lock().unwrap().iter().any(|open| open == id)
}

fn toggle_options(id: &str) -> bool {
    let mut open = OPTIONS_OPEN.lock().unwrap();
    if let Some(position) = open.iter().position(|entry| entry == id) {
        open.remove(position);
        false
    } else {
        open.push(id.to_string());
        true
    }
}
const ACTION_NAMES: &[&str] = &[
    "exec",
    "close",
    "fullscreen",
    "float",
    "pseudo",
    "resize",
    "focus",
    "focus_last",
    "move",
    "move_dir",
    "resize_dir",
    "drag",
    "layout",
    "exit",
];

#[derive(Clone)]
struct Conflict {
    target: String,
    other: String,
    key: String,
    mods: Vec<String>,
    label: String,
}

fn path() -> std::path::PathBuf {
    crate::config::config_dir().join("hypr/binds.json")
}

fn load() -> Result<Value, String> {
    let text = std::fs::read_to_string(path()).map_err(|error| error.to_string())?;
    let root: Value = serde_json::from_str(&text).map_err(|error| error.to_string())?;
    if root.get("bindings").is_some_and(Value::is_array) || multi(&root) {
        Ok(root)
    } else {
        Err("Unrecognized binds.json schema".into())
    }
}

fn multi(root: &Value) -> bool {
    root.get("bindings").is_none()
        && ["layouts", "globals", "common"]
            .iter()
            .any(|key| root.get(key).is_some())
}

fn layouts(root: &Value) -> Vec<String> {
    root.get("layouts")
        .and_then(Value::as_object)
        .map(|items| items.keys().cloned().collect())
        .unwrap_or_default()
}

fn groups(root: &Value) -> Vec<(String, String)> {
    if !multi(root) {
        return vec![("/bindings".into(), "Shortcuts".into())];
    }
    let mut groups = vec![
        ("/globals".into(), "Media and function keys".into()),
        ("/common".into(), "In every layout".into()),
    ];
    groups.extend(
        layouts(root)
            .into_iter()
            .map(|name| (layout_path(&name), format!("Layout: {name}"))),
    );
    groups
}

fn layout_path(name: &str) -> String {
    format!("/layouts/{}", name.replace('~', "~0").replace('/', "~1"))
}

fn label(bind: &Value) -> &str {
    bind.get("label")
        .and_then(Value::as_str)
        .or_else(|| bind.get("action").and_then(Value::as_str))
        .unwrap_or("Shortcut")
}

// Display names for Hyprland bind tokens, ported from
// frontend/src/lib/keyDisplay.ts. Stored combos keep the exact tokens;
// only the chip labels use this table.
const KEY_LABELS: &[(&str, &str)] = &[
    ("SUPER", "Super"),
    ("CTRL", "Ctrl"),
    ("ALT", "Alt"),
    ("SHIFT", "Shift"),
    ("comma", ","),
    ("slash", "/"),
    ("period", "."),
    ("semicolon", ";"),
    ("apostrophe", "'"),
    ("bracketleft", "["),
    ("bracketright", "]"),
    ("minus", "-"),
    ("equal", "="),
    ("grave", "`"),
    ("backslash", "\\"),
    ("plus", "+"),
    ("RETURN", "Enter"),
    ("SPACE", "Space"),
    ("ESCAPE", "Esc"),
    ("TAB", "Tab"),
    ("BACKSPACE", "Backspace"),
    ("DELETE", "Delete"),
    ("left", "Left"),
    ("right", "Right"),
    ("up", "Up"),
    ("down", "Down"),
    ("mouse:272", "Left click"),
    ("mouse:273", "Right click"),
    ("mouse_down", "Scroll down"),
    ("mouse_up", "Scroll up"),
    ("XF86AudioRaiseVolume", "Vol +"),
    ("XF86AudioLowerVolume", "Vol -"),
    ("XF86AudioMute", "Mute"),
    ("XF86AudioMicMute", "Mic mute"),
    ("XF86MonBrightnessUp", "Bright +"),
    ("XF86MonBrightnessDown", "Bright -"),
    ("XF86AudioNext", "Next"),
    ("XF86AudioPrev", "Prev"),
    ("XF86AudioPlay", "Play"),
    ("XF86Calculator", "Calculator"),
    ("Print", "Print"),
];

fn key_label(token: &str) -> String {
    let trimmed = token.trim();
    if trimmed.is_empty() {
        return String::new();
    }
    if let Some((_, label)) = KEY_LABELS.iter().find(|(key, _)| *key == trimmed) {
        return (*label).to_string();
    }
    let lowered = trimmed.to_ascii_lowercase();
    KEY_LABELS
        .iter()
        .find(|(key, _)| key.to_ascii_lowercase() == lowered)
        .map(|(_, label)| (*label).to_string())
        .unwrap_or_else(|| trimmed.to_string())
}

/// The chip labels for a combination: one per modifier plus the key, in
/// stored order. A combo without a key shows only its modifiers.
fn combo_labels(mods: &[String], key: &str) -> Vec<String> {
    mods.iter()
        .map(|token| key_label(token))
        .chain(std::iter::once(key_label(key)))
        .filter(|label| !label.is_empty())
        .collect()
}

fn combo_text(mods: &[String], key: &str) -> String {
    combo_labels(mods, key).join(" + ")
}

fn signature(bind: &Value, path: &str, position: usize) -> String {
    let mut hash = DefaultHasher::new();
    bind.to_string().hash(&mut hash);
    format!("{path}/{position}@{}", hash.finish())
}

fn pointer<'a>(root: &Value, id: &'a str) -> Result<&'a str, String> {
    let (pointer, _) = id.rsplit_once('@').ok_or("Invalid shortcut reference")?;
    let (list, index) = pointer
        .rsplit_once('/')
        .ok_or("Invalid shortcut reference")?;
    let position = index
        .parse::<usize>()
        .map_err(|_| "Invalid shortcut reference")?;
    let bind = root
        .pointer(pointer)
        .ok_or("The shortcut changed. Review it again.")?;
    if signature(bind, list, position) != id {
        return Err("The shortcut changed. Review it again.".into());
    }
    Ok(pointer)
}

fn parse_mods(raw: &str) -> Result<Vec<String>, String> {
    let mut mods = Vec::new();
    for part in raw
        .split(|ch: char| ch.is_whitespace() || ch == ',' || ch == '+')
        .filter(|part| !part.is_empty())
    {
        let part = part.to_ascii_uppercase();
        if ![
            "SUPER", "SHIFT", "CTRL", "ALT", "CONTROL", "META", "MOD2", "MOD3", "MOD5",
        ]
        .contains(&part.as_str())
        {
            return Err(format!("Unknown modifier: {part}"));
        }
        if !mods.contains(&part) {
            mods.push(part);
        }
    }
    Ok(mods)
}

fn mod_list(value: Option<&Value>) -> Vec<String> {
    value
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .map(String::from)
        .collect()
}

fn combo_mods(mut mods: Vec<String>) -> Vec<String> {
    for modifier in &mut mods {
        *modifier = match modifier.to_ascii_uppercase().as_str() {
            "META" => "SUPER".into(),
            "CONTROL" => "CTRL".into(),
            name => name.into(),
        };
    }
    mods.sort();
    mods.dedup();
    mods
}

fn combo(root: &Value, id: &str, key: &str, mods: &[String]) -> Option<(String, String)> {
    let formats = combo_mods(mods.to_vec());
    let list = id.rsplit_once('/').map(|(list, _)| list)?;
    let active = root
        .get("active_layout")
        .and_then(Value::as_str)
        .map(layout_path);
    let default = mod_list(root.get("default_mods"));
    for (scope, _) in groups(root) {
        if scope.starts_with("/layouts/")
            && scope != list
            && (list.starts_with("/layouts/") || active.as_deref() != Some(&scope))
        {
            continue;
        }
        for (index, bind) in root
            .pointer(&scope)
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .enumerate()
        {
            let other = signature(bind, &scope, index);
            if other == id
                || !bind
                    .get("key")
                    .and_then(Value::as_str)
                    .is_some_and(|found| found.eq_ignore_ascii_case(key))
            {
                continue;
            }
            let existing_mods = if bind.get("mods").is_some() {
                mod_list(bind.get("mods"))
            } else {
                default.clone()
            };
            if combo_mods(existing_mods) == formats {
                return Some((other, label(bind).into()));
            }
        }
    }
    None
}

/// The pending-confirmation record for a combo that is already taken, if
/// any. Detection only: it borrows the root, so finding a conflict can
/// never overwrite the original binding. The caller parks this in CONFLICT
/// and writes nothing until the user confirms the replacement.
fn conflict_for(root: &Value, id: &str, key: &str, mods: &[String]) -> Option<Conflict> {
    combo(root, id, key, mods).map(|(other, label)| Conflict {
        target: id.into(),
        other,
        label,
        key: key.into(),
        mods: mods.to_vec(),
    })
}

fn apply_combo(root: &mut Value, id: &str, key: &str, mods: Vec<String>) -> Result<(), String> {
    let pointer = pointer(root, id)?;
    let bind = root
        .pointer_mut(pointer)
        .and_then(Value::as_object_mut)
        .ok_or("Invalid shortcut")?;
    bind.insert("key".into(), json!(key));
    bind.insert("mods".into(), json!(mods));
    Ok(())
}

fn remove(root: &mut Value, pointer: &str) -> Result<(), String> {
    let (list, index) = pointer.rsplit_once('/').ok_or("Invalid shortcut")?;
    let position = index.parse::<usize>().map_err(|_| "Invalid shortcut")?;
    let rows = root
        .pointer_mut(list)
        .and_then(Value::as_array_mut)
        .ok_or("Shortcut list changed")?;
    if position >= rows.len() {
        return Err("Shortcut list changed".into());
    }
    rows.remove(position);
    Ok(())
}

pub fn action(id: &str, action: &str) -> Result<(), String> {
    if let Some(signature) = id.strip_prefix("shortcut-options:") {
        if action == "action" {
            toggle_options(signature);
        }
        return Ok(());
    }
    if id == "shortcut-search" {
        if let Some(text) = action.strip_prefix("input:") {
            *QUERY.lock().unwrap() = text.to_lowercase();
        }
        return Ok(());
    }
    let mut root = load()?;
    if id == "shortcut-category" {
        if let Some(index) = index(action) {
            *CATEGORY.lock().unwrap() =
                filter_groups().get(index).cloned().ok_or("Invalid group")?;
        }
        return Ok(());
    }
    if (id == "shortcut-cancel-conflict" && action == "action")
        || (id == "shortcut-replace" && action == "action2")
    {
        *CONFLICT.lock().unwrap() = None;
        return Ok(());
    }
    if id == "shortcut-replace" && matches!(action, "confirmed" | "action") {
        let conflict = CONFLICT
            .lock()
            .unwrap()
            .take()
            .ok_or("The conflict is no longer pending")?;
        let other = pointer(&root, &conflict.other)?.to_string();
        if combo(&root, &conflict.target, &conflict.key, &conflict.mods).map(|(id, _)| id)
            != Some(conflict.other)
        {
            return Err("The conflicting shortcut changed. Try again.".into());
        }
        apply_combo(&mut root, &conflict.target, &conflict.key, conflict.mods)?;
        remove(&mut root, &other)?;
    } else if id == "shortcut-default" {
        if let Some(picked) = index(action) {
            let current = mod_list(root.get("default_mods")).join(", ");
            let token = main_mod_options(&current)
                .get(picked)
                .cloned()
                .ok_or("Choose a main modifier key")?;
            root["default_mods"] = json!(parse_mods(&token)?);
        } else if let Some(text) = action.strip_prefix("input:") {
            root["default_mods"] = json!(parse_mods(text)?);
        } else {
            return Ok(());
        }
    } else if id == "shortcut-active" && multi(&root) {
        let name = index(action)
            .and_then(|index| layouts(&root).get(index).cloned())
            .ok_or("Invalid layout")?;
        root["active_layout"] = json!(name);
    } else if id == "shortcut-layout-add" && multi(&root) {
        let name = action
            .strip_prefix("input:")
            .ok_or("Enter a layout name")?
            .trim();
        if name.is_empty() || layouts(&root).iter().any(|existing| existing == name) {
            return Err("Choose a unique layout name".into());
        }
        if root.get("layouts").is_none() {
            root["layouts"] = json!({});
        }
        root.get_mut("layouts")
            .and_then(Value::as_object_mut)
            .ok_or("Invalid layouts")?
            .insert(name.into(), json!([]));
        if root["active_layout"]
            .as_str()
            .unwrap_or_default()
            .is_empty()
        {
            root["active_layout"] = json!(name);
        }
    } else if let Some(name) = id
        .strip_prefix("shortcut-layout-remove:")
        .filter(|_| action == "confirmed" && multi(&root))
    {
        root.get_mut("layouts")
            .and_then(Value::as_object_mut)
            .ok_or("Invalid layouts")?
            .remove(name);
        if root["active_layout"].as_str() == Some(name) {
            root["active_layout"] = json!(layouts(&root).first().cloned().unwrap_or_default());
        }
    } else if let Some(list) = id.strip_prefix("shortcut-add:") {
        if !groups(&root).iter().any(|(path, _)| path == list) {
            return Err("Unknown shortcut list".into());
        }
        if action == "action" {
            if root.pointer(list).is_none() {
                root[&list[1..]] = json!([]);
            }
            root.pointer_mut(list)
                .and_then(Value::as_array_mut)
                .ok_or("Invalid shortcut list")?
                .push(json!({ "action": "exec" }));
        } else {
            let text = action
                .strip_prefix("input:")
                .ok_or("Enter Label | KEY | command")?;
            let mut fields = text.splitn(3, '|').map(str::trim);
            let name = fields
                .next()
                .filter(|name| !name.is_empty())
                .ok_or("Enter a label")?;
            let keys = fields.next().ok_or("Enter a key or combination")?;
            let command = fields
                .next()
                .filter(|command| !command.is_empty())
                .ok_or("Enter a command")?;
            let (key, mods) = parse_keys(keys)?;
            let new_id = format!("{list}/new");
            if let Some((_, label)) = combo(&root, &new_id, key, &mods) {
                return Err(format!("That key combination is already used by {label}."));
            }
            if root.pointer(list).is_none() {
                root[&list[1..]] = json!([]);
            }
            root.pointer_mut(list)
                .and_then(Value::as_array_mut)
                .ok_or("Invalid shortcut list")?
                .push(json!({ "action":"exec", "label":name, "key":key, "mods":mods, "category":"apps", "command":command }));
        }
    } else if let Some(signature) = id
        .strip_prefix("shortcut-key:")
        .filter(|_| action == "confirmed")
    {
        // The chip row carries the Remove confirmation (the shipping app
        // puts Remove on the bind's top row), so a confirmed removal
        // arrives on the shortcut-key id rather than a separate row.
        let reference = pointer(&root, signature)?;
        remove(&mut root, reference)?;
    } else if let Some(id) = id.strip_prefix("shortcut-key:") {
        let captured = action.strip_prefix("capture:");
        let raw = captured
            .or_else(|| action.strip_prefix("input:"))
            .ok_or("Enter a key")?;
        let (key, mods) = parse_keys(raw)?;
        let shift = mods.iter().any(|item| item == "SHIFT");
        let mapped = captured
            .map(|_| captured_key_name(key, shift))
            .transpose()?;
        let key = mapped.as_deref().unwrap_or(key);
        let reference = pointer(&root, id)?;
        let bind = root.pointer(reference).unwrap();
        let explicit = captured.is_some() || raw.split_whitespace().count() > 1;
        let mods = if explicit {
            mods
        } else if bind.get("mods").is_some() {
            mod_list(bind.get("mods"))
        } else {
            mod_list(root.get("default_mods"))
        };
        if let Some(conflict) = conflict_for(&root, id, key, &mods) {
            *CONFLICT.lock().unwrap() = Some(conflict);
            return Ok(());
        }
        if explicit {
            apply_combo(&mut root, id, key, mods)?;
        } else {
            root.pointer_mut(reference)
                .and_then(Value::as_object_mut)
                .ok_or("Invalid shortcut")?
                .insert("key".into(), json!(key));
        }
    } else if let Some(id) = id.strip_prefix("shortcut-mods:") {
        let reference = pointer(&root, id)?;
        let raw = action.strip_prefix("input:").ok_or("Enter modifiers")?;
        let bind = root.pointer(reference).unwrap();
        let modifiers = if raw.eq_ignore_ascii_case("default") {
            mod_list(root.get("default_mods"))
        } else {
            parse_mods(raw)?
        };
        if let Some(key) = bind.get("key").and_then(Value::as_str) {
            if let Some(conflict) = conflict_for(&root, id, key, &modifiers) {
                *CONFLICT.lock().unwrap() = Some(conflict);
                return Ok(());
            }
        }
        let bind = root
            .pointer_mut(reference)
            .and_then(Value::as_object_mut)
            .ok_or("Invalid shortcut")?;
        if raw.eq_ignore_ascii_case("default") {
            bind.remove("mods");
        } else {
            bind.insert("mods".into(), json!(modifiers));
        }
    } else if let Some(id) = id.strip_prefix("shortcut-type:") {
        let reference = pointer(&root, id)?;
        let name = index(action)
            .and_then(|index| ACTION_NAMES.get(index))
            .ok_or("Choose an action, or edit the raw action for a custom type")?;
        root.pointer_mut(reference)
            .and_then(Value::as_object_mut)
            .ok_or("Invalid shortcut")?
            .insert("action".into(), json!(name));
    } else if let Some((field, id)) = id
        .strip_prefix("shortcut-field:")
        .and_then(|id| id.split_once(':'))
    {
        let reference = pointer(&root, id)?;
        let text = action
            .strip_prefix("input:")
            .ok_or("Enter an action option")?
            .trim();
        let value = match field {
            "command" | "direction" | "layout" => json!(text),
            "workspace" | "x" | "y" => serde_json::from_str::<Value>(text)
                .ok()
                .filter(|value| value.is_number() || value.is_string())
                .unwrap_or_else(|| json!(text)),
            _ => return Err("This action option is not editable here".into()),
        };
        root.pointer_mut(reference)
            .and_then(Value::as_object_mut)
            .ok_or("Invalid shortcut")?
            .insert(field.into(), value);
    } else if let Some(id) = id.strip_prefix("shortcut-action:") {
        let reference = pointer(&root, id)?;
        let raw = action
            .strip_prefix("input:")
            .ok_or("Enter shortcut action JSON")?;
        let mut replacement = serde_json::from_str::<serde_json::Map<String, Value>>(raw)
            .map_err(|error| error.to_string())?;
        if !replacement
            .get("action")
            .and_then(Value::as_str)
            .is_some_and(|action| !action.is_empty())
        {
            return Err("An action name is required".into());
        }
        if replacement.contains_key("key") || replacement.contains_key("mods") {
            return Err("Edit keys and modifiers separately".into());
        }
        let bind = root
            .pointer_mut(reference)
            .and_then(Value::as_object_mut)
            .ok_or("Invalid shortcut")?;
        for key in ["key", "mods"] {
            if let Some(value) = bind.get(key) {
                replacement.insert(key.into(), value.clone());
            }
        }
        *bind = replacement;
    } else if let Some(id) = id
        .strip_prefix("shortcut-remove:")
        .filter(|_| action == "confirmed")
    {
        let reference = pointer(&root, id)?;
        remove(&mut root, reference)?;
    } else {
        return Ok(());
    }

    let text = serde_json::to_string_pretty(&root).map_err(|error| error.to_string())?;
    crate::config::atomic_write(&path(), &text).map_err(|error| error.to_string())?;
    *CONFLICT.lock().unwrap() = None;
    crate::util::hypr_reload();
    Ok(())
}

/// The base character a shifted symbol came from on a US layout, matching
/// the Svelte capture mapping: Shift+! binds SHIFT+1, never a literal "!".
/// Only applied when Shift was part of the captured combination.
fn shifted_base(ch: char) -> char {
    match ch {
        '!' => '1',
        '@' => '2',
        '#' => '3',
        '$' => '4',
        '%' => '5',
        '^' => '6',
        '&' => '7',
        '*' => '8',
        '(' => '9',
        ')' => '0',
        '_' => '-',
        '+' => '=',
        '{' => '[',
        '}' => ']',
        '|' => '\\',
        ':' => ';',
        '"' => '\'',
        '?' => '/',
        '~' => '`',
        other => other,
    }
}

/// Turn a captured key (already layout-produced by the toolkit, so a
/// Dvorak or AZERTY press arrives as the character it produces) into the
/// Hyprland keysym name, mirroring the Svelte capture translation.
fn captured_key_name(key: &str, shift: bool) -> Result<String, String> {
    let Some(first) = key.chars().next() else {
        return Err("No key was captured".into());
    };
    if matches!(first, '\u{f704}'..='\u{f71b}') {
        return Ok(format!("F{}", u32::from(first) - 0xf703));
    }
    let ch = if shift && key.chars().count() == 1 {
        shifted_base(first)
    } else {
        first
    };
    let name = match ch {
        _ if key == "Return" => "Return",
        _ if key == "Tab" => "Tab",
        _ if key == "Escape" => "Escape",
        _ if key == "BackSpace" => "BackSpace",
        _ if key == "Delete" => "Delete",
        _ if key == "Space" => "Space",
        '\u{f700}' => "Up",
        '\u{f701}' => "Down",
        '\u{f702}' => "Left",
        '\u{f703}' => "Right",
        '\u{f727}' => "Insert",
        '\u{f729}' => "Home",
        '\u{f72b}' => "End",
        '\u{f72c}' => "Page_Up",
        '\u{f72d}' => "Page_Down",
        '\u{f72e}' | '\u{f731}' => "Print",
        '-' => "minus",
        '=' => "equal",
        ',' => "comma",
        '.' => "period",
        '/' => "slash",
        '\\' => "backslash",
        '[' => "bracketleft",
        ']' => "bracketright",
        ';' => "semicolon",
        '\'' => "apostrophe",
        '`' => "grave",
        '<' => "less",
        '>' => "greater",
        _ if key.chars().count() == 1 && ch.is_ascii_alphanumeric() => {
            return Ok(ch.to_ascii_uppercase().to_string())
        }
        _ if key.chars().count() == 1 && !ch.is_control() => {
            // Accented letters and other symbols: xkb understands Uxxxx
            // names, the same fallback the Svelte capture uses.
            return Ok(format!("U{:04X}", u32::from(ch)));
        }
        _ => {
            return Err(
                "This key could not be captured. Enter its Hyprland key name instead.".into(),
            )
        }
    };
    Ok(name.into())
}

fn parse_keys(raw: &str) -> Result<(&str, Vec<String>), String> {
    let split = raw.trim_end().rfind(char::is_whitespace);
    let (raw_mods, key) = split
        .map(|pos| raw.trim_end().split_at(pos))
        .unwrap_or(("", raw));
    let key = key.trim();
    if key.is_empty() || key.chars().any(char::is_control) {
        return Err("Enter a key name, like RETURN or bracketright".into());
    }
    Ok((key, parse_mods(raw_mods)?))
}

fn index(action: &str) -> Option<usize> {
    action.strip_prefix("seg:")?.parse().ok()
}

fn action_options(bind: &Value, id: &str) -> Vec<Row> {
    let action = bind
        .get("action")
        .and_then(Value::as_str)
        .unwrap_or_default();
    let mut choices: Vec<String> = ACTION_NAMES.iter().map(|name| (*name).into()).collect();
    let selected = choices
        .iter()
        .position(|name| name == action)
        .unwrap_or_else(|| {
            choices.push(action.into());
            choices.len() - 1
        });
    let mut rows = vec![Row {
        kind: "choice".into(),
        selected: selected as i32,
        options: choices,
        ..button(&format!("shortcut-type:{id}"), "Action", "")
    }];
    let fields: &[(&str, &str)] = match action {
        "exec" => &[("command", "Command")],
        "move_dir" | "resize_dir" => &[("direction", "Direction")],
        "focus" | "move" => &[("workspace", "Workspace")],
        "resize" => &[("x", "Horizontal change"), ("y", "Vertical change")],
        "layout" => &[("layout", "Window layout")],
        _ => &[],
    };
    for (field, label) in fields {
        rows.push(Row {
            kind: "input".into(),
            value: bind
                .get(field)
                .map(|value| {
                    value
                        .as_str()
                        .map(String::from)
                        .unwrap_or_else(|| value.to_string())
                })
                .unwrap_or_default(),
            ..button(&format!("shortcut-field:{field}:{id}"), label, "Save")
        });
    }
    rows
}

/// The Find a shortcut group filter, matching the shipping app's
/// groupOf: media commands first, then exec binds, then everything else.
/// The empty first entry is the all-groups choice.
fn filter_groups() -> Vec<String> {
    vec![
        String::new(),
        "Applications".into(),
        "Windows".into(),
        "Media".into(),
    ]
}

fn group_of(bind: &Value) -> &'static str {
    let command = bind.get("command").and_then(Value::as_str).unwrap_or("");
    if ["wpctl", "playerctl", "brightnessctl"]
        .iter()
        .any(|tool| command.contains(tool))
    {
        "Media"
    } else if bind.get("action").and_then(Value::as_str) == Some("exec") {
        "Applications"
    } else {
        "Windows"
    }
}

/// The main modifier choices, matching the shipping SelectField: the
/// configured value first, then the fixed alternatives, deduplicated.
fn main_mod_options(current: &str) -> Vec<String> {
    let mut options: Vec<String> = Vec::new();
    for token in [current, "SUPER", "ALT", "CTRL", "SUPER, SHIFT"] {
        if !token.is_empty() && !options.iter().any(|option| option == token) {
            options.push(token.to_string());
        }
    }
    options
}

fn main_mod_labels(options: &[String]) -> Vec<String> {
    options
        .iter()
        .map(|token| match token.as_str() {
            "SUPER" => "Super".to_string(),
            "ALT" => "Alt".to_string(),
            "CTRL" => "Ctrl".to_string(),
            "SUPER, SHIFT" => "Super + Shift".to_string(),
            other => other.to_string(),
        })
        .collect()
}

#[cfg(test)]
#[test]
fn conflict_scope_keeps_distinct_named_layouts_and_honors_explicit_no_modifiers() {
    let root = json!({
        "active_layout":"us", "default_mods":["SUPER"],
        "globals":[{"key":"F1", "mods":[], "action":"exec"}],
        "common":[{"key":"A", "action":"exec"}],
        "layouts":{"us":[{"key":"M", "action":"exec"}],"gb":[{"key":"M", "action":"exec"}]}
    });
    let us = signature(&root["layouts"]["us"][0], "/layouts/us", 0);
    assert!(combo(&root, &us, "M", &["SUPER".into()]).is_none());
    assert!(combo(&root, &us, "A", &["SUPER".into()]).is_some());
    assert!(combo(&root, &us, "F1", &[]).is_some());
    assert!(combo(&root, &us, "F1", &["SUPER".into()]).is_none());
    assert_eq!(pointer(&root, &us).unwrap(), "/layouts/us/0");
    let mut changed = root.clone();
    changed["layouts"]["us"][0]["key"] = json!("X");
    assert!(pointer(&changed, &us).is_err());
}

#[test]
fn capture_maps_produced_characters_shifted_symbols_and_unicode() {
    // Non-QWERTY layouts: capture receives the produced character, so the
    // physical position never leaks into the bind (Dvorak o, AZERTY a).
    assert_eq!(captured_key_name("o", false).unwrap(), "O");
    assert_eq!(captured_key_name("a", false).unwrap(), "A");
    assert_eq!(captured_key_name("B", true).unwrap(), "B");
    // Shifted symbols bind the base key, with SHIFT carried by the mods.
    assert_eq!(captured_key_name("!", true).unwrap(), "1");
    assert_eq!(captured_key_name("?", true).unwrap(), "slash");
    assert_eq!(captured_key_name("_", true).unwrap(), "minus");
    assert_eq!(captured_key_name("{", true).unwrap(), "bracketleft");
    assert_eq!(captured_key_name("<", true).unwrap(), "less");
    // Without shift, an unshifted symbol keeps its own keysym.
    assert_eq!(captured_key_name(";", false).unwrap(), "semicolon");
    // Accented letters fall back to Uxxxx names.
    assert_eq!(captured_key_name("\u{00e9}", false).unwrap(), "U00E9");
    // Function keys arrive as private-use characters from the toolkit.
    assert_eq!(captured_key_name("\u{f708}", false).unwrap(), "F5");
    assert!(captured_key_name("", false).is_err());
}

#[test]
fn combo_labels_match_the_svelte_key_display_table() {
    assert_eq!(
        combo_labels(&["SUPER".into()], "B"),
        vec!["Super".to_string(), "B".to_string()]
    );
    assert_eq!(
        combo_labels(&["CTRL".into(), "SHIFT".into()], "comma"),
        vec!["Ctrl".to_string(), "Shift".to_string(), ",".to_string()]
    );
    // Casing disagreements between capture and stored binds resolve to the
    // same display label, and an empty key shows only the modifiers.
    assert_eq!(combo_labels(&[], "return"), vec!["Enter".to_string()]);
    assert_eq!(
        combo_labels(&["SUPER".into()], ""),
        vec!["Super".to_string()]
    );
    assert_eq!(
        combo_labels(&[], "XF86AudioRaiseVolume"),
        vec!["Vol +".to_string()]
    );
    assert_eq!(
        combo_labels(&[], "mouse:272"),
        vec!["Left click".to_string()]
    );
    assert!(combo_labels(&[], "").is_empty());
}

#[test]
fn group_of_matches_the_svelte_find_filter() {
    assert_eq!(
        group_of(
            &json!({"action": "exec", "command": "wpctl set-volume @DEFAULT_AUDIO_SINK@ 5%+"})
        ),
        "Media"
    );
    assert_eq!(
        group_of(&json!({"action": "exec", "command": "brightnessctl s 5%+"})),
        "Media"
    );
    assert_eq!(
        group_of(&json!({"action": "exec", "command": "kitty"})),
        "Applications"
    );
    assert_eq!(group_of(&json!({"action": "close"})), "Windows");
    assert_eq!(
        filter_groups(),
        vec![
            String::new(),
            "Applications".to_string(),
            "Windows".to_string(),
            "Media".to_string()
        ]
    );
}

#[test]
fn main_mod_options_put_the_configured_value_first() {
    assert_eq!(
        main_mod_options("SUPER"),
        vec![
            "SUPER".to_string(),
            "ALT".to_string(),
            "CTRL".to_string(),
            "SUPER, SHIFT".to_string()
        ]
    );
    assert_eq!(
        main_mod_options("SUPER, SHIFT")[0],
        "SUPER, SHIFT".to_string()
    );
    assert_eq!(
        main_mod_labels(&main_mod_options("SUPER")),
        vec![
            "Super".to_string(),
            "Alt".to_string(),
            "Ctrl".to_string(),
            "Super + Shift".to_string()
        ]
    );
    assert_eq!(
        main_mod_options("")[0],
        "SUPER".to_string(),
        "an empty configured value drops out like the shipping select"
    );
}

#[test]
fn options_disclosure_toggles_per_bind_signature() {
    let id = "/bindings/99999@options-toggle-test";
    assert!(!options_open(id));
    assert!(toggle_options(id));
    assert!(options_open(id));
    assert!(!toggle_options(id));
    assert!(!options_open(id));
}

#[test]
fn differential_fixtures_cover_flat_and_every_named_list() {
    // Flat schema: a single Bindings list, conflicts stay inside it.
    let flat = json!({
        "bindings": [
            {"key": "Q", "mods": ["SUPER"], "action": "exec"},
            {"key": "F2", "mods": [], "action": "exec"}
        ]
    });
    assert!(multi(&flat) == false);
    assert_eq!(
        groups(&flat),
        vec![("/bindings".to_string(), "Shortcuts".to_string())]
    );
    let q = signature(&flat["bindings"][0], "/bindings", 0);
    assert!(combo(&flat, &q, "F2", &["SUPER".into()]).is_none());
    assert!(combo(&flat, &q, "F2", &[]).is_some());

    // Named schema: globals (media), common, and each layout list are all
    // represented, and scope rules differ per list pair.
    let root = json!({
        "active_layout": "gb", "default_mods": ["SUPER"],
        "globals": [{"key": "XF86AudioMute", "mods": [], "action": "exec"}],
        "common": [{"key": "T", "action": "exec"}],
        "layouts": {
            "us": [{"key": "M", "action": "exec"}],
            "gb": [{"key": "M", "action": "exec"}]
        }
    });
    let named: Vec<String> = groups(&root).iter().map(|(path, _)| path.clone()).collect();
    for expected in ["/globals", "/common", "/layouts/gb", "/layouts/us"] {
        assert!(
            named.contains(&expected.to_string()),
            "missing list {expected}"
        );
    }
    assert_eq!(named.len(), 4);
    let gb = signature(&root["layouts"]["gb"][0], "/layouts/gb", 0);
    // From the inactive layout, the other layout's same combo is no conflict.
    assert!(combo(&root, &gb, "M", &["SUPER".into()]).is_none());
    // Common and global combos conflict from any layout.
    assert!(combo(&root, &gb, "T", &["SUPER".into()]).is_some());
    assert!(combo(&root, &gb, "XF86AudioMute", &[]).is_some());
    assert!(combo(&root, &gb, "XF86AudioMute", &["SUPER".into()]).is_none());
}

#[test]
fn detecting_a_conflict_never_overwrites_the_original_binding() {
    let root = json!({
        "active_layout": "us", "default_mods": ["SUPER"],
        "common": [{"key": "A", "action": "exec", "command": "keep-me"}],
        "layouts": {"us": [{"key": "M", "action": "exec"}]}
    });
    let target = signature(&root["layouts"]["us"][0], "/layouts/us", 0);
    let before = root.to_string();
    let pending = conflict_for(&root, &target, "A", &["SUPER".into()])
        .expect("common A conflicts with the us target at SUPER");
    assert_eq!(pending.target, target);
    assert_eq!(pointer(&root, &pending.other).unwrap(), "/common/0");
    // Detection is read-only: the original binding is byte-identical until
    // a separate confirmed replacement applies and removes it.
    assert_eq!(root.to_string(), before);
    let mut confirmed = root.clone();
    apply_combo(&mut confirmed, &target, "A", vec!["SUPER".into()]).unwrap();
    let other_pointer = pointer(&confirmed, &pending.other).unwrap().to_string();
    remove(&mut confirmed, &other_pointer).unwrap();
    assert_eq!(confirmed["layouts"]["us"][0]["key"], json!("A"));
    assert_eq!(confirmed["common"].as_array().unwrap().len(), 0);
}

pub fn blocks() -> Vec<Block> {
    let mut find = group("Find a shortcut");
    let root = match load() {
        Ok(root) => root,
        Err(error) => {
            find.rows
                .push(row("hint", &format!("Couldn't read shortcuts: {error}")));
            return vec![find];
        }
    };
    let query = QUERY.lock().unwrap().clone();
    let category = CATEGORY.lock().unwrap().clone();
    blocks_from(&root, &query, &category, &options_open)
}

/// Pure page builder behind [`blocks`], matching Keybinds.svelte: Find a
/// shortcut; Defaults (flat) or Layout plus the named-layout groups; and
/// the Add layout group last for multi-layout files.
pub(crate) fn blocks_from(
    root: &Value,
    query: &str,
    category: &str,
    is_open: &dyn Fn(&str) -> bool,
) -> Vec<Block> {
    let mut find = group("Find a shortcut");
    let filter = filter_groups();
    find.rows.extend([
        Row {
            kind: "input".into(),
            value: query.to_string(),
            placeholder: "Action or key combination".into(),
            // TextField.svelte input: width 28ch (~237px at 13.5px Varela
            // Round), 6px/10px padding and 1px transparent border.
            tag: "textfield".into(),
            amount: 237.0,
            ..button("shortcut-search", "Search shortcuts", "")
        },
        Row {
            kind: "choice".into(),
            selected: filter
                .iter()
                .position(|choice| choice.as_str() == category)
                .unwrap_or(0) as i32,
            options: filter
                .into_iter()
                .map(|group_name| {
                    if group_name.is_empty() {
                        "All shortcuts".into()
                    } else {
                        group_name
                    }
                })
                .collect(),
            ..button("shortcut-category", "Group", "")
        },
    ]);
    let conflict_row = CONFLICT.lock().unwrap().as_ref().map(|conflict| Row {
        kind: "conflict".into(),
        id: "shortcut-replace".into(),
        label: format!(
            "{} is already used by {}. Replacing it removes that shortcut.",
            combo_text(&conflict.mods, &conflict.key),
            conflict.label
        ),
        action: "Replace".into(),
        value: "Cancel".into(),
        detail: format!(
            "Replace the shortcut for {}? The existing binding will be removed.",
            conflict.label
        ),
        ..Row::default()
    });
    let mut result = vec![find];
    if let Some(row) = conflict_row {
        result.push(Block {
            kind: "bare".into(),
            rows: vec![row],
            ..Block::default()
        });
    }
    let is_multi = multi(root);
    let mut defaults = group(if is_multi { "Layout" } else { "Defaults" });
    defaults.hint = "Click a shortcut, then press the keys you want.".into();
    if is_multi {
        let options = layouts(root);
        if !options.is_empty() {
            defaults.rows.push(Row {
                kind: "choice".into(),
                selected: options
                    .iter()
                    .position(|name| Some(name.as_str()) == root["active_layout"].as_str())
                    .map_or(-1, |index| index as i32),
                options,
                ..button("shortcut-active", "Active layout", "")
            });
        }
    }
    let current_mods = mod_list(root.get("default_mods")).join(", ");
    let mod_options = main_mod_options(&current_mods);
    let mod_selected = mod_options
        .iter()
        .position(|option| *option == current_mods)
        .unwrap_or(0) as i32;
    defaults.rows.push(Row {
        kind: "choice".into(),
        selected: mod_selected,
        options: main_mod_labels(&mod_options),
        hint: "Used by every shortcut that doesn't name its own.".into(),
        ..button("shortcut-default", "Main modifier key", "")
    });
    result.push(defaults);
    for (list, name) in groups(root) {
        let mut group = group(&name);
        if let Some(layout) = name.strip_prefix("Layout: ") {
            group.rows.push(Row {
                kind: "dangerbutton".into(),
                id: format!("shortcut-layout-remove:{layout}"),
                label: "Remove layout".into(),
                action: "Remove layout".into(),
                tag: "confirm-explicit".into(),
                detail: "Deletes every bind defined under this layout. This can't be undone here."
                    .into(),
                ..Row::default()
            });
        }
        let mut matched = 0;
        for (index, bind) in root
            .pointer(&list)
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .enumerate()
        {
            let key = bind.get("key").and_then(Value::as_str).unwrap_or_default();
            if !bind.to_string().to_lowercase().contains(query)
                || (!category.is_empty() && group_of(bind) != category)
            {
                continue;
            }
            matched += 1;
            let id = signature(bind, &list, index);
            let Some(mut fields) = bind.as_object().cloned() else {
                continue;
            };
            fields.remove("mods");
            fields.remove("key");
            let effective_mods = if bind.get("mods").is_some() {
                mod_list(bind.get("mods"))
            } else {
                mod_list(root.get("default_mods"))
            };
            group.rows.push(Row {
                kind: "shortcut-key".into(),
                detail: format!("Remove shortcut for {}?", label(bind)),
                options: combo_labels(&effective_mods, key),
                tag: "confirm-explicit".into(),
                value: key.into(),
                ..button(&format!("shortcut-key:{id}"), label(bind), "Remove")
            });
            group.rows.push(Row {
                kind: "shortcut-options".into(),
                action: "action".into(),
                ..button(&format!("shortcut-options:{id}"), "Options", "")
            });
            if is_open(&id) {
                group.rows.push(Row {
                    kind: "input".into(),
                    value: if bind.get("mods").is_some() {
                        mod_list(bind.get("mods")).join(" + ")
                    } else {
                        "Default".into()
                    },
                    hint: "Default inherits the main modifier. Empty means no modifiers.".into(),
                    ..button(&format!("shortcut-mods:{id}"), "Modifiers", "Save")
                });
                group.rows.extend(action_options(bind, &id));
                group.rows.push(Row {
                    kind: "multiline".into(),
                    value: serde_json::to_string_pretty(&fields).unwrap_or_default(),
                    tag: "shortcut".into(),
                    ..button(
                        &format!("shortcut-action:{id}"),
                        "Action and options",
                        "Save action",
                    )
                });
            }
        }
        if matched == 0 {
            group.rows.push(row("hint", "No matching shortcuts."));
        }
        group.rows.push(Row {
            kind: "leftbutton".into(),
            id: format!("shortcut-add:{list}"),
            label: "Add a shortcut".into(),
            action: "Add a shortcut".into(),
            tag: "solid".into(),
            ..Row::default()
        });
        result.push(group);
    }
    if is_multi {
        let mut add_layout = group("Add layout");
        add_layout.rows.push(Row {
            kind: "inline-input".into(),
            id: "shortcut-layout-add".into(),
            label: "Add layout".into(),
            placeholder: "new layout name".into(),
            action: "Add layout".into(),
            primary: true,
            ..Row::default()
        });
        result.push(add_layout);
    }
    result
}

#[cfg(test)]
#[test]
fn conflict_banner_matches_the_svelte_copy_and_buttons() {
    *CONFLICT.lock().unwrap() = Some(Conflict {
        target: "/bindings/1".into(),
        other: "/bindings/0".into(),
        key: "B".into(),
        mods: vec!["SUPER".into(), "SHIFT".into()],
        label: "Open breadbug".into(),
    });
    let root = json!({
        "default_mods": ["SUPER"],
        "bindings": [
            {"label": "Open breadbug", "action": "exec", "command": "breadbug", "key": "B", "mods": ["SUPER", "SHIFT"]},
            {"label": "Other", "action": "exec", "command": "other", "key": "B", "mods": ["SUPER", "SHIFT"]}
        ]
    });
    let blocks = blocks_from(&root, "", "", &|_| false);
    *CONFLICT.lock().unwrap() = None;
    assert_eq!(blocks[0].title, "Find a shortcut");
    assert_eq!(blocks[1].kind, "bare");
    let row = &blocks[1].rows[0];
    assert_eq!(row.kind, "conflict");
    assert_eq!(row.id, "shortcut-replace");
    assert_eq!(
        row.label,
        "Super + Shift + B is already used by Open breadbug. Replacing it removes that shortcut."
    );
    assert_eq!(row.action, "Replace");
    assert_eq!(row.value, "Cancel");
    assert_eq!(blocks[2].title, "Defaults");
}
