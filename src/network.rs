//! Wi-Fi, VPN and breadcrumbs settings used by the Network page.

use std::collections::HashSet;
use std::path::PathBuf;
use std::process::{Command, Output, Stdio};
use std::time::{Duration, Instant};

#[derive(Clone, Debug, PartialEq)]
pub struct Wifi {
    pub ssid: String,
    pub signal: i32,
    pub secured: bool,
    pub active: bool,
    pub known: bool,
}

#[derive(Clone, Debug, Default)]
pub struct Info {
    pub radio: bool,
    pub ethernet: Option<String>,
    pub ssid: Option<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Vpn {
    pub name: String,
    pub kind: String,
    pub active: bool,
    pub autoconnect: bool,
}

#[derive(Clone, Debug, Default)]
pub struct Place {
    pub name: String,
    pub networks: Vec<String>,
    pub detect: Vec<String>,
    pub tailscale: bool,
    pub include_all: bool,
    pub exit_node: String,
    pub bootstrap: String,
}

#[derive(Clone, Debug, Default)]
pub struct Advanced {
    pub dns: String,
    pub exit_node: String,
    pub connectivity_url: String,
    pub ping_host: String,
    pub connect_wait: i64,
    pub watch_interval: i64,
    pub default_profile: String,
}

fn config_dir() -> PathBuf {
    std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".config")))
        .unwrap_or_else(|| PathBuf::from(".config"))
}

fn text(program: &str, args: &[&str]) -> Option<String> {
    let out = Command::new(program).args(args).output().ok()?;
    out.status
        .success()
        .then(|| String::from_utf8_lossy(&out.stdout).trim().to_string())
}

pub fn set_radio(enabled: bool) -> Result<(), String> {
    let out = Command::new("nmcli")
        .args(["radio", "wifi", if enabled { "on" } else { "off" }])
        .output()
        .map_err(|error| error.to_string())?;
    if out.status.success() {
        Ok(())
    } else {
        Err(String::from_utf8_lossy(&out.stderr).trim().to_string())
    }
}

pub fn info() -> Info {
    let radio = text("nmcli", &["radio", "wifi"]).is_some_and(|value| value == "enabled");
    let ethernet = text("nmcli", &["-t", "-f", "DEVICE,TYPE,STATE", "dev"]).and_then(|value| {
        value.lines().find_map(|line| {
            let mut cols = line.splitn(3, ':');
            let (device, kind, state) = (cols.next()?, cols.next()?, cols.next()?);
            (kind == "ethernet").then(|| format!("{device}: {state}"))
        })
    });
    let ssid = text(
        "nmcli",
        &[
            "-t",
            "--escape",
            "no",
            "-f",
            "ACTIVE,SSID",
            "device",
            "wifi",
            "list",
            "--rescan",
            "no",
        ],
    )
    .and_then(|value| {
        value
            .lines()
            .find_map(|line| line.strip_prefix("yes:").map(str::to_string))
    });
    Info {
        radio,
        ethernet,
        ssid,
    }
}

fn saved_names() -> HashSet<String> {
    text("nmcli", &["-t", "-f", "NAME", "connection", "show"])
        .map(|value| value.lines().map(str::to_string).collect())
        .unwrap_or_default()
}

pub fn networks_path() -> PathBuf {
    config_dir().join("breadcrumbs/networks.toml")
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct SavedNetwork {
    pub ssid: String,
    pub hidden: bool,
    pub has_password: bool,
}

/// Saved networks. `networks.toml` wins when present; otherwise fall back to
/// a leftover inline `[[networks]]` block in breadcrumbs.toml, the same
/// source `get_breadcrumbs_config` reads before the next save migrates it.
pub fn breadcrumbs_networks() -> Vec<SavedNetwork> {
    let networks = networks_path();
    let path = if networks.exists() {
        networks
    } else {
        breadcrumbs_path()
    };
    let text = std::fs::read_to_string(path).unwrap_or_default();
    parse_networks(&text)
}

pub fn parse_networks(text: &str) -> Vec<SavedNetwork> {
    let Ok(doc) = text.parse::<toml_edit::DocumentMut>() else {
        return Vec::new();
    };
    let Some(entries) = doc
        .get("networks")
        .and_then(|item| item.as_array_of_tables())
    else {
        return Vec::new();
    };
    entries
        .iter()
        .filter_map(|table| {
            let ssid = table.get("ssid").and_then(|item| item.as_str())?.trim();
            (!ssid.is_empty()).then(|| SavedNetwork {
                ssid: ssid.to_string(),
                hidden: table
                    .get("hidden")
                    .and_then(|item| item.as_bool())
                    .unwrap_or(false),
                has_password: table
                    .get("password")
                    .and_then(|item| item.as_str())
                    .is_some_and(|value| !value.trim().is_empty()),
            })
        })
        .collect()
}

/// Per-network keys this editor owns. Anything else a saved network carries (a
/// breadcrumbs field this app does not model, or one added by hand) is copied
/// across untouched, the same merge the old backend does.
const MANAGED_NETWORK_KEYS: [&str; 3] = ["ssid", "password", "hidden"];

// Match breadcrumbs' flock. Only the outer read/modify/write entry points
// take this guard. Dropping the file releases the lock.
fn config_lock(path: &std::path::Path) -> Result<std::fs::File, String> {
    use std::os::unix::fs::OpenOptionsExt;
    let dir = path.parent().ok_or("Missing config directory")?;
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let file = std::fs::OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .mode(0o600)
        .open(dir.join(".lock"))
        .map_err(|e| e.to_string())?;
    file.lock().map_err(|e| e.to_string())?;
    Ok(file)
}

fn write_networks_at(
    path: &std::path::Path,
    networks: &[SavedNetwork],
    passwords: &[(String, String)],
) -> Result<(), String> {
    // This file holds Wi-Fi passwords. A file that does not parse is left
    // exactly as it is: writing over it would throw away every saved network
    // and every field this editor does not know about.
    let mut doc = match std::fs::read_to_string(path) {
        Ok(text) if !text.trim().is_empty() => {
            text.parse::<toml_edit::DocumentMut>().map_err(|error| {
                format!(
                    "{} is not valid TOML, so nothing was saved: {error}",
                    path.display()
                )
            })?
        }
        _ => toml_edit::DocumentMut::new(),
    };
    let previous: Vec<toml_edit::Table> = doc
        .get("networks")
        .and_then(|item| item.as_array_of_tables())
        .map(|entries| entries.iter().cloned().collect())
        .unwrap_or_default();
    let mut tables = toml_edit::ArrayOfTables::new();
    for network in networks {
        let old = previous.iter().find(|table| {
            table.get("ssid").and_then(toml_edit::Item::as_str) == Some(network.ssid.as_str())
        });
        let mut table = toml_edit::Table::new();
        table.insert("ssid", toml_edit::value(&network.ssid));
        let password = passwords
            .iter()
            .find(|(ssid, _)| ssid == &network.ssid)
            .map(|(_, password)| password.clone())
            .or_else(|| {
                old.and_then(|table| table.get("password"))
                    .and_then(toml_edit::Item::as_str)
                    .map(str::to_string)
            });
        if let Some(password) = password.filter(|value| !value.trim().is_empty()) {
            table.insert("password", toml_edit::value(password));
        }
        table.insert("hidden", toml_edit::value(network.hidden));
        if let Some(old) = old {
            for (key, item) in old.iter() {
                if !MANAGED_NETWORK_KEYS.contains(&key) && !table.contains_key(key) {
                    table.insert(key, item.clone());
                }
            }
        }
        tables.push(table);
    }
    doc["networks"] = toml_edit::Item::ArrayOfTables(tables);
    // Mode 0600 through a temp file: the same care breadcrumbs' own
    // networks.toml gets.
    crate::util::write_secure(path, &doc.to_string())
}

pub fn save_network(
    ssid: &str,
    password: Option<&str>,
    hidden: bool,
    rename_from: Option<&str>,
) -> Result<(), String> {
    let _lock = config_lock(&networks_path())?;
    save_network_with(
        &networks_path(),
        breadcrumbs_networks(),
        ssid,
        password,
        hidden,
        rename_from,
    )
}

/// Update one saved network in a specific networks.toml path. Production
/// uses `save_network`; tests point this at a fixture file so commit-on-Done
/// can be checked without touching the user's config.
pub fn save_network_at(
    path: &std::path::Path,
    ssid: &str,
    password: Option<&str>,
    hidden: bool,
    rename_from: Option<&str>,
) -> Result<(), String> {
    let _lock = config_lock(path)?;
    let networks = std::fs::read_to_string(path)
        .map(|text| parse_networks(&text))
        .unwrap_or_default();
    save_network_with(path, networks, ssid, password, hidden, rename_from)
}

fn save_network_with(
    path: &std::path::Path,
    mut networks: Vec<SavedNetwork>,
    ssid: &str,
    password: Option<&str>,
    hidden: bool,
    rename_from: Option<&str>,
) -> Result<(), String> {
    let ssid = ssid.trim();
    if ssid.is_empty() || ssid.contains(['\n', '\0']) {
        return Err("enter a network name".into());
    }
    if let Some(old) = rename_from.filter(|old| *old != ssid) {
        networks.retain(|network| network.ssid != old);
    }
    let mut passwords = Vec::new();
    if let Some(password) = password {
        passwords.push((ssid.to_string(), password.to_string()));
    }
    match networks.iter_mut().find(|network| network.ssid == ssid) {
        Some(network) => {
            network.hidden = hidden;
            if password.is_some_and(|value| !value.is_empty()) {
                network.has_password = true;
            }
        }
        None => networks.push(SavedNetwork {
            ssid: ssid.to_string(),
            hidden,
            has_password: password.is_some_and(|value| !value.is_empty()),
        }),
    }
    write_networks_at(path, &networks, &passwords)
}

pub fn forget_network(ssid: &str) -> Result<(), String> {
    let path = networks_path();
    let _lock = config_lock(&path)?;
    let mut networks = breadcrumbs_networks();
    networks.retain(|network| network.ssid != ssid);
    write_networks_at(&path, &networks, &[])
}

pub fn rename_network(old: &str, new: &str) -> Result<(), String> {
    rename_network_at(&networks_path(), old, new)
}

/// Rename one saved network in place: only the ssid value changes, so the
/// stored password and any keys this editor does not model stay attached to
/// the entry. A name that is already saved is refused before anything is
/// written. The file is rewritten through the secure 0600 writer, never
/// through a freshly built table that would drop fields.
fn rename_network_at(path: &std::path::Path, old: &str, new: &str) -> Result<(), String> {
    let _lock = config_lock(path)?;
    let new = new.trim();
    if new == old {
        return Ok(());
    }
    if new.is_empty() || new.contains(['\n', '\r', '\0']) {
        return Err("Enter a network name".into());
    }
    let original = std::fs::read_to_string(path).map_err(|error| error.to_string())?;
    let mut doc = original
        .parse::<toml_edit::DocumentMut>()
        .map_err(|error| error.to_string())?;
    let networks = doc
        .get_mut("networks")
        .and_then(|item| item.as_array_of_tables_mut())
        .ok_or("No saved networks")?;
    if networks
        .iter()
        .any(|network| network.get("ssid").and_then(|item| item.as_str()) == Some(new))
    {
        return Err("That network name is already saved".into());
    }
    let network = networks
        .iter_mut()
        .find(|network| network.get("ssid").and_then(|item| item.as_str()) == Some(old))
        .ok_or("That network is no longer saved")?;
    network.insert("ssid", toml_edit::value(new));
    crate::util::write_secure(path, &doc.to_string())
}

/// Run one command with a deadline so a stuck NetworkManager or bluetoothd
/// cannot leave a page worker blocked forever. Returns the command output;
/// a timeout kills the child and reports a normal failure.
fn output_bounded(command: &mut Command, limit: Duration) -> Result<Output, String> {
    let mut child = command
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|error| error.to_string())?;
    let start = Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(_)) => return child.wait_with_output().map_err(|error| error.to_string()),
            Ok(None) if start.elapsed() < limit => {
                std::thread::sleep(Duration::from_millis(25));
            }
            Ok(None) => {
                let _ = child.kill();
                let _ = child.wait();
                return Err("timed out".into());
            }
            Err(error) => {
                let _ = child.kill();
                return Err(error.to_string());
            }
        }
    }
}

/// `nmcli dev wifi rescan` wait before listing. Mirrors scan_wifi's 2s.
const SCAN_SETTLE: Duration = Duration::from_secs(2);
const COMMAND_LIMIT: Duration = Duration::from_secs(5);

pub fn scan() -> Vec<Wifi> {
    let mut rescan = Command::new("nmcli");
    rescan.args(["dev", "wifi", "rescan"]);
    let _ = output_bounded(&mut rescan, COMMAND_LIMIT);
    std::thread::sleep(SCAN_SETTLE);
    let known = saved_names();
    let mut list_cmd = Command::new("nmcli");
    list_cmd.args([
        "-t",
        "--escape",
        "no",
        "-f",
        "IN-USE,SIGNAL,SECURITY,SSID",
        "dev",
        "wifi",
        "list",
    ]);
    let list = output_bounded(&mut list_cmd, COMMAND_LIMIT)
        .ok()
        .filter(|out| out.status.success())
        .map(|out| String::from_utf8_lossy(&out.stdout).trim().to_string())
        .unwrap_or_default();
    let mut networks = parse_wifi(&list, &known);
    if let Some(active) = info().ssid {
        for net in &mut networks {
            if net.ssid == active {
                net.active = true;
            }
        }
    }
    networks
}

/// Signal wording from the measured percentage, shared with the nearby rows.
pub fn strength(signal: i32) -> &'static str {
    if signal >= 75 {
        "strong signal"
    } else if signal >= 50 {
        "good signal"
    } else if signal >= 25 {
        "weak signal"
    } else {
        "very weak signal"
    }
}

/// Join a place's network list the way breadcrumbs.svelte.ts `list` does:
/// one item as-is, two with " or ", three or more with commas and a final
/// " or ".
pub fn place_list(items: &[String]) -> String {
    let items: Vec<&str> = items
        .iter()
        .map(String::as_str)
        .filter(|item| !item.is_empty())
        .collect();
    match items.len() {
        0 => String::new(),
        1 => items[0].to_string(),
        2 => format!("{} or {}", items[0], items[1]),
        _ => {
            let (last, rest) = items.split_last().unwrap();
            format!("{} or {}", rest.join(", "), last)
        }
    }
}

/// One plain sentence describing what a place does, matching
/// `placeSentence` in frontend/src/lib/breadcrumbs.svelte.ts.
pub fn place_sentence(place: &Place, global_exit: &str) -> String {
    let mut parts: Vec<String> = Vec::new();
    if !place.networks.is_empty() {
        parts.push(format!(
            "Join {}{}",
            place_list(&place.networks),
            if place.include_all {
                ", or any other saved network"
            } else {
                ""
            }
        ));
    } else if place.include_all {
        parts.push("Join any saved network".into());
    } else {
        parts.push("No networks chosen yet".into());
    }
    if place.tailscale && !place.bootstrap.is_empty() {
        parts.push(format!("sign in through {} first", place.bootstrap));
    }
    if place.tailscale {
        let node = if !place.exit_node.is_empty() {
            place.exit_node.as_str()
        } else {
            global_exit
        };
        parts.push(if node.is_empty() {
            "require Tailscale".into()
        } else {
            format!("send traffic through {node} with Tailscale")
        });
    }
    let mut sentence = if parts.len() > 1 {
        let (last, rest) = parts.split_last().unwrap();
        format!("{} and {}.", rest.join(", "), last)
    } else {
        format!("{}.", parts[0])
    };
    if !place.detect.is_empty() {
        sentence.push_str(&format!(
            " Recognised when {} is nearby.",
            place_list(&place.detect)
        ));
    }
    sentence
}

/// Tailscale fields set while the place does not use Tailscale, matching
/// `unusedTailscaleBits` in breadcrumbs.svelte.ts.
pub fn unused_tailscale_bits(place: &Place) -> Option<String> {
    if place.tailscale {
        return None;
    }
    let mut bits = Vec::new();
    if !place.bootstrap.is_empty() {
        bits.push(format!("sign in through {}", place.bootstrap));
    }
    if !place.exit_node.is_empty() {
        bits.push(format!("use {} as the exit node", place.exit_node));
    }
    if bits.is_empty() {
        None
    } else {
        Some(format!(
            "Set to {}, but Tailscale is off for this place, so that is skipped.",
            bits.join(" and ")
        ))
    }
}

pub fn parse_wifi(text: &str, known: &HashSet<String>) -> Vec<Wifi> {
    use std::collections::HashMap;
    let mut by_ssid: HashMap<String, Wifi> = HashMap::new();
    for line in text.lines() {
        let mut cols = line.splitn(4, ':');
        let (Some(active), Some(signal), Some(security), Some(ssid)) =
            (cols.next(), cols.next(), cols.next(), cols.next())
        else {
            continue;
        };
        if ssid.is_empty() {
            continue;
        }
        let net = Wifi {
            ssid: ssid.to_string(),
            signal: signal.parse().unwrap_or(0),
            secured: !security.is_empty(),
            active: active == "*",
            known: known.contains(ssid),
        };
        match by_ssid.entry(net.ssid.clone()) {
            std::collections::hash_map::Entry::Vacant(slot) => {
                slot.insert(net);
            }
            std::collections::hash_map::Entry::Occupied(mut slot) => {
                let existing = slot.get();
                let active = existing.active || net.active;
                if net.active || (!existing.active && net.signal > existing.signal) {
                    *slot.get_mut() = net;
                }
                slot.get_mut().active = active;
            }
        }
    }
    let mut list: Vec<_> = by_ssid.into_values().collect();
    list.sort_by_key(|net| std::cmp::Reverse(net.signal));
    list
}

fn valid_id(value: &str) -> bool {
    // Connection ids go to nmcli as argv; `util` holds the one check.
    crate::util::valid_nm_id(value)
}

fn join_with_password(program: &std::path::Path, ssid: &str, password: &str) -> Result<(), String> {
    use std::io::Write;

    if password.contains(['\r', '\n', '\0']) || password.len() > 1024 {
        return Err("Invalid Wi-Fi password".into());
    }
    // The add command reads one line. Close stdin before waiting, and never
    // forward diagnostics from a process handling a secret to the UI.
    let mut add = Command::new(program)
        .args(["add", "--password-stdin", "--", ssid])
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| e.to_string())?;
    let sent = writeln!(add.stdin.take().unwrap(), "{password}");
    let status = add.wait().map_err(|e| e.to_string())?;
    if sent.is_err() || !status.success() {
        return Err("Could not save the Wi-Fi password".into());
    }
    let join = Command::new(program)
        .args(["join", "--", ssid])
        .output()
        .map_err(|e| e.to_string())?;
    if !join.status.success() {
        return Err("Could not join. Check the Wi-Fi password and try again.".into());
    }
    Ok(())
}

pub fn connect(ssid: &str, password: Option<&str>) -> Result<(), String> {
    if !valid_id(ssid) {
        return Err(format!("invalid network name '{ssid}'"));
    }
    if let Some(password) = password.filter(|value| !value.is_empty()) {
        return join_with_password(std::path::Path::new("breadcrumbs"), ssid, password);
    }
    let mut command = Command::new("nmcli");
    if saved_names().contains(ssid) {
        command.args(["connection", "up", "id", ssid]);
    } else {
        command.args(["dev", "wifi", "connect", ssid]);
    }
    let out = command.output().map_err(|error| error.to_string())?;
    if out.status.success() {
        Ok(())
    } else {
        let message = String::from_utf8_lossy(&out.stderr).trim().to_string();
        Err(if message.is_empty() {
            "NetworkManager refused the connection".into()
        } else {
            message
        })
    }
}

pub fn vpns() -> Result<Vec<Vpn>, String> {
    let output = Command::new("nmcli")
        .args([
            "-t",
            "-f",
            "NAME,TYPE,STATE,AUTOCONNECT",
            "connection",
            "show",
        ])
        .output()
        .map_err(|error| error.to_string())?;
    if !output.status.success() {
        return Err(crate::util::fail_output(&output, "Reading VPN connections"));
    }
    Ok(parse_vpns(&String::from_utf8_lossy(&output.stdout)))
}

fn nmcli_columns(line: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut current = String::new();
    let mut chars = line.chars();
    while let Some(ch) = chars.next() {
        match ch {
            '\\' => {
                if let Some(next) = chars.next() {
                    current.push(next);
                }
            }
            ':' => out.push(std::mem::take(&mut current)),
            _ => current.push(ch),
        }
    }
    out.push(current);
    out
}

pub fn parse_vpns(text: &str) -> Vec<Vpn> {
    text.lines()
        .filter_map(|line| {
            let cols = nmcli_columns(line);
            if cols.len() < 3 || !matches!(cols[1].as_str(), "vpn" | "wireguard") {
                return None;
            }
            Some(Vpn {
                name: cols[0].clone(),
                kind: cols[1].clone(),
                active: matches!(cols[2].as_str(), "activated" | "activating"),
                autoconnect: cols.get(3).is_some_and(|value| value == "yes"),
            })
        })
        .collect()
}

pub fn vpn_toggle(name: &str, up: bool) -> Result<(), String> {
    if !valid_id(name) {
        return Err("invalid connection name".into());
    }
    let out = Command::new("nmcli")
        .args(["connection", if up { "up" } else { "down" }, "id", name])
        .output()
        .map_err(|error| error.to_string())?;
    if out.status.success() {
        Ok(())
    } else {
        Err(String::from_utf8_lossy(&out.stderr).trim().to_string())
    }
}

pub fn import_vpn_dialog() -> Result<String, String> {
    let out = Command::new("zenity")
        .args([
            "--file-selection",
            "--title=Add a VPN",
            "--file-filter=WireGuard or OpenVPN | *.conf *.ovpn",
        ])
        .output()
        .map_err(|error| error.to_string())?;
    if !out.status.success() {
        return Err("cancelled".into());
    }
    let path = String::from_utf8_lossy(&out.stdout).trim().to_string();
    import_vpn(&path)?;
    Ok(path)
}

pub fn import_vpn(path: &str) -> Result<(), String> {
    let path = path.trim();
    let file = std::path::Path::new(path);
    if !file.is_absolute() || !file.is_file() {
        return Err("pick an existing .conf or .ovpn file".into());
    }
    let kind = match file
        .extension()
        .and_then(|value| value.to_str())
        .map(str::to_ascii_lowercase)
        .as_deref()
    {
        Some("ovpn") => "openvpn",
        Some("conf") => "wireguard",
        _ => return Err("import a WireGuard .conf or OpenVPN .ovpn file".into()),
    };
    let out = Command::new("nmcli")
        .args(["connection", "import", "type", kind, "file", path])
        .output()
        .map_err(|error| error.to_string())?;
    if out.status.success() {
        Ok(())
    } else {
        Err(String::from_utf8_lossy(&out.stderr).trim().to_string())
    }
}

pub fn breadcrumbs_path() -> PathBuf {
    config_dir().join("breadcrumbs/breadcrumbs.toml")
}

pub fn places() -> (Vec<Place>, Option<String>) {
    let config = std::fs::read_to_string(breadcrumbs_path()).unwrap_or_default();
    let current = text("breadcrumbs", &["profile", "get"]).filter(|value| !value.is_empty());
    (parse_places(&config), current)
}

pub fn parse_places(text: &str) -> Vec<Place> {
    let Ok(doc) = text.parse::<toml_edit::DocumentMut>() else {
        return Vec::new();
    };
    let Some(profiles) = doc.get("profiles").and_then(|item| item.as_table_like()) else {
        return Vec::new();
    };
    let string_list = |item: Option<&toml_edit::Item>| {
        item.and_then(|value| value.as_array())
            .map(|array| {
                array
                    .iter()
                    .filter_map(|value| value.as_str().map(str::to_string))
                    .collect()
            })
            .unwrap_or_default()
    };
    profiles
        .iter()
        .map(|(name, item)| Place {
            name: name.to_string(),
            networks: string_list(item.get("networks")),
            detect: string_list(item.get("detect_ssids")),
            tailscale: item
                .get("tailscale")
                .and_then(|v| v.as_bool())
                .unwrap_or(false),
            include_all: item
                .get("include_all_known")
                .and_then(|v| v.as_bool())
                .unwrap_or(false),
            exit_node: item
                .get("exit_node")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string(),
            bootstrap: item
                .get("bootstrap")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string(),
        })
        .collect()
}

pub fn add_place() -> Result<String, String> {
    let path = breadcrumbs_path();
    let _lock = config_lock(&path)?;
    let text = std::fs::read_to_string(&path).unwrap_or_default();
    let mut doc = text
        .parse::<toml_edit::DocumentMut>()
        .map_err(|error| error.to_string())?;
    if !doc.contains_key("profiles") {
        doc["profiles"] = toml_edit::Item::Table(toml_edit::Table::new());
    }
    let existing: Vec<String> = parse_places(&doc.to_string())
        .into_iter()
        .map(|place| place.name)
        .collect();
    let profiles = doc["profiles"]
        .as_table_like_mut()
        .ok_or("profiles is not a table")?;
    let mut name = "New place".to_string();
    let mut index = 2;
    while existing.contains(&name) {
        name = format!("New place {index}");
        index += 1;
    }
    let mut table = toml_edit::Table::new();
    table.insert("networks", toml_edit::value(toml_edit::Array::new()));
    table.insert("detect_ssids", toml_edit::value(toml_edit::Array::new()));
    table.insert("bootstrap", toml_edit::value(""));
    table.insert("exit_node", toml_edit::value(""));
    table.insert("tailscale", toml_edit::value(false));
    table.insert("include_all_known", toml_edit::value(false));
    profiles.insert(&name, toml_edit::Item::Table(table));
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|error| error.to_string())?;
    }
    crate::config::atomic_write(&path, &doc.to_string()).map_err(|e| e.to_string())?;
    Ok(name)
}

fn mutate_place(
    name: &str,
    change: impl FnOnce(&mut dyn toml_edit::TableLike) -> Result<(), String>,
) -> Result<(), String> {
    let path = breadcrumbs_path();
    let _lock = config_lock(&path)?;
    let text = std::fs::read_to_string(&path).unwrap_or_default();
    let mut doc = text
        .parse::<toml_edit::DocumentMut>()
        .map_err(|error| error.to_string())?;
    let profiles = doc
        .get_mut("profiles")
        .and_then(|item| item.as_table_like_mut())
        .ok_or("profiles is not a table")?;
    let profile = profiles
        .get_mut(name)
        .and_then(|item| item.as_table_like_mut())
        .ok_or_else(|| format!("there is no place called {name}"))?;
    change(profile)?;
    crate::config::atomic_write(&path, &doc.to_string()).map_err(|e| e.to_string())
}

pub fn set_place_bool(name: &str, key: &str, value: bool) -> Result<(), String> {
    if !matches!(key, "tailscale" | "include_all_known") {
        return Err("unknown place setting".into());
    }
    mutate_place(name, |profile| {
        profile.insert(key, toml_edit::value(value));
        Ok(())
    })
}

pub fn set_place_string(name: &str, key: &str, value: &str) -> Result<(), String> {
    if !matches!(key, "exit_node" | "bootstrap") {
        return Err("unknown place setting".into());
    }
    mutate_place(name, |profile| {
        profile.insert(key, toml_edit::value(value));
        Ok(())
    })
}

fn list_key(key: &str) -> Result<&'static str, String> {
    match key {
        "networks" => Ok("networks"),
        "detect" => Ok("detect_ssids"),
        _ => Err("unknown place list".into()),
    }
}

pub fn add_place_list(name: &str, key: &str, value: &str) -> Result<(), String> {
    let key = list_key(key)?;
    let value = value.trim();
    if value.is_empty() {
        return Ok(());
    }
    mutate_place(name, |profile| {
        let array = profile
            .entry(key)
            .or_insert(toml_edit::value(toml_edit::Array::new()))
            .as_array_mut()
            .ok_or("place list is not an array")?;
        if !array.iter().any(|item| item.as_str() == Some(value)) {
            array.push(value);
        }
        Ok(())
    })
}

pub fn remove_place_list(name: &str, key: &str, index: usize) -> Result<(), String> {
    let key = list_key(key)?;
    mutate_place(name, |profile| {
        let array = profile
            .get_mut(key)
            .and_then(|item| item.as_array_mut())
            .ok_or("place list is not an array")?;
        if index < array.len() {
            array.remove(index);
        }
        Ok(())
    })
}

pub fn remove_place(name: &str) -> Result<(), String> {
    let path = breadcrumbs_path();
    let _lock = config_lock(&path)?;
    let text = std::fs::read_to_string(&path).unwrap_or_default();
    let mut doc = text
        .parse::<toml_edit::DocumentMut>()
        .map_err(|error| error.to_string())?;
    if let Some(profiles) = doc
        .get_mut("profiles")
        .and_then(|item| item.as_table_like_mut())
    {
        profiles.remove(name);
    }
    if let Some(settings) = doc
        .get_mut("settings")
        .and_then(|item| item.as_table_like_mut())
    {
        if settings
            .get("default_profile")
            .and_then(|item| item.as_str())
            == Some(name)
        {
            settings.insert("default_profile", toml_edit::value(""));
        }
    }
    crate::config::atomic_write(&path, &doc.to_string()).map_err(|e| e.to_string())
}

pub fn leftover_places<'a>(
    places: &'a [Place],
    current: Option<&str>,
    default: &str,
) -> Vec<&'a str> {
    places
        .iter()
        .filter(|place| is_leftover_place(place, current, default))
        .map(|place| place.name.as_str())
        .collect()
}

/// Older breadcrumbs created lowercase home/work/away places even when the
/// user had their own. An empty one that is neither in use nor the default
/// is clutter the page offers to tidy up, matching `isLeftoverPlace`.
pub fn is_leftover_place(place: &Place, current: Option<&str>, default: &str) -> bool {
    matches!(place.name.as_str(), "home" | "work" | "away")
        && place.networks.is_empty()
        && place.detect.is_empty()
        && place.bootstrap.is_empty()
        && place.exit_node.is_empty()
        && !place.tailscale
        && Some(place.name.as_str()) != current
        && place.name != default
}

/// Places the Places card shows above the leftover notice.
pub fn visible_places<'a>(
    places: &'a [Place],
    current: Option<&str>,
    default: &str,
) -> Vec<&'a Place> {
    places
        .iter()
        .filter(|place| !is_leftover_place(place, current, default))
        .collect()
}

pub fn tidy_places() -> Result<(), String> {
    let current = self::text("breadcrumbs", &["profile", "get"]);
    let path = breadcrumbs_path();
    let _lock = config_lock(&path)?;
    let text = std::fs::read_to_string(&path).map_err(|error| error.to_string())?;
    let mut doc = text
        .parse::<toml_edit::DocumentMut>()
        .map_err(|error| error.to_string())?;
    let default = parse_advanced(&text).default_profile;
    let places = parse_places(&text);
    if let Some(profiles) = doc
        .get_mut("profiles")
        .and_then(|item| item.as_table_like_mut())
    {
        for name in leftover_places(&places, current.as_deref(), &default) {
            profiles.remove(name);
        }
    }
    crate::config::atomic_write(&path, &doc.to_string()).map_err(|error| error.to_string())
}

/// Rename one place in a specific breadcrumbs.toml path. A blank or invalid
/// name is refused here so the editor stays open and the page can surface
/// the validation instead of silently closing over an unchanged place.
pub fn rename_place_at(path: &std::path::Path, old: &str, new: &str) -> Result<(), String> {
    let new = new.trim();
    if new.is_empty() {
        return Err("Every place needs a name.".into());
    }
    if old == new {
        return Ok(());
    }
    if !valid_id(new) {
        return Err("That name can't be used for a place.".into());
    }
    let _lock = config_lock(path)?;
    let mut doc = std::fs::read_to_string(path)
        .unwrap_or_default()
        .parse::<toml_edit::DocumentMut>()
        .map_err(|error| error.to_string())?;
    let existing: Vec<String> = parse_places(&doc.to_string())
        .into_iter()
        .map(|place| place.name)
        .collect();
    if existing.iter().any(|name| name == new) {
        return Err(format!("There is already a place called {new}."));
    }
    {
        let profiles = doc
            .get_mut("profiles")
            .and_then(|item| item.as_table_like_mut())
            .ok_or("profiles is not a table")?;
        let item = profiles.remove(old).ok_or("place not found")?;
        profiles.insert(new, item);
    }
    if let Some(settings) = doc
        .get_mut("settings")
        .and_then(|item| item.as_table_like_mut())
    {
        if settings
            .get("default_profile")
            .and_then(|item| item.as_str())
            == Some(old)
        {
            settings.insert("default_profile", toml_edit::value(new));
        }
    }
    crate::config::atomic_write(path, &doc.to_string()).map_err(|e| e.to_string())
}

pub fn set_default_place(name: &str) -> Result<(), String> {
    let path = breadcrumbs_path();
    let _lock = config_lock(&path)?;
    let text = std::fs::read_to_string(&path).unwrap_or_default();
    let mut doc = text
        .parse::<toml_edit::DocumentMut>()
        .map_err(|error| error.to_string())?;
    if !doc.contains_key("settings") {
        doc["settings"] = toml_edit::Item::Table(toml_edit::Table::new());
    }
    let settings = doc["settings"]
        .as_table_like_mut()
        .ok_or("settings is not a table")?;
    settings.insert("default_profile", toml_edit::value(name));
    crate::config::atomic_write(&path, &doc.to_string()).map_err(|e| e.to_string())
}

pub fn switch_place(name: &str) -> Result<(), String> {
    if !valid_id(name) {
        return Err("invalid place name".into());
    }
    let out = Command::new("breadcrumbs")
        .args(["profile", "set", name])
        .output()
        .map_err(|error| format!("Couldn't run breadcrumbs: {error}"))?;
    if out.status.success() {
        Ok(())
    } else {
        Err(String::from_utf8_lossy(&out.stderr).trim().to_string())
    }
}

pub fn advanced() -> Advanced {
    let text = std::fs::read_to_string(breadcrumbs_path()).unwrap_or_default();
    parse_advanced(&text)
}

pub fn parse_advanced(text: &str) -> Advanced {
    // Mirrors get_breadcrumbs_config defaults: breadcrumbs' own default
    // profile is "away", the DNS/ping fallbacks are 1.1.1.1 and the
    // service watch runs every 12 seconds.
    let mut out = Advanced {
        dns: "1.1.1.1".into(),
        ping_host: "1.1.1.1".into(),
        connectivity_url: "http://connectivitycheck.gstatic.com/generate_204".into(),
        default_profile: "away".into(),
        connect_wait: 8,
        watch_interval: 12,
        ..Advanced::default()
    };
    let Ok(doc) = text.parse::<toml_edit::DocumentMut>() else {
        return out;
    };
    let Some(settings) = doc.get("settings").and_then(|item| item.as_table_like()) else {
        return out;
    };
    let string = |key: &str, fallback: &str| {
        settings
            .get(key)
            .and_then(|value| value.as_str())
            .unwrap_or(fallback)
            .to_string()
    };
    out.dns = string("dns", "1.1.1.1");
    out.exit_node = string("exit_node", "");
    out.connectivity_url = string(
        "connectivity_url",
        "http://connectivitycheck.gstatic.com/generate_204",
    );
    out.ping_host = string("ping_host", "1.1.1.1");
    out.default_profile = string("default_profile", "away");
    out.connect_wait = settings
        .get("connect_wait")
        .or_else(|| settings.get("nmcli_wait"))
        .and_then(|value| value.as_integer())
        .unwrap_or(8);
    out.watch_interval = settings
        .get("watch_interval")
        .and_then(|value| value.as_integer())
        .unwrap_or(12);
    out
}

pub fn save_setting(key: &str, value: &str) -> Result<(), String> {
    let allowed = [
        "dns",
        "exit_node",
        "connectivity_url",
        "ping_host",
        "connect_wait",
        "watch_interval",
    ];
    if !allowed.contains(&key) {
        return Err("unknown setting".into());
    }
    let path = breadcrumbs_path();
    let _lock = config_lock(&path)?;
    let text = std::fs::read_to_string(&path).unwrap_or_default();
    let mut doc = text
        .parse::<toml_edit::DocumentMut>()
        .map_err(|error| error.to_string())?;
    if !doc.contains_key("settings") {
        doc["settings"] = toml_edit::Item::Table(toml_edit::Table::new());
    }
    let settings = doc["settings"]
        .as_table_like_mut()
        .ok_or("settings is not a table")?;
    if matches!(key, "connect_wait" | "watch_interval") {
        settings.insert(
            key,
            toml_edit::value(value.parse::<i64>().map_err(|_| "not a number")?),
        );
        if key == "connect_wait" {
            settings.remove("nmcli_wait");
        }
    } else {
        settings.insert(key, toml_edit::value(value));
    }
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|error| error.to_string())?;
    }
    crate::config::atomic_write(&path, &doc.to_string()).map_err(|error| error.to_string())
}

#[derive(Clone, Debug, Default)]
pub struct Service {
    pub active: bool,
    pub enabled: bool,
}

pub fn breadcrumbs_service() -> Service {
    match crate::service::status("breadcrumbs.service") {
        Ok(status) => Service {
            active: status.active,
            enabled: status.enabled,
        },
        Err(_) => Service::default(),
    }
}

pub fn service_action(action: &str) -> Result<(), String> {
    crate::service::action("breadcrumbs.service", action)
}

pub fn open_editor() {
    let _ = Command::new("nm-connection-editor").spawn();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn place_sentences_and_unused_bits_match_svelte() {
        let away = Place {
            name: "Away".into(),
            networks: vec!["Totally NCC".into()],
            include_all: true,
            ..Place::default()
        };
        assert_eq!(
            place_sentence(&away, ""),
            "Join Totally NCC, or any other saved network."
        );
        let home = Place {
            name: "Home".into(),
            networks: vec![
                "Totally NCC".into(),
                "NetComm 4887_5G".into(),
                "NetComm 4887".into(),
            ],
            detect: vec!["NetComm 4887".into(), "NetComm 4887_5G".into()],
            ..Place::default()
        };
        assert_eq!(
            place_sentence(&home, ""),
            "Join Totally NCC, NetComm 4887_5G or NetComm 4887. Recognised when NetComm 4887 or NetComm 4887_5G is nearby."
        );
        let school = Place {
            name: "School".into(),
            networks: vec!["NCC".into()],
            detect: vec!["NCC".into()],
            ..Place::default()
        };
        assert_eq!(
            place_sentence(&school, ""),
            "Join NCC. Recognised when NCC is nearby."
        );
        let tail = Place {
            name: "Travel".into(),
            networks: vec!["Cafe".into()],
            bootstrap: "Hotel".into(),
            tailscale: true,
            exit_node: "".into(),
            ..Place::default()
        };
        assert_eq!(
            place_sentence(&tail, "Home Exit"),
            "Join Cafe, sign in through Hotel first and send traffic through Home Exit with Tailscale."
        );
        let skipped = Place {
            name: "Home".into(),
            bootstrap: "Cafe".into(),
            exit_node: "Office".into(),
            ..Place::default()
        };
        assert_eq!(
            unused_tailscale_bits(&skipped).as_deref(),
            Some("Set to sign in through Cafe and use Office as the exit node, but Tailscale is off for this place, so that is skipped.")
        );
        assert_eq!(unused_tailscale_bits(&tail), None);
        assert_eq!(
            place_sentence(&Place::default(), ""),
            "No networks chosen yet."
        );
    }

    #[test]
    fn leftovers_skip_current_and_default_and_ignore_include_all() {
        let places = vec![
            Place {
                name: "home".into(),
                ..Place::default()
            },
            Place {
                name: "work".into(),
                include_all: true,
                ..Place::default()
            },
            Place {
                name: "away".into(),
                networks: vec!["NCC".into()],
                ..Place::default()
            },
        ];
        let leftovers = leftover_places(&places, None, "away");
        assert_eq!(leftovers, vec!["home", "work"]);
        assert_eq!(
            visible_places(&places, None, "away")
                .iter()
                .map(|place| place.name.as_str())
                .collect::<Vec<_>>(),
            vec!["away"]
        );
        assert_eq!(leftover_places(&places, Some("home"), "away"), vec!["work"]);
    }

    #[test]
    fn advanced_defaults_match_get_breadcrumbs_config() {
        let advanced = parse_advanced("");
        assert_eq!(advanced.default_profile, "away");
        assert_eq!(advanced.dns, "1.1.1.1");
        assert_eq!(advanced.ping_host, "1.1.1.1");
        assert_eq!(
            advanced.connectivity_url,
            "http://connectivitycheck.gstatic.com/generate_204"
        );
        assert_eq!(advanced.connect_wait, 8);
        assert_eq!(advanced.watch_interval, 12);
    }

    #[test]
    fn signal_strength_wording_uses_svelte_thresholds() {
        assert_eq!(strength(75), "strong signal");
        assert_eq!(strength(74), "good signal");
        assert_eq!(strength(50), "good signal");
        assert_eq!(strength(49), "weak signal");
        assert_eq!(strength(25), "weak signal");
        assert_eq!(strength(24), "very weak signal");
        assert_eq!(strength(0), "very weak signal");
    }

    #[test]
    fn wifi_rows_sort_by_signal_and_merge_duplicates() {
        let known: HashSet<String> = ["Saved".to_string()].into_iter().collect();
        let list = parse_wifi(
            " :55:WPA2:Open-ish
 :80::Open
 :54:WPA2:Saved
 :54:WPA2:Saved
",
            &known,
        );
        let ssids: Vec<&str> = list.iter().map(|net| net.ssid.as_str()).collect();
        assert_eq!(ssids, vec!["Open", "Open-ish", "Saved"]);
        assert!(!list[0].secured, "empty security is open");
        assert!(list[1].secured);
        assert!(list[2].known);
        assert_eq!(list.len(), 3);
    }

    #[test]
    fn wifi_rows_merge_bands_and_keep_the_active_ap() {
        let known: HashSet<String> = ["NCC".to_string()].into_iter().collect();
        let list = parse_wifi(
            " :90:WPA2:Totally NCC\n*:70:WPA2:NCC\n :82:WPA2:NCC\n",
            &known,
        );
        assert_eq!(list.len(), 2);
        let ncc = list.iter().find(|net| net.ssid == "NCC").unwrap();
        assert!(ncc.active);
        assert!(ncc.known);
        assert_eq!(ncc.signal, 70);
    }

    #[test]
    fn ssid_colon_is_kept() {
        let list = parse_wifi("*:80:WPA2:Lab: guest\n", &HashSet::new());
        assert_eq!(list[0].ssid, "Lab: guest");
    }

    #[test]
    fn vpns_skip_wifi_and_unescape_names() {
        let list = parse_vpns(
            "Work\\:VPN:vpn:activated:yes\nHome:802-11-wireless:activated\nWG:wireguard:\n",
        );
        assert_eq!(list.len(), 2);
        assert_eq!(list[0].name, "Work:VPN");
        assert!(list[0].active);
    }

    #[test]
    fn places_and_advanced_read_the_real_schema() {
        let text = "[settings]\ndns = \"1.1.1.1\"\nconnect_wait = 12\n[profiles.home]\nnetworks = [\"A\", \"B\"]\ndetect_ssids = [\"A\"]\ntailscale = true\n";
        let places = parse_places(text);
        assert_eq!(places.len(), 1);
        assert_eq!(places[0].name, "home");
        assert_eq!(places[0].networks, ["A", "B"]);
        assert!(places[0].tailscale);
        let advanced = parse_advanced(text);
        assert_eq!(advanced.dns, "1.1.1.1");
        assert_eq!(advanced.connect_wait, 12);
    }

    #[test]
    fn password_only_reaches_add_stdin() {
        use std::os::unix::fs::PermissionsExt;
        let (dir, _) = temp_networks("argv");
        let fake = dir.join("breadcrumbs");
        std::fs::write(
            &fake,
            r#"#!/bin/sh
printf '%s\n' "$@" >> "$0.args"
if [ "$1" = add ]; then cat > "$0.input"; else exit 1; fi
"#,
        )
        .unwrap();
        std::fs::set_permissions(&fake, std::fs::Permissions::from_mode(0o700)).unwrap();
        let err = join_with_password(&fake, "Test AP", "test $ecret").unwrap_err();
        assert!(err.contains("password"));
        assert_eq!(
            std::fs::read_to_string(fake.with_extension("args")).unwrap(),
            "add\n--password-stdin\n--\nTest AP\njoin\n--\nTest AP\n"
        );
        assert_eq!(
            std::fs::read_to_string(fake.with_extension("input")).unwrap(),
            "test $ecret\n"
        );
        std::fs::remove_dir_all(dir).unwrap();
    }

    /// One directory per test: these run in parallel, and sharing a file let
    /// one test rewrite another's networks.toml.
    fn temp_networks(name: &str) -> (std::path::PathBuf, std::path::PathBuf) {
        let dir = std::env::temp_dir().join(format!(
            "bos-settings-networks-{}-{name}",
            std::process::id()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("networks.toml");
        (dir, path)
    }

    #[test]
    fn concurrent_saves_keep_every_network() {
        let (dir, path) = temp_networks("parallel");
        let start = std::sync::Barrier::new(8);
        std::thread::scope(|scope| {
            for i in 0..8 {
                let (path, start) = (&path, &start);
                scope.spawn(move || {
                    start.wait();
                    save_network_at(path, &format!("AP{i}"), Some("fixture"), false, None).unwrap();
                });
            }
        });
        assert_eq!(
            parse_networks(&std::fs::read_to_string(path).unwrap()).len(),
            8
        );
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn saving_networks_keeps_passwords_unknown_keys_and_secrecy() {
        let (dir, path) = temp_networks("keep");
        std::fs::write(
            &path,
            "# hand written\n[[networks]]\nssid = \"Home\"\npassword = \"secret\"\n\nhidden = false\nautoconnect = false\n",
        )
        .unwrap();
        let networks = vec![SavedNetwork {
            ssid: "Home".into(),
            hidden: true,
            has_password: true,
        }];
        write_networks_at(&path, &networks, &[]).unwrap();
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(
            text.contains("password = \"secret\""),
            "the stored password is kept: {text}"
        );
        assert!(
            text.contains("autoconnect = false"),
            "a key this editor does not model is carried over: {text}"
        );
        assert!(text.contains("hidden = true"));
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = std::fs::metadata(&path).unwrap().permissions().mode() & 0o777;
            assert_eq!(mode, 0o600, "networks.toml must be 0600, got {mode:o}");
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_new_password_replaces_the_stored_one() {
        let (dir, path) = temp_networks("replace");
        std::fs::write(&path, "[[networks]]\nssid = \"Home\"\npassword = \"old\"\n").unwrap();
        let networks = vec![SavedNetwork {
            ssid: "Home".into(),
            hidden: false,
            has_password: true,
        }];
        write_networks_at(&path, &networks, &[("Home".into(), "new-pass".into())]).unwrap();
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(text.contains("password = \"new-pass\""), "{text}");
        assert!(!text.contains("old"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn renaming_a_network_keeps_its_password_and_extra_keys() {
        let (dir, path) = temp_networks("rename");
        std::fs::write(
            &path,
            "[[networks]]\nssid = \"Home\"\npassword = \"fixture-only\"\n\nhidden = true\nautoconnect = false\n\n[[networks]]\nssid = \"Cabin\"\n",
        )
        .unwrap();
        rename_network_at(&path, "Home", "Home 5G").unwrap();
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(text.contains("ssid = \"Home 5G\""), "ssid is renamed");
        assert!(!text.contains("ssid = \"Home\""), "old ssid is gone");
        assert!(text.contains("password ="), "password key is kept");
        assert!(text.contains("autoconnect = false"), "extra key is kept");
        assert!(text.contains("hidden = true"), "managed key is kept");
        assert!(
            text.contains("ssid = \"Cabin\""),
            "other network is untouched"
        );
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = std::fs::metadata(&path).unwrap().permissions().mode() & 0o777;
            assert_eq!(mode, 0o600, "networks.toml must be 0600, got {mode:o}");
        }
        // Collision: refusing the rename must leave the file byte-identical.
        let before = std::fs::read_to_string(&path).unwrap();
        let error = rename_network_at(&path, "Cabin", "Home 5G").unwrap_err();
        assert!(
            error.contains("already saved"),
            "collision is refused: {error}"
        );
        assert_eq!(std::fs::read_to_string(&path).unwrap(), before);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_file_that_does_not_parse_is_left_alone() {
        let (dir, path) = temp_networks("broken");
        let broken = "this is not toml [[[\n";
        std::fs::write(&path, broken).unwrap();
        let error = write_networks_at(&path, &[], &[]).unwrap_err();
        assert!(error.contains("not valid TOML"), "{error}");
        assert_eq!(
            std::fs::read_to_string(&path).unwrap(),
            broken,
            "the file must not be rewritten"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }
}
