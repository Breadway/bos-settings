//! Bluetooth adapter and device actions over `bluetoothctl`.
//!
//! Mirrors src/src/commands/bluetooth.rs: BlueZ `show` answers whether the
//! controller is present and powered, `devices Paired`/`devices Connected`
//! feed the device cards, and every child is bounded because bluetoothd
//! waits forever when its service is not running.

use std::collections::HashSet;
use std::path::Path;
use std::process::{Command, Output, Stdio};
use std::time::{Duration, Instant};

const QUICK: Duration = Duration::from_secs(5);
const SCAN: Duration = Duration::from_secs(15);
const PAIR: Duration = Duration::from_secs(30);
const START_WAIT: Duration = Duration::from_secs(10);
const POLL: Duration = Duration::from_millis(250);

#[derive(Clone, Debug, PartialEq)]
pub enum State {
    NoAdapter,
    ServiceOff,
    Ready { powered: bool },
}

#[derive(Clone, Debug, PartialEq)]
pub struct Device {
    pub address: String,
    pub name: String,
    pub connected: bool,
    pub battery: Option<u32>,
    pub paired: bool,
    pub icon: String,
    pub named: bool,
}

/// A BlueZ device-class "Icon" maps to one type glyph and one word, matching
/// the `kind()` table in frontend/src/lib/views/Bluetooth.svelte.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Kind {
    pub icon: &'static str,
    pub word: &'static str,
}

pub fn kind(icon: &str) -> Kind {
    let i = icon;
    if i.starts_with("audio-head") {
        return Kind {
            icon: "headphones",
            word: "Headphones",
        };
    }
    if i == "input-gaming" {
        return Kind {
            icon: "gamepad",
            word: "Controller",
        };
    }
    if i == "input-mouse" {
        return Kind {
            icon: "mouse",
            word: "Mouse",
        };
    }
    if i == "input-tablet" {
        return Kind {
            icon: "mouse",
            word: "Tablet",
        };
    }
    if i == "input-keyboard" {
        return Kind {
            icon: "keyboard",
            word: "Keyboard",
        };
    }
    if i.starts_with("phone") {
        return Kind {
            icon: "phone",
            word: "Phone",
        };
    }
    if i.starts_with("audio-") {
        return Kind {
            icon: "speaker",
            word: "Speaker",
        };
    }
    if i == "computer" {
        return Kind {
            icon: "laptop",
            word: "Computer",
        };
    }
    if i.contains("watch") {
        return Kind {
            icon: "watch",
            word: "Watch",
        };
    }
    Kind {
        icon: "bluetooth",
        word: "",
    }
}

/// Run one child with a deadline; a timeout kills it so a stopped service
/// cannot hang the page worker.
fn bounded(program: &str, args: &[&str], limit: Duration) -> Result<Output, String> {
    let mut child = Command::new(program)
        .args(args)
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
                return Err(
                    "Bluetooth isn't responding. The Bluetooth service may be stopped.".into(),
                );
            }
            Err(error) => {
                let _ = child.kill();
                return Err(error.to_string());
            }
        }
    }
}

fn btctl(args: &[&str], limit: Duration) -> Result<Output, String> {
    bounded("bluetoothctl", args, limit)
}

fn service_active() -> bool {
    bounded(
        "systemctl",
        &["is-active", "--quiet", "bluetooth.service"],
        QUICK,
    )
    .map(|status| status.status.success())
    .unwrap_or(false)
}

fn has_adapter_in(sysfs: &Path) -> bool {
    std::fs::read_dir(sysfs)
        .map(|mut entries| {
            entries.any(|entry| {
                entry
                    .map(|entry| entry.file_name().to_string_lossy().starts_with("hci"))
                    .unwrap_or(false)
            })
        })
        .unwrap_or(false)
}

fn has_adapter() -> bool {
    has_adapter_in(Path::new("/sys/class/bluetooth"))
}

/// A controller block from `bluetoothctl show`; an empty or error line is
/// not an answer from bluetoothd.
fn parse_controller_show(text: &str) -> Option<bool> {
    if !text.trim_start().starts_with("Controller") {
        return None;
    }
    Some(text.lines().any(|line| line.trim() == "Powered: yes"))
}

/// BlueZ answering `show` wins over systemd's view: if it reports a
/// controller, Bluetooth is usable. Otherwise a controller in sysfs means
/// the service is the missing piece, and no controller means no adapter.
fn classify(powered: Option<bool>, adapter: bool) -> State {
    match powered {
        Some(powered) => State::Ready { powered },
        None if adapter => State::ServiceOff,
        None => State::NoAdapter,
    }
}

fn adapter_powered() -> Option<bool> {
    let out = btctl(&["show"], QUICK).ok()?;
    if !out.status.success() {
        return None;
    }
    parse_controller_show(&String::from_utf8_lossy(&out.stdout))
}

fn probe() -> (State, bool) {
    let active = service_active();
    let powered = if active { adapter_powered() } else { None };
    (classify(powered, has_adapter()), active)
}

pub fn state() -> State {
    probe().0
}

fn start_message(state: &State, service_active: bool) -> String {
    match state {
        State::Ready { .. } => "Bluetooth service started.".into(),
        State::NoAdapter => {
            "The Bluetooth service started, but this computer has no Bluetooth adapter."
                .into()
        }
        State::ServiceOff if service_active => {
            "The Bluetooth service started, but Bluetooth isn't answering yet. Check again in a moment."
                .into()
        }
        State::ServiceOff => {
            "The start command finished, but the Bluetooth service isn't running yet. Check again in a moment."
                .into()
        }
    }
}

fn wait_for_started(limit: Duration) -> (State, bool) {
    let start = Instant::now();
    loop {
        let (state, active) = probe();
        // A just-started daemon with an adapter present can still answer
        // nothing at first: keep polling for a real answer.
        if active && state != State::ServiceOff {
            return (state, active);
        }
        if start.elapsed() >= limit {
            return (state, active);
        }
        std::thread::sleep(POLL);
    }
}

/// Start bluetoothd after asking for the admin password. Only this fixed
/// unit, never a caller-supplied one, and the returned message reflects the
/// re-probed state so a successful start does not leave the old screen.
pub fn start_service() -> Result<String, String> {
    let out = Command::new("pkexec")
        .args(["systemctl", "start", "bluetooth.service"])
        .output()
        .map_err(|error| format!("couldn't ask for the admin password: {error}"))?;
    if !out.status.success() {
        return Err(crate::util::fail_output(
            &out,
            "Starting the Bluetooth service",
        ));
    }
    let (state, active) = wait_for_started(START_WAIT);
    Ok(start_message(&state, active))
}

pub fn set_power(on: bool) -> Result<(), String> {
    let value = if on { "on" } else { "off" };
    let out = btctl(&["power", value], QUICK)?;
    if !out.status.success() || adapter_powered() != Some(on) {
        return Err(crate::util::fail_output(&out, "Changing Bluetooth power"));
    }
    Ok(())
}

fn has_real_name(name: &str, address: &str) -> bool {
    let stand_in = name.replace('-', ":");
    !name.is_empty() && !stand_in.eq_ignore_ascii_case(address)
}

fn parse_device_lines(text: &str) -> Vec<Device> {
    text.lines()
        .filter_map(|line| {
            let rest = line.strip_prefix("Device ")?;
            let (address, name) = rest.split_once(' ')?;
            let address = address.trim();
            let name = name.trim();
            Some(Device {
                address: address.to_string(),
                name: name.to_string(),
                connected: false,
                battery: None,
                paired: false,
                icon: String::new(),
                named: has_real_name(name, address),
            })
        })
        .collect()
}

fn info_field(info: &str, key: &str) -> Option<String> {
    info.lines()
        .find_map(|line| line.trim().strip_prefix(key))
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty())
}

fn battery_percent(info: &str) -> Option<u32> {
    info_field(info, "Battery Percentage:")
        .and_then(|value| {
            value
                .split_once('(')
                .map(|(_, value)| value.trim_end_matches(')').to_string())
        })
        .and_then(|value| value.parse::<u32>().ok())
        .filter(|value| *value <= 100)
}

/// Icon is read for every paired device; battery is only requested from
/// connected devices, the same gate as `get_paired_devices` in src.
fn apply_info(device: &mut Device, connected: bool, info: &str) {
    device.connected = connected;
    device.icon = info_field(info, "Icon:").unwrap_or_default();
    if connected {
        device.battery = battery_percent(info);
    }
}

fn run_devices(filter: Option<&str>) -> Vec<Device> {
    let mut args = vec!["devices"];
    if let Some(filter) = filter {
        args.push(filter);
    }
    let Ok(out) = btctl(&args, QUICK) else {
        return Vec::new();
    };
    parse_device_lines(&String::from_utf8_lossy(&out.stdout))
}

/// Paired devices with their connected state, type icon and battery.
pub fn get_paired_devices() -> Vec<Device> {
    let mut devices = run_devices(Some("Paired"));
    let connected: HashSet<String> = run_devices(Some("Connected"))
        .into_iter()
        .map(|device| device.address)
        .collect();
    for device in &mut devices {
        device.paired = true;
        let is_connected = connected.contains(&device.address);
        if let Ok(out) = btctl(&["info", &device.address], QUICK) {
            let info = String::from_utf8_lossy(&out.stdout);
            apply_info(device, is_connected, &info);
        } else {
            device.connected = is_connected;
        }
    }
    devices
}

/// Scans for a few seconds and returns every device BlueZ has seen that
/// isn't already paired. Named devices come first; their type icons are
/// read while unnamed beacons are left without one.
pub fn scan() -> Vec<Device> {
    let _ = btctl(&["--timeout", "5", "scan", "on"], SCAN);
    let paired: HashSet<String> = run_devices(Some("Paired"))
        .into_iter()
        .map(|device| device.address)
        .collect();
    let mut found: Vec<Device> = run_devices(None)
        .into_iter()
        .filter(|device| !paired.contains(&device.address))
        .collect();
    for device in found.iter_mut().filter(|device| device.named) {
        if let Ok(out) = btctl(&["info", &device.address], QUICK) {
            device.icon =
                info_field(&String::from_utf8_lossy(&out.stdout), "Icon:").unwrap_or_default();
        }
    }
    found.sort_by_key(|device| !device.named);
    found
}

pub fn connect(address: &str, up: bool) -> Result<(), String> {
    let out = btctl(
        &[if up { "connect" } else { "disconnect" }, address],
        if up { PAIR } else { QUICK },
    )?;
    if out.status.success() {
        Ok(())
    } else {
        Err(String::from_utf8_lossy(&out.stdout).trim().to_string())
    }
}

pub fn forget(address: &str) -> Result<(), String> {
    let out = btctl(&["remove", address], QUICK)?;
    if out.status.success() {
        Ok(())
    } else {
        Err(String::from_utf8_lossy(&out.stdout).trim().to_string())
    }
}

/// Pair, then confirm it actually landed in the paired-device cache:
/// bluetoothctl's exit code alone isn't a reliable signal for pairing.
pub fn pair(address: &str) -> Result<(), String> {
    let out = btctl(&["pair", address], PAIR)?;
    let now_paired = run_devices(Some("Paired"))
        .iter()
        .any(|device| device.address == address);
    if now_paired {
        Ok(())
    } else {
        Err(String::from_utf8_lossy(&out.stdout).trim().to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kind_maps_bluez_icons_like_svelte() {
        assert_eq!(
            kind("audio-headset"),
            Kind {
                icon: "headphones",
                word: "Headphones"
            }
        );
        assert_eq!(
            kind("audio-headphones"),
            Kind {
                icon: "headphones",
                word: "Headphones"
            }
        );
        assert_eq!(
            kind("input-gaming"),
            Kind {
                icon: "gamepad",
                word: "Controller"
            }
        );
        assert_eq!(
            kind("input-mouse"),
            Kind {
                icon: "mouse",
                word: "Mouse"
            }
        );
        assert_eq!(
            kind("input-tablet"),
            Kind {
                icon: "mouse",
                word: "Tablet"
            }
        );
        assert_eq!(
            kind("input-keyboard"),
            Kind {
                icon: "keyboard",
                word: "Keyboard"
            }
        );
        assert_eq!(
            kind("phone"),
            Kind {
                icon: "phone",
                word: "Phone"
            }
        );
        assert_eq!(
            kind("audio-card"),
            Kind {
                icon: "speaker",
                word: "Speaker"
            }
        );
        assert_eq!(
            kind("computer"),
            Kind {
                icon: "laptop",
                word: "Computer"
            }
        );
        assert_eq!(
            kind("watch"),
            Kind {
                icon: "watch",
                word: "Watch"
            }
        );
        assert_eq!(
            kind(""),
            Kind {
                icon: "bluetooth",
                word: ""
            }
        );
    }

    #[test]
    fn device_lines_keep_addresses_and_real_names() {
        let devices = parse_device_lines(
            "Device AC:80:0A:C9:E6 WH-1000XM4\n\
             Device 7D:70:3F:22:2D:62 7D-70-3F-22-2D-62\n\
             Device E8:C9:13:88:AE:3F Galaxy Buds3\n",
        );
        assert_eq!(devices.len(), 3);
        assert_eq!(devices[0].address, "AC:80:0A:C9:E6");
        assert_eq!(devices[0].name, "WH-1000XM4");
        assert!(devices[0].named);
        assert!(!devices[1].named);
        assert!(devices[2].named);
        assert!(!has_real_name("7d-70-3f-22-2d-62", "7D:70:3F:22:2D:62"));
    }

    #[test]
    fn battery_parses_bluez_percentage_and_is_connected_only() {
        let info = "Device AC:80:0A:C9:E6\n\
                    \tName: WH-1000XM4\n\
                    \tIcon: audio-headset\n\
                    \tConnected: yes\n\
                    \tBattery Percentage: 0x50 (80)\n";
        assert_eq!(battery_percent(info), Some(80));
        let mut device = Device {
            address: "AC:80:0A:C9:E6".into(),
            name: "WH-1000XM4".into(),
            connected: false,
            battery: None,
            paired: true,
            icon: String::new(),
            named: true,
        };
        apply_info(&mut device, true, info);
        assert_eq!(device.icon, "audio-headset");
        assert_eq!(device.battery, Some(80));
        assert!(device.connected);

        let mut disconnected = device.clone();
        disconnected.battery = None;
        let later =
            "Device AC:80:0A:C9:E6\n\tIcon: audio-headset\n\tBattery Percentage: 0x50 (80)\n";
        apply_info(&mut disconnected, false, later);
        assert_eq!(disconnected.icon, "audio-headset");
        assert_eq!(disconnected.battery, None);
        assert_eq!(
            battery_percent("\tBattery Percentage: 0x64 (101)\n"),
            None,
            "values above 100 are ignored"
        );
    }

    #[test]
    fn controller_show_and_adapter_classification_match_svelte() {
        assert_eq!(parse_controller_show(""), None);
        assert_eq!(
            parse_controller_show("Failed to connect to bluetoothd"),
            None
        );
        assert_eq!(
            parse_controller_show("Controller AA:BB:CC:DD:EE:FF\n\tPowered: yes\n"),
            Some(true)
        );
        assert_eq!(
            parse_controller_show("Controller AA:BB:CC:DD:EE:FF\n\tPowered: no\n"),
            Some(false)
        );
        assert_eq!(classify(None, true), State::ServiceOff);
        assert_eq!(classify(None, false), State::NoAdapter);
        assert_eq!(classify(Some(true), true), State::Ready { powered: true });
        assert_eq!(
            classify(Some(false), false),
            State::Ready { powered: false }
        );
    }

    #[test]
    fn start_messages_match_the_shipping_command() {
        assert_eq!(
            start_message(&State::Ready { powered: true }, true),
            "Bluetooth service started."
        );
        assert_eq!(
            start_message(&State::NoAdapter, true),
            "The Bluetooth service started, but this computer has no Bluetooth adapter."
        );
        assert_eq!(
            start_message(&State::ServiceOff, true),
            "The Bluetooth service started, but Bluetooth isn't answering yet. Check again in a moment."
        );
        assert_eq!(
            start_message(&State::ServiceOff, false),
            "The start command finished, but the Bluetooth service isn't running yet. Check again in a moment."
        );
    }
}
