//! Home and Appearance, the two pages with their own layout rather than shared
//! page data.
//!
//! Home reads the same sources the shipping dashboard does (nmcli, bluetoothctl,
//! upower, df, pacman, bakery). Appearance reads and writes
//! `hypr/settings.json` with the same merge the Tauri command uses: only the
//! keys this page owns are replaced, everything else in the file stays, and the
//! previous file is kept as a sibling backup. A failed Hyprland reload is
//! reported, not hidden.

use std::path::{Path, PathBuf};
use std::process::Command;

use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq)]
pub struct ConnectedDevice {
    pub name: String,
    pub battery: Option<u32>,
}

/// Battery rows from the shipping `get_power_info` command, before the
/// frontend derives its Home strings. `status` is the human label
/// (`Fully charged`, `On battery`, ...), and the two time fields are only
/// filled for the state where upower's estimate is meaningful.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct PowerState {
    pub charge: Option<String>,
    pub status: Option<String>,
    pub time_remaining: Option<String>,
    pub time_until_full: Option<String>,
    pub health: Option<String>,
    pub power_source: String,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Summary {
    Battery { label: String, detail: String },
    Device { name: String, detail: String },
    Storage { detail: String, fraction: f32 },
}

#[derive(Clone, Debug, PartialEq)]
pub struct QuickTileData {
    pub id: &'static str,
    pub title: String,
    pub detail: String,
    pub glyph: &'static str,
    pub on: bool,
    pub enabled: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum BtStatus {
    NoAdapter,
    ServiceOff,
    On,
    Off,
}

struct Bluetooth {
    status: BtStatus,
    connected: Vec<ConnectedDevice>,
    note: Option<String>,
}

#[derive(Clone)]
pub struct Home {
    pub account_name: String,
    pub hostname: String,
    pub greeting: String,
    pub lede: String,
    pub tiles: Vec<QuickTileData>,
    pub summaries: Vec<Summary>,
    /// Status notes in shipping order, with the updates note split out so
    /// the fast phase can apply before the slow update check lands. It
    /// belongs at `update_note_index` in this list (after the Wi-Fi and
    /// Bluetooth notes, before the storage note); see `home_status_text`.
    pub notes: Vec<String>,
    pub update_note: Option<String>,
    pub update_note_index: usize,
    pub cache_bytes: Option<u64>,
    pub update_count: usize,
    pub update_error: bool,
    pub backup_ready: bool,
    pub wifi_on: bool,
    pub bluetooth_on: bool,
    pub automatic_power: bool,
    pub power_mode: String,
    pub power_profiles: Vec<String>,
    pub airplane_on: bool,
}

/// The greeting Home.svelte derives from the hour and the account name
/// (`greetingWithName` in frontend/src/lib/greeting.ts): the late-night
/// greeting is a question, so the name goes before the question mark, and
/// an empty name leaves the plain greeting (with its question mark).
pub fn greeting_for_hour(hour: u32, person: &str) -> String {
    let base = if hour < 5 {
        "Still up"
    } else if hour < 12 {
        "Good morning"
    } else if hour < 18 {
        "Good afternoon"
    } else {
        "Good evening"
    };
    let person = person.trim();
    if person.is_empty() {
        if hour < 5 {
            format!("{base}?")
        } else {
            base.to_string()
        }
    } else if hour < 5 {
        format!("{base}, {person}?")
    } else {
        format!("{base}, {person}")
    }
}

/// The status line under the Home summaries: the notes in shipping order
/// with the (possibly deferred) updates note inserted at its index.
pub fn home_status_text(home: &Home) -> String {
    let mut parts: Vec<&str> = home.notes.iter().map(String::as_str).collect();
    if let Some(note) = &home.update_note {
        parts.insert(home.update_note_index.min(parts.len()), note.as_str());
    }
    parts.join(" ")
}

/// Everything on Home except the slow update check and the cache `du`
/// scans (measured on hermes: `bakery --dry-run update --all` about
/// 1.8s, `du ~/.cache` about 0.5s, `pacman -Qu` about 0.14s, and every
/// call below together under 0.1s). Splitting lets the shell paint and
/// the tiles fill while the slow half runs in the worker; the updates
/// fields stay at their empty defaults until `load_home_slow` lands.
pub fn load_home_fast() -> Home {
    let account = account();
    let wifi = wifi();
    let bluetooth = bluetooth();
    let power = load_power();
    let (storage, storage_note) = storage();
    let night = crate::nightlight::load();
    let night_installed = command_exists("hyprsunset");
    let dnd = notification_state();
    let automatic_power = automatic_power();
    let modes = power_modes();
    let (airplane_available, airplane_on) = airplane_state();
    let backup_ready = backup_repo().is_some();
    let mut notes = Vec::new();
    notes.extend(wifi.note.clone());
    notes.extend(bluetooth.note.clone());
    // The updates note belongs here in the shipping order (Wi-Fi,
    // Bluetooth, updates, storage); the slow phase fills it in.
    let update_note_index = notes.len();
    notes.extend(storage_note);

    let greeting = greeting_for_hour(local_hour(), &account.display_name);

    let connected_names: Vec<String> = bluetooth
        .connected
        .iter()
        .map(|device| device.name.clone())
        .collect();
    let lede = build_lede(wifi.ssid.as_deref(), &power, &connected_names);
    let summaries = summary_inventory(&power, &bluetooth.connected, storage.as_ref());

    let bt_on = matches!(bluetooth.status, BtStatus::On);
    let bt_detail = match bluetooth.status {
        BtStatus::On if connected_names.is_empty() => "On".to_string(),
        BtStatus::On => connected_names.join(", "),
        BtStatus::Off => "Off".to_string(),
        BtStatus::ServiceOff => "Service off".to_string(),
        BtStatus::NoAdapter => "No adapter".to_string(),
    };
    let bt_enabled = matches!(bluetooth.status, BtStatus::On | BtStatus::Off);

    let night_detail = if night_installed {
        if night.enabled {
            "On"
        } else {
            "Off"
        }
    } else {
        "Not installed"
    };
    let (dnd_on, dnd_detail, dnd_enabled) = match &dnd {
        Some((on, detail)) => (*on, detail.clone(), true),
        None => (false, "Not available".to_string(), false),
    };
    let mode_detail = match modes.current.as_str() {
        "power-saver" => "Battery saver".to_string(),
        "balanced" => "Balanced".to_string(),
        "performance" => "Performance".to_string(),
        _ if modes.tlp_setup_available => "Set up in Power".to_string(),
        _ => "Not available".to_string(),
    };
    let power_title = if automatic_power {
        "Power mode · Auto".to_string()
    } else {
        "Power mode".to_string()
    };
    let power_on = !modes.current.is_empty();
    let power_enabled =
        !automatic_power && (!modes.profiles.is_empty() || modes.tlp_setup_available);
    let plane_detail = if airplane_available {
        if airplane_on {
            "Radios off"
        } else {
            "Off"
        }
    } else {
        "No radios found"
    };
    let tiles = vec![
        QuickTileData {
            id: "wifi",
            title: "Wi-Fi".to_string(),
            detail: wifi.detail.clone(),
            glyph: "wifi",
            on: wifi.on,
            enabled: wifi.available,
        },
        QuickTileData {
            id: "bluetooth",
            title: "Bluetooth".to_string(),
            detail: bt_detail,
            glyph: "bluetooth",
            on: bt_on,
            enabled: bt_enabled,
        },
        QuickTileData {
            id: "night",
            title: "Night light".to_string(),
            detail: night_detail.to_string(),
            glyph: "moon",
            on: night.enabled,
            enabled: night_installed,
        },
        QuickTileData {
            id: "dnd",
            title: "Do not disturb".to_string(),
            detail: dnd_detail,
            glyph: "bell",
            on: dnd_on,
            enabled: dnd_enabled,
        },
        QuickTileData {
            id: "power",
            title: power_title,
            detail: mode_detail,
            glyph: "zap",
            on: power_on,
            enabled: power_enabled,
        },
        QuickTileData {
            id: "plane",
            title: "Airplane mode".to_string(),
            detail: plane_detail.to_string(),
            glyph: "plane",
            on: airplane_on,
            enabled: airplane_available,
        },
    ];

    Home {
        greeting,
        lede,
        account_name: account.display_name,
        hostname: if account.hostname.is_empty() {
            "Bread OS".into()
        } else {
            format!("{} · Bread OS", account.hostname)
        },
        tiles,
        summaries,
        notes,
        update_note: None,
        update_note_index,
        cache_bytes: None,
        update_count: 0,
        update_error: false,
        backup_ready,
        wifi_on: wifi.on,
        bluetooth_on: bt_on,
        automatic_power,
        power_mode: modes.current,
        power_profiles: modes.profiles,
        airplane_on,
    }
}

/// The slow half of Home: the package update check (pacman plus the
/// bakery dry run) and the cache sizes, in parallel: the two
/// `du` scans do not wait for the bakery dry run.
pub struct HomeSlow {
    pub cache_bytes: Option<u64>,
    pub update_count: usize,
    pub update_error: bool,
    pub note: Option<String>,
}

pub fn load_home_slow() -> HomeSlow {
    let (updates, cache_bytes) = std::thread::scope(|scope| {
        let updates = scope.spawn(updates);
        let cache_bytes = scope.spawn(cache_bytes);
        let updates = updates.join().unwrap_or(Updates {
            count: 0,
            error: true,
            note: Some("Updates: update check failed.".into()),
        });
        (updates, cache_bytes.join().ok().flatten())
    });
    HomeSlow {
        cache_bytes,
        update_count: updates.count,
        update_error: updates.error,
        note: updates.note,
    }
}

/// The full Home load used by tile refreshes: fast phase, then the slow
/// update check and cache scans merged in.
pub fn load_home() -> Home {
    let mut home = load_home_fast();
    let slow = load_home_slow();
    home.cache_bytes = slow.cache_bytes;
    home.update_count = slow.update_count;
    home.update_error = slow.update_error;
    home.update_note = slow.note;
    home
}

/// The six quick tiles in their pre-data state, matching Home.svelte's
/// first render with every read still pending: Wi-Fi, Bluetooth and
/// Night light say "Checking…", Do not disturb and Power mode say "Not
/// available", Airplane mode says "No radios found", and every tile is
/// disabled and off. No summary cards exist yet in the shipping app
/// either (they are all behind loaded power, devices or storage).
pub fn home_placeholder_tiles() -> Vec<QuickTileData> {
    let tile = |id: &'static str, title: &str, detail: &str, glyph: &'static str| QuickTileData {
        id,
        title: title.to_string(),
        detail: detail.to_string(),
        glyph,
        on: false,
        enabled: false,
    };
    vec![
        tile("wifi", "Wi-Fi", "Checking…", "wifi"),
        tile("bluetooth", "Bluetooth", "Checking…", "bluetooth"),
        tile("night", "Night light", "Checking…", "moon"),
        tile("dnd", "Do not disturb", "Not available", "bell"),
        tile("power", "Power mode", "Not available", "zap"),
        tile("plane", "Airplane mode", "No radios found", "plane"),
    ]
}

/// Home before any slow read lands, for the first painted frame. The
/// greeting and account come from local file reads (milliseconds), the
/// lede is the shipping no-data base line, and the tiles are the
/// placeholders above; summaries stay empty until power, devices and
/// storage load, exactly as in Home.svelte.
pub fn home_skeleton() -> Home {
    let account = account();
    Home {
        greeting: greeting_for_hour(local_hour(), &account.display_name),
        lede: build_lede(None, &PowerState::default(), &[]),
        account_name: account.display_name,
        hostname: if account.hostname.is_empty() {
            "Bread OS".into()
        } else {
            format!("{} · Bread OS", account.hostname)
        },
        tiles: home_placeholder_tiles(),
        summaries: Vec::new(),
        notes: Vec::new(),
        update_note: None,
        update_note_index: 0,
        cache_bytes: None,
        update_count: 0,
        update_error: false,
        backup_ready: false,
        wifi_on: false,
        bluetooth_on: false,
        automatic_power: false,
        power_mode: String::new(),
        power_profiles: Vec::new(),
        airplane_on: false,
    }
}

/// The Home lede, mirroring Home.svelte line 89:
/// base (SSID or desktop), ` · battery <charge>`, `, <note>`, ` · <names>
/// connected`, then a period. The note prefers the discharging estimate, then
/// the charging estimate, then the lowercased battery state label.
pub fn build_lede(ssid: Option<&str>, power: &PowerState, connected: &[String]) -> String {
    let mut text = match ssid.filter(|value| !value.is_empty()) {
        Some(ssid) => format!("On {ssid}"),
        None => "Your desktop at a glance".to_string(),
    };
    if let Some(charge) = &power.charge {
        text.push_str(&format!(" · battery {charge}"));
    }
    let note = battery_note(power);
    if !note.is_empty() {
        text.push_str(&format!(", {note}"));
    }
    if !connected.is_empty() {
        text.push_str(&format!(" · {} connected", connected.join(", ")));
    }
    text.push('.');
    text
}

pub fn battery_note(power: &PowerState) -> String {
    if let Some(time) = &power.time_remaining {
        format!("about {time} left")
    } else if let Some(time) = &power.time_until_full {
        format!("charging, full in {time}")
    } else if let Some(status) = &power.status {
        status.to_lowercase()
    } else {
        String::new()
    }
}

/// The Battery summary card's small line, mirroring Home.svelte line 104.
pub fn battery_sublabel(power: &PowerState) -> String {
    let state = if let Some(time) = &power.time_remaining {
        format!("{time} left")
    } else if let Some(time) = &power.time_until_full {
        format!("Full in {time}")
    } else if let Some(status) = &power.status {
        status.clone()
    } else {
        power.power_source.clone()
    };
    let health = power
        .health
        .clone()
        .unwrap_or_else(|| "Health unavailable".to_string());
    format!("{state} · {health}")
}

pub fn battery_ring_label(power: &PowerState) -> String {
    power.charge.clone().unwrap_or_else(|| "AC".to_string())
}

pub fn device_detail(device: &ConnectedDevice) -> String {
    match device.battery {
        Some(percent) => format!("Connected · {percent}% battery"),
        None => "Connected".to_string(),
    }
}

fn summary_inventory(
    power: &PowerState,
    connected: &[ConnectedDevice],
    storage: Option<&Storage>,
) -> Vec<Summary> {
    let mut cards = vec![Summary::Battery {
        label: battery_ring_label(power),
        detail: battery_sublabel(power),
    }];
    for device in connected {
        cards.push(Summary::Device {
            name: device.name.clone(),
            detail: device_detail(device),
        });
    }
    if let Some(storage) = storage {
        cards.push(Summary::Storage {
            detail: storage.detail.clone(),
            fraction: storage.fraction,
        });
    }
    cards
}

/// `battery_state_label` from src/src/commands/power.rs.
pub fn battery_state_label(state: &str) -> &str {
    match state {
        "charging" => "Charging",
        "discharging" => "On battery",
        "fully-charged" => "Fully charged",
        "pending-charge" => "Plugged in, not charging",
        "pending-discharge" => "About to discharge",
        "empty" => "Empty",
        other => other,
    }
}

/// Build the power state the way `get_power_info` does: upower only (no sysfs
/// fallback), with time estimates restricted to the matching battery state.
pub fn parse_power_info(battery: Option<&str>, ac: Option<&str>) -> PowerState {
    let state = battery
        .and_then(|text| upower_field(text, "state"))
        .unwrap_or_default();
    let status = if state.is_empty() {
        None
    } else {
        Some(battery_state_label(&state).to_string())
    };
    let charge = battery.and_then(|text| upower_field(text, "percentage"));
    let time_remaining = if matches!(state.as_str(), "discharging" | "pending-discharge") {
        battery.and_then(|text| upower_field(text, "time to empty"))
    } else {
        None
    };
    let time_until_full = if state == "charging" {
        battery.and_then(|text| upower_field(text, "time to full"))
    } else {
        None
    };
    let health = battery.and_then(|text| {
        let full = upower_field(text, "energy-full");
        let design = upower_field(text, "energy-full-design");
        battery_health(full.as_deref(), design.as_deref())
    });
    let power_source = match ac {
        Some(text) => match upower_field(text, "online") {
            Some(value) if value == "yes" => "AC power".to_string(),
            Some(_) => "Battery".to_string(),
            None => "Unknown".to_string(),
        },
        None => "Unknown".to_string(),
    };
    PowerState {
        charge,
        status,
        time_remaining,
        time_until_full,
        health,
        power_source,
    }
}

fn battery_health(full: Option<&str>, design: Option<&str>) -> Option<String> {
    let full: f64 = full?.split_whitespace().next()?.parse().ok()?;
    let design: f64 = design?.split_whitespace().next()?.parse().ok()?;
    (design > 0.0).then(|| format!("{:.0}% of design capacity", full / design * 100.0))
}

fn upower_field(text: &str, name: &str) -> Option<String> {
    text.lines()
        .find_map(|line| {
            let (key, value) = line.split_once(':')?;
            (key.trim() == name).then(|| value.trim().to_string())
        })
        .filter(|value| !value.is_empty())
}

fn upower_devices() -> Option<Vec<String>> {
    let out = Command::new("upower").arg("-e").output().ok()?;
    Some(
        String::from_utf8_lossy(&out.stdout)
            .lines()
            .map(str::to_string)
            .collect(),
    )
}

fn upower_device_info(path: &str) -> Option<String> {
    let out = Command::new("upower").args(["-i", path]).output().ok()?;
    Some(String::from_utf8_lossy(&out.stdout).to_string())
}

fn load_power() -> PowerState {
    let devices = upower_devices().unwrap_or_default();
    let bat = devices
        .iter()
        .find(|line| line.to_lowercase().contains("bat"))
        .cloned();
    let ac = devices
        .iter()
        .find(|line| line.to_lowercase().contains("ac"))
        .cloned();
    let battery_text = bat.and_then(|path| upower_device_info(&path));
    let ac_text = ac.and_then(|path| upower_device_info(&path));
    parse_power_info(battery_text.as_deref(), ac_text.as_deref())
}

struct Account {
    display_name: String,
    hostname: String,
}

fn account() -> Account {
    let username = std::env::var("USER").unwrap_or_else(|_| "User".into());
    let display_name = std::fs::read_to_string("/etc/passwd")
        .ok()
        .and_then(|s| {
            s.lines().find_map(|line| {
                let fields: Vec<_> = line.split(':').collect();
                (fields.len() > 4 && fields[0] == username)
                    .then(|| fields[4].split(',').next().unwrap_or("").to_string())
            })
        })
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| username.clone());
    let hostname = std::fs::read_to_string("/etc/hostname")
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .or_else(|| std::env::var("HOSTNAME").ok())
        .unwrap_or_default();
    Account {
        display_name,
        hostname,
    }
}

struct Wifi {
    on: bool,
    ssid: Option<String>,
    detail: String,
    available: bool,
    note: Option<String>,
}

fn wifi() -> Wifi {
    let radio = Command::new("nmcli").args(["radio", "wifi"]).output();
    let Ok(radio) = radio else {
        return Wifi {
            on: false,
            ssid: None,
            detail: "Unavailable".into(),
            available: false,
            note: Some("Wi-Fi: nmcli is not installed.".into()),
        };
    };
    let on = String::from_utf8_lossy(&radio.stdout).trim() == "enabled";
    let ssid = Command::new("nmcli")
        .args([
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
        ])
        .output()
        .ok()
        .filter(|o| o.status.success())
        .and_then(|o| {
            String::from_utf8_lossy(&o.stdout).lines().find_map(|line| {
                line.strip_prefix("yes:")
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .map(str::to_string)
            })
        });
    let detail = if !on {
        "Off".into()
    } else {
        ssid.clone().unwrap_or_else(|| "On".into())
    };
    Wifi {
        on,
        detail,
        ssid,
        available: true,
        note: None,
    }
}

fn bluetooth_adapter_present() -> bool {
    std::fs::read_dir("/sys/class/bluetooth")
        .map(|mut entries| {
            entries.any(|entry| {
                entry
                    .map(|entry| entry.file_name().to_string_lossy().starts_with("hci"))
                    .unwrap_or(false)
            })
        })
        .unwrap_or(false)
}

fn parse_controller_show(text: &str) -> Option<bool> {
    if !text.trim_start().starts_with("Controller") {
        return None;
    }
    Some(text.lines().any(|line| line.trim() == "Powered: yes"))
}

fn classify_bluetooth(powered: Option<bool>, adapter: bool) -> BtStatus {
    match powered {
        Some(true) => BtStatus::On,
        Some(false) => BtStatus::Off,
        None if adapter => BtStatus::ServiceOff,
        None => BtStatus::NoAdapter,
    }
}

fn parse_device_lines(text: &str) -> Vec<(String, String)> {
    text.lines()
        .filter_map(|line| {
            let rest = line.strip_prefix("Device ")?;
            let (address, name) = rest.split_once(' ')?;
            let address = address.trim();
            let name = name.trim();
            (!address.is_empty() && !name.is_empty())
                .then(|| (address.to_string(), name.to_string()))
        })
        .collect()
}

fn parse_bt_battery(info: &str) -> Option<u32> {
    let line = info
        .lines()
        .find_map(|line| line.trim().strip_prefix("Battery Percentage:"))?;
    let (_, value) = line.split_once('(')?;
    value
        .trim()
        .trim_end_matches(')')
        .parse::<u32>()
        .ok()
        .filter(|percent| *percent <= 100)
}

fn connected_devices() -> Vec<ConnectedDevice> {
    let Ok(connected_out) = Command::new("bluetoothctl")
        .args(["devices", "Connected"])
        .output()
    else {
        return Vec::new();
    };
    let connected_addresses: Vec<String> =
        parse_device_lines(&String::from_utf8_lossy(&connected_out.stdout))
            .into_iter()
            .map(|(address, _)| address)
            .collect();
    if connected_addresses.is_empty() {
        return Vec::new();
    }
    let Ok(paired_out) = Command::new("bluetoothctl")
        .args(["devices", "Paired"])
        .output()
    else {
        return Vec::new();
    };
    parse_device_lines(&String::from_utf8_lossy(&paired_out.stdout))
        .into_iter()
        .filter(|(address, _)| connected_addresses.contains(address))
        .map(|(address, name)| {
            let battery = Command::new("bluetoothctl")
                .args(["info", &address])
                .output()
                .ok()
                .filter(|out| out.status.success())
                .and_then(|out| parse_bt_battery(&String::from_utf8_lossy(&out.stdout)));
            ConnectedDevice { name, battery }
        })
        .collect()
}

fn bluetooth() -> Bluetooth {
    let service_active = Command::new("systemctl")
        .args(["is-active", "--quiet", "bluetooth.service"])
        .status()
        .is_ok_and(|status| status.success());
    let mut note = None;
    let powered = if service_active {
        match Command::new("bluetoothctl").args(["show"]).output() {
            Ok(out) if out.status.success() => {
                parse_controller_show(&String::from_utf8_lossy(&out.stdout))
            }
            Ok(_) => None,
            Err(_) => {
                note = Some("Bluetooth: bluetoothctl is not installed.".into());
                None
            }
        }
    } else {
        None
    };
    let status = classify_bluetooth(powered, bluetooth_adapter_present());
    let connected = if matches!(status, BtStatus::On) {
        connected_devices()
    } else {
        Vec::new()
    };
    Bluetooth {
        status,
        connected,
        note,
    }
}

struct Updates {
    count: usize,
    error: bool,
    note: Option<String>,
}

fn updates() -> Updates {
    // The bakery dry run dominates (about 1.8s against pacman's 0.14s on
    // hermes), so the two checks run side by side instead of in sequence.
    let (pacman, bakery) = std::thread::scope(|scope| {
        let pacman = scope.spawn(crate::updates::pacman_updates);
        let bakery = scope.spawn(crate::updates::bakery_updates);
        (
            pacman
                .join()
                .unwrap_or_else(|_| Err("update check failed".into())),
            bakery
                .join()
                .unwrap_or_else(|_| Err("update check failed".into())),
        )
    });
    let mut notes = Vec::new();
    let pacman_list = match pacman {
        Ok(list) => list,
        Err(error) => {
            notes.push(format!("Updates: {error}"));
            Vec::new()
        }
    };
    let bakery_list = match bakery {
        Ok(list) => list,
        Err(error) => {
            notes.push(format!("Updates: {error}"));
            Vec::new()
        }
    };
    let count = crate::updates::package_total(&pacman_list, &bakery_list);
    Updates {
        count,
        error: !notes.is_empty(),
        note: (!notes.is_empty()).then(|| notes.join(" ")),
    }
}

struct Storage {
    detail: String,
    fraction: f32,
}

fn storage() -> (Option<Storage>, Option<String>) {
    match Command::new("df")
        .args(["-B1", "--output=size,used,avail", "/"])
        .output()
    {
        Ok(out) if out.status.success() => {
            let text = String::from_utf8_lossy(&out.stdout);
            let fields: Vec<_> = text
                .lines()
                .nth(1)
                .unwrap_or("")
                .split_whitespace()
                .collect();
            let total: u64 = fields.first().and_then(|s| s.parse().ok()).unwrap_or(0);
            let used: u64 = fields.get(1).and_then(|s| s.parse().ok()).unwrap_or(0);
            (
                Some(Storage {
                    detail: format!("{} of {} used", gib(used), gib(total)),
                    fraction: if total == 0 {
                        0.0
                    } else {
                        used as f32 / total as f32
                    },
                }),
                None,
            )
        }
        _ => (None, Some("Storage: df failed.".into())),
    }
}

fn gib(bytes: u64) -> String {
    format!("{:.1} GiB", bytes as f64 / 1024_f64.powi(3))
}

pub fn command_exists(name: &str) -> bool {
    Command::new("sh")
        .args(["-c", "command -v \"$1\" >/dev/null 2>&1", "sh", name])
        .status()
        .is_ok_and(|status| status.success())
}

fn notification_state() -> Option<(bool, String)> {
    let prefs = crate::notifications::load().ok()?;
    let effective = prefs
        .get("effective_dnd")
        .and_then(serde_json::Value::as_bool)
        .or_else(|| prefs.get("dnd").and_then(serde_json::Value::as_bool))
        .unwrap_or(false);
    let scheduled = prefs
        .get("schedule")
        .and_then(serde_json::Value::as_bool)
        .unwrap_or(false);
    Some((
        effective,
        if effective {
            "On".into()
        } else if scheduled {
            "Scheduled".into()
        } else {
            "Off".into()
        },
    ))
}

/// Toggle Do Not Disturb like Home.svelte does: turning it off also clears the
/// schedule flag, so an enabled schedule cannot keep effective_dnd on.
pub fn toggle_dnd() -> Result<(), String> {
    let mut prefs = crate::notifications::load()?;
    let object = prefs
        .as_object_mut()
        .ok_or("notification settings must be an object")?;
    let was_on = object
        .get("effective_dnd")
        .and_then(serde_json::Value::as_bool)
        .or_else(|| object.get("dnd").and_then(serde_json::Value::as_bool))
        .unwrap_or(false);
    object.insert("dnd".into(), serde_json::Value::Bool(!was_on));
    if was_on {
        object.insert("schedule".into(), serde_json::Value::Bool(false));
    }
    crate::notifications::save(&prefs)
}

struct PowerModes {
    backend: String,
    current: String,
    profiles: Vec<String>,
    tlp_setup_available: bool,
}

fn command_text(program: &str, args: &[&str]) -> Option<String> {
    let out = Command::new(program).args(args).output().ok()?;
    out.status
        .success()
        .then(|| String::from_utf8_lossy(&out.stdout).trim().to_string())
}

fn power_modes() -> PowerModes {
    for backend in ["powerprofilesctl", "tlpctl"] {
        if let Some(list) = command_text(backend, &["list"]) {
            let profiles = ["power-saver", "balanced", "performance"]
                .into_iter()
                .filter(|profile| list.contains(profile))
                .map(str::to_string)
                .collect::<Vec<_>>();
            if !profiles.is_empty() {
                return PowerModes {
                    backend: backend.to_string(),
                    current: command_text(backend, &["get"]).unwrap_or_default(),
                    profiles,
                    tlp_setup_available: false,
                };
            }
        }
    }
    PowerModes {
        backend: String::new(),
        current: String::new(),
        profiles: Vec::new(),
        tlp_setup_available: command_exists("tlp") && !command_exists("tlpctl"),
    }
}

fn automatic_power() -> bool {
    Command::new("systemctl")
        .args(["is-enabled", "bos-settings-power-auto.timer"])
        .output()
        .is_ok_and(|out| out.status.success())
}

#[derive(Clone, Serialize, Deserialize)]
pub struct Radio {
    pub id: u32,
    pub kind: String,
    pub blocked: bool,
    pub hardware_blocked: bool,
}

pub fn radio_states() -> Result<Vec<Radio>, String> {
    let out = Command::new("rfkill")
        .arg("--json")
        .env("LC_ALL", "C")
        .output()
        .map_err(|error| error.to_string())?;
    if !out.status.success() {
        return Err(crate::util::fail_output(&out, "Reading radio state"));
    }
    let value: serde_json::Value =
        serde_json::from_slice(&out.stdout).map_err(|error| error.to_string())?;
    let rows = value
        .get("rfkilldevices")
        .and_then(|v| v.as_array())
        .ok_or("Invalid radio status")?;
    Ok(rows
        .iter()
        .filter_map(|row| {
            let kind = row.get("type")?.as_str()?;
            if !["wlan", "bluetooth", "wwan"].contains(&kind) {
                return None;
            }
            Some(Radio {
                id: u32::try_from(row.get("id")?.as_u64()?).ok()?,
                kind: kind.into(),
                blocked: row.get("soft").and_then(|v| v.as_str()) == Some("blocked"),
                hardware_blocked: row.get("hard").and_then(|v| v.as_str()) == Some("blocked"),
            })
        })
        .collect())
}

fn block_radios(blocked: bool, ids: &[u32]) -> Result<(), String> {
    for id in ids {
        let out = Command::new("rfkill")
            .arg(if blocked { "block" } else { "unblock" })
            .arg(id.to_string())
            .output()
            .map_err(|error| error.to_string())?;
        if !out.status.success() {
            return Err(crate::util::fail_output(&out, "Changing airplane mode"));
        }
    }
    Ok(())
}

fn airplane_state() -> (bool, bool) {
    let Ok(radios) = radio_states() else {
        return (false, false);
    };
    if radios.is_empty() {
        return (false, false);
    }
    (true, radios.iter().all(|radio| radio.blocked))
}

pub fn backup_repo() -> Option<String> {
    let path = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".config")))
        .unwrap_or_else(|| PathBuf::from(".config"))
        .join("bos-settings/backup.toml");
    let text = std::fs::read_to_string(path).ok()?;
    let doc = text.parse::<toml_edit::DocumentMut>().ok()?;
    doc.get("repo")
        .and_then(toml_edit::Item::as_str)
        .map(str::trim)
        .filter(|repo| !repo.is_empty())
        .map(str::to_string)
}

pub fn set_wifi_radio(enabled: bool) -> Result<(), String> {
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

pub fn set_bluetooth_power(on: bool) -> Result<(), String> {
    let out = Command::new("bluetoothctl")
        .args(["power", if on { "on" } else { "off" }])
        .output()
        .map_err(|error| error.to_string())?;
    if out.status.success() {
        Ok(())
    } else {
        Err(String::from_utf8_lossy(&out.stderr).trim().to_string())
    }
}

pub fn set_power_mode(profile: &str) -> Result<(), String> {
    let modes = power_modes();
    if modes.backend.is_empty() || !modes.profiles.iter().any(|item| item == profile) {
        return Err("This power profile is not available".into());
    }
    let out = Command::new(&modes.backend)
        .args(["set", profile])
        .output()
        .map_err(|error| error.to_string())?;
    if out.status.success() {
        Ok(())
    } else {
        Err(String::from_utf8_lossy(&out.stderr).trim().to_string())
    }
}

pub fn set_airplane(enabled: bool) -> Result<(), String> {
    let radios = radio_states()?;
    let ids: Vec<u32> = radios.iter().map(|radio| radio.id).collect();
    if ids.is_empty() {
        return Err("No wireless radios found".into());
    }
    block_radios(enabled, &ids)
}

fn cache_bytes() -> Option<u64> {
    let package = dir_size_allocated(Path::new("/var/cache/pacman/pkg"));
    let app = absolute_env("XDG_CACHE_HOME")
        .or_else(|| std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".cache")))
        .and_then(|path| dir_size_allocated(&path));
    let trash = absolute_env("XDG_DATA_HOME")
        .or_else(|| std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".local/share")))
        .and_then(|path| dir_size_allocated(&path.join("Trash")));
    match (package, app, trash) {
        (None, None, None) => None,
        (package, app, trash) => Some(package.unwrap_or(0) + app.unwrap_or(0) + trash.unwrap_or(0)),
    }
}

fn absolute_env(name: &str) -> Option<PathBuf> {
    std::env::var_os(name)
        .map(PathBuf::from)
        .filter(|path| path.is_absolute())
}

/// Match src/src/commands/storage.rs size(): missing paths count as zero and
/// du runs in allocated 1-byte blocks (-s -B1), not apparent size (-sb).
fn dir_size_allocated(path: &Path) -> Option<u64> {
    if !path.exists() {
        return Some(0);
    }
    let out = Command::new("du")
        .args(["-s", "-B1", "--"])
        .arg(path)
        .output()
        .ok()?;
    String::from_utf8_lossy(&out.stdout)
        .split_whitespace()
        .next()?
        .parse()
        .ok()
}

fn local_hour() -> u32 {
    // The shipping greeting uses the machine's local hour. UTC is hours off
    // on this laptop (AWST), which is why the prototype said morning at 13:00.
    let Ok(out) = Command::new("date").args(["+%H"]).output() else {
        return 12;
    };
    String::from_utf8_lossy(&out.stdout)
        .trim()
        .parse()
        .unwrap_or(12)
}

#[cfg(test)]
mod home_tests {
    use super::*;

    const AC_ONLINE: &str = "  online:             yes\n";
    const DISCHARGING: &str = "\
  state:               discharging
  energy-rate:         10 W
  percentage:          97%
  time to empty:       50.3 hours
  energy-full:         60 Wh
  energy-full-design:  64.5 Wh
";
    const CHARGING: &str = "\
  state:               charging
  percentage:          80%
  time to full:        45 minutes
  energy-full:         51.6 Wh
  energy-full-design:  64.5 Wh
";
    const FULL: &str = "\
  state:               fully-charged
  percentage:          97%
  time to empty:       50.3 hours
  energy-full:         62.6 Wh
  energy-full-design:  67.3 Wh
";

    fn storage_fixture() -> Storage {
        Storage {
            detail: "541.0 GiB of 732.9 GiB used".into(),
            fraction: 541.0 / 732.9,
        }
    }

    fn device(name: &str, battery: Option<u32>) -> ConnectedDevice {
        ConnectedDevice {
            name: name.into(),
            battery,
        }
    }

    #[test]
    fn lede_composition_matches_svelte_across_battery_states() {
        let discharging = parse_power_info(Some(DISCHARGING), Some(AC_ONLINE));
        let connected = vec![
            "CMF Buds Pro 2".to_string(),
            "Purple PS5 Controller".to_string(),
        ];
        assert_eq!(
            build_lede(Some("HomeNet"), &discharging, &connected),
            "On HomeNet · battery 97%, about 50.3 hours left · CMF Buds Pro 2, Purple PS5 Controller connected."
        );
        assert_eq!(
            build_lede(None, &discharging, &connected),
            "Your desktop at a glance · battery 97%, about 50.3 hours left · CMF Buds Pro 2, Purple PS5 Controller connected."
        );

        // upower still reports "time to empty" on AC; fully charged ignores it.
        let full = parse_power_info(Some(FULL), Some(AC_ONLINE));
        assert_eq!(
            build_lede(None, &full, &[]),
            "Your desktop at a glance · battery 97%, fully charged."
        );

        let charging = parse_power_info(Some(CHARGING), Some(AC_ONLINE));
        assert_eq!(
            build_lede(None, &charging, &[]),
            "Your desktop at a glance · battery 80%, charging, full in 45 minutes."
        );

        let no_battery = parse_power_info(None, Some(AC_ONLINE));
        assert_eq!(
            build_lede(None, &no_battery, &[]),
            "Your desktop at a glance."
        );
        assert_eq!(build_lede(Some("Cafe"), &no_battery, &[]), "On Cafe.");
    }

    #[test]
    fn battery_sublabel_selection_matches_svelte() {
        let discharging = parse_power_info(Some(DISCHARGING), Some(AC_ONLINE));
        assert_eq!(
            battery_sublabel(&discharging),
            "50.3 hours left · 93% of design capacity"
        );
        assert_eq!(battery_ring_label(&discharging), "97%");

        let charging = parse_power_info(Some(CHARGING), Some(AC_ONLINE));
        assert_eq!(
            battery_sublabel(&charging),
            "Full in 45 minutes · 80% of design capacity"
        );

        let full = parse_power_info(Some(FULL), Some(AC_ONLINE));
        assert_eq!(
            battery_sublabel(&full),
            "Fully charged · 93% of design capacity"
        );

        let no_battery = parse_power_info(None, None);
        assert_eq!(
            battery_sublabel(&no_battery),
            "Unknown · Health unavailable"
        );
        assert_eq!(battery_ring_label(&no_battery), "AC");
    }

    #[test]
    fn summary_inventory_covers_zero_one_and_two_connected_devices() {
        let power = parse_power_info(Some(FULL), Some(AC_ONLINE));
        let storage = storage_fixture();

        let zero = summary_inventory(&power, &[], Some(&storage));
        assert_eq!(
            zero,
            vec![
                Summary::Battery {
                    label: "97%".into(),
                    detail: "Fully charged · 93% of design capacity".into(),
                },
                Summary::Storage {
                    detail: "541.0 GiB of 732.9 GiB used".into(),
                    fraction: 541.0 / 732.9,
                },
            ]
        );

        let one = summary_inventory(
            &power,
            &[device("CMF Buds Pro 2", Some(80))],
            Some(&storage),
        );
        assert_eq!(
            one,
            vec![
                Summary::Battery {
                    label: "97%".into(),
                    detail: "Fully charged · 93% of design capacity".into(),
                },
                Summary::Device {
                    name: "CMF Buds Pro 2".into(),
                    detail: "Connected · 80% battery".into(),
                },
                Summary::Storage {
                    detail: "541.0 GiB of 732.9 GiB used".into(),
                    fraction: 541.0 / 732.9,
                },
            ]
        );

        let two = summary_inventory(
            &power,
            &[
                device("CMF Buds Pro 2", Some(80)),
                device("Purple PS5 Controller", None),
            ],
            Some(&storage),
        );
        assert_eq!(
            two,
            vec![
                Summary::Battery {
                    label: "97%".into(),
                    detail: "Fully charged · 93% of design capacity".into(),
                },
                Summary::Device {
                    name: "CMF Buds Pro 2".into(),
                    detail: "Connected · 80% battery".into(),
                },
                Summary::Device {
                    name: "Purple PS5 Controller".into(),
                    detail: "Connected".into(),
                },
                Summary::Storage {
                    detail: "541.0 GiB of 732.9 GiB used".into(),
                    fraction: 541.0 / 732.9,
                },
            ]
        );

        assert_eq!(two.len(), 4);
        assert!(matches!(two.first(), Some(Summary::Battery { .. })));
        assert!(matches!(two.last(), Some(Summary::Storage { .. })));
    }

    #[test]
    fn bluetooth_parsing_matches_the_shipping_device_rows() {
        let paired = "\
Device AA:BB:CC:DD:EE:01 CMF Buds Pro 2
Device AA:BB:CC:DD:EE:02 Purple PS5 Controller
Device AA:BB:CC:DD:EE:03 Unconnected Speaker
";
        let connected = "Device AA:BB:CC:DD:EE:02 Purple PS5 Controller\nDevice AA:BB:CC:DD:EE:01 CMF Buds Pro 2\n";
        let connected_addresses: Vec<String> = parse_device_lines(connected)
            .into_iter()
            .map(|(address, _)| address)
            .collect();
        let filtered: Vec<String> = parse_device_lines(paired)
            .into_iter()
            .filter(|(address, _)| connected_addresses.contains(address))
            .map(|(_, name)| name)
            .collect();
        // Order follows the paired list, as get_paired_devices does.
        assert_eq!(filtered, ["CMF Buds Pro 2", "Purple PS5 Controller"]);
        assert_eq!(
            parse_bt_battery("  Battery Percentage: 0x50 (80)\n"),
            Some(80)
        );
        assert_eq!(parse_bt_battery("  Battery Percentage: 0x64 (101)\n"), None);
        assert_eq!(classify_bluetooth(None, true), BtStatus::ServiceOff);
        assert_eq!(classify_bluetooth(None, false), BtStatus::NoAdapter);
    }

    #[test]
    fn greeting_matches_greeting_with_name() {
        assert_eq!(greeting_for_hour(3, ""), "Still up?");
        assert_eq!(greeting_for_hour(3, "Riley"), "Still up, Riley?");
        assert_eq!(greeting_for_hour(9, ""), "Good morning");
        assert_eq!(greeting_for_hour(9, "Riley"), "Good morning, Riley");
        assert_eq!(greeting_for_hour(13, "Riley"), "Good afternoon, Riley");
        assert_eq!(greeting_for_hour(20, "  "), "Good evening");
        assert_eq!(greeting_for_hour(5, "Riley"), "Good morning, Riley");
        assert_eq!(greeting_for_hour(18, "Riley"), "Good evening, Riley");
    }

    #[test]
    fn status_text_keeps_updates_note_in_shipping_order() {
        let notes = vec!["Wi-Fi: nmcli is not installed.".to_string()];
        let mut home = home_skeleton();
        home.notes = notes;
        home.update_note_index = 1;
        assert_eq!(home_status_text(&home), "Wi-Fi: nmcli is not installed.");
        home.update_note = Some("Updates: pacman failed.".into());
        assert_eq!(
            home_status_text(&home),
            "Wi-Fi: nmcli is not installed. Updates: pacman failed."
        );
        home.notes.push("Storage: df failed.".into());
        assert_eq!(
            home_status_text(&home),
            "Wi-Fi: nmcli is not installed. Updates: pacman failed. Storage: df failed."
        );
    }

    #[test]
    fn skeleton_tiles_match_svelte_preload_home() {
        let tiles = home_placeholder_tiles();
        let got: Vec<(&str, &str, bool, bool)> = tiles
            .iter()
            .map(|tile| (tile.id, tile.detail.as_str(), tile.on, tile.enabled))
            .collect();
        assert_eq!(
            got,
            vec![
                ("wifi", "Checking…", false, false),
                ("bluetooth", "Checking…", false, false),
                ("night", "Checking…", false, false),
                ("dnd", "Not available", false, false),
                ("power", "Not available", false, false),
                ("plane", "No radios found", false, false),
            ]
        );
        assert_eq!(tiles[4].title, "Power mode");
    }

    #[test]
    fn skeleton_is_the_svelte_no_data_home() {
        let home = home_skeleton();
        assert_eq!(home.lede, "Your desktop at a glance.");
        assert!(home.summaries.is_empty());
        assert_eq!(home.tiles.len(), 6);
        assert_eq!(home.cache_bytes, None);
        assert_eq!(home.update_count, 0);
        assert!(!home.greeting.is_empty());
        assert!(!home.account_name.is_empty());
        assert_eq!(home_status_text(&home), "");
    }
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Appearance {
    pub gaps_in: i64,
    pub gaps_out: i64,
    pub border_size: i64,
    pub active_border: String,
    pub inactive_border: String,
    pub rounding: i64,
    pub blur_enabled: bool,
    pub blur_size: i64,
    pub blur_passes: i64,
    pub shadow_enabled: bool,
    pub shadow_range: i64,
    pub layout: String,
    pub resize_on_border: bool,
}

impl Default for Appearance {
    fn default() -> Self {
        Self {
            gaps_in: 5,
            gaps_out: 10,
            border_size: 2,
            active_border: "rgba(88c0d0ff)".into(),
            inactive_border: "rgba(4c566aff)".into(),
            rounding: 8,
            blur_enabled: true,
            blur_size: 6,
            blur_passes: 2,
            shadow_enabled: true,
            shadow_range: 12,
            layout: "dwindle".into(),
            resize_on_border: true,
        }
    }
}

fn settings_path() -> PathBuf {
    let base = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))
        .unwrap_or_else(|| PathBuf::from(".config"));
    base.join("hypr/settings.json")
}

pub fn load_appearance() -> Appearance {
    std::fs::read_to_string(settings_path())
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

/// Merge the keys this page owns into the existing JSON object and reload
/// Hyprland. Other keys (colours, keyboard, scroll) are left untouched.
pub fn save_appearance(appearance: &Appearance) -> Result<(), String> {
    let path = settings_path();
    let mut stored = std::fs::read_to_string(&path)
        .ok()
        .and_then(|s| serde_json::from_str::<serde_json::Value>(&s).ok())
        .unwrap_or_else(|| serde_json::json!({}));
    let values = serde_json::to_value(appearance).map_err(|e| e.to_string())?;
    let object = stored
        .as_object_mut()
        .ok_or("Appearance settings must be a JSON object")?;
    for (key, value) in values
        .as_object()
        .expect("appearance serializes to an object")
    {
        object.insert(key.clone(), value.clone());
    }
    let json = serde_json::to_string_pretty(&stored).map_err(|e| e.to_string())?;
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    if path.exists() {
        let backup = path.with_extension("json.bak");
        std::fs::copy(&path, &backup).map_err(|e| format!("could not back up settings: {e}"))?;
    }
    let tmp = path.with_extension("json.tmp");
    std::fs::write(&tmp, json).map_err(|e| e.to_string())?;
    std::fs::rename(&tmp, &path).map_err(|e| e.to_string())?;
    match Command::new("hyprctl").arg("reload").status() {
        Ok(status) if status.success() => Ok(()),
        Ok(_) => Err("Saved, but Hyprland refused the reload.".into()),
        Err(_) => Err("Saved. hyprctl is not available here, so nothing was reloaded.".into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn appearance_round_trips_only_its_own_keys() {
        let dir = std::env::temp_dir().join(format!("bos-slint-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("hypr")).unwrap();
        let path = dir.join("hypr/settings.json");
        std::fs::write(&path, r#"{"kb_layout":"us","gaps_in":1,"extra":true}"#).unwrap();
        // The helper reads XDG paths, so exercise the merge directly.
        let mut stored: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
        let appearance = Appearance {
            gaps_in: 9,
            ..Appearance::default()
        };
        let values = serde_json::to_value(&appearance).unwrap();
        for (key, value) in values.as_object().unwrap() {
            stored
                .as_object_mut()
                .unwrap()
                .insert(key.clone(), value.clone());
        }
        assert_eq!(stored["kb_layout"], "us");
        assert_eq!(stored["extra"], true);
        assert_eq!(stored["gaps_in"], 9);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Builtin preview rows carry tokens resolved from bread-theme's
    /// registry, distinct per theme; custom and removed-builtin rows do
    /// not (their existing preview rendering is untouched).
    #[test]
    fn builtin_preview_rows_carry_resolved_tokens() {
        let ids: Vec<&str> = BUILTIN_THEMES.iter().map(|(id, _)| *id).collect();
        assert_eq!(ids, ["liquid-motion", "glass-workbench", "spotlight"]);

        // One palette snapshot for derivation and expectations alike: the
        // live palette is read from disk/env, so a concurrent test that
        // sandboxes HOME must not flip values mid-assertion.
        let palette = bread_theme::load_palette();
        let by_name = palette_hex_by_name(&palette);
        let tokens_for = |id: &str| {
            let theme = bread_theme::shell::load_named(id).expect("builtin must resolve");
            preview_tokens_for(&theme, &by_name)
        };
        let lm = tokens_for("liquid-motion");
        let gw = tokens_for("glass-workbench");
        let spot = tokens_for("spotlight");
        for tokens in [&lm, &gw, &spot] {
            for hex in [&tokens.bar_bg, &tokens.accent, &tokens.selected, &tokens.fg] {
                assert!(
                    hex.starts_with('#') && hex.len() == 7,
                    "expected #rrggbb from the palette, got: {hex}"
                );
            }
            assert!(!tokens.light);
        }
        assert_eq!(
            (lm.radius_bar, gw.radius_bar, spot.radius_bar),
            (16, 0, 999)
        );
        assert_eq!(lm.bar_border, "full");
        assert_eq!(gw.bar_border, "bottom");
        assert!(spot.bar_centered && !lm.bar_centered && !gw.bar_centered);
        assert_eq!((lm.selected_alpha, gw.selected_alpha), (0.22, 0.28));

        assert_eq!(lm.accent, palette.color4);
        assert_eq!(gw.accent, palette.color2);
        assert_eq!(spot.accent, palette.foreground);
        assert_eq!(spot.selected, palette.foreground);
        assert_ne!(lm.accent, gw.accent);
        assert_ne!(lm.accent, spot.accent);
    }

    #[test]
    fn custom_and_removed_rows_get_no_preview_tokens() {
        // A user theme extending spotlight (spotlight-varela) is custom:
        // tokens must stay None however it resolves on disk.
        assert!(preview_tokens("spotlight-varela", true).is_none());
        assert!(preview_tokens("spotlight", true).is_none());
        assert!(preview_tokens("liquid-motion", true).is_none());
        for id in ["loaf", "daylight"] {
            assert!(
                preview_tokens(id, false).is_none(),
                "'{id}' must stay unpreviewed"
            );
            assert!(
                !BUILTIN_THEMES.iter().any(|(b, _)| b == &id),
                "'{id}' must not be a listed builtin"
            );
        }
    }
}

// ---- Appearance hub: shell themes, wallpapers, text settings ----

/// Preview swatches for one standard (builtin) shell theme, resolved from
/// bread-theme's declarative registry at runtime: the loaded `ShellTheme`'s
/// `[tokens]` / `[launcher]` / window spec, palette token names resolved
/// against the live session palette via
/// `bread_theme::css_custom_properties`. Mirrors the shipping backend in
/// `src/src/commands/shell_theme.rs` (separate crates; this prototype has
/// no shared code path with the Tauri crate, and no per-theme hex is
/// hard-coded in either).
#[derive(Debug, Clone, PartialEq)]
pub struct PreviewTokens {
    pub bar_bg: String,
    pub bar_alpha: f64,
    pub panel_alpha: f64,
    pub accent: String,
    pub accent_to: String,
    pub selected: String,
    pub selected_alpha: f64,
    pub fg: String,
    pub line: String,
    pub line_alpha: f64,
    pub radius_bar: i64,
    pub radius_panel: i64,
    pub radius_row: i64,
    pub bar_border: String,
    pub bar_centered: bool,
    pub light: bool,
}

pub struct ThemeInfo {
    pub id: String,
    pub name: String,
    /// Theme id the preview matches on, as the shipping data-theme
    /// selectors do: only an exact id picks a specialised bar.
    pub preview: String,
    pub custom: bool,
    /// Token-derived preview for builtin themes; `None` for custom themes,
    /// which keep their existing preview rendering untouched.
    pub preview_tokens: Option<PreviewTokens>,
}

pub struct LibItem {
    pub name: String,
    pub path: String,
}

pub struct Extra {
    pub themes: Vec<ThemeInfo>,
    pub active_theme: String,
    pub wallpaper: Option<String>,
    pub wallpaper_name: String,
    pub library_dir: String,
    pub library: Vec<LibItem>,
    pub text_size: i64,
    pub font: String,
    pub monitors: Vec<MonitorInfo>,
    pub wallpapers: Vec<(String, String)>,
}

#[derive(Clone)]
pub struct MonitorInfo {
    pub name: String,
    pub mode: String,
}

/// bread_theme's standard compiled-in themes, in presentation order.
/// Daylight and Loaf are being removed upstream, so they are neither
/// listed nor previewed here even though the pinned bread-theme tag
/// (v0.8.2, same as the shipping app) still ships them.
const BUILTIN_THEMES: &[(&str, &str)] = &[
    ("liquid-motion", "Liquid Motion"),
    ("glass-workbench", "Glass Workbench"),
    ("spotlight", "Spotlight"),
];

fn is_removed_builtin(id: &str) -> bool {
    matches!(id, "loaf" | "daylight")
}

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
    // Same panel/ink swap as bread_theme::shell::style::subst_pairs.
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

/// `None` for custom themes (including a user's `spotlight-varela`, which
/// extends spotlight but is found on disk) and for removed builtins: those
/// rows keep their existing preview and never route through tokens.
pub fn preview_tokens(id: &str, custom: bool) -> Option<PreviewTokens> {
    if custom || is_removed_builtin(id) {
        return None;
    }
    let theme = bread_theme::shell::load_named(id).ok()?;
    let by_name = palette_hex_by_name(&bread_theme::load_palette());
    Some(preview_tokens_for(&theme, &by_name))
}

const WALLPAPER_EXTS: &[&str] = &["png", "jpg", "jpeg", "webp", "gif", "bmp"];
const MAX_THUMBS: usize = 12;

fn config_dir() -> PathBuf {
    std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))
        .unwrap_or_else(|| PathBuf::from(".config"))
}

fn home_dir() -> PathBuf {
    std::env::var_os("HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("/root"))
}

fn shell_toml() -> PathBuf {
    config_dir().join("bread/shell.toml")
}

pub fn load_extra() -> Extra {
    let (themes, active_theme) = themes();
    let (wallpaper, wallpaper_name) = current_wallpaper();
    let library_dir = home_dir().join("Pictures/Backgrounds");
    Extra {
        themes,
        active_theme,
        wallpaper,
        wallpaper_name,
        library_dir: library_dir.to_string_lossy().to_string(),
        library: library(&library_dir),
        text_size: text_prefs().0,
        font: text_prefs().1,
        monitors: live_monitors(),
        wallpapers: wallpapers_by_output(),
    }
}

pub fn live_monitors() -> Vec<MonitorInfo> {
    let Ok(out) = Command::new("hyprctl").args(["monitors", "-j"]).output() else {
        return Vec::new();
    };
    let Ok(value) = serde_json::from_slice::<serde_json::Value>(&out.stdout) else {
        return Vec::new();
    };
    value
        .as_array()
        .map(|rows| {
            rows.iter()
                .filter_map(|row| {
                    let name = row.get("name")?.as_str()?.to_string();
                    let width = row.get("width").and_then(|v| v.as_i64()).unwrap_or(0);
                    let height = row.get("height").and_then(|v| v.as_i64()).unwrap_or(0);
                    Some(MonitorInfo {
                        name,
                        mode: format!("{width}x{height}"),
                    })
                })
                .collect()
        })
        .unwrap_or_default()
}

pub fn wallpapers_by_output() -> Vec<(String, String)> {
    let path = config_dir().join("breadpaper/current.json");
    let Ok(text) = std::fs::read_to_string(path) else {
        return Vec::new();
    };
    let Ok(value) = serde_json::from_str::<serde_json::Value>(&text) else {
        return Vec::new();
    };
    value
        .get("outputs")
        .and_then(|v| v.as_object())
        .map(|outputs| {
            outputs
                .iter()
                .filter_map(|(output, path)| Some((output.clone(), path.as_str()?.to_string())))
                .collect()
        })
        .unwrap_or_default()
}

pub fn set_wallpaper_on(output: &str, path: &str) -> Result<(), String> {
    let status = Command::new("breadpaper")
        .args(["--output", output, "set"])
        .arg(path)
        .status()
        .map_err(|error| error.to_string())?;
    if status.success() {
        Ok(())
    } else {
        Err("breadpaper refused the wallpaper".into())
    }
}

fn themes() -> (Vec<ThemeInfo>, String) {
    let mut out: Vec<ThemeInfo> = Vec::new();
    let mut seen: Vec<String> = Vec::new();
    for dir in [
        config_dir().join("bread/themes"),
        PathBuf::from("/usr/share/bread/themes"),
    ] {
        let Ok(entries) = std::fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let id = entry.file_name().to_string_lossy().to_string();
            if seen.contains(&id) {
                continue;
            }
            let Ok(text) = std::fs::read_to_string(entry.path().join("theme.toml")) else {
                continue;
            };
            let Ok(value) = text.parse::<toml::Value>() else {
                continue;
            };
            let name = value
                .get("name")
                .and_then(|n| n.as_str())
                .unwrap_or(&id)
                .to_string();
            let preview = id.clone();
            seen.push(id.clone());
            out.push(ThemeInfo {
                id,
                name,
                preview,
                custom: true,
                preview_tokens: None,
            });
        }
    }
    for (id, name) in BUILTIN_THEMES {
        if !seen.iter().any(|s| s == id) {
            out.push(ThemeInfo {
                id: (*id).into(),
                name: (*name).into(),
                preview: (*id).into(),
                custom: false,
                preview_tokens: preview_tokens(id, false),
            });
        }
    }
    (out, active_theme())
}

fn active_theme() -> String {
    std::fs::read_to_string(shell_toml())
        .ok()
        .and_then(|s| s.parse::<toml::Value>().ok())
        .and_then(|v| v.get("active").and_then(|a| a.as_str()).map(str::to_string))
        .unwrap_or_else(|| "liquid-motion".into())
}

pub fn set_theme(id: &str) -> Result<(), String> {
    let available = themes().0;
    if !available.iter().any(|theme| theme.id == id) {
        return Err(format!("no shell theme with id '{id}'"));
    }
    let path = shell_toml();
    let text = std::fs::read_to_string(&path).unwrap_or_default();
    let line = format!("active = \"{id}\"");
    let mut out: Vec<String> = Vec::new();
    let mut replaced = false;
    for existing in text.lines() {
        if !replaced && existing.trim_start().starts_with("active") && existing.contains('=') {
            out.push(line.clone());
            replaced = true;
        } else {
            out.push(existing.to_string());
        }
    }
    if !replaced {
        out.push(line);
    }
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    std::fs::write(&path, out.join("\n") + "\n").map_err(|e| e.to_string())
}

pub fn restart_shell() -> Result<(), String> {
    use std::process::{Command, Stdio};
    for app in ["breadbar", "breadbox"] {
        let _ = Command::new("pkill").args(["-x", app]).status();
    }
    std::thread::sleep(std::time::Duration::from_millis(250));
    let spawn = |prog: &str, args: &[&str]| {
        let _ = Command::new("setsid")
            .arg("-f")
            .arg(prog)
            .args(args)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
    };
    spawn("breadbar", &[]);
    spawn("breadbox", &["listen"]);
    Ok(())
}

pub fn current_wallpaper() -> (Option<String>, String) {
    let out = Command::new("breadpaper").arg("get").output();
    let path = out
        .ok()
        .filter(|o| o.status.success())
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
        .filter(|s| !s.is_empty());
    let name = path
        .as_deref()
        .and_then(|p| p.rsplit('/').next())
        .unwrap_or("")
        .to_string();
    (path, name)
}

fn library(dir: &PathBuf) -> Vec<LibItem> {
    fn walk(dir: &std::path::Path, depth: usize, out: &mut Vec<PathBuf>) {
        if depth == 0 || out.len() >= MAX_THUMBS {
            return;
        }
        let Ok(entries) = std::fs::read_dir(dir) else {
            return;
        };
        let mut entries: Vec<_> = entries.flatten().collect();
        entries.sort_by_key(|e| e.file_name());
        for entry in entries {
            if out.len() >= MAX_THUMBS {
                return;
            }
            let path = entry.path();
            if path.is_dir() {
                walk(&path, depth - 1, out);
            } else if path
                .extension()
                .and_then(|e| e.to_str())
                .map(|e| WALLPAPER_EXTS.iter().any(|x| x.eq_ignore_ascii_case(e)))
                .unwrap_or(false)
            {
                out.push(path);
            }
        }
    }
    let mut paths = Vec::new();
    walk(dir, 2, &mut paths);
    paths
        .into_iter()
        .map(|p| LibItem {
            name: p
                .file_name()
                .map(|n| n.to_string_lossy().to_string())
                .unwrap_or_default(),
            path: p.to_string_lossy().to_string(),
        })
        .collect()
}

pub fn set_wallpaper(path: &str) -> Result<(), String> {
    let status = Command::new("breadpaper")
        .args(["set", path])
        .status()
        .map_err(|e| e.to_string())?;
    if status.success() {
        Ok(())
    } else {
        Err("breadpaper refused the wallpaper".into())
    }
}

pub fn choose_wallpaper() -> Option<String> {
    let out = Command::new("zenity")
        .args([
            "--file-selection",
            "--title=Choose a wallpaper",
            "--file-filter=Images | *.png *.jpg *.jpeg *.webp *.gif *.bmp",
        ])
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    let path = String::from_utf8_lossy(&out.stdout).trim().to_string();
    (!path.is_empty()).then_some(path)
}

fn text_prefs() -> (i64, String) {
    let path = config_dir().join("hypr/bos-settings-v2.json");
    let value: serde_json::Value = std::fs::read_to_string(path)
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_else(|| serde_json::json!({}));
    (
        value
            .get("text_size")
            .and_then(|v| v.as_u64())
            .unwrap_or(14) as i64,
        value
            .get("font_family")
            .and_then(|v| v.as_str())
            .unwrap_or("Varela Round")
            .to_string(),
    )
}

pub fn save_text(size: i64, font: &str) -> Result<(), String> {
    let mut prefs = crate::prefs::load();
    prefs.text_size = size as u32;
    prefs.font_family = font.to_string();
    crate::prefs::save(&prefs)
}

fn set_ini_key(text: &str, key: &str, value: &str) -> String {
    let mut lines: Vec<String> = text.lines().map(String::from).collect();
    let start = lines.iter().position(|l| l.trim() == "[Settings]");
    let Some(start) = start else {
        lines.push("[Settings]".into());
        lines.push(format!("{key}={value}"));
        return lines.join("\n") + "\n";
    };
    let end = (start + 1..lines.len())
        .find(|&i| lines[i].trim().starts_with('['))
        .unwrap_or(lines.len());
    let found = (start + 1..end).find(|&i| {
        lines[i]
            .split_once('=')
            .is_some_and(|(k, _)| k.trim() == key)
    });
    match found {
        Some(i) => lines[i] = format!("{key}={value}"),
        None => lines.insert(end, format!("{key}={value}")),
    }
    lines.join("\n") + "\n"
}

// ---- About ----

pub struct About {
    pub os: String,
    pub version: Option<String>,
    pub kernel: String,
    pub cpu: String,
    pub gpu: String,
    pub gpu_full: String,
    pub memory: String,
    pub disk: String,
    pub uptime: String,
    pub hostname: String,
    pub channel: String,
}

pub struct HealthCheck {
    pub name: String,
    pub ok: bool,
    pub output: String,
}

pub fn load_about() -> About {
    let os_release = std::fs::read_to_string("/etc/os-release").unwrap_or_default();
    let field = |key: &str| {
        os_release.lines().find_map(|line| {
            line.strip_prefix(key)
                .map(|rest| rest.trim_start_matches('=').trim_matches('"').to_string())
        })
    };
    let os = field("PRETTY_NAME").unwrap_or_else(|| "BOS".into());
    let version = field("VERSION_ID").filter(|v| !v.is_empty());
    let kernel = command_line("uname", &["-r"]).unwrap_or_else(|| "unknown".into());
    let gpu_full = gpu_name();
    About {
        os,
        version,
        kernel,
        cpu: cpu_name(),
        gpu: friendly_gpu(&gpu_full),
        gpu_full,
        memory: memory_total(),
        disk: disk_usage(),
        uptime: command_line("uptime", &["-p"]).unwrap_or_else(|| "unknown".into()),
        hostname: std::fs::read_to_string("/etc/hostname")
            .map(|s| s.trim().to_string())
            .unwrap_or_else(|_| "unknown".into()),
        channel: bakery_track(),
    }
}

fn command_line(program: &str, args: &[&str]) -> Option<String> {
    let out = Command::new(program).args(args).output().ok()?;
    if !out.status.success() {
        return None;
    }
    let text = String::from_utf8_lossy(&out.stdout).trim().to_string();
    (!text.is_empty()).then_some(text)
}

fn cpu_name() -> String {
    let model = std::fs::read_to_string("/proc/cpuinfo")
        .ok()
        .and_then(|text| {
            text.lines().find_map(|line| {
                line.strip_prefix("model name")
                    .map(|rest| rest.trim_start_matches([':', ' ', '\t']).to_string())
            })
        })
        .unwrap_or_else(|| "unknown".into());
    let threads = std::thread::available_parallelism()
        .map(|n| n.get())
        .unwrap_or(0);
    if threads > 0 {
        format!("{model} ({threads} threads)")
    } else {
        model
    }
}

fn gpu_name() -> String {
    let Some(text) = command_line("lspci", &[]) else {
        return "unknown".into();
    };
    text.lines()
        .find(|line| {
            line.contains("VGA compatible controller")
                || line.contains("3D controller")
                || line.contains("Display controller")
        })
        .and_then(|line| line.split(": ").nth(1))
        .unwrap_or("unknown")
        .to_string()
}

/// Port of About.svelte's friendlyGpu: keep the marketing model out of a
/// raw lspci string ("... [Radeon 840M / 860M Graphics] (rev c2)").
fn friendly_gpu(raw: &str) -> String {
    if raw.is_empty() {
        return raw.into();
    }
    let mut text = raw.trim().to_string();
    if let Some(start) = text.rfind(" (rev ") {
        if text.ends_with(')') {
            text.truncate(start);
        }
    }
    if let Some(open) = text.rfind('[') {
        if let Some(close) = text[open..].find(']') {
            text = text[open + 1..open + close].to_string();
        }
    } else if let Some(pos) = text.find(", Inc. ") {
        text = text[pos + 6..].to_string();
    }
    if let Some(slash) = text.find(" / ") {
        let head = text.split_whitespace().next().unwrap_or("").to_string();
        let tail = text[slash + 3..].split_whitespace().next().unwrap_or("");
        if !head.is_empty() && !tail.is_empty() {
            text = format!("{head} {tail}");
        }
    }
    for suffix in [" Graphics", " Controller", " Series"] {
        if text.ends_with(suffix) {
            let len = text.len() - suffix.len();
            text.truncate(len);
        }
    }
    let text = text.trim().to_string();
    if text.is_empty() {
        raw.into()
    } else {
        text
    }
}

fn memory_total() -> String {
    let kb = std::fs::read_to_string("/proc/meminfo")
        .ok()
        .and_then(|text| {
            text.lines()
                .find(|line| line.starts_with("MemTotal:"))
                .and_then(|line| line.split_whitespace().nth(1))
                .and_then(|v| v.parse::<u64>().ok())
        });
    match kb {
        Some(kb) => format!("{:.1} GiB", kb as f64 / 1024.0 / 1024.0),
        None => "unknown".into(),
    }
}

fn disk_usage() -> String {
    let Some(text) = command_line("df", &["-h", "--output=used,size,pcent", "/"]) else {
        return "unknown".into();
    };
    text.lines()
        .nth(1)
        .map(|line| {
            let cols: Vec<&str> = line.split_whitespace().collect();
            match cols.as_slice() {
                [used, size, pcent] => format!("{used} of {size} used ({pcent})"),
                _ => line.trim().to_string(),
            }
        })
        .unwrap_or_else(|| "unknown".into())
}

fn bakery_track() -> String {
    command_line("bakery", &["track", "show"])
        .and_then(|text| {
            text.split_whitespace()
                .last()
                .map(|track| track.to_string())
        })
        .unwrap_or_else(|| "Unavailable".into())
}

/// RFC 1123 labels (digit start allowed), no leading `-`. Linux static
/// hostnames are also capped at `HOST_NAME_MAX` (64). Mirrors
/// src/src/commands/about.rs valid_hostname.
pub(crate) fn valid_hostname(name: &str) -> bool {
    let name = name.trim();
    if name.is_empty() || name.len() > 64 || name.starts_with('-') {
        return false;
    }
    if name.contains('\n') || name.contains('\r') || name.contains('\0') {
        return false;
    }
    name.split('.').all(valid_dns_label)
}

fn valid_dns_label(label: &str) -> bool {
    let b = label.as_bytes();
    if b.is_empty() || b.len() > 63 {
        return false;
    }
    if !b[0].is_ascii_alphanumeric() || !b[b.len() - 1].is_ascii_alphanumeric() {
        return false;
    }
    b.iter().all(|c| c.is_ascii_alphanumeric() || *c == b'-')
}

pub fn set_hostname(name: &str) -> Result<(), String> {
    let name = name.trim();
    if !valid_hostname(name) {
        return Err("invalid hostname".into());
    }
    let out = Command::new("pkexec")
        .args(["hostnamectl", "set-hostname", name])
        .output()
        .map_err(|error| error.to_string())?;
    if out.status.success() {
        Ok(())
    } else {
        Err(String::from_utf8_lossy(&out.stderr).trim().to_string())
    }
}

pub fn health_checks() -> Vec<HealthCheck> {
    let mut out = Vec::new();
    for (name, program, arg) in [
        ("Bread daemon and desktop", "bread", "doctor"),
        ("Packages", "bakery", "doctor"),
    ] {
        let (ok, output) = match Command::new(program).arg(arg).output() {
            Ok(result) => (
                result.status.success(),
                format!(
                    "{}{}",
                    String::from_utf8_lossy(&result.stdout),
                    String::from_utf8_lossy(&result.stderr)
                ),
            ),
            Err(err) => (false, err.to_string()),
        };
        out.push(HealthCheck {
            name: name.into(),
            ok,
            output: output.trim().to_string(),
        });
    }
    out
}

pub fn copy_to_clipboard(text: &str) -> Result<(), String> {
    use std::io::Write;
    let mut child = Command::new("wl-copy")
        .stdin(std::process::Stdio::piped())
        .spawn()
        .map_err(|e| format!("no clipboard tool: {e}"))?;
    if let Some(stdin) = child.stdin.as_mut() {
        stdin
            .write_all(text.as_bytes())
            .map_err(|e| e.to_string())?;
    }
    child.wait().map_err(|e| e.to_string())?;
    Ok(())
}
