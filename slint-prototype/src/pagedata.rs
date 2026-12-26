//! Data for every sidebar page that used to fall through to the placeholder.
//!
//! Each page is a flat list of blocks that ui/spec.slint renders with the
//! shipping app's shared Group/Row/hero/dev-card pieces, so geometry stays
//! identical across pages. Reads mirror src/src/commands/*; nothing here shells
//! out to bos-settings itself.

use std::collections::HashMap;
use std::path::PathBuf;
use std::process::Command;
use std::sync::{Mutex, OnceLock};

/// One monitor panel on the Arrangement canvas, matching the grouped shape
/// Display.svelte draws (a source and any outputs mirroring it).
#[derive(Clone, Default, serde::Serialize)]
pub struct StageMonitor {
    pub name: String,
    pub label: String,
    pub x: f32,
    pub y: f32,
    pub box_width: f32,
    pub box_height: f32,
    pub selected: bool,
    pub mirrored: bool,
}

#[derive(Clone, serde::Serialize)]
pub struct Row {
    pub kind: String,
    pub id: String,
    pub label: String,
    pub hint: String,
    pub value: String,
    pub detail: String,
    pub icon: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub image_path: String,
    pub action: String,
    pub tag: String,
    pub avatar: String,
    pub badges: Vec<String>,
    pub chip_icons: Vec<String>,
    pub checked: bool,
    pub primary: bool,
    pub enabled: bool,
    pub amount: f32,
    pub min: f32,
    pub max: f32,
    pub options: Vec<String>,
    pub selected: i32,
    pub placeholder: String,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub no_submit: bool,
    /// Get apps' search input is an unstyled browser input in Svelte
    /// (GetAppsHub.svelte only sets flex/min-width), while Printers' address
    /// field uses .ui-input.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub native_input: bool,
    pub secondary_enabled: bool,
    pub confirm_label: String,
    pub commit_on_blur: bool,
    /// Arrangement canvas entries (only for row kind "monitor-stage").
    pub stage: Vec<StageMonitor>,
    pub stage_min_x: f32,
    pub stage_min_y: f32,
    pub stage_bw: f32,
    pub stage_bh: f32,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub no_separator: bool,
}

impl Default for Row {
    fn default() -> Self {
        Self {
            kind: String::new(),
            id: String::new(),
            label: String::new(),
            hint: String::new(),
            value: String::new(),
            detail: String::new(),
            icon: String::new(),
            image_path: String::new(),
            action: String::new(),
            tag: String::new(),
            avatar: String::new(),
            badges: Vec::new(),
            chip_icons: Vec::new(),
            checked: false,
            primary: false,
            // Rows are enabled unless a page says otherwise; a plain derive
            // would default this to false and dim every control.
            enabled: true,
            amount: 0.0,
            min: 0.0,
            max: 0.0,
            options: Vec::new(),
            selected: -1,
            placeholder: String::new(),
            no_submit: false,
            native_input: false,
            secondary_enabled: true,
            confirm_label: String::new(),
            commit_on_blur: false,
            stage: Vec::new(),
            stage_min_x: 0.0,
            stage_min_y: 0.0,
            stage_bw: 1.0,
            stage_bh: 1.0,
            no_separator: false,
        }
    }
}

#[derive(Clone, Default, serde::Serialize)]
pub struct Block {
    pub kind: String,
    pub title: String,
    pub hint: String,
    pub icon: String,
    pub value: String,
    pub action: String,
    pub tag: String,
    pub on: bool,
    pub primary: bool,
    pub amount: f32,
    pub chart: String,
    pub chart_area: String,
    pub arc: String,
    pub action_icon: String,
    pub chip_icons: Vec<String>,
    pub rows: Vec<Row>,
    pub chips: Vec<String>,
    pub chip: i32,
    /// Monitor groups keep the compositor's casing (Display.svelte's
    /// preserveTitleCase) instead of the uppercase section style.
    pub preserve_title: bool,
}

#[derive(Clone, Default, serde::Serialize)]
pub struct Page {
    pub id: String,
    pub crumb: String,
    pub title: String,
    pub lede: String,
    pub status: String,
    pub blocks: Vec<Block>,
}

pub fn row(kind: &str, label: &str) -> Row {
    Row {
        kind: kind.into(),
        label: label.into(),
        enabled: true,
        ..Row::default()
    }
}

pub fn group(title: &str) -> Block {
    Block {
        kind: "group".into(),
        title: title.into(),
        ..Block::default()
    }
}

pub fn hero(title: &str, sub: &str) -> Block {
    Block {
        kind: "hero".into(),
        title: title.into(),
        hint: sub.into(),
        amount: -1.0,
        ..Block::default()
    }
}

pub fn note(text: &str) -> Block {
    Block {
        kind: "note".into(),
        value: text.into(),
        ..Block::default()
    }
}

fn page(id: &str, crumb: &str, title: &str, lede: &str) -> Page {
    Page {
        id: id.into(),
        crumb: crumb.into(),
        title: title.into(),
        lede: lede.into(),
        status: String::new(),
        blocks: Vec::new(),
    }
}

impl Page {
    fn push(mut self, block: Block) -> Self {
        self.blocks.push(block);
        self
    }
    fn rows(mut self, title: &str, rows: Vec<Row>) -> Self {
        let mut block = group(title);
        block.rows = rows;
        self.blocks.push(block);
        self
    }
    fn bare(mut self, rows: Vec<Row>) -> Self {
        let mut block = Block {
            kind: "bare".into(),
            rows,
            ..Block::default()
        };
        block.kind = "bare".into();
        self.blocks.push(block);
        self
    }
}

fn panel_block(rows: Vec<Row>) -> Block {
    Block {
        kind: "panel".into(),
        rows,
        ..Block::default()
    }
}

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

fn run(program: &str, args: &[&str]) -> Option<String> {
    let out = Command::new(program).args(args).output().ok()?;
    if !out.status.success() {
        return None;
    }
    Some(String::from_utf8_lossy(&out.stdout).to_string())
}

fn write(program: &str, args: &[&str]) -> Result<(), String> {
    let out = Command::new(program)
        .args(args)
        .output()
        .map_err(|e| format!("{program}: {e}"))?;
    if out.status.success() {
        return Ok(());
    }
    let message = String::from_utf8_lossy(&out.stderr).trim().to_string();
    Err(if message.is_empty() {
        format!("{program} exited with {}", out.status)
    } else {
        message
    })
}

fn command_exists(program: &str) -> bool {
    crate::util::command_exists(program)
}

fn which(program: &str) -> bool {
    command_exists(program)
}

fn toggle(id: &str, label: &str, hint: &str, on: bool) -> Row {
    Row {
        kind: "toggle".into(),
        id: id.into(),
        label: label.into(),
        hint: hint.into(),
        checked: on,
        ..Row::default()
    }
}

pub(crate) fn button(id: &str, label: &str, action: &str) -> Row {
    Row {
        kind: "button".into(),
        id: id.into(),
        label: label.into(),
        action: action.into(),
        ..Row::default()
    }
}

fn item(id: &str, icon: &str, label: &str, hint: &str) -> Row {
    Row {
        kind: "item".into(),
        id: id.into(),
        icon: icon.into(),
        label: label.into(),
        hint: hint.into(),
        enabled: true,
        ..Row::default()
    }
}

// ---------------------------------------------------------------- notifications

/// Settings that Knead has nothing for yet. A switch that does nothing is worse
/// than none. A name ending in `:` stands for everything that starts with it.
const NOT_IN_KNEAD: [&str; 10] = [
    "turn:",
    "vrr:",
    "night-light",
    "night-enabled",
    "zoom",
    "zoom-level",
    "cursor-size",
    "follow-mouse",
    "stronger-borders",
    "reduce-motion",
];

fn leave_out_for_knead(page: &mut Page) {
    let missing = |row: &Row| {
        NOT_IN_KNEAD
            .iter()
            .any(|id| row.id == *id || (id.ends_with(':') && row.id.starts_with(id)))
    };
    page.blocks.retain_mut(|block| {
        let had = block.rows.len();
        block.rows.retain(|row| !missing(row));
        had == 0 || !block.rows.is_empty()
    });
}

pub fn load(id: &str) -> Page {
    let mut page = load_any(id);
    if crate::desktop::is_knead() {
        leave_out_for_knead(&mut page);
    }
    page
}

fn load_any(id: &str) -> Page {
    match id {
        "notifications" => notifications(),
        "sharing" => sharing(),
        "defaults" => defaults(),
        "printers" => printers(),
        "datetime" => datetime(),
        "a11y" => a11y(),
        "users" => users(),
        "startup" => startup(),
        "storage" => storage(),
        "sound" => sound(),
        "power" => power(),
        "displays" => displays(),
        "bluetooth" => bluetooth(),
        "network" => network(),
        "mouse" => mouse(),
        "lock" => lock(),
        "privacy" => privacy(),
        "updates" => updates(),
        "restore" => restore_page(),
        "memory" => memory(),
        "getapps" => getapps(),
        "aur" => aur(),
        "packages" => packages(),
        "firmware" => firmware(),
        "channel" => channel(),
        "snapshots" => snapshot_page(),
        "backup" => file_backup_page(),
        "systemhub" => systemhub(),
        "inputhub" => inputhub(),
        "appshub" => appshub(),
        "restorehub" => restore_page(),
        "privacyhub" => privacy(),
        "keyboardhub" => keyboard(),
        "desktophub" => desktop(),
        "power-menu" => power_menu(),
        "nightlight" => nightlight(),
        "ime" => ime_page(),
        "bread" => bread(),
        "desktop" => desktop(),
        "keyboard" => keyboard(),
        other => page(other, "", other, ""),
    }
}

/// The page shell shown the instant a page is selected, before its data
/// loads in the worker, so navigation never lands on a blank pane. The
/// crumb, title and lede are the page builder's own static values; the
/// blocks mirror the shipping view's pre-data state where it has one
/// (Network's checking hero and scanning group, Bluetooth's and
/// Firmware's and Channel's "Loading…", Updates' checking hero,
/// Storage's "Measuring storage…") and a plain "Loading…" note
/// elsewhere, the same muted placeholder those views use. Function ids
/// the builders reach only through hub tabs fall back to the id as the
/// title, matching `load`'s own fallback, and swap out as soon as the
/// real page lands.
pub fn shell(id: &str) -> Page {
    let mut p = match id {
        "notifications" => page(id, "Personalise", "Notifications", "Choose what can interrupt you, and when."),
        "sharing" => page(id, "Connect", "Sharing", "Let nearby devices send you things, or reach this computer."),
        "defaults" => page(id, "Apps", "Default apps", ""),
        "printers" => page(id, "Devices", "Printers", "Printers on your network usually show up on their own."),
        "datetime" => page(id, "System", "Date & language", "Time, region and language."),
        "a11y" => page(id, "System", "Accessibility", "Make BOS easier to see, hear and use."),
        "users" => page(id, "System", "Users", "People who can log in to this computer."),
        "startup" => page(id, "Apps", "Startup", "Apps that open when you log in."),
        "storage" => page(id, "System", "Storage", "See what is using space, and clear what you don't need."),
        "sound" => page(id, "Devices", "Sound", "Where sound goes, what it picks up, and how loud each app is."),
        "power" => page(id, "Devices", "Power & battery", "Battery, performance, and what happens when you step away."),
        "displays" => page(id, "Devices", "Displays", "Drag to arrange. Every change can be kept or reverted."),
        "bluetooth" => page(id, "Connect", "Bluetooth", "Your devices, with battery where they report it."),
        "network" => page(id, "Connect", "Wi-Fi & network", "Connected networks, places that switch settings for you, and VPN."),
        "mouse" => page(id, "Devices", "Mouse & touchpad", "Pointer speed, scrolling and touchpad gestures."),
        "lock" => page(id, "Personalise", "Lock screen", "What you see when the screen locks."),
        "privacy" => page(id, "System", "Privacy & security", "Who can reach this computer, and what apps can do."),
        "updates" => page(id, "System", "Updates", "Keep your system, bread apps and firmware up to date."),
        "restore" => page(id, "System", "Backup & restore", "Go back to an earlier system, or bring back your files."),
        "memory" => page(id, "System", "Memory", ""),
        "getapps" => page(id, "Apps", "Get apps", "Apps from Flathub, the BOS repositories and the AUR, in one place."),
        "desktop" => page(id, "Personalise", "Desktop & bar", "Bar, launcher, screenshots and desktop tools."),
        "keyboard" => page(id, "Devices", "Keyboard", "Layouts, shortcuts and input methods."),
        "firmware" => page(id, "System", "Firmware", "Updates for the computer itself: the BIOS, camera, dock and other parts that support it."),
        "channel" => page(id, "System", "Update channel", "How new the bread apps you get are. Nothing changes until you update."),
        "bread" => page(id, "Personalise", "Automations", "The bread daemon reacts to your devices, screens and network, and runs your automation modules."),
        "ime" => page(id, "Devices", "Input method", "Type Japanese, Chinese or Korean with an input method."),
        "nightlight" => page(id, "Displays", "Night light", "A warmer screen after dark helps you wind down."),
        "power-menu" => page(id, "Power", "Power", "Choose what happens next."),
        "snapshots" => page(id, "System", "Snapshots", ""),
        "backup" => page(id, "System", "Backup", ""),
        "aur" => page(id, "System", "AUR", "Packages built by the community. Review the PKGBUILD before you confirm."),
        "packages" => page(id, "System", "Packages", "Bread apps installed with bakery, and the system packages below them."),
        other => page(other, "", other, ""),
    };
    p = match id {
        // Network.svelte while the scan is in flight: the hero reads
        // "Checking…" over "Looking at your connections." and the group
        // is titled "Nearby networks · scanning…" holding
        // "Looking for networks…".
        "network" => {
            let mut h = hero("Checking…", "Looking at your connections.");
            h.icon = crate::icons::commands("wifi-off").into();
            let mut group = group("Nearby networks · scanning…");
            group.rows = vec![row("hint", "Looking for networks…")];
            p.push(h).push(group)
        }
        // Updates.svelte's checking hero, shown while the update status
        // is still null.
        "updates" => {
            let mut h = hero("Checking for updates…", "This takes a few seconds.");
            h.icon = crate::icons::commands("download").into();
            p.push(h)
        }
        // Storage.svelte with no info yet.
        "storage" => p.push(note("Measuring storage…")),
        _ => p.push(note("Loading…")),
    };
    p
}

fn notifications() -> Page {
    let mut p = page(
        "notifications",
        "Personalise",
        "Notifications",
        "Choose what can interrupt you, and when.",
    );
    match notification_prefs() {
        Some(prefs) => {
            let mut rows = vec![
                toggle(
                    "dnd",
                    "Do not disturb",
                    "Only critical alerts get through.",
                    prefs.dnd,
                ),
                toggle(
                    "schedule",
                    "Turn on automatically",
                    "Use a nightly schedule.",
                    prefs.schedule,
                ),
            ];
            if prefs.schedule {
                rows.push(Row {
                    kind: "input".into(),
                    id: "notif-start".into(),
                    label: "Quiet hours start".into(),
                    hint: "24-hour time, like 22:00.".into(),
                    value: prefs.start.clone(),
                    action: "Set".into(),
                    ..Row::default()
                });
                rows.push(Row {
                    kind: "input".into(),
                    id: "notif-end".into(),
                    label: "Quiet hours end".into(),
                    hint: "24-hour time, like 07:00.".into(),
                    value: prefs.end.clone(),
                    action: "Set".into(),
                    ..Row::default()
                });
            }
            rows.push(toggle(
                "lock-screen",
                "Show on the lock screen",
                "",
                prefs.lock_screen,
            ));
            rows.push(Row {
                enabled: prefs.sound_available,
                ..toggle(
                    "sound",
                    "Sound",
                    if prefs.sound_available {
                        ""
                    } else {
                        "Install libcanberra to enable notification sounds."
                    },
                    prefs.sound,
                )
            });
            p = p.rows("Notifications", rows);
            let mut apps: Vec<Row> = prefs
                .apps
                .iter()
                .map(|(name, policy)| Row {
                    kind: "choice".into(),
                    id: format!("app:{name}"),
                    label: name.clone(),
                    value: policy_label(policy).into(),
                    options: vec![
                        "Banners and sound".into(),
                        "Banners".into(),
                        "Only in history".into(),
                        "Off".into(),
                    ],
                    selected: policy_index(policy),
                    ..Row::default()
                })
                .collect();
            apps.sort_by(|a, b| a.label.cmp(&b.label));
            if apps.is_empty() {
                apps.push(row("hint", "No apps have sent notifications yet. Apps appear here after their first notification."));
            }
            let mut block = group("Apps");
            block.rows = apps;
            p = p.push(block);
        }
        None => {
            p = p.push(note(
                "Notification settings aren't available yet. The bar that shows your notifications doesn't offer these settings in the version you're running. Notification history below still works.",
            ));
        }
    }
    p.rows(
        "History and appearance",
        vec![
            button("history", "Notification history", "Open history"),
            button("theme", "Notification appearance", "open:appearance"),
        ],
    )
}

struct NotifPrefs {
    dnd: bool,
    schedule: bool,
    start: String,
    end: String,
    lock_screen: bool,
    sound: bool,
    sound_available: bool,
    apps: Vec<(String, String)>,
}

fn notification_prefs() -> Option<NotifPrefs> {
    let out = Command::new("busctl")
        .args([
            "--timeout=2",
            "--user",
            "--json=short",
            "call",
            "org.freedesktop.Notifications",
            "/dev/breadway/Bar",
            "dev.breadway.Bar",
            "GetNotificationPreferences",
        ])
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    let value: serde_json::Value = serde_json::from_slice(&out.stdout).ok()?;
    let text = value.get("data")?.get(0)?.as_str()?.to_string();
    let prefs: serde_json::Value = serde_json::from_str(&text).ok()?;
    let apps = prefs
        .get("apps")
        .and_then(|v| v.as_object())
        .map(|map| {
            map.iter()
                .map(|(k, v)| (k.clone(), v.as_str().unwrap_or("all").to_string()))
                .collect()
        })
        .unwrap_or_default();
    Some(NotifPrefs {
        dnd: prefs.get("dnd").and_then(|v| v.as_bool()).unwrap_or(false),
        schedule: prefs
            .get("schedule")
            .and_then(|v| v.as_bool())
            .unwrap_or(false),
        start: prefs
            .get("start")
            .and_then(|v| v.as_str())
            .unwrap_or("22:00")
            .into(),
        end: prefs
            .get("end")
            .and_then(|v| v.as_str())
            .unwrap_or("07:00")
            .into(),
        lock_screen: prefs
            .get("lock_screen")
            .and_then(|v| v.as_bool())
            .unwrap_or(true),
        sound: prefs.get("sound").and_then(|v| v.as_bool()).unwrap_or(true),
        sound_available: prefs
            .get("sound_available")
            .and_then(|v| v.as_bool())
            .unwrap_or(true),
        apps,
    })
}

fn policy_label(policy: &str) -> &'static str {
    match policy {
        "banners" => "Banners",
        "history" => "Only in history",
        "off" => "Off",
        _ => "Banners and sound",
    }
}

fn policy_index(policy: &str) -> i32 {
    match policy {
        "banners" => 1,
        "history" => 2,
        "off" => 3,
        _ => 0,
    }
}

// -------------------------------------------------------------------- sharing

#[derive(Clone, Debug)]
struct SharingState {
    hostname: String,
    ssh_installed: bool,
    ssh_running: bool,
    localsend_installed: bool,
    phone_link_installed: bool,
}

static SSH_ENABLE_PROMPT: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

fn sharing_state() -> SharingState {
    SharingState {
        hostname: std::fs::read_to_string("/etc/hostname")
            .map(|s| s.trim().to_string())
            .unwrap_or_else(|_| "Unknown".into()),
        ssh_installed: which("sshd"),
        ssh_running: run("systemctl", &["is-active", "sshd.service"]).is_some(),
        localsend_installed: which("localsend")
            || run("flatpak", &["info", "org.localsend.localsend_app"]).is_some(),
        phone_link_installed: which("kdeconnect-settings"),
    }
}

fn sharing() -> Page {
    let state = sharing_state();
    let confirm = SSH_ENABLE_PROMPT.load(std::sync::atomic::Ordering::Relaxed);
    sharing_with(&state, confirm)
}

fn sharing_with(state: &SharingState, ssh_confirm: bool) -> Page {
    let mut p = page(
        "sharing",
        "Connect",
        "Sharing",
        "Let nearby devices send you things, or reach this computer.",
    );

    let mut nearby = Vec::new();
    nearby.push(Row {
        kind: "item".into(),
        id: "receive-files".into(),
        icon: crate::icons::commands("share").into(),
        label: "Receive files".into(),
        hint: if state.localsend_installed {
            "Phones and laptops on this network can send you files with LocalSend.".into()
        } else {
            "LocalSend lets phones and laptops nearby send you files.".into()
        },
        action: if state.localsend_installed {
            "Open".into()
        } else {
            "Get LocalSend".into()
        },
        tag: if state.localsend_installed {
            ""
        } else {
            "open:getapps"
        }
        .into(),
        ..Row::default()
    });
    let mut phone = item(
        "phone-link",
        crate::icons::commands("phone"),
        "Phone link",
        "Notifications, clipboard and files with your phone, through KDE Connect.",
    );
    phone.action = if state.phone_link_installed {
        "Open".into()
    } else {
        "Install".into()
    };
    nearby.push(phone);
    p = p.rows("Nearby devices", nearby);

    let mut remote = Vec::new();
    if !state.ssh_installed {
        remote.push(Row {
            kind: "hint".into(),
            id: "ssh-missing".into(),
            label: "The SSH server isn't installed, so this computer can't be reached remotely."
                .into(),
            ..Row::default()
        });
    }
    if state.ssh_installed {
        // Sharing.svelte line 50: SwitchField label/hint and `ssh_running` value.
        remote.push(toggle(
            "ssh",
            "Remote login (SSH)",
            "Lets you open a terminal on this computer from another one. Asks for your password.",
            state.ssh_running,
        ));
    }
    let mut firewall = item(
        "firewall",
        crate::icons::commands("shield"),
        "Firewall",
        "Choose what can connect in.",
    );
    firewall.action = "open:privacy".into();
    firewall.tag = "open:privacy".into();
    remote.push(firewall);
    p = p.rows("Remote login", remote);

    if ssh_confirm && state.ssh_installed && !state.ssh_running {
        // Sharing.svelte line 32: confirmAction before enabling remote login.
        p = p.rows(
            "Enable remote login?",
            vec![Row {
                kind: "line".into(),
                id: "ssh-confirm".into(),
                label: "Other computers can try to log in to this computer using SSH. Firewall rules still apply."
                    .into(),
                action: "Enable".into(),
                value: "Cancel".into(),
                ..Row::default()
            }],
        );
    }

    p = p.rows(
        "This computer",
        vec![Row {
            kind: "input".into(),
            id: "hostname".into(),
            label: "Name on the network".into(),
            hint: format!(
                "Others see it as {}.local. Needs your password.",
                state.hostname
            ),
            value: state.hostname.clone(),
            action: "Rename".into(),
            // Sharing.svelte line 62: `.name { width:150px; }`.
            amount: 150.0,
            ..Row::default()
        }],
    );
    p
}

// ------------------------------------------------------------------- defaults

/// Category ids, labels and MIME types in Defaults.svelte order,
/// matching src/src/commands/defaults.rs CATEGORIES.
const DEFAULT_CATEGORIES: &[(&str, &str, &[&str])] = &[
    (
        "browser",
        "Browser",
        &[
            "x-scheme-handler/http",
            "x-scheme-handler/https",
            "text/html",
        ],
    ),
    ("files", "File manager", &["inode/directory"]),
    ("terminal", "Terminal", &["x-scheme-handler/terminal"]),
    (
        "image",
        "Images",
        &[
            "image/png",
            "image/jpeg",
            "image/webp",
            "image/gif",
            "image/svg+xml",
        ],
    ),
    ("pdf", "PDF", &["application/pdf"]),
    ("editor", "Editor", &["text/plain", "text/markdown"]),
];

fn defaults() -> Page {
    let p = page("defaults", "Apps", "Default apps", "");
    let text = std::fs::read_to_string(config_dir().join("mimeapps.list")).unwrap_or_default();
    let defaults_map = parse_default_applications(&text);
    let terminals_text = std::fs::read_to_string(config_dir().join("xdg-terminals.list")).ok();
    let bound_terminal = read_terminal_bind_command();
    let dirs = applications_dirs();
    let apps = scan_default_apps_in(&dirs);
    let resolver = |id: &str| hidden_desktop_name_in(&dirs, id);
    let rows = defaults_rows(
        &defaults_map,
        terminals_text.as_deref(),
        bound_terminal.as_deref(),
        &apps,
        &resolver,
    );
    p.rows("Apps", rows)
}

/// Build the Default apps card rows. Mirrors Defaults.svelte (one
/// `<Hint>` after the last row, not one per row) and the Tauri
/// `get_default_apps` detection in src/src/commands/defaults.rs:
/// current comes from the [Default Applications] section only, and
/// the terminal falls back to the Super+Enter bind, then to a sole
/// installed terminal. A current desktop id that is not in the
/// scanned options (for example a hidden `userapp-*.desktop` the
/// browser registered) is inserted as the first option, so the
/// select shows it instead of "Not set".
fn defaults_rows(
    defaults_map: &HashMap<String, String>,
    terminals_text: Option<&str>,
    bound_terminal: Option<&str>,
    apps: &[DefaultAppMeta],
    current_name: &dyn Fn(&str) -> Option<String>,
) -> Vec<Row> {
    let mut rows = Vec::new();
    for (id, label, mimes) in DEFAULT_CATEGORIES {
        let value = if *id == "terminal" {
            effective_terminal(defaults_map, terminals_text, apps, bound_terminal)
        } else {
            current_for_category(defaults_map, mimes)
        };
        let options = options_for_category(apps, id, mimes, &value, current_name);
        let mut choices = vec!["Not set".to_string()];
        choices.extend(options.iter().map(|(_, name)| name.clone()));
        let selected = options
            .iter()
            .position(|(desktop, _)| desktop == &value)
            .map(|index| index as i32 + 1)
            .unwrap_or(0);
        let display = if value.is_empty() {
            "Not set".to_string()
        } else {
            options
                .iter()
                .find(|(desktop, _)| desktop == &value)
                .map(|(_, name)| name.clone())
                .unwrap_or_else(|| desktop_name(&value))
        };
        rows.push(Row {
            kind: "choice".into(),
            id: format!("cat:{id}"),
            label: (*label).into(),
            value: display,
            detail: value,
            selected,
            options: choices,
            ..Row::default()
        });
    }
    // Defaults.svelte line 58: a single Hint at the bottom of the Apps
    // card. `tag: "plain"` keeps the row separator off, like the
    // Svelte <p class="hint"> which is not a .field-row.
    rows.push(Row {
        kind: "hint".into(),
        id: "defaults-hint".into(),
        label: "Applies as you change it.".into(),
        tag: "plain".into(),
        ..Row::default()
    });
    rows
}

fn default_mimes(id: &str) -> &'static [&'static str] {
    match id {
        "browser" => &[
            "x-scheme-handler/http",
            "x-scheme-handler/https",
            "text/html",
        ],
        "files" => &["inode/directory"],
        "terminal" => &["x-scheme-handler/terminal"],
        "image" => &[
            "image/png",
            "image/jpeg",
            "image/webp",
            "image/gif",
            "image/svg+xml",
        ],
        "pdf" => &["application/pdf"],
        "editor" => &["text/plain", "text/markdown"],
        _ => &[],
    }
}

fn applications_dirs() -> [PathBuf; 3] {
    [
        PathBuf::from("/usr/share/applications"),
        PathBuf::from("/usr/local/share/applications"),
        home_dir().join(".local/share/applications"),
    ]
}

/// Every installed app's desktop id and display name, first directory wins.
fn installed_apps() -> Vec<(String, String)> {
    let mut options: Vec<(String, String)> = Vec::new();
    for dir in applications_dirs() {
        let Ok(entries) = std::fs::read_dir(dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let file = entry.file_name().to_string_lossy().to_string();
            if !file.ends_with(".desktop") || options.iter().any(|(id, _)| id == &file) {
                continue;
            }
            let Ok(text) = std::fs::read_to_string(entry.path()) else {
                continue;
            };
            let mut name = String::new();
            let mut in_entry = false;
            for line in text.lines().map(str::trim) {
                if line.starts_with('[') {
                    in_entry = line.eq_ignore_ascii_case("[Desktop Entry]");
                } else if in_entry {
                    if let Some(value) = line.strip_prefix("Name=").filter(|_| name.is_empty()) {
                        name = value.to_string();
                    }
                }
            }
            if !name.is_empty() {
                options.push((file, name));
            }
        }
    }
    options.sort_by(|a, b| a.1.cmp(&b.1));
    options
}

/// One scanned desktop entry, mirroring `DesktopMeta` in
/// src/src/commands/defaults.rs.
#[derive(Clone, Debug, PartialEq)]
struct DefaultAppMeta {
    id: String,
    name: String,
    exec: Option<String>,
    mimes: Vec<String>,
    terminal: bool,
}

/// First word of an Exec line with any path and quotes removed.
fn default_command_binary(command: &str) -> Option<String> {
    let first = command.split_whitespace().next()?;
    let first = first.trim_matches(|c| c == '"' || c == '\'');
    let name = first.rsplit('/').next()?;
    (!name.is_empty()).then(|| name.to_string())
}

fn parse_default_desktop(id: &str, text: &str) -> Option<DefaultAppMeta> {
    let mut in_entry = false;
    let mut name = String::new();
    let mut exec = None;
    let mut mimes = Vec::new();
    let mut terminal = false;
    let mut hidden = false;
    for line in text.lines().map(str::trim) {
        if line.starts_with('[') {
            in_entry = line.eq_ignore_ascii_case("[Desktop Entry]");
            continue;
        }
        if !in_entry {
            continue;
        }
        if let Some(v) = line.strip_prefix("Name=") {
            if name.is_empty() {
                name = v.to_string();
            }
        } else if let Some(v) = line.strip_prefix("Exec=") {
            if exec.is_none() {
                exec = default_command_binary(v);
            }
        } else if let Some(v) = line.strip_prefix("MimeType=") {
            mimes = v
                .split(';')
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(str::to_string)
                .collect();
        } else if let Some(v) = line.strip_prefix("Categories=") {
            terminal |= v.split(';').any(|c| c.trim() == "TerminalEmulator");
        } else if line == "Hidden=true" || line == "NoDisplay=true" {
            hidden = true;
        }
    }
    if hidden || name.is_empty() {
        return None;
    }
    Some(DefaultAppMeta {
        id: id.to_string(),
        name,
        exec,
        mimes,
        terminal,
    })
}

fn scan_default_apps_in(dirs: &[PathBuf]) -> Vec<DefaultAppMeta> {
    let mut out = Vec::new();
    let mut seen = std::collections::HashSet::new();
    for dir in dirs {
        let Ok(entries) = std::fs::read_dir(dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.extension().and_then(|e| e.to_str()) != Some("desktop") {
                continue;
            }
            let Some(id) = path.file_name().and_then(|n| n.to_str()) else {
                continue;
            };
            if !seen.insert(id.to_string()) {
                continue;
            }
            let Ok(text) = std::fs::read_to_string(&path) else {
                continue;
            };
            if let Some(meta) = parse_default_desktop(id, &text) {
                out.push(meta);
            }
        }
    }
    out.sort_by_key(|a| a.name.to_lowercase());
    out
}

/// The [Default Applications] section of mimeapps.list only, first
/// desktop id per MIME type (later duplicates win, as in the Tauri
/// backend's map). [Added Associations] is not a default.
fn parse_default_applications(text: &str) -> HashMap<String, String> {
    let mut map = HashMap::new();
    let mut in_defaults = false;
    for line in text.lines() {
        let t = line.trim();
        if t.starts_with('[') {
            in_defaults = t.eq_ignore_ascii_case("[Default Applications]");
            continue;
        }
        if !in_defaults || t.is_empty() || t.starts_with('#') {
            continue;
        }
        if let Some((k, v)) = t.split_once('=') {
            let desktop = v.split(';').next().unwrap_or("").trim();
            if !desktop.is_empty() {
                map.insert(k.trim().to_string(), desktop.to_string());
            }
        }
    }
    map
}

fn current_for_category(defaults_map: &HashMap<String, String>, mimes: &[&str]) -> String {
    for mime in mimes {
        if let Some(v) = defaults_map.get(*mime) {
            return v.clone();
        }
    }
    String::new()
}

fn options_for_category(
    apps: &[DefaultAppMeta],
    category: &str,
    mimes: &[&str],
    current: &str,
    current_name: &dyn Fn(&str) -> Option<String>,
) -> Vec<(String, String)> {
    let mut out: Vec<(String, String)> = Vec::new();
    let mut seen = std::collections::HashSet::new();
    for app in apps {
        let matches = if category == "terminal" {
            app.terminal || app.mimes.iter().any(|m| mimes.contains(&m.as_str()))
        } else {
            app.mimes.iter().any(|m| mimes.contains(&m.as_str()))
        };
        if matches && seen.insert(app.id.clone()) {
            out.push((app.id.clone(), app.name.clone()));
        }
    }
    if !current.is_empty() && !seen.contains(current) {
        out.insert(
            0,
            (
                current.to_string(),
                current_name(current)
                    .unwrap_or_else(|| current.trim_end_matches(".desktop").to_string()),
            ),
        );
    }
    out
}

fn valid_default_desktop_id(id: &str) -> bool {
    let bytes = id.as_bytes();
    bytes.ends_with(b".desktop")
        && bytes.len() > ".desktop".len()
        && bytes.len() <= 128
        && bytes
            .iter()
            .all(|b| b.is_ascii_alphanumeric() || matches!(*b, b'-' | b'_' | b'.' | b'+'))
}

/// Name of a desktop entry the scan skips (NoDisplay/Hidden), read
/// straight from its file, like `hidden_desktop_name` in the Tauri
/// backend. Invalid ids are never joined onto a directory.
fn hidden_desktop_name_in(dirs: &[PathBuf], id: &str) -> Option<String> {
    if !valid_default_desktop_id(id) {
        return None;
    }
    dirs.iter().find_map(|dir| {
        let text = std::fs::read_to_string(dir.join(id)).ok()?;
        let mut in_entry = false;
        for line in text.lines().map(str::trim) {
            if line.starts_with('[') {
                in_entry = line.eq_ignore_ascii_case("[Desktop Entry]");
            } else if in_entry {
                if let Some(v) = line.strip_prefix("Name=") {
                    return Some(v.to_string()).filter(|v| !v.is_empty());
                }
            }
        }
        None
    })
}

fn is_terminal_app(app: &DefaultAppMeta) -> bool {
    app.terminal || app.mimes.iter().any(|m| m == "x-scheme-handler/terminal")
}

fn matches_terminal_binary(app: &DefaultAppMeta, binary: &str) -> bool {
    let stem = app.id.trim_end_matches(".desktop");
    app.exec.as_deref() == Some(binary) || stem.eq_ignore_ascii_case(binary)
}

/// An explicit user choice: xdg-terminals.list first, then the
/// terminal MIME association, returned as written even if the
/// desktop entry has since been removed.
fn configured_terminal(
    defaults_map: &HashMap<String, String>,
    terminals_text: Option<&str>,
) -> String {
    let listed = terminals_text
        .into_iter()
        .flat_map(str::lines)
        .map(str::trim)
        .find(|l| !l.is_empty() && !l.starts_with('#'))
        .unwrap_or("");
    if !listed.is_empty() {
        return listed.to_string();
    }
    current_for_category(defaults_map, &["x-scheme-handler/terminal"])
}

/// The terminal the desktop will actually use when nothing is
/// configured: the Super+Enter bind if it names an installed
/// terminal, else a sole installed terminal, else unset.
fn effective_terminal(
    defaults_map: &HashMap<String, String>,
    terminals_text: Option<&str>,
    apps: &[DefaultAppMeta],
    bound_command: Option<&str>,
) -> String {
    let configured = configured_terminal(defaults_map, terminals_text);
    if !configured.is_empty() {
        return configured;
    }
    if let Some(binary) = bound_command.and_then(default_command_binary) {
        if let Some(app) = apps
            .iter()
            .find(|a| is_terminal_app(a) && matches_terminal_binary(a, &binary))
        {
            return app.id.clone();
        }
    }
    let terminals: Vec<&DefaultAppMeta> = apps.iter().filter(|a| is_terminal_app(a)).collect();
    if terminals.len() == 1 {
        return terminals[0].id.clone();
    }
    String::new()
}

/// The command bound to Super+Enter in binds.json, mirroring
/// `terminal_bind_in` in src/src/commands/keybinds.rs. Stored binds
/// carry `command` at the top level of each bind object.
fn terminal_bind_command_from_binds(text: &str) -> Option<String> {
    let root: serde_json::Value = serde_json::from_str(text).ok()?;
    let default_mods: Vec<String> = root
        .get("default_mods")
        .and_then(serde_json::Value::as_array)
        .map(|mods| {
            mods.iter()
                .filter_map(|m| m.as_str().map(str::to_string))
                .collect()
        })
        .unwrap_or_default();
    let mut binds: Vec<&serde_json::Value> = Vec::new();
    for key in ["bindings", "globals", "common"] {
        if let Some(arr) = root.get(key).and_then(serde_json::Value::as_array) {
            binds.extend(arr.iter());
        }
    }
    if let Some(layouts) = root.get("layouts").and_then(serde_json::Value::as_object) {
        for arr in layouts.values() {
            if let Some(arr) = arr.as_array() {
                binds.extend(arr.iter());
            }
        }
    }
    for bind in binds {
        if bind.get("action").and_then(serde_json::Value::as_str) != Some("exec") {
            continue;
        }
        let Some(key) = bind.get("key").and_then(serde_json::Value::as_str) else {
            continue;
        };
        if !key.eq_ignore_ascii_case("RETURN") && !key.eq_ignore_ascii_case("ENTER") {
            continue;
        }
        let mods: Vec<String> = match bind.get("mods") {
            Some(serde_json::Value::Array(mods)) => mods
                .iter()
                .filter_map(|m| m.as_str().map(str::to_string))
                .collect(),
            _ => default_mods.clone(),
        };
        if !mods.iter().any(|m| m.eq_ignore_ascii_case("SUPER")) {
            continue;
        }
        if let Some(command) = bind.get("command").and_then(serde_json::Value::as_str) {
            return Some(command.to_string());
        }
    }
    None
}

fn read_terminal_bind_command() -> Option<String> {
    let text = std::fs::read_to_string(config_dir().join("hypr/binds.json")).ok()?;
    terminal_bind_command_from_binds(&text)
}

/// Set every MIME type of one category to `desktop` in the
/// [Default Applications] section, creating the section if needed.
/// Mirrors `upsert_defaults` in src/src/commands/defaults.rs for a
/// single category: named keys are replaced in place, missing keys
/// are appended at the end of the section, everything else (other
/// sections, comments) is preserved.
fn upsert_default_category(existing: &str, mimes: &[&str], desktop: &str) -> String {
    if existing.trim().is_empty() {
        let mut out = String::from("[Default Applications]\n");
        for mime in mimes {
            out.push_str(&format!("{mime}={desktop}\n"));
        }
        return out;
    }
    let mut out = String::new();
    let mut in_defaults = false;
    let mut seen: std::collections::HashSet<&str> = std::collections::HashSet::new();
    let mut wrote_header = false;
    for line in existing.lines() {
        let t = line.trim();
        if t.starts_with('[') {
            if in_defaults {
                for mime in mimes {
                    if seen.insert(mime) {
                        out.push_str(&format!("{mime}={desktop}\n"));
                    }
                }
            }
            in_defaults = t.eq_ignore_ascii_case("[Default Applications]");
            if in_defaults {
                wrote_header = true;
            }
            out.push_str(line);
            out.push('\n');
            continue;
        }
        if in_defaults {
            if let Some((k, _)) = t.split_once('=') {
                let key = k.trim();
                if mimes.contains(&key) {
                    out.push_str(&format!("{key}={desktop}\n"));
                    seen.insert(mimes.iter().copied().find(|m| *m == key).unwrap());
                    continue;
                }
            }
        }
        out.push_str(line);
        out.push('\n');
    }
    if in_defaults {
        for mime in mimes {
            if seen.insert(mime) {
                out.push_str(&format!("{mime}={desktop}\n"));
            }
        }
    } else if !wrote_header {
        if !out.ends_with('\n') && !out.is_empty() {
            out.push('\n');
        }
        out.push_str("\n[Default Applications]\n");
        for mime in mimes {
            out.push_str(&format!("{mime}={desktop}\n"));
        }
    }
    out
}

fn defaults_action(id: &str, action: &str) -> Result<(), String> {
    let Some(category) = id.strip_prefix("cat:") else {
        return Ok(());
    };
    let index: usize = match action.strip_prefix("seg:") {
        Some(index) => index.parse().map_err(|_| "Unknown app choice")?,
        // The old cycling control is kept working for any row still using it.
        None if action == "select" => 1,
        None => return Ok(()),
    };
    if index == 0 {
        return Ok(());
    }
    let path = config_dir().join("mimeapps.list");
    let text = std::fs::read_to_string(&path).unwrap_or_default();
    let mimes = default_mimes(category);
    let dirs = applications_dirs();
    let apps = scan_default_apps_in(&dirs);
    let defaults_map = parse_default_applications(&text);
    let terminals_text = std::fs::read_to_string(config_dir().join("xdg-terminals.list")).ok();
    let current = if category == "terminal" {
        effective_terminal(
            &defaults_map,
            terminals_text.as_deref(),
            &apps,
            read_terminal_bind_command().as_deref(),
        )
    } else {
        current_for_category(&defaults_map, mimes)
    };
    let resolver = |id: &str| hidden_desktop_name_in(&dirs, id);
    let options = options_for_category(&apps, category, mimes, &current, &resolver);
    if options.is_empty() {
        return Err("no installed app handles that".into());
    }
    let index = if action == "select" {
        options
            .iter()
            .position(|(desktop, _)| desktop == &current)
            .map(|index| (index + 1) % options.len())
            .unwrap_or(0)
    } else {
        index - 1
    };
    let desktop = options
        .get(index)
        .ok_or("That app is no longer installed")?
        .0
        .clone();
    if !valid_default_desktop_id(&desktop) {
        return Err(format!("invalid desktop id '{desktop}'"));
    }
    if category == "terminal" {
        crate::config::atomic_write(
            &config_dir().join("xdg-terminals.list"),
            &format!("{desktop}\n"),
        )
        .map_err(|error| error.to_string())?;
    }
    let out = upsert_default_category(&text, mimes, &desktop);
    std::fs::create_dir_all(config_dir()).map_err(|error| error.to_string())?;
    std::fs::write(&path, out).map_err(|error| error.to_string())?;
    let _ = Command::new("update-desktop-database")
        .arg(home_dir().join(".local/share/applications"))
        .status();
    Ok(())
}

fn desktop_name(id: &str) -> String {
    if id.is_empty() {
        return "Not set".into();
    }
    for dir in [
        PathBuf::from("/usr/share/applications"),
        PathBuf::from("/usr/local/share/applications"),
        home_dir().join(".local/share/applications"),
    ] {
        if let Ok(text) = std::fs::read_to_string(dir.join(id)) {
            let mut in_entry = false;
            for line in text.lines().map(str::trim) {
                if line.starts_with('[') {
                    in_entry = line.eq_ignore_ascii_case("[Desktop Entry]");
                } else if in_entry {
                    if let Some(v) = line.strip_prefix("Name=") {
                        if !v.is_empty() {
                            return v.to_string();
                        }
                    }
                }
            }
        }
    }
    id.trim_end_matches(".desktop").to_string()
}

#[cfg(test)]
mod defaults_tests {
    use super::*;

    fn fixture_dir(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "bos-settings-defaults-test-{}-{tag}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn write_desktop(dir: &PathBuf, file: &str, body: &str) {
        std::fs::write(dir.join(file), body).unwrap();
    }

    fn meta(id: &str, exec: &str, terminal: bool) -> DefaultAppMeta {
        DefaultAppMeta {
            id: id.into(),
            name: id.trim_end_matches(".desktop").into(),
            exec: default_command_binary(exec),
            mimes: vec![],
            terminal,
        }
    }

    #[test]
    fn parse_default_applications_reads_only_default_applications() {
        let text = "\
[Added Associations]
text/html=added.desktop;
x-scheme-handler/http=added.desktop;

[Default Applications]
# a comment
x-scheme-handler/http=userapp-Zen-W24BP3.desktop
text/html=zen.desktop;userapp-Zen-W24BP3.desktop;
text/html=last.desktop
inode/directory=org.kde.dolphin.desktop;
";
        let map = parse_default_applications(text);
        assert_eq!(
            map.get("x-scheme-handler/http").unwrap(),
            "userapp-Zen-W24BP3.desktop"
        );
        assert_eq!(map.get("text/html").unwrap(), "last.desktop");
        assert_eq!(
            map.get("inode/directory").unwrap(),
            "org.kde.dolphin.desktop"
        );
        assert_eq!(map.len(), 3);
        assert_eq!(
            current_for_category(
                &map,
                &[
                    "x-scheme-handler/http",
                    "x-scheme-handler/https",
                    "text/html"
                ]
            ),
            "userapp-Zen-W24BP3.desktop"
        );
    }

    #[test]
    fn effective_terminal_matches_tauri_detection() {
        let apps = vec![
            meta("kitty.desktop", "kitty", true),
            meta("foot.desktop", "foot", true),
        ];
        let empty = HashMap::new();
        // Explicit xdg-terminals.list choice wins over the bind.
        assert_eq!(
            effective_terminal(&empty, Some("foot.desktop\n"), &apps, Some("kitty")),
            "foot.desktop"
        );
        // Explicit mimeapps choice is also honoured as written.
        let mut with_mime = HashMap::new();
        with_mime.insert("x-scheme-handler/terminal".into(), "foot.desktop".into());
        assert_eq!(
            effective_terminal(&with_mime, None, &apps, None),
            "foot.desktop"
        );
        // Bound terminal when installed.
        assert_eq!(
            effective_terminal(&empty, None, &apps, Some("/usr/bin/foot --server")),
            "foot.desktop"
        );
        // Several installed terminals and no choice: unset, never guessed.
        assert_eq!(effective_terminal(&empty, None, &apps, None), "");
        // A bound terminal that is not installed is not claimed; the
        // sole installed terminal is used instead.
        let only_foot = vec![meta("foot.desktop", "foot", true)];
        assert_eq!(
            effective_terminal(&empty, None, &only_foot, Some("kitty")),
            "foot.desktop"
        );
        assert_eq!(effective_terminal(&empty, None, &[], None), "");
        assert_eq!(
            effective_terminal(&empty, None, &only_foot, None),
            "foot.desktop"
        );
    }

    #[test]
    fn terminal_bind_command_finds_super_enter() {
        let flat = r#"{"default_mods":["SUPER"],"bindings":[
            {"action":"exec","key":"Q","command":"nope"},
            {"action":"exec","key":"RETURN","command":"/usr/bin/kitty"}
        ]}"#;
        assert_eq!(
            terminal_bind_command_from_binds(flat).as_deref(),
            Some("/usr/bin/kitty")
        );
        let layouts = r#"{"layouts":{"us":[
            {"action":"exec","key":"enter","mods":["ctrl"],"command":"not-super"},
            {"action":"exec","key":"ENTER","mods":["SUPER"],"command":"foot"}
        ]}}"#;
        assert_eq!(
            terminal_bind_command_from_binds(layouts).as_deref(),
            Some("foot")
        );
        let no_bind = r#"{"bindings":[{"action":"exec","key":"RETURN","mods":[],"command":"x"}]}"#;
        assert_eq!(terminal_bind_command_from_binds(no_bind), None);
        assert_eq!(terminal_bind_command_from_binds("not json"), None);
    }

    #[test]
    fn upsert_replaces_named_keys_and_appends_missing() {
        let existing = "\
# keep
[Default Applications]
text/html=old.desktop
image/png=org.gnome.Loupe.desktop

[Added Associations]
text/html=extra.desktop;
";
        let out = upsert_default_category(
            existing,
            &[
                "x-scheme-handler/http",
                "x-scheme-handler/https",
                "text/html",
            ],
            "zen.desktop",
        );
        assert!(out.contains("# keep"));
        assert!(out.contains("x-scheme-handler/http=zen.desktop\n"));
        assert!(out.contains("x-scheme-handler/https=zen.desktop\n"));
        assert!(out.contains("text/html=zen.desktop\n"));
        assert!(!out.contains("old.desktop"));
        assert!(out.contains("image/png=org.gnome.Loupe.desktop"));
        assert!(out.contains("[Added Associations]"));
        assert!(out.contains("text/html=extra.desktop;"));
        assert_eq!(out.matches("[Default Applications]").count(), 1);
        assert_eq!(out.matches("text/html=zen.desktop").count(), 1);
        // Missing keys land inside the section, before the next one.
        let defaults_at = out.find("[Default Applications]").unwrap();
        let http_at = out.find("x-scheme-handler/http=zen.desktop").unwrap();
        let added_at = out.find("[Added Associations]").unwrap();
        assert!(defaults_at < http_at && http_at < added_at);

        // Section at EOF: appended in place, no second header.
        let eof = "[Default Applications]\ntext/html=old.desktop\n";
        let out =
            upsert_default_category(eof, &["text/html", "x-scheme-handler/http"], "zen.desktop");
        assert_eq!(out.matches("[Default Applications]").count(), 1);
        assert!(out.contains("x-scheme-handler/http=zen.desktop\n"));
        assert!(!out.contains("old.desktop"));

        // No section yet, and empty file.
        let out = upsert_default_category("[Other]\na=b\n", &["text/plain"], "ed.desktop");
        assert!(out.contains("[Default Applications]\ntext/plain=ed.desktop\n"));
        let out = upsert_default_category("", &["text/plain"], "ed.desktop");
        assert_eq!(out, "[Default Applications]\ntext/plain=ed.desktop\n");
    }

    #[test]
    fn fixture_scan_and_rows_detect_browser_and_terminal() {
        let sys = fixture_dir("sys");
        let home = fixture_dir("home");
        write_desktop(
            &sys,
            "zen.desktop",
            "[Desktop Entry]\nName=Zen Browser\nExec=zen %u\nMimeType=x-scheme-handler/http;x-scheme-handler/https;text/html;\n",
        );
        write_desktop(
            &sys,
            "kitty.desktop",
            "[Desktop Entry]\nName=kitty\nExec=/usr/bin/kitty --single-instance\nCategories=System;TerminalEmulator;\n",
        );
        write_desktop(
            &sys,
            "foot.desktop",
            "[Desktop Entry]\nName=foot\nExec=foot\nCategories=TerminalEmulator;\n",
        );
        write_desktop(
            &sys,
            "org.kde.dolphin.desktop",
            "[Desktop Entry]\nName=Dolphin\nExec=dolphin\nMimeType=inode/directory;\n",
        );
        write_desktop(
            &sys,
            "swayimg.desktop",
            "[Desktop Entry]\nName=swayimg\nExec=swayimg\nMimeType=image/png;image/jpeg;image/webp;image/gif;image/svg+xml;\n",
        );
        write_desktop(
            &sys,
            "evince.desktop",
            "[Desktop Entry]\nName=Evince\nExec=evince\nMimeType=application/pdf;\n",
        );
        write_desktop(
            &sys,
            "org.gnome.TextEditor.desktop",
            "[Desktop Entry]\nName=Text Editor\nExec=gnome-text-editor\nMimeType=text/plain;text/markdown;\n",
        );
        // The browser-registered hidden entry: NoDisplay, no MimeType.
        write_desktop(
            &home,
            "userapp-Zen-W24BP3.desktop",
            "[Desktop Entry]\nNoDisplay=true\nExec=/opt/zen/zen-bin %u\nName=Zen\n",
        );
        let dirs = vec![sys.clone(), home.clone()];
        let apps = scan_default_apps_in(&dirs);
        let mimeapps = "\
[Default Applications]
x-scheme-handler/http=userapp-Zen-W24BP3.desktop
x-scheme-handler/https=userapp-Zen-W24BP3.desktop
text/html=userapp-Zen-W24BP3.desktop
inode/directory=org.kde.dolphin.desktop
x-scheme-handler/terminal=kitty.desktop
image/png=swayimg.desktop
application/pdf=evince.desktop
text/plain=org.gnome.TextEditor.desktop

[Added Associations]
text/html=zen.desktop;
";
        let map = parse_default_applications(mimeapps);
        let resolver = |id: &str| hidden_desktop_name_in(&dirs, id);
        let rows = defaults_rows(&map, Some("kitty.desktop\n"), None, &apps, &resolver);
        let scanned_ids: Vec<String> = apps.iter().map(|a| a.id.clone()).collect();
        let _ = std::fs::remove_dir_all(&sys);
        let _ = std::fs::remove_dir_all(&home);

        // Hidden entries are not scanned as options.
        assert!(!scanned_ids
            .iter()
            .any(|id| id == "userapp-Zen-W24BP3.desktop"));
        assert!(scanned_ids.iter().any(|id| id == "kitty.desktop"));

        let labels: Vec<&str> = rows.iter().map(|r| r.label.as_str()).collect();
        assert_eq!(
            labels,
            [
                "Browser",
                "File manager",
                "Terminal",
                "Images",
                "PDF",
                "Editor",
                "Applies as you change it."
            ]
        );
        // Exactly one applies-hint, at the bottom of the card, and no
        // per-row hints.
        let hint_rows: Vec<&Row> = rows
            .iter()
            .filter(|r| {
                r.label == "Applies as you change it." || r.hint == "Applies as you change it."
            })
            .collect();
        assert_eq!(hint_rows.len(), 1);
        assert_eq!(rows.last().unwrap().kind, "hint");
        assert_eq!(rows.last().unwrap().tag, "plain");
        for row in &rows[..6] {
            assert_eq!(row.kind, "choice");
            assert_eq!(row.hint, "");
        }

        let by_label = |label: &str| rows.iter().find(|r| r.label == label).unwrap();
        // Browser: the hidden userapp entry is the current default and
        // is shown by name, not as "Not set".
        let browser = by_label("Browser");
        assert_eq!(browser.detail, "userapp-Zen-W24BP3.desktop");
        assert_eq!(browser.value, "Zen");
        assert_eq!(browser.selected, 1);
        assert_eq!(browser.options[0], "Not set");
        assert_eq!(browser.options[1], "Zen");
        assert!(browser.options.iter().any(|o| o == "Zen Browser"));
        // Terminal: kitty has no MimeType, only the TerminalEmulator
        // category, and must still be an option and the selection.
        let terminal = by_label("Terminal");
        assert_eq!(terminal.detail, "kitty.desktop");
        assert_eq!(terminal.value, "kitty");
        assert!(terminal.selected > 0);
        assert_eq!(
            terminal.options[terminal.selected as usize].as_str(),
            "kitty"
        );
        assert!(terminal.options.iter().any(|o| o == "foot"));
        // The remaining categories resolve from mimeapps.list.
        assert_eq!(by_label("File manager").detail, "org.kde.dolphin.desktop");
        assert_eq!(by_label("File manager").value, "Dolphin");
        assert_eq!(by_label("Images").detail, "swayimg.desktop");
        assert_eq!(by_label("PDF").detail, "evince.desktop");
        assert_eq!(by_label("Editor").detail, "org.gnome.TextEditor.desktop");
        for label in ["File manager", "Images", "PDF", "Editor"] {
            assert!(by_label(label).selected > 0, "{label} must be set");
        }
    }

    #[test]
    fn unset_categories_show_not_set() {
        let apps = vec![
            meta("kitty.desktop", "kitty", true),
            meta("foot.desktop", "foot", true),
            DefaultAppMeta {
                id: "zen.desktop".into(),
                name: "Zen Browser".into(),
                exec: Some("zen".into()),
                mimes: vec!["text/html".into()],
                terminal: false,
            },
        ];
        let no_name = |_: &str| None;
        let rows = defaults_rows(&HashMap::new(), None, None, &apps, &no_name);
        let browser = rows.iter().find(|r| r.label == "Browser").unwrap();
        assert_eq!(browser.detail, "");
        assert_eq!(browser.value, "Not set");
        assert_eq!(browser.selected, 0);
        assert!(browser.options.iter().any(|o| o == "Zen Browser"));
        // Two installed terminals, no explicit choice: unset.
        let terminal = rows.iter().find(|r| r.label == "Terminal").unwrap();
        assert_eq!(terminal.detail, "");
        assert_eq!(terminal.value, "Not set");
        assert_eq!(terminal.selected, 0);
        // Bound terminal resolves when nothing is configured.
        let rows = defaults_rows(&HashMap::new(), None, Some("foot"), &apps, &no_name);
        let terminal = rows.iter().find(|r| r.label == "Terminal").unwrap();
        assert_eq!(terminal.detail, "foot.desktop");
        assert!(terminal.selected > 0);
    }
}

// ------------------------------------------------------------------- printers

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct PrinterEntry {
    pub name: String,
    pub status: String,
    pub enabled: bool,
    pub is_default: bool,
}

/// Parse `lpstat -p -d` into rows the way src/src/commands/printing.rs does.
pub(crate) fn parse_printers(text: &str) -> Vec<PrinterEntry> {
    let mut printers = Vec::new();
    let mut default = None;
    for line in text.lines() {
        let line = line.trim();
        if let Some(rest) = line.strip_prefix("printer ") {
            let mut parts = rest.splitn(2, ' ');
            let name = parts.next().unwrap_or("").to_string();
            let rest = parts.next().unwrap_or("");
            if name.is_empty() {
                continue;
            }
            let enabled = !rest.contains("disabled");
            let status = rest
                .strip_prefix("is ")
                .unwrap_or(rest)
                .split(".  ")
                .next()
                .unwrap_or(rest)
                .trim()
                .to_string();
            printers.push(PrinterEntry {
                name,
                status,
                enabled,
                is_default: false,
            });
        } else if let Some(name) = line.strip_prefix("system default destination: ") {
            default = Some(name.trim().to_string());
        } else if line == "no system default destination" {
            default = None;
        }
    }
    if let Some(name) = default {
        for printer in &mut printers {
            printer.is_default = printer.name == name;
        }
    }
    printers
}

fn printer_display_name(name: &str) -> String {
    let mut out = String::with_capacity(name.len());
    let mut separator = false;
    for ch in name.chars() {
        if ch == '_' || ch == '-' {
            if !separator {
                out.push(' ');
            }
            separator = true;
        } else {
            out.push(ch);
            separator = false;
        }
    }
    out
}

fn printer_state(printer: &PrinterEntry) -> String {
    if !printer.enabled {
        return "Turned off".into();
    }
    let status = printer.status.to_lowercase();
    if status.contains("idle") {
        return "Ready".into();
    }
    if status.contains("print") {
        return "Printing".into();
    }
    let mut chars = printer.status.chars();
    match chars.next() {
        Some(first) => first.to_uppercase().collect::<String>() + chars.as_str(),
        None => String::new(),
    }
}

fn printers_from(entries: Vec<PrinterEntry>, state: Option<(&str, bool)>) -> Page {
    let mut p = page(
        "printers",
        "Devices",
        "Printers",
        "Printers on your network usually show up on their own.",
    );
    let mut block = group("Your printers");
    let count = entries.len();
    for printer in &entries {
        let mut row = item(
            &format!("printer:{}", printer.name),
            crate::icons::commands("printer"),
            &printer_display_name(&printer.name),
            &format!(
                "{}{}",
                printer_state(printer),
                if printer.is_default {
                    " · default printer"
                } else {
                    ""
                }
            ),
        );
        if !printer.is_default && count > 1 {
            row.action = "Make default".into();
        }
        block.rows.push(row);
    }
    if let Some((text, error)) = state {
        block.rows.push(Row {
            kind: if error { "error" } else { "hint" }.into(),
            id: "state".into(),
            label: text.into(),
            ..Row::default()
        });
    }
    p = p.push(block);
    let mut add = item(
        "find",
        crate::icons::commands("search"),
        "Find a printer",
        "Looks on your network and USB, and installs drivers.",
    );
    add.action = "Open".into();
    add.primary = true;
    let mut add_block = group("Add a printer");
    add_block.rows = vec![add, disclosure_row("printer-address", "Add by address")];
    if disclosure_open("printer-address", false) {
        add_block.rows.push(Row {
            kind: "inline-input".into(),
            id: "printer-add".into(),
            placeholder: "192.168.1.20 or ipp://printer.local/ipp/print".into(),
            value: String::new(),
            action: "Add".into(),
            tag: "require-input".into(),
            no_submit: true,
            ..Row::default()
        });
        add_block.rows.push(Row {
            kind: "hint".into(),
            id: "printer-add-hint".into(),
            label: "For printers that aren't found by themselves. Works with most printers made after 2015.".into(),
            tag: "plain".into(),
            ..Row::default()
        });
    }
    p.push(add_block)
}

fn printers() -> Page {
    let out = Command::new("lpstat").args(["-p", "-d"]).output();
    match out {
        Ok(o) => {
            let stdout = String::from_utf8_lossy(&o.stdout).to_string();
            let stderr = String::from_utf8_lossy(&o.stderr).to_string();
            let text = format!("{stdout}\n{stderr}").to_ascii_lowercase();
            let no_destinations = text.contains("no destinations added");
            if o.status.success() || no_destinations {
                let entries = parse_printers(&stdout);
                let state = entries
                    .is_empty()
                    .then_some(("No printers configured yet. Add one below.", false));
                printers_from(entries, state)
            } else {
                let detail = stderr.trim();
                let detail = if detail.is_empty() {
                    stdout.trim()
                } else {
                    detail
                };
                let message = if detail.is_empty() {
                    "The printing service isn't answering. Check that CUPS is installed and running.".into()
                } else {
                    format!("The printing service isn't answering. {detail}")
                };
                printers_from(Vec::new(), Some((&message, true)))
            }
        }
        Err(error) => {
            let message = format!("The printing service isn't answering. {error}");
            printers_from(Vec::new(), Some((&message, true)))
        }
    }
}

fn add_printer(name: &str, uri: &str) -> Result<(), String> {
    let args = ["-p", name, "-E", "-v", uri, "-m", "everywhere"];
    let out = Command::new("lpadmin")
        .args(args)
        .output()
        .map_err(|error| error.to_string())?;
    if out.status.success() {
        return Ok(());
    }
    let mut privileged = vec!["lpadmin"];
    privileged.extend(args);
    let out = Command::new("pkexec")
        .args(&privileged)
        .output()
        .map_err(|error| error.to_string())?;
    if out.status.success() {
        Ok(())
    } else {
        Err(crate::util::fail_output(&out, "lpadmin"))
    }
}

// ------------------------------------------------------------------- datetime

fn datetime() -> Page {
    let mut p = page(
        "datetime",
        "System",
        "Date & language",
        "Time, region and language.",
    );
    let ntp = run("timedatectl", &["show", "--property=NTP"]).unwrap_or_default();
    let synced = run("timedatectl", &["show", "--property=NTPSynchronized"]).unwrap_or_default();
    let tz = run("timedatectl", &["show", "--property=Timezone"]).unwrap_or_default();
    let now = run("date", &["+%A, %d %B %Y  %H:%M"]).unwrap_or_default();
    let ntp_on = ntp.trim() == "NTP=yes";
    let synced = synced.trim() == "NTPSynchronized=yes";
    let tz = tz.trim().trim_start_matches("Timezone=").to_string();
    let mut time_rows = vec![toggle(
        "ntp",
        "Set the time automatically",
        &if ntp_on {
            if synced {
                format!("Synced · now {}", now.trim())
            } else {
                "Waiting for the network to sync".into()
            }
        } else {
            format!("Now {}", now.trim())
        },
        ntp_on,
    )];
    let zones = run("timedatectl", &["list-timezones"])
        .map(|s| s.lines().map(str::to_string).collect::<Vec<String>>())
        .unwrap_or_default();
    if !zones.is_empty() {
        time_rows.push(Row {
            kind: "choice".into(),
            id: "tz".into(),
            label: "Time zone".into(),
            value: tz.replace('_', " "),
            detail: tz.clone(),
            options: zones
                .iter()
                .map(|zone| zone.replace('_', " "))
                .collect::<Vec<_>>(),
            selected: zones.iter().position(|zone| *zone == tz).unwrap_or(0) as i32,
            ..Row::default()
        });
    } else {
        time_rows.push(Row {
            kind: "muted".into(),
            id: "tz-unavailable".into(),
            label: "Time zones couldn't be listed on this system.".into(),
            no_separator: true,
            ..Row::default()
        });
    }
    time_rows.push(Row {
        kind: "seg".into(),
        id: "clock".into(),
        label: "Clock".into(),
        options: vec!["24-hour".into(), "12-hour".into()],
        selected: if clock_24h() { 0 } else { 1 },
        ..Row::default()
    });
    p = p.rows("Time", time_rows);
    if let Some(locale) = locale_info() {
        let language_options = locale_options(&locale.locales, &locale.language);
        let region_options = locale_options(&locale.locales, &locale.region);
        let lang = Row {
            kind: "choice".into(),
            id: "language".into(),
            label: "Language".into(),
            value: locale_label(&locale.language),
            detail: locale.language.clone(),
            selected: language_options
                .iter()
                .position(|name| *name == locale.language)
                .unwrap_or(0) as i32,
            options: language_options.iter().map(|id| locale_label(id)).collect(),
            ..Row::default()
        };
        let formats = Row {
            kind: "choice".into(),
            id: "region".into(),
            label: "Formats".into(),
            hint: sample_formats(&locale.region),
            value: locale_label(&locale.region),
            detail: locale.region.clone(),
            selected: region_options
                .iter()
                .position(|name| *name == locale.region)
                .unwrap_or(0) as i32,
            options: region_options.iter().map(|id| locale_label(id)).collect(),
            ..Row::default()
        };
        let mut block = group("Language and region");
        block.hint = "Changes here apply the next time you log in.".into();
        block.rows = vec![lang, formats];
        p.push(block)
    } else {
        p
    }
}

struct LocaleInfo {
    locales: Vec<String>,
    language: String,
    region: String,
}

/// The installed spelling of a configured locale, as the Tauri backend's
/// `canonical_locale` does it: "en_US.UTF-8" in locale.conf matches the
/// installed "en_US.utf8" from `locale -a`, so the dropdowns do not grow a
/// second entry for the same locale.
fn canonical_locale(choice: &str, installed: &[String]) -> Option<String> {
    let normalized = |s: &str| s.to_ascii_lowercase().replace("utf-8", "utf8");
    installed
        .iter()
        .find(|s| normalized(s) == normalized(choice))
        .cloned()
}

/// One dropdown's option ids, in the Svelte order: the installed list as
/// `locale -a` returned it, deduplicated keeping first occurrence, with the
/// current value appended when it is not installed (`DateTime.svelte` builds
/// `[...locales, language]` through a Set, and likewise for the region).
fn locale_options(locales: &[String], current: &str) -> Vec<String> {
    let mut options: Vec<String> = Vec::new();
    for locale in locales.iter().chain(std::iter::once(&current.to_string())) {
        if !options.contains(locale) {
            options.push(locale.clone());
        }
    }
    options
}

/// The keys `localectl set-locale` gets: the language plus every regional
/// format key, so dates, numbers, money and measurements stay consistent.
fn locale_args(language: &str, region: &str) -> Vec<String> {
    vec![
        format!("LANG={language}"),
        format!("LC_TIME={region}"),
        format!("LC_NUMERIC={region}"),
        format!("LC_MONETARY={region}"),
        format!("LC_MEASUREMENT={region}"),
    ]
}

fn clock_24h() -> bool {
    std::fs::read_to_string(config_dir().join("breadbar/clock.json"))
        .ok()
        .and_then(|text| serde_json::from_str::<serde_json::Value>(&text).ok())
        .and_then(|value| value.get("clock_24h").and_then(|flag| flag.as_bool()))
        .unwrap_or(true)
}

fn datetime_action(id: &str, action: &str, checked: bool) -> Result<(), String> {
    if id == "ntp" && action == "toggle" {
        let out = Command::new("pkexec")
            .args([
                "timedatectl",
                "set-ntp",
                if checked { "false" } else { "true" },
            ])
            .output()
            .map_err(|error| error.to_string())?;
        return if out.status.success() {
            Ok(())
        } else {
            Err(String::from_utf8_lossy(&out.stderr).trim().to_string())
        };
    }
    if id == "tz" && (action == "select" || action.starts_with("seg:")) {
        let zones: Vec<String> = run("timedatectl", &["list-timezones"])
            .map(|text| text.lines().map(str::to_string).collect())
            .unwrap_or_default();
        if zones.is_empty() {
            return Err("no time zones are available".into());
        }
        let current = run("timedatectl", &["show", "--property=Timezone"])
            .unwrap_or_default()
            .trim()
            .trim_start_matches("Timezone=")
            .to_string();
        let index = match action
            .strip_prefix("seg:")
            .and_then(|index| index.parse::<usize>().ok())
        {
            Some(index) => index,
            None => zones
                .iter()
                .position(|zone| zone == &current)
                .map(|index| (index + 1) % zones.len())
                .unwrap_or(0),
        };
        let zone = zones.get(index).ok_or("unknown time zone")?;
        let out = Command::new("pkexec")
            .args(["timedatectl", "set-timezone", zone])
            .output()
            .map_err(|error| error.to_string())?;
        return if out.status.success() {
            Ok(())
        } else {
            Err(String::from_utf8_lossy(&out.stderr).trim().to_string())
        };
    }
    if id == "clock" && action.starts_with("seg:") {
        let twelve = action.strip_prefix("seg:").unwrap_or("0") == "1";
        let path = config_dir().join("breadbar/clock.json");
        let body = serde_json::json!({ "clock_24h": !twelve }).to_string();
        crate::config::atomic_write(&path, &body).map_err(|error| error.to_string())?;
        return Ok(());
    }
    if (id == "language" || id == "region") && (action == "select" || action.starts_with("seg:")) {
        let Some(locale) = locale_info() else {
            return Err("locale information is unavailable".into());
        };
        let current = if id == "language" {
            &locale.language
        } else {
            &locale.region
        };
        let options = locale_options(&locale.locales, current);
        let index = match action
            .strip_prefix("seg:")
            .and_then(|index| index.parse::<usize>().ok())
        {
            Some(index) => index,
            None => options
                .iter()
                .position(|name| name == current)
                .map(|index| (index + 1) % options.len())
                .unwrap_or(0),
        };
        let chosen = options
            .get(index)
            .ok_or("Choose an installed locale")?
            .clone();
        let (language, region) = if id == "language" {
            (chosen, locale.region.clone())
        } else {
            (locale.language.clone(), chosen)
        };
        // localed owns system persistence; all five region keys move together
        // or dates, numbers, money and measurements disagree.
        let args = locale_args(&language, &region);
        let out = Command::new("pkexec")
            .arg("localectl")
            .arg("set-locale")
            .args(&args)
            .output()
            .map_err(|error| error.to_string())?;
        return if out.status.success() {
            Ok(())
        } else {
            Err(String::from_utf8_lossy(&out.stderr).trim().to_string())
        };
    }
    Ok(())
}

fn locale_info() -> Option<LocaleInfo> {
    // /etc/locale.conf is what localed wrote and does not need a running
    // localectl or its D-Bus; localectl status only fills gaps.
    let config = std::fs::read_to_string("/etc/locale.conf").unwrap_or_default();
    let from_file = |key: &str| {
        config.lines().find_map(|line| {
            line.trim()
                .strip_prefix(&format!("{key}="))
                .map(|value| value.trim_matches('"').to_string())
        })
    };
    let mut language = from_file("LANG").unwrap_or_default();
    let mut region = from_file("LC_TIME").unwrap_or_default();
    let status = run("localectl", &["status"]).unwrap_or_default();
    for line in status.lines() {
        if let Some(v) = line.trim().strip_prefix("System Locale:") {
            for pair in v.split_whitespace() {
                if let Some(lang) = pair.strip_prefix("LANG=").filter(|_| language.is_empty()) {
                    language = lang.to_string();
                }
                if let Some(lc) = pair.strip_prefix("LC_TIME=").filter(|_| region.is_empty()) {
                    region = lc.to_string();
                }
            }
        }
    }
    if language.is_empty() {
        language = "C.UTF-8".into();
    }
    if region.is_empty() {
        region = language.clone();
    }
    // The backend returns every `locale -a` line unfiltered and unsorted;
    // C and POSIX are real entries there (with their own labels), so keep
    // them. The current values are canonicalized to the installed spelling.
    let locales: Vec<String> = run("locale", &["-a"])
        .map(|s| {
            s.lines()
                .filter(|l| !l.trim().is_empty())
                .map(str::to_string)
                .collect()
        })
        .unwrap_or_default();
    let language = canonical_locale(&language, &locales).unwrap_or(language);
    let region = canonical_locale(&region, &locales).unwrap_or(region);
    Some(LocaleInfo {
        locales,
        language,
        region,
    })
}

/// Human-readable name for a glibc locale id, porting
/// `frontend/src/lib/localeNames.ts`: Svelte asks
/// `Intl.DisplayNames(["en"], {type: "language", languageDisplay: "standard"})`
/// for the base tag ("en_US.utf8" -> "English (United States)") and falls
/// back to the raw id when Intl knows nothing better. The tables below hold
/// the same ICU English names (dumped from `Intl.DisplayNames`); synthesis
/// follows ICU's rules for tags it does not list, so unknown languages keep
/// their code ("xx (YY)") and known languages with an unknown region read
/// "English (Unknown Region)".
fn table_lookup<'a>(table: &'a [(&str, &str)], key: &str) -> Option<&'a str> {
    table
        .iter()
        .find(|(name, _)| *name == key)
        .map(|(_, value)| *value)
}

fn locale_label(id: &str) -> String {
    let base = id.split('.').next().unwrap_or(id);
    let base = base.split('@').next().unwrap_or(base);
    if base.is_empty() || base == "C" || base == "POSIX" {
        return if id.starts_with("C.") || id == "C" {
            "Computer default (C)".into()
        } else {
            id.into()
        };
    }
    let mut parts = base.split('_');
    let lang_raw = parts.next().unwrap_or(base);
    if lang_raw.len() < 2
        || lang_raw.len() > 3
        || !lang_raw.chars().all(|c| c.is_ascii_alphabetic())
    {
        return id.into();
    }
    let lang_lower = lang_raw.to_ascii_lowercase();
    // Deprecated ISO codes Intl canonicalizes (iw_IL, in_ID).
    let lang = match lang_lower.as_str() {
        "iw" => "he",
        "in" => "id",
        "ji" => "yi",
        other => other,
    };
    let mut script: Option<String> = None;
    let mut region: Option<String> = None;
    for part in parts {
        let alpha = part.chars().all(|c| c.is_ascii_alphabetic());
        if part.len() == 4 && alpha && script.is_none() && region.is_none() {
            let mut title = part.to_ascii_lowercase();
            title.replace_range(..1, &part[..1].to_ascii_uppercase());
            script = Some(title);
        } else if (part.len() == 2 && alpha
            || part.len() == 3 && part.chars().all(|c| c.is_ascii_digit()))
            && region.is_none()
        {
            region = Some(part.to_ascii_uppercase());
        } else {
            return id.into();
        }
    }
    let lang_name = table_lookup(LANGUAGE_NAMES, lang);
    let mut qualifiers: Vec<String> = Vec::new();
    if let Some(script) = &script {
        qualifiers.push(
            table_lookup(SCRIPT_NAMES, script)
                .unwrap_or("Unknown Script")
                .to_string(),
        );
    }
    if let Some(region) = &region {
        qualifiers.push(match lang_name {
            Some(_) => table_lookup(REGION_NAMES, region)
                .unwrap_or("Unknown Region")
                .to_string(),
            None => region.clone(),
        });
    }
    let name = match lang_name {
        Some(name) => name.to_string(),
        None => lang_lower,
    };
    let result = if qualifiers.is_empty() {
        name
    } else {
        format!("{name} ({})", qualifiers.join(", "))
    };
    if result == base {
        id.into()
    } else {
        result
    }
}

const LANGUAGE_NAMES: &[(&str, &str)] = &[
    ("en", "English"),
    ("de", "German"),
    ("fr", "French"),
    ("es", "Spanish"),
    ("it", "Italian"),
    ("pt", "Portuguese"),
    ("nl", "Dutch"),
    ("sv", "Swedish"),
    ("da", "Danish"),
    ("nb", "Norwegian Bokmål"),
    ("nn", "Norwegian Nynorsk"),
    ("no", "Norwegian"),
    ("fi", "Finnish"),
    ("ru", "Russian"),
    ("uk", "Ukrainian"),
    ("be", "Belarusian"),
    ("pl", "Polish"),
    ("cs", "Czech"),
    ("sk", "Slovak"),
    ("hu", "Hungarian"),
    ("ro", "Romanian"),
    ("bg", "Bulgarian"),
    ("hr", "Croatian"),
    ("sr", "Serbian"),
    ("sl", "Slovenian"),
    ("et", "Estonian"),
    ("lv", "Latvian"),
    ("lt", "Lithuanian"),
    ("el", "Greek"),
    ("tr", "Turkish"),
    ("he", "Hebrew"),
    ("iw", "Hebrew"),
    ("yi", "Yiddish"),
    ("ar", "Arabic"),
    ("fa", "Persian"),
    ("ur", "Urdu"),
    ("hi", "Hindi"),
    ("bn", "Bangla"),
    ("ta", "Tamil"),
    ("te", "Telugu"),
    ("ml", "Malayalam"),
    ("mr", "Marathi"),
    ("gu", "Gujarati"),
    ("kn", "Kannada"),
    ("pa", "Punjabi"),
    ("or", "Odia"),
    ("as", "Assamese"),
    ("zh", "Chinese"),
    ("ja", "Japanese"),
    ("ko", "Korean"),
    ("th", "Thai"),
    ("vi", "Vietnamese"),
    ("id", "Indonesian"),
    ("in", "Indonesian"),
    ("ms", "Malay"),
    ("fil", "Filipino"),
    ("tl", "Filipino"),
    ("ca", "Catalan"),
    ("eu", "Basque"),
    ("gl", "Galician"),
    ("cy", "Welsh"),
    ("ga", "Irish"),
    ("gd", "Scottish Gaelic"),
    ("br", "Breton"),
    ("fy", "Western Frisian"),
    ("is", "Icelandic"),
    ("mt", "Maltese"),
    ("sq", "Albanian"),
    ("mk", "Macedonian"),
    ("bs", "Bosnian"),
    ("az", "Azerbaijani"),
    ("ka", "Georgian"),
    ("hy", "Armenian"),
    ("kk", "Kazakh"),
    ("ky", "Kyrgyz"),
    ("uz", "Uzbek"),
    ("tg", "Tajik"),
    ("tk", "Turkmen"),
    ("mn", "Mongolian"),
    ("ne", "Nepali"),
    ("si", "Sinhala"),
    ("km", "Khmer"),
    ("lo", "Lao"),
    ("my", "Burmese"),
    ("am", "Amharic"),
    ("ti", "Tigrinya"),
    ("so", "Somali"),
    ("sw", "Swahili"),
    ("yo", "Yoruba"),
    ("ig", "Igbo"),
    ("ha", "Hausa"),
    ("zu", "Zulu"),
    ("af", "Afrikaans"),
    ("st", "Southern Sotho"),
    ("tn", "Tswana"),
    ("xh", "Xhosa"),
    ("rw", "Kinyarwanda"),
    ("ast", "Asturian"),
    ("co", "Corsican"),
    ("lb", "Luxembourgish"),
    ("rm", "Romansh"),
    ("sa", "Sanskrit"),
    ("dz", "Dzongkha"),
    ("bo", "Tibetan"),
    ("ug", "Uyghur"),
    ("ps", "Pashto"),
    ("ku", "Kurdish"),
    ("sd", "Sindhi"),
    ("ks", "Kashmiri"),
    ("doi", "Dogri"),
    ("mai", "Maithili"),
    ("mni", "Manipuri"),
    ("sat", "Santali"),
    ("brx", "Bodo"),
    ("tcy", "Tulu"),
    ("gom", "Konkani"),
    ("chr", "Cherokee"),
    ("kl", "Kalaallisut"),
    ("fo", "Faroese"),
    ("mi", "Māori"),
    ("haw", "Hawaiian"),
    ("sm", "Samoan"),
    ("dv", "Divehi"),
    ("ii", "Sichuan Yi"),
    ("gn", "Guarani"),
    ("ay", "Aymara"),
    ("qu", "Quechua"),
    ("an", "Aragonese"),
    ("wa", "Walloon"),
    ("li", "Limburgish"),
    ("nds", "Low German"),
    ("frr", "Northern Frisian"),
    ("sma", "Southern Sami"),
    ("sme", "Northern Sami"),
    ("smj", "Lule Sami"),
    ("smn", "Inari Sami"),
    ("sms", "Skolt Sami"),
    ("se", "Northern Sami"),
    ("oc", "Occitan"),
    ("sc", "Sardinian"),
    ("yue", "Cantonese"),
];

const REGION_NAMES: &[(&str, &str)] = &[
    ("US", "United States"),
    ("GB", "United Kingdom"),
    ("AU", "Australia"),
    ("CA", "Canada"),
    ("NZ", "New Zealand"),
    ("IE", "Ireland"),
    ("IN", "India"),
    ("ZA", "South Africa"),
    ("SG", "Singapore"),
    ("PH", "Philippines"),
    ("DE", "Germany"),
    ("AT", "Austria"),
    ("CH", "Switzerland"),
    ("FR", "France"),
    ("BE", "Belgium"),
    ("ES", "Spain"),
    ("MX", "Mexico"),
    ("AR", "Argentina"),
    ("CL", "Chile"),
    ("CO", "Colombia"),
    ("PE", "Peru"),
    ("VE", "Venezuela"),
    ("PT", "Portugal"),
    ("BR", "Brazil"),
    ("IT", "Italy"),
    ("NL", "Netherlands"),
    ("SE", "Sweden"),
    ("FI", "Finland"),
    ("DK", "Denmark"),
    ("NO", "Norway"),
    ("RU", "Russia"),
    ("UA", "Ukraine"),
    ("BY", "Belarus"),
    ("PL", "Poland"),
    ("CZ", "Czechia"),
    ("SK", "Slovakia"),
    ("HU", "Hungary"),
    ("RO", "Romania"),
    ("BG", "Bulgaria"),
    ("HR", "Croatia"),
    ("RS", "Serbia"),
    ("SI", "Slovenia"),
    ("EE", "Estonia"),
    ("LV", "Latvia"),
    ("LT", "Lithuania"),
    ("GR", "Greece"),
    ("TR", "Türkiye"),
    ("IL", "Israel"),
    ("EG", "Egypt"),
    ("SA", "Saudi Arabia"),
    ("IR", "Iran"),
    ("PK", "Pakistan"),
    ("BD", "Bangladesh"),
    ("LK", "Sri Lanka"),
    ("NP", "Nepal"),
    ("CN", "China"),
    ("TW", "Taiwan"),
    ("HK", "Hong Kong SAR China"),
    ("MO", "Macao SAR China"),
    ("JP", "Japan"),
    ("KR", "South Korea"),
    ("TH", "Thailand"),
    ("VN", "Vietnam"),
    ("ID", "Indonesia"),
    ("MY", "Malaysia"),
    ("KH", "Cambodia"),
    ("LA", "Laos"),
    ("MM", "Myanmar [Burma]"),
    ("CY", "Cyprus"),
    ("AL", "Albania"),
    ("MK", "North Macedonia"),
    ("BA", "Bosnia & Herzegovina"),
    ("AZ", "Azerbaijan"),
    ("GE", "Georgia"),
    ("AM", "Armenia"),
    ("KZ", "Kazakhstan"),
    ("KG", "Kyrgyzstan"),
    ("UZ", "Uzbekistan"),
    ("TJ", "Tajikistan"),
    ("TM", "Turkmenistan"),
    ("MN", "Mongolia"),
    ("AF", "Afghanistan"),
    ("KE", "Kenya"),
    ("NG", "Nigeria"),
    ("ET", "Ethiopia"),
    ("SO", "Somalia"),
    ("TZ", "Tanzania"),
    ("UG", "Uganda"),
    ("GH", "Ghana"),
    ("ZW", "Zimbabwe"),
    ("MZ", "Mozambique"),
    ("IS", "Iceland"),
    ("MT", "Malta"),
    ("LU", "Luxembourg"),
    ("LI", "Liechtenstein"),
    ("AD", "Andorra"),
    ("MC", "Monaco"),
    ("SM", "San Marino"),
    ("VA", "Vatican City"),
    ("FO", "Faroe Islands"),
    ("GL", "Greenland"),
    ("GI", "Gibraltar"),
    ("JE", "Jersey"),
    ("GG", "Guernsey"),
    ("IM", "Isle of Man"),
    ("AX", "Åland Islands"),
    ("BV", "Bouvet Island"),
    ("GS", "South Georgia & South Sandwich Islands"),
    ("HM", "Heard & McDonald Islands"),
    ("IO", "British Indian Ocean Territory"),
    ("SH", "St. Helena"),
    ("UM", "U.S. Outlying Islands"),
    ("AQ", "Antarctica"),
    ("BQ", "Caribbean Netherlands"),
    ("CW", "Curaçao"),
    ("SS", "South Sudan"),
    ("SX", "Sint Maarten"),
    ("MF", "St. Martin"),
    ("BL", "St. Barthélemy"),
    ("GF", "French Guiana"),
    ("GP", "Guadeloupe"),
    ("MQ", "Martinique"),
    ("RE", "Réunion"),
    ("YT", "Mayotte"),
    ("NC", "New Caledonia"),
    ("PF", "French Polynesia"),
    ("NU", "Niue"),
    ("TK", "Tokelau"),
    ("WS", "Samoa"),
    ("TO", "Tonga"),
    ("VU", "Vanuatu"),
    ("SB", "Solomon Islands"),
    ("FJ", "Fiji"),
    ("KI", "Kiribati"),
    ("NR", "Nauru"),
    ("PW", "Palau"),
    ("MH", "Marshall Islands"),
    ("FM", "Micronesia"),
    ("GU", "Guam"),
    ("MP", "Northern Mariana Islands"),
    ("AS", "American Samoa"),
    ("VI", "U.S. Virgin Islands"),
    ("PR", "Puerto Rico"),
    ("419", "Latin America"),
    ("150", "Europe"),
    ("001", "world"),
    ("009", "Oceania"),
    ("015", "Northern Africa"),
    ("018", "Southern Africa"),
    ("021", "Northern America"),
    ("029", "Caribbean"),
    ("030", "Eastern Asia"),
    ("034", "Southern Asia"),
    ("039", "Southern Europe"),
    ("053", "Australasia"),
    ("057", "Micronesian Region"),
    ("061", "Polynesia"),
    ("081", "081"),
    ("082", "082"),
    ("084", "Belize"),
    ("087", "087"),
    ("090", "Solomon Islands"),
    ("104", "Myanmar [Burma]"),
    ("122", "122"),
    ("140", "Central African Republic"),
    ("142", "Asia"),
    ("143", "Central Asia"),
    ("145", "Western Asia"),
    ("149", "149"),
    ("151", "Eastern Europe"),
    ("154", "Northern Europe"),
    ("155", "Western Europe"),
    ("160", "160"),
    ("185", "185"),
    ("187", "187"),
    ("202", "Sub-Saharan Africa"),
    ("203", "Czechia"),
    ("205", "205"),
    ("210", "210"),
    ("211", "211"),
    ("212", "Dominica"),
    ("213", "213"),
    ("214", "Dominican Republic"),
    ("215", "215"),
    ("216", "216"),
    ("217", "217"),
    ("218", "Ecuador"),
    ("219", "219"),
    ("220", "220"),
    ("221", "221"),
    ("222", "El Salvador"),
    ("223", "223"),
    ("224", "224"),
    ("225", "225"),
    ("226", "Equatorial Guinea"),
    ("227", "227"),
    ("228", "228"),
    ("229", "229"),
    ("230", "Ethiopia"),
    ("231", "Ethiopia"),
    ("232", "Eritrea"),
    ("233", "Estonia"),
    ("234", "Faroe Islands"),
    ("235", "235"),
    ("236", "236"),
    ("237", "237"),
    ("238", "Falkland Islands"),
    ("239", "South Georgia & South Sandwich Islands"),
    ("242", "Fiji"),
    ("243", "243"),
    ("244", "244"),
    ("245", "245"),
    ("246", "Finland"),
    ("247", "247"),
    ("248", "Åland Islands"),
    ("249", "France"),
    ("250", "France"),
    ("251", "251"),
    ("252", "252"),
    ("253", "253"),
    ("254", "French Guiana"),
    ("255", "255"),
    ("256", "256"),
    ("257", "257"),
    ("258", "French Polynesia"),
    ("259", "259"),
    ("260", "French Southern Territories"),
    ("261", "261"),
    ("262", "Djibouti"),
    ("263", "263"),
    ("264", "264"),
    ("265", "265"),
    ("266", "Gabon"),
    ("267", "267"),
    ("268", "Georgia"),
    ("269", "269"),
    ("270", "Gambia"),
    ("271", "271"),
    ("272", "272"),
    ("273", "273"),
    ("274", "274"),
    ("275", "Palestinian Territories"),
    ("276", "Germany"),
    ("277", "277"),
    ("278", "Germany"),
    ("279", "279"),
    ("280", "Germany"),
    ("281", "281"),
    ("282", "282"),
    ("283", "283"),
    ("284", "284"),
    ("285", "285"),
    ("286", "286"),
    ("287", "287"),
    ("288", "Ghana"),
    ("289", "289"),
    ("290", "290"),
    ("291", "291"),
    ("292", "Gibraltar"),
    ("293", "293"),
    ("294", "294"),
    ("295", "295"),
    ("296", "Kiribati"),
    ("297", "297"),
    ("298", "298"),
    ("299", "299"),
    ("300", "Greece"),
    ("301", "301"),
    ("302", "302"),
    ("303", "303"),
    ("304", "Greenland"),
    ("305", "305"),
    ("306", "306"),
    ("307", "307"),
    ("308", "Grenada"),
    ("309", "309"),
    ("310", "310"),
];

const SCRIPT_NAMES: &[(&str, &str)] = &[
    ("Hans", "Simplified"),
    ("Hant", "Traditional"),
    ("Latn", "Latin"),
    ("Cyrl", "Cyrillic"),
    ("Arab", "Arabic"),
    ("Deva", "Devanagari"),
    ("Ethi", "Ethiopic"),
    ("Geor", "Georgian"),
    ("Grek", "Greek"),
    ("Hang", "Hangul"),
    ("Hani", "Han"),
    ("Hebr", "Hebrew"),
    ("Jpan", "Japanese"),
    ("Kore", "Korean"),
    ("Thai", "Thai"),
    ("Tibt", "Tibetan"),
    ("Armn", "Armenian"),
    ("Beng", "Bangla"),
    ("Guru", "Gurmukhi"),
    ("Gujr", "Gujarati"),
    ("Knda", "Kannada"),
    ("Mlym", "Malayalam"),
    ("Orya", "Odia"),
    ("Sinh", "Sinhala"),
    ("Taml", "Tamil"),
    ("Telu", "Telugu"),
    ("Khmr", "Khmer"),
    ("Laoo", "Lao"),
    ("Mymr", "Myanmar"),
    ("Thaa", "Thaana"),
    ("Adlm", "Adlam"),
    ("Bali", "Balinese"),
    ("Bamu", "Bamum"),
    ("Bass", "Bassa Vah"),
    ("Batk", "Batak"),
    ("Brai", "Braille"),
    ("Bugi", "Buginese"),
    ("Buhd", "Buhid"),
    ("Cakm", "Chakma"),
    ("Cans", "Unified Canadian Aboriginal Syllabics"),
    ("Cher", "Cherokee"),
    ("Cham", "Cham"),
    ("Copt", "Coptic"),
    ("Cprt", "Cypriot"),
    ("Dsrt", "Deseret"),
    ("Egyp", "Egyptian hieroglyphs"),
    ("Elba", "Elbasan"),
    ("Elym", "Elymaic"),
    ("Glag", "Glagolitic"),
    ("Goth", "Gothic"),
    ("Gran", "Grantha"),
    ("Hano", "Hanunoo"),
    ("Hatr", "Hatran"),
    ("Hung", "Old Hungarian"),
    ("Ital", "Old Italic"),
    ("Java", "Javanese"),
    ("Kali", "Kayah Li"),
    ("Khar", "Kharoshthi"),
    ("Khoj", "Khojki"),
    ("Lana", "Lanna"),
    ("Lepc", "Lepcha"),
    ("Limb", "Limbu"),
    ("Lina", "Linear A"),
    ("Linb", "Linear B"),
    ("Lisu", "Fraser"),
    ("Lyci", "Lycian"),
    ("Lydi", "Lydian"),
    ("Mahj", "Mahajani"),
    ("Maka", "Makasar"),
    ("Mand", "Mandaean"),
    ("Mani", "Manichaean"),
    ("Marc", "Marchen"),
    ("Medf", "Medefaidrin"),
    ("Mend", "Mende"),
    ("Merc", "Meroitic Cursive"),
    ("Mero", "Meroitic"),
    ("Modi", "Modi"),
    ("Mong", "Mongolian"),
    ("Mroo", "Mro"),
    ("Mtei", "Meitei Mayek"),
    ("Mult", "Multani"),
    ("Narb", "Old North Arabian"),
    ("Nbat", "Nabataean"),
    ("Newa", "Newa"),
    ("Nkoo", "N’Ko"),
    ("Ogam", "Ogham"),
    ("Olck", "Ol Chiki"),
    ("Orkh", "Orkhon"),
    ("Osma", "Osmanya"),
    ("Ougr", "Old Uyghur"),
    ("Palm", "Palmyrene"),
    ("Pauc", "Pau Cin Hau"),
    ("Perm", "Old Permic"),
    ("Phag", "Phags-pa"),
    ("Phlp", "Psalter Pahlavi"),
    ("Phnx", "Phoenician"),
    ("Plrd", "Pollard Phonetic"),
    ("Prti", "Inscriptional Parthian"),
    ("Ranj", "Ranj"),
    ("Runr", "Runic"),
    ("Samr", "Samaritan"),
    ("Sarb", "Old South Arabian"),
    ("Saur", "Sourashtra"),
    ("Sgnw", "SignWriting"),
    ("Shaw", "Shavian"),
    ("Shrd", "Sharada"),
    ("Sind", "Khudawadi"),
    ("Sogd", "Sogdian"),
    ("Sora", "Sora Sompeng"),
    ("Soyo", "Soyombo"),
    ("Sund", "Sundanese"),
    ("Sylo", "Syloti Nagri"),
    ("Syrc", "Syriac"),
    ("Tagb", "Tagbanwa"),
    ("Tagr", "Tagr"),
    ("Tale", "Tai Le"),
    ("Talu", "New Tai Lue"),
    ("Tang", "Tangut"),
    ("Tavt", "Tai Viet"),
    ("Tfng", "Tifinagh"),
    ("Tglg", "Tagalog"),
    ("Tirh", "Tirhuta"),
    ("Tnsa", "Tangsa"),
    ("Toto", "Toto"),
    ("Ugar", "Ugaritic"),
    ("Vaii", "Vai"),
    ("Visp", "Visible Speech"),
    ("Vith", "Vithkuqi"),
    ("Wara", "Varang Kshiti"),
    ("Wcho", "Wancho"),
    ("Xpeo", "Old Persian"),
    ("Xsux", "Sumero-Akkadian Cuneiform"),
    ("Yiii", "Yi"),
    ("Zanb", "Zanabazar Square"),
    ("Zinh", "Inherited"),
    ("Zmth", "Mathematical Notation"),
    ("Zsye", "Emoji"),
    ("Zyyy", "Common"),
    ("Zzzz", "Unknown Script"),
];

const SAMPLE_FALLBACK: &str = "Dates, numbers, currency and measurements.";

/// (tag, date template, grouping separator, decimal separator) for the
/// Formats preview. Templates use {Y}, {M}, {D} and {Y+543} for the
/// Buddhist year th-TH uses. Values were captured from the same ICU
/// defaults Svelte's `toLocaleDateString` / `toLocaleString` calls use
/// (default options, 1234.56) for 2026-12-19; locales whose digits are not
/// Latin (ar, fa, ne, my, dz, sa, ks) are left out and fall back to the
/// en-US pattern below, as Intl's root does for unknown tags.
type SamplePattern = (&'static str, &'static str, Option<char>, char);
const SAMPLE_EN_US: SamplePattern = ("en-us", "{M}/{D}/{Y}", Some(','), '.');

const SAMPLE_PATTERNS: &[SamplePattern] = &[
    ("en-us", "{M}/{D}/{Y}", Some(','), '.'), // "12/19/2026" | "1,234.56"
    ("en-gb", "{D}/{M}/{Y}", Some(','), '.'), // "19/12/2026" | "1,234.56"
    ("en-au", "{D}/{M}/{Y}", Some(','), '.'), // "19/12/2026" | "1,234.56"
    ("en-ca", "{Y}-{M}-{D}", Some(','), '.'), // "2026-12-19" | "1,234.56"
    ("en-nz", "{D}/{M}/{Y}", Some(','), '.'), // "19/12/2026" | "1,234.56"
    ("en-ie", "{D}/{M}/{Y}", Some(','), '.'), // "19/12/2026" | "1,234.56"
    ("en-in", "{D}/{M}/{Y}", Some(','), '.'), // "19/12/2026" | "1,234.56"
    ("en-za", "{Y}/{M}/{D}", Some('\u{a0}'), ','), // "2026/12/19" | "1 234,56"
    ("en-sg", "{D}/{M}/{Y}", Some(','), '.'), // "19/12/2026" | "1,234.56"
    ("en-ph", "{M}/{D}/{Y}", Some(','), '.'), // "12/19/2026" | "1,234.56"
    ("de-de", "{D}.{M}.{Y}", Some('.'), ','), // "19.12.2026" | "1.234,56"
    ("de-at", "{D}.{M}.{Y}", Some('\u{a0}'), ','), // "19.12.2026" | "1 234,56"
    ("de-ch", "{D}.{M}.{Y}", Some('\''), '.'), // "19.12.2026" | "1'234.56"
    ("fr-fr", "{D}/{M}/{Y}", Some('\u{202f}'), ','), // "19/12/2026" | "1 234,56"
    ("fr-ca", "{Y}-{M}-{D}", Some('\u{a0}'), ','), // "2026-12-19" | "1 234,56"
    ("fr-be", "{D}/{M}/{Y}", Some('\u{202f}'), ','), // "19/12/2026" | "1 234,56"
    ("es-es", "{D}/{M}/{Y}", None, ','),      // "19/12/2026" | "1234,56"
    ("es-mx", "{D}/{M}/{Y}", Some(','), '.'), // "19/12/2026" | "1,234.56"
    ("es-ar", "{D}/{M}/{Y}", Some('.'), ','), // "19/12/2026" | "1.234,56"
    ("es-cl", "{D}-{M}-{Y}", Some('.'), ','), // "19-12-2026" | "1.234,56"
    ("pt-pt", "{D}/{M}/{Y}", None, ','),      // "19/12/2026" | "1234,56"
    ("pt-br", "{D}/{M}/{Y}", Some('.'), ','), // "19/12/2026" | "1.234,56"
    ("it-it", "{D}/{M}/{Y}", None, ','),      // "19/12/2026" | "1234,56"
    ("it-ch", "{D}/{M}/{Y}", None, '.'),      // "19/12/2026" | "1234.56"
    ("nl-nl", "{D}-{M}-{Y}", Some('.'), ','), // "19-12-2026" | "1.234,56"
    ("nl-be", "{D}/{M}/{Y}", Some('.'), ','), // "19/12/2026" | "1.234,56"
    ("sv-se", "{Y}-{M}-{D}", Some('\u{a0}'), ','), // "2026-12-19" | "1 234,56"
    ("sv-fi", "{D}.{M}.{Y}", Some('\u{a0}'), ','), // "19.12.2026" | "1 234,56"
    ("da-dk", "{D}.{M}.{Y}", Some('.'), ','), // "19.12.2026" | "1.234,56"
    ("nb-no", "{D}.{M}.{Y}", Some('\u{a0}'), ','), // "19.12.2026" | "1 234,56"
    ("nn-no", "{D}.{M}.{Y}", Some('\u{a0}'), ','), // "19.12.2026" | "1 234,56"
    ("fi-fi", "{D}.{M}.{Y}", Some('\u{a0}'), ','), // "19.12.2026" | "1 234,56"
    ("ru-ru", "{D}.{M}.{Y}", Some('\u{a0}'), ','), // "19.12.2026" | "1 234,56"
    ("uk-ua", "{D}.{M}.{Y}", Some('\u{a0}'), ','), // "19.12.2026" | "1 234,56"
    ("be-by", "{D}.{M}.{Y}", None, ','),      // "19.12.2026" | "1234,56"
    ("pl-pl", "{D}.{M}.{Y}", None, ','),      // "19.12.2026" | "1234,56"
    ("cs-cz", "{D}. {M}. {Y}", Some('\u{a0}'), ','), // "19. 12. 2026" | "1 234,56"
    ("sk-sk", "{D}. {M}. {Y}", Some('\u{a0}'), ','), // "19. 12. 2026" | "1 234,56"
    ("hu-hu", "{Y}. {M}. {D}.", None, ','),   // "2026. 12. 19." | "1234,56"
    ("ro-ro", "{D}.{M}.{Y}", Some('.'), ','), // "19.12.2026" | "1.234,56"
    ("bg-bg", "{D}.{M}.{Y} г.", None, ','),   // "19.12.2026 г." | "1234,56"
    ("hr-hr", "{D}. {M}. {Y}.", Some('.'), ','), // "19. 12. 2026." | "1.234,56"
    ("sr-rs", "{D}. {M}. {Y}.", Some('.'), ','), // "19. 12. 2026." | "1.234,56"
    ("sl-si", "{D}. {M}. {Y}", None, ','),    // "19. 12. 2026" | "1234,56"
    ("et-ee", "{D}.{M}.{Y}", None, ','),      // "19.12.2026" | "1234,56"
    ("lv-lv", "{D}.{M}.{Y}.", None, ','),     // "19.12.2026." | "1234,56"
    ("lt-lt", "{Y}-{M}-{D}", Some('\u{a0}'), ','), // "2026-12-19" | "1 234,56"
    ("el-gr", "{D}/{M}/{Y}", Some('.'), ','), // "19/12/2026" | "1.234,56"
    ("tr-tr", "{D}.{M}.{Y}", Some('.'), ','), // "19.12.2026" | "1.234,56"
    ("he-il", "{D}.{M}.{Y}", Some(','), '.'), // "19.12.2026" | "1,234.56"
    ("hi-in", "{D}/{M}/{Y}", Some(','), '.'), // "19/12/2026" | "1,234.56"
    ("zh-cn", "{Y}/{M}/{D}", Some(','), '.'), // "2026/12/19" | "1,234.56"
    ("zh-tw", "{Y}/{M}/{D}", Some(','), '.'), // "2026/12/19" | "1,234.56"
    ("zh-hk", "{D}/{M}/{Y}", Some(','), '.'), // "19/12/2026" | "1,234.56"
    ("ja-jp", "{Y}/{M}/{D}", Some(','), '.'), // "2026/12/19" | "1,234.56"
    ("ko-kr", "{Y}. {M}. {D}.", Some(','), '.'), // "2026. 12. 19." | "1,234.56"
    ("th-th", "{D}/{M}/{Y+543}", Some(','), '.'), // "19/12/2569" | "1,234.56"
    ("vi-vn", "{D}/{M}/{Y}", Some('.'), ','), // "19/12/2026" | "1.234,56"
    ("id-id", "{D}/{M}/{Y}", Some('.'), ','), // "19/12/2026" | "1.234,56"
    ("ms-my", "{D}/{M}/{Y}", Some(','), '.'), // "19/12/2026" | "1,234.56"
    ("fil-ph", "{M}/{D}/{Y}", Some(','), '.'), // "12/19/2026" | "1,234.56"
    ("ca-es", "{D}/{M}/{Y}", Some('.'), ','), // "19/12/2026" | "1.234,56"
    ("eu-es", "{Y}/{M}/{D}", Some('.'), ','), // "2026/12/19" | "1.234,56"
    ("gl-es", "{D}/{M}/{Y}", Some('.'), ','), // "19/12/2026" | "1.234,56"
    ("cy-gb", "{D}/{M}/{Y}", Some(','), '.'), // "19/12/2026" | "1,234.56"
    ("ga-ie", "{D}/{M}/{Y}", Some(','), '.'), // "19/12/2026" | "1,234.56"
    ("gd-gb", "{D}/{M}/{Y}", Some(','), '.'), // "19/12/2026" | "1,234.56"
    ("af-za", "{Y}-{M}-{D}", Some('\u{a0}'), ','), // "2026-12-19" | "1 234,56"
    ("sq-al", "{D}.{M}.{Y}", None, ','),      // "19.12.2026" | "1234,56"
    ("mk-mk", "{D}.{M}.{Y} г.", Some('.'), ','), // "19.12.2026 г." | "1.234,56"
    ("bs-ba", "{D}. {M}. {Y}.", Some('.'), ','), // "19. 12. 2026." | "1.234,56"
    ("az-az", "{D}.{M}.{Y}", Some('.'), ','), // "19.12.2026" | "1.234,56"
    ("ka-ge", "{D}.{M}.{Y}", None, ','),      // "19.12.2026" | "1234,56"
    ("hy-am", "{D}.{M}.{Y}", None, ','),      // "19.12.2026" | "1234,56"
    ("kk-kz", "{D}.{M}.{Y}", Some('\u{a0}'), ','), // "19.12.2026" | "1 234,56"
    ("ky-kg", "{Y}-{D}-{M}", Some('\u{a0}'), ','), // "2026-19-12" | "1 234,56"
    ("uz-uz", "{D}/{M}/{Y}", Some('\u{a0}'), ','), // "19/12/2026" | "1 234,56"
    ("tg-tj", "{D}.{M}.{Y}", Some('\u{a0}'), ','), // "19.12.2026" | "1 234,56"
    ("tk-tm", "{D}.{M}.{Y}", Some('\u{a0}'), ','), // "19.12.2026" | "1 234,56"
    ("mn-mn", "{Y}.{M}.{D}", Some(','), '.'), // "2026.12.19" | "1,234.56"
    ("si-lk", "{Y}-{M}-{D}", Some(','), '.'), // "2026-12-19" | "1,234.56"
    ("km-kh", "{D}/{M}/{Y}", Some(','), '.'), // "19/12/2026" | "1,234.56"
    ("lo-la", "{D}/{M}/{Y}", Some('.'), ','), // "19/12/2026" | "1.234,56"
    ("am-et", "{D}/{M}/{Y}", Some(','), '.'), // "19/12/2026" | "1,234.56"
    ("ti-er", "{M}/{D}/{Y}", Some(','), '.'), // "12/19/2026" | "1,234.56"
    ("so-so", "{M}/{D}/{Y}", Some(','), '.'), // "12/19/2026" | "1,234.56"
    ("sw-ke", "{D}/{M}/{Y}", Some(','), '.'), // "19/12/2026" | "1,234.56"
    ("is-is", "{D}.{M}.{Y}", Some('.'), ','), // "19.12.2026" | "1.234,56"
    ("mt-mt", "{M}/{D}/{Y}", Some(','), '.'), // "12/19/2026" | "1,234.56"
    ("lb-lu", "{D}.{M}.{Y}", Some('.'), ','), // "19.12.2026" | "1.234,56"
    ("ast-es", "{D}/{M}/{Y}", Some('.'), ','), // "19/12/2026" | "1.234,56"
    ("oc-fr", "{D}/{M}/{Y}", Some('\u{a0}'), ','), // "19/12/2026" | "1 234,56"
    ("wa-be", "{M}/{D}/{Y}", Some(','), '.'), // "12/19/2026" | "1,234.56"
    ("fy-nl", "{D}-{M}-{Y}", Some('.'), ','), // "19-12-2026" | "1.234,56"
    ("fo-fo", "{D}.{M}.{Y}", Some('.'), ','), // "19.12.2026" | "1.234,56"
    ("kl-gl", "{Y}-{M}-{D}", Some('.'), ','), // "2026-12-19" | "1.234,56"
    ("mi-nz", "{D}-{M}-{Y}", Some(','), '.'), // "19-12-2026" | "1,234.56"
    ("haw-us", "{D}/{M}/{Y}", Some(','), '.'), // "19/12/2026" | "1,234.56"
    ("sm-ws", "{M}/{D}/{Y}", Some(','), '.'), // "12/19/2026" | "1,234.56"
    ("to-to", "{D}/{M}/{Y}", Some(','), '.'), // "19/12/2026" | "1,234.56"
    ("chr-us", "{M}/{D}/{Y}", Some(','), '.'), // "12/19/2026" | "1,234.56"
    ("ii-cn", "{Y}-{M}-{D}", Some(','), '.'), // "2026-12-19" | "1,234.56"
    ("ug-cn", "{Y}-{D}-{M}", Some(','), '.'), // "2026-19-12" | "1,234.56"
    ("bo-cn", "{Y}-{M}-{D}", Some(','), '.'), // "2026-12-19" | "1,234.56"
];

/// Svelte's preview: `new Date().toLocaleDateString(tag)` and
/// `(1234.56).toLocaleString(tag)` with default options for
/// `tag = region.split(".")[0]` with "_" turned into "-", falling back to
/// SAMPLE_FALLBACK when Intl rejects the tag (including "C"). Intl accepts
/// "POSIX" and formats it like en-US, so that case keeps the en-US pattern.
fn format_sample_preview(region: &str, year: i32, month: u32, day: u32) -> String {
    if region.is_empty() {
        return SAMPLE_FALLBACK.into();
    }
    let base = region.split('.').next().unwrap_or(region);
    if base.is_empty() || base.contains('@') || base == "C" {
        return SAMPLE_FALLBACK.into();
    }
    let render = |pattern: &SamplePattern| {
        let date = pattern
            .1
            .replace("{Y+543}", &(year + 543).to_string())
            .replace("{Y}", &year.to_string())
            .replace("{M}", &month.to_string())
            .replace("{D}", &day.to_string());
        let int_part = match pattern.2 {
            Some(group) => format!("1{group}234"),
            None => "1234".to_string(),
        };
        format!("{date} · {int_part}{}56", pattern.3)
    };
    if base == "POSIX" {
        return render(&SAMPLE_EN_US);
    }
    let Some(tag) = normalized_preview_tag(base) else {
        return SAMPLE_FALLBACK.into();
    };
    let pattern = SAMPLE_PATTERNS
        .iter()
        .find(|(name, _, _, _)| *name == tag)
        .unwrap_or(&SAMPLE_EN_US);
    render(pattern)
}

/// Lowercase hyphenated form of a structurally valid tag ("de_DE" ->
/// "de-de"), or None when Intl would reject it.
fn normalized_preview_tag(base: &str) -> Option<String> {
    let mut parts = base.split('_');
    let lang = parts.next()?;
    if lang.len() < 2 || lang.len() > 3 || !lang.chars().all(|c| c.is_ascii_alphabetic()) {
        return None;
    }
    let mut tag = vec![lang.to_ascii_lowercase()];
    let mut seen_script = false;
    let mut seen_region = false;
    for part in parts {
        let alpha = part.chars().all(|c| c.is_ascii_alphabetic());
        if part.len() == 4 && alpha && !seen_script && !seen_region {
            let mut title = part.to_ascii_lowercase();
            title.replace_range(..1, &part[..1].to_ascii_uppercase());
            tag.push(title.to_ascii_lowercase());
            seen_script = true;
        } else if (part.len() == 2 && alpha
            || part.len() == 3 && part.chars().all(|c| c.is_ascii_digit()))
            && !seen_region
        {
            tag.push(part.to_ascii_lowercase());
            seen_region = true;
        } else {
            return None;
        }
    }
    Some(tag.join("-"))
}

fn sample_formats(region: &str) -> String {
    let today = run("date", &["+%Y-%m-%d"]).unwrap_or_default();
    let mut parts = today.trim().split('-');
    let parsed = (
        parts.next().and_then(|s| s.parse::<i32>().ok()),
        parts.next().and_then(|s| s.parse::<u32>().ok()),
        parts.next().and_then(|s| s.parse::<u32>().ok()),
    );
    match parsed {
        (Some(year), Some(month), Some(day)) => format_sample_preview(region, year, month, day),
        _ => SAMPLE_FALLBACK.into(),
    }
}

// ------------------------------------------------------------------------ a11y

fn a11y() -> Page {
    let mut p = page(
        "a11y",
        "System",
        "Accessibility",
        "Make BOS easier to see, hear and use.",
    );
    let prefs = desktop_prefs();
    let zoom = hypr_option("cursor:zoom_factor").unwrap_or(1.0);
    let orca_installed = which("orca");
    let orca_running = Command::new("pgrep")
        .args(["-x", "orca"])
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false);
    let kmag = which("kmag");
    let mut seeing = vec![toggle(
        "zoom",
        "Zoom",
        "Enlarges everything around the pointer.",
        zoom > 1.0,
    )];
    if zoom > 1.0 {
        seeing.push(Row {
            kind: "slider".into(),
            id: "zoom-level".into(),
            label: "Zoom level".into(),
            value: format!("{}%", (zoom * 100.0).round() as i64),
            amount: zoom,
            min: 1.25,
            max: 8.0,
            ..Row::default()
        });
    }
    seeing.push(Row {
        kind: "seg".into(),
        id: "text-size".into(),
        label: "Text size".into(),
        options: vec!["Default".into(), "Large".into(), "Larger".into()],
        selected: match prefs.text_size {
            16 => 1,
            18 => 2,
            _ => 0,
        },
        ..Row::default()
    });
    seeing.push(Row {
        kind: "seg".into(),
        id: "cursor-size".into(),
        label: "Cursor size".into(),
        options: vec!["Default".into(), "Large".into(), "Larger".into()],
        selected: match prefs.cursor_size {
            32 => 1,
            48 => 2,
            _ => 0,
        },
        ..Row::default()
    });
    seeing.push(toggle(
        "stronger-borders",
        "Stronger window borders",
        "",
        prefs.stronger_borders,
    ));
    p = p.rows("Seeing", seeing);
    p = p.rows(
        "Motion",
        vec![toggle(
            "reduce-motion",
            "Reduce motion",
            "Turns off window and workspace animations.",
            prefs.reduce_motion,
        )],
    );
    p = p.rows(
        "Hearing and reading",
        vec![toggle(
            "orca",
            "Read the screen aloud",
            if orca_installed {
                "Uses the Orca screen reader."
            } else {
                "Uses the Orca screen reader. Installs it the first time, which needs your password."
            },
            orca_running,
        )],
    );
    if kmag {
        p = p.rows(
            "Other tools",
            vec![Row {
                kind: "line".into(),
                id: "kmag".into(),
                label: "Open the magnifier".into(),
                hint: "A movable lens that follows the pointer.".into(),
                action: "Open".into(),
                ..Row::default()
            }],
        );
    } else {
        p = p.rows(
            "Other tools",
            vec![Row {
                kind: "line".into(),
                id: "kmag-install".into(),
                label: "Magnifier window".into(),
                hint: "KMag shows a zoomed copy of part of the screen in its own window.".into(),
                action: "Install".into(),
                ..Row::default()
            }],
        );
    }
    p
}

/// The zoom level the user last chose, so turning Zoom off and on again
/// returns to it instead of jumping to a fixed 2x.
fn last_zoom() -> &'static Mutex<f64> {
    static LAST: OnceLock<Mutex<f64>> = OnceLock::new();
    LAST.get_or_init(|| Mutex::new(2.0))
}

fn set_zoom(factor: f64) -> Result<(), String> {
    let factor = factor.clamp(1.0, 8.0);
    let eval = format!("hl.config({{ cursor = {{ zoom_factor = {factor:.2} }} }})");
    let out = Command::new("hyprctl")
        .args(["eval", &eval])
        .output()
        .map_err(|error| error.to_string())?;
    let text = format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    if out.status.success() && text.to_ascii_lowercase().contains("ok") {
        Ok(())
    } else {
        Err(text.trim().to_string())
    }
}

type DesktopPrefs = crate::prefs::Preferences;

fn desktop_prefs() -> DesktopPrefs {
    crate::prefs::load()
}

fn hypr_option(name: &str) -> Option<f32> {
    let out = run("hyprctl", &["getoption", name])?;
    for line in out.lines() {
        if let Some(v) = line.trim().strip_prefix("float:") {
            return v.trim().parse().ok();
        }
        if let Some(v) = line.trim().strip_prefix("int:") {
            return v.trim().parse().ok();
        }
    }
    None
}

// ----------------------------------------------------------------------- users

#[derive(Debug, Clone, PartialEq, Eq)]
struct AccountInfo {
    username: String,
    full_name: String,
    admin: bool,
}

fn current_user() -> String {
    ["USER", "LOGNAME"]
        .iter()
        .find_map(|key| {
            std::env::var(key)
                .ok()
                .filter(|value| !value.trim().is_empty())
        })
        .unwrap_or_default()
}

/// Members of the groups that grant sudo (`wheel` on Arch, `sudo` on Debian),
/// matching src/src/commands/users.rs `admin_members`.
fn admin_members(group_text: &str) -> Vec<String> {
    group_text
        .lines()
        .filter_map(|line| {
            let fields: Vec<&str> = line.split(':').collect();
            if fields.len() < 4 || !matches!(fields[0], "wheel" | "sudo") {
                return None;
            }
            Some(
                fields[3]
                    .split(',')
                    .filter(|member| !member.is_empty())
                    .map(str::to_string)
                    .collect::<Vec<_>>(),
            )
        })
        .flatten()
        .collect()
}

/// A shell a person can actually log in with, matching users.rs
/// `is_login_shell`.
fn is_login_shell(shell: &str) -> bool {
    let shell = shell.trim();
    !shell.is_empty()
        && !shell.ends_with("nologin")
        && !shell.ends_with("/false")
        && shell != "/bin/sync"
}

/// A home directory rather than a service path, matching users.rs
/// `has_real_home`.
fn has_real_home(home: &str) -> bool {
    let home = home.trim();
    if home.is_empty() {
        return false;
    }
    if home == "/" || home == "/nonexistent" || home.starts_with("/nonexistent/") {
        return false;
    }
    !["/run", "/var", "/usr", "/proc", "/sys", "/dev"]
        .iter()
        .any(|root| home == *root || home.starts_with(&format!("{root}/")))
}

/// Human accounts are decided by shell and home, not only a UID window:
/// BOS's live user is UID 60001 (BSET-99), above the old 1000..60000 filter.
/// A UID floor still keeps system accounts out alongside the shell and home
/// checks, and `nobody` (65534) never counts as a person. Mirrors users.rs
/// `is_human_account`.
fn is_human_account(uid: u32, shell: &str, home: &str) -> bool {
    uid != 0 && (1000..65534).contains(&uid) && is_login_shell(shell) && has_real_home(home)
}

/// Mirrors src/src/commands/users.rs `list_accounts_from`: preserve passwd
/// order, keep only login accounts, and always include the current account
/// even when a UID, shell or home rule would drop it.
fn list_accounts_from(passwd: &str, group: &str, current: &str) -> Vec<AccountInfo> {
    let admins = admin_members(group);
    let mut accounts: Vec<AccountInfo> = passwd
        .lines()
        .filter_map(|line| {
            let fields: Vec<&str> = line.split(':').collect();
            if fields.len() < 7 {
                return None;
            }
            let uid: u32 = fields[2].parse().ok()?;
            let username = fields[0];
            if username != current && !is_human_account(uid, fields[6], fields[5]) {
                return None;
            }
            Some(AccountInfo {
                username: username.to_string(),
                full_name: fields[4].split(',').next().unwrap_or("").to_string(),
                admin: admins.iter().any(|admin| admin == username),
            })
        })
        .collect();
    if !current.is_empty() && !accounts.iter().any(|a| a.username == current) {
        accounts.push(AccountInfo {
            username: current.to_string(),
            full_name: String::new(),
            admin: admins.iter().any(|admin| admin == current),
        });
    }
    accounts
}

fn users_from(passwd: &str, group: &str, current: &str) -> Page {
    let mut p = page(
        "users",
        "System",
        "Users",
        "People who can log in to this computer.",
    );
    let accounts = list_accounts_from(passwd, group, current);
    let mut rows = Vec::with_capacity(accounts.len() + 1);
    for account in accounts {
        let mut parts = vec![if account.admin {
            "Administrator"
        } else {
            "Standard account"
        }
        .to_string()];
        if !account.full_name.is_empty() && account.full_name != account.username {
            parts.push(account.username.clone());
        }
        if account.username == current {
            parts.push("you".into());
        }
        let label = if account.full_name.is_empty() {
            account.username.clone()
        } else {
            account.full_name.clone()
        };
        let shown = if account.full_name.is_empty() {
            &account.username
        } else {
            &account.full_name
        };
        rows.push(Row {
            kind: "user".into(),
            id: format!("user:{}", account.username),
            label,
            hint: parts.join(" · "),
            detail: account.username.clone(),
            action: "Change password".into(),
            tag: if account.username == current {
                "".into()
            } else {
                "Remove".into()
            },
            avatar: shown
                .chars()
                .next()
                .map(|c| c.to_uppercase().to_string())
                .unwrap_or_default(),
            ..Row::default()
        });
    }
    let mut add = row("user-add", "Add a person");
    add.id = "add-user".into();
    add.action = "Add a person".into();
    add.icon = crate::icons::commands("plus").into();
    rows.push(add);
    p = p.push(Block {
        kind: "usercard".into(),
        rows,
        ..Block::default()
    });
    p
}

fn users() -> Page {
    let current = current_user();
    let passwd = std::fs::read_to_string("/etc/passwd").unwrap_or_default();
    let group = std::fs::read_to_string("/etc/group").unwrap_or_default();
    users_from(&passwd, &group, &current)
}

fn users_action(id: &str, action: &str) -> Result<(), String> {
    if let Some(name) = id.strip_prefix("user:") {
        if let Some(password) = action.strip_prefix("password:") {
            return crate::users::change_password(name, password);
        }
        if action == "remove" {
            return crate::users::remove(name);
        }
    }
    if id == "add-user" {
        if let Some(form) = action.strip_prefix("add:") {
            let (username, rest) = form.split_once('\n').ok_or("Missing username")?;
            let (full_name, password) = rest.split_once('\n').ok_or("Missing password")?;
            return crate::users::add(username, full_name, password);
        }
    }
    Ok(())
}

// --------------------------------------------------------------------- startup

fn is_system_startup(command: &str) -> bool {
    const CORE: [&str; 5] = [
        "breadbar",
        "hypridle",
        "bos-netcheck",
        "breadhelp --autostart",
        "bash -c 'command -v bos-first-boot >/dev/null && exec bos-first-boot'",
    ];
    const BUSES: [&str; 9] = [
        "breadpaper",
        "breadshot",
        "breadlock",
        "breadbox",
        "breadhelp",
        "breadpad",
        "breadclip",
        "breadsearch",
        "bread",
    ];
    CORE.contains(&command)
        || BUSES.iter().any(|bus| {
            command == format!("bash -c 'command -v {bus} >/dev/null && exec {bus} listen'")
        })
        || command == "hyprsunset"
        || (command.starts_with("hyprsunset ") && !command.contains(';'))
}

fn startup_form() -> &'static Mutex<Option<&'static str>> {
    static FORM: OnceLock<Mutex<Option<&'static str>>> = OnceLock::new();
    FORM.get_or_init(|| Mutex::new(None))
}

/// Desktop services stay locked until the user confirms the risk once.
fn startup_unlocked_cell() -> &'static Mutex<bool> {
    static UNLOCKED: OnceLock<Mutex<bool>> = OnceLock::new();
    UNLOCKED.get_or_init(|| Mutex::new(false))
}

fn startup_unlocked() -> bool {
    *startup_unlocked_cell().lock().unwrap()
}

fn autostart_json_path() -> PathBuf {
    config_dir().join("hypr/autostart.json")
}

#[derive(Clone)]
struct AutostartRow {
    command: String,
    label: String,
    enabled: bool,
}

/// The same hypr/autostart.json the shipping page edits.
fn autostart_rows() -> Vec<AutostartRow> {
    let text = std::fs::read_to_string(autostart_json_path()).unwrap_or_default();
    parse_autostart(&text)
}

fn parse_autostart(text: &str) -> Vec<AutostartRow> {
    let value: serde_json::Value = text.parse().unwrap_or(serde_json::Value::Null);
    value
        .get("extra")
        .and_then(|extra| extra.as_array())
        .map(|rows| {
            rows.iter()
                .map(|row| AutostartRow {
                    command: row
                        .get("command")
                        .and_then(|v| v.as_str())
                        .unwrap_or_default()
                        .into(),
                    label: row
                        .get("label")
                        .and_then(|v| v.as_str())
                        .unwrap_or_default()
                        .into(),
                    enabled: row
                        .get("enabled")
                        .and_then(|v| v.as_bool())
                        .unwrap_or(false),
                })
                .collect()
        })
        .unwrap_or_default()
}

fn save_autostart_rows(rows: &[AutostartRow]) -> Result<(), String> {
    crate::config::atomic_write(&autostart_json_path(), &autostart_body(rows)?)
        .map_err(|error| error.to_string())
}

fn autostart_body(rows: &[AutostartRow]) -> Result<String, String> {
    let extra: Vec<serde_json::Value> = rows
        .iter()
        .map(|row| {
            serde_json::json!({
                "command": row.command,
                "label": row.label,
                "enabled": row.enabled,
            })
        })
        .collect();
    serde_json::to_string_pretty(&serde_json::json!({ "extra": extra }))
        .map_err(|error| error.to_string())
}

/// "gtk-launch org.gnome.Nautilus.desktop" -> "org.gnome.Nautilus";
/// a path -> its file name.
fn startup_app_name(command: &str) -> String {
    let mut words = command.split_whitespace();
    let first = words.next().unwrap_or("");
    let target = if first == "gtk-launch" {
        words.next().unwrap_or("")
    } else {
        first
    };
    let name = target
        .trim_end_matches(".desktop")
        .rsplit('/')
        .next()
        .unwrap_or("");
    if name.is_empty() {
        "Command".into()
    } else {
        name.into()
    }
}

fn startup_add(command: &str) -> Result<(), String> {
    let command = command.trim();
    if command.is_empty() || command.contains(['\n', '\r']) {
        return Err("enter a command".into());
    }
    let mut rows = autostart_rows();
    rows.push(AutostartRow {
        label: startup_app_name(command),
        command: command.into(),
        enabled: true,
    });
    save_autostart_rows(&rows)
}

fn apply_startup_icon(row: &mut Row, icons: &crate::startup::IconResolver, command: &str) {
    row.icon = crate::icons::commands(crate::startup::FALLBACK_GLYPH).into();
    if let Some(path) = icons.resolve_command(command) {
        row.image_path = path.to_string_lossy().into_owned();
    }
}

/// Builds the Startup page from autostart rows with the Svelte layout.
/// Anchors: frontend/src/lib/views/Autostart.svelte:61-96.
fn build_startup(
    rows: &[AutostartRow],
    open: bool,
    unlocked: bool,
    icons: &crate::startup::IconResolver,
) -> Page {
    let mut p = page(
        "startup",
        "Apps",
        "Startup",
        "Apps that open when you log in.",
    );
    let mut yours = group("Your apps");
    // Autostart.svelte:62-70: each non-system entry is a ui-item with label,
    // sublabel, Edit and Switch; the row's icon tile is populated below.
    for (index, entry) in rows.iter().enumerate() {
        if is_system_startup(&entry.command) {
            continue;
        }
        let label = if entry.label.is_empty() {
            startup_app_name(&entry.command)
        } else {
            entry.label.clone()
        };
        let mut row = Row {
            kind: "item".into(),
            id: format!("startup-json:{index}"),
            label,
            hint: if entry.enabled {
                "Opens at login".into()
            } else {
                "Off".into()
            },
            action: "Edit".into(),
            tag: "toggle".into(),
            checked: entry.enabled,
            ..Row::default()
        };
        apply_startup_icon(&mut row, icons, &entry.command);
        yours.rows.push(row);
    }
    // Autostart.svelte:71: p.empty when no user entries are present.
    if !rows.iter().any(|entry| !is_system_startup(&entry.command)) {
        yours.rows.push(Row {
            kind: "empty-note".into(),
            id: "startup-empty".into(),
            label: "Nothing opens at login yet.".into(),
            no_separator: true,
            ..Row::default()
        });
    }
    // Autostart.svelte:72-75: .foot holds Add an app (+ icon) then Add a
    // command side by side after the list, before the card ends.
    yours.rows.push(Row {
        kind: "foot".into(),
        id: "startup-add-app".into(),
        label: "Add an app".into(),
        value: "Add a command".into(),
        tag: "startup-add-command".into(),
        icon: crate::icons::commands("plus").into(),
        no_separator: true,
        ..Row::default()
    });
    p = p.push(yours);

    // Autostart.svelte:78-96: Desktop services card with a collapsed
    // <details> summary, note, system rows and (when locked) Change these…
    let system: Vec<(usize, &AutostartRow)> = rows
        .iter()
        .enumerate()
        .filter(|(_, entry)| is_system_startup(&entry.command))
        .collect();
    let mut services = group("Desktop services");
    services.rows.push(Row {
        kind: "disclosure".into(),
        id: "startup-services".into(),
        label: format!("Started by BOS ({})", system.len()),
        action: if open { "Hide" } else { "Show" }.into(),
        ..Row::default()
    });
    if open {
        services.rows.push(Row {
            kind: "empty-note".into(),
            id: "startup-services-note".into(),
            label: "These run the bar, locking, screenshots and other parts of the desktop. Leave them on unless you are replacing one.".into(),
            no_separator: true,
            ..Row::default()
        });
        for (position, (index, entry)) in system.iter().enumerate() {
            let mut row = Row {
                kind: "item".into(),
                id: format!("startup-json:{index}"),
                label: if entry.label.is_empty() {
                    entry.command.clone()
                } else {
                    entry.label.clone()
                },
                hint: if entry.enabled {
                    "Runs at login".into()
                } else {
                    "Turned off".into()
                },
                checked: entry.enabled,
                enabled: unlocked,
                // The first system row follows the note paragraph, not an
                // earlier ui-item, so it has no divider above it.
                no_separator: position == 0,
                ..Row::default()
            };
            if unlocked {
                row.tag = "toggle".into();
            }
            apply_startup_icon(&mut row, icons, &entry.command);
            services.rows.push(row);
        }
        if !unlocked {
            services.rows.push(Row {
                kind: "footbutton".into(),
                id: "startup-unlock".into(),
                label: "Change these…".into(),
                // The inline confirmation uses `detail` as the prompt and
                // `action` as the confirm button label.
                action: "Change them".into(),
                tag: "confirm-explicit".into(),
                detail: "Turning one off can stop locking, screenshots, the wallpaper or other parts of the desktop.".into(),
                no_separator: true,
                ..Row::default()
            });
        }
    }
    p = p.push(services);

    let form = *startup_form()
        .lock()
        .unwrap_or_else(|error| error.into_inner());
    match form {
        Some("app") => {
            let apps = installed_apps();
            p = p.rows(
                "Add an app",
                vec![
                    Row {
                        kind: "choice".into(),
                        id: "startup-pick-app".into(),
                        label: "Installed apps".into(),
                        options: apps.iter().map(|(_, name)| name.clone()).collect(),
                        selected: 0,
                        ..Row::default()
                    },
                    Row {
                        kind: "input".into(),
                        id: "startup-new-app".into(),
                        label: "App id".into(),
                        hint: "Like org.gnome.Nautilus.desktop".into(),
                        action: "Add".into(),
                        ..Row::default()
                    },
                ],
            );
        }
        Some("command") => {
            p = p.rows(
                "Add a command",
                vec![Row {
                    kind: "input".into(),
                    id: "startup-new-command".into(),
                    label: "Command".into(),
                    hint: "Runs once each time you log in.".into(),
                    action: "Add".into(),
                    ..Row::default()
                }],
            );
        }
        _ => {}
    }
    p
}

fn startup() -> Page {
    let rows = autostart_rows();
    let icons = crate::startup::IconResolver::system();
    build_startup(
        &rows,
        disclosure_open("startup-services", false),
        startup_unlocked(),
        &icons,
    )
}

// --------------------------------------------------------------------- storage

/// One disk summary card, Storage.svelte:38-45: "{available} free" over
/// "{location} · {used} of {total} used", a horizontal bar under the text,
/// and the amber warning inside the card under the bar when the disk is
/// over 85% full. The hero block carries this as tag "disk" with amount =
/// percent used; value holds the warning line only past the threshold
/// (spec.slint draws the bar and warning from those fields, no ring).
fn disk_hero(location: &str, total: u64, used: u64, available: u64) -> Block {
    let pct = if total == 0 {
        0.0
    } else {
        100.0 * used as f32 / total as f32
    };
    let mut card = hero(
        &format!("{} free", size(Some(available))),
        &format!(
            "{location} · {} of {} used",
            size(Some(used)),
            size(Some(total))
        ),
    );
    card.tag = "disk".into();
    card.amount = pct;
    if pct > 85.0 {
        card.value = "Getting full. Clearing the items below can help.".into();
    }
    card
}

/// Storage.svelte:47-64 "Free up space" rows, in source order with source
/// hints. The cache review sub-list ends with the Close-an-app paragraph
/// (Storage.svelte:53); there is no App cache folder button in Svelte.
fn free_up_rows(
    sizes: [Option<u64>; 3],
    caches: &Option<Vec<(String, u64)>>,
    unused: &Option<Vec<String>>,
    selected: &[String],
    revision: u64,
) -> Vec<Row> {
    let [packages_size, cache_size, trash_size] = sizes;
    let mut free = vec![
        cleanup_row(
            "package-cache",
            "Old package downloads",
            &format!(
                "{} · BOS keeps the last 3 versions of each package.",
                size(packages_size)
            ),
            "Clean",
        ),
        Row {
            hint: format!("{} · apps rebuild these when needed.", size(cache_size)),
            ..button("app-cache", "App caches", "Review")
        },
    ];
    if let Some(caches) = caches {
        if caches.is_empty() {
            free.push(row("hint", "No app caches found."));
        }
        for (name, bytes) in caches {
            let mut cache =
                cleanup_row(&format!("cache:{name}"), name, &size(Some(*bytes)), "Clean");
            cache
                .detail
                .push_str(" Close the app first. It will rebuild its cache when needed.");
            free.push(cache);
        }
        free.push(Row {
            kind: "hint".into(),
            tag: "plain".into(),
            label: "Close an app before cleaning its cache.".into(),
            no_separator: true,
            ..Row::default()
        });
    }
    let mut trash = cleanup_row("trash", "Trash", &size(trash_size), "Empty");
    trash.enabled = trash_size != Some(0);
    free.push(trash);
    free.push(Row {
        hint: "Installed to support apps that are gone now.".into(),
        ..button("unused", "Unused packages", "Review")
    });
    if let Some(packages) = unused {
        if packages.is_empty() {
            free.push(row("hint", "Nothing unused."));
        } else {
            for package in packages {
                free.push(Row {
                    kind: "check".into(),
                    id: format!("unused:{package}"),
                    checked: selected.contains(package),
                    label: package.clone(),
                    ..Row::default()
                });
            }
            let count = selected.len();
            free.push(Row {
                enabled: count != 0,
                detail: format!("Remove these unused dependencies? {}. Only the selected packages will be removed.", selected.join(", ")),
                ..cleanup_row(&format!("unused-remove:{revision}"), "Unused dependencies", "", &format!("Remove {count} selected"))
            });
        }
    }
    free
}

/// Storage.svelte:65-72 "Where space goes": the Measure folders row (with
/// its hint) only until folders have been measured; afterwards one value
/// row per entry plus the snapshots-shared-space paragraph. The Measure
/// row never appears alongside measured entries.
fn breakdown_rows(
    entries: Option<[(&'static str, Option<u64>); 3]>,
    root_used: Option<u64>,
) -> Vec<Row> {
    match entries {
        None => vec![Row {
            hint: "Takes a moment on a full disk.".into(),
            ..button("breakdown", "Measure folders", "Measure")
        }],
        Some(entries) => {
            let mut rows: Vec<Row> = entries
                .iter()
                .map(|(label, bytes)| Row {
                    value: if *label == "System snapshots"
                        && bytes
                            .zip(root_used)
                            .is_some_and(|(bytes, used)| bytes > used)
                    {
                        "Shared with the system".into()
                    } else {
                        size(*bytes)
                    },
                    ..row("value", label)
                })
                .collect();
            rows.push(Row {
                kind: "hint".into(),
                tag: "plain".into(),
                label: "Snapshots share space with the system, so these numbers overlap. Folders only the system can read aren't counted.".into(),
                no_separator: true,
                ..Row::default()
            });
            rows
        }
    }
}

/// Storage.svelte:76: Refresh and Open your files are bare ghost buttons
/// below the cards, in one wrapping row (the actions div), not rows in a
/// card of their own. The foot row kind renders its two labels as the two
/// buttons; tag "ghost" makes both ghost style.
fn storage_actions_block() -> Block {
    Block {
        kind: "bare".into(),
        rows: vec![Row {
            kind: "foot".into(),
            id: "storage-actions".into(),
            label: "Refresh".into(),
            value: "Open your files".into(),
            tag: "ghost".into(),
            no_separator: true,
            ..Row::default()
        }],
        ..Block::default()
    }
}

fn storage() -> Page {
    let mut p = page(
        "storage",
        "System",
        "Storage",
        "See what is using space, and clear what you don't need.",
    );
    let state = STORAGE.lock().unwrap().clone();
    let [packages_size, cache_size, trash_size] = *STORAGE_SIZES
        .lock()
        .unwrap()
        .get_or_insert_with(storage_sizes);
    let mut source = None;
    let mut root_used = None;
    for path in [PathBuf::from("/"), home_dir()] {
        let Some((device, total, used, available)) = disk_usage(&path) else {
            p = p.push(note(&format!(
                "Could not read disk usage for {}.",
                path.display()
            )));
            continue;
        };
        if source.as_ref() == Some(&device) {
            continue;
        }
        let location = if path == std::path::Path::new("/") {
            root_used = Some(used);
            "This computer"
        } else {
            path.to_str().unwrap_or("Home")
        };
        source = Some(device);
        p = p.push(disk_hero(location, total, used, available));
    }
    let free = free_up_rows(
        [packages_size, cache_size, trash_size],
        &state.caches,
        &state.unused,
        &state.selected,
        state.revision,
    );
    let breakdown = breakdown_rows(state.breakdown, root_used);
    p.rows("Free up space", free)
        .rows("Where space goes", breakdown)
        .push(storage_actions_block())
}

#[derive(Clone, Default)]
struct StorageReview {
    unused: Option<Vec<String>>,
    selected: Vec<String>,
    revision: u64,
    caches: Option<Vec<(String, u64)>>,
    breakdown: Option<[(&'static str, Option<u64>); 3]>,
}

static STORAGE: std::sync::LazyLock<Mutex<StorageReview>> =
    std::sync::LazyLock::new(|| Mutex::new(StorageReview::default()));

static STORAGE_SIZES: Mutex<Option<[Option<u64>; 3]>> = Mutex::new(None);

fn storage_sizes() -> [Option<u64>; 3] {
    let data = std::env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .filter(|path| path.is_absolute())
        .unwrap_or_else(|| home_dir().join(".local/share"));
    [
        PathBuf::from("/var/cache/pacman/pkg"),
        cache_home(),
        data.join("Trash"),
    ]
    .map(|path| {
        if path.exists() {
            dir_size(&path)
        } else {
            Some(0)
        }
    })
}

fn cleanup_row(id: &str, label: &str, hint: &str, action: &str) -> Row {
    Row {
        kind: "line".into(),
        hint: hint.into(),
        tag: "confirm-explicit".into(),
        detail: format!(
            "{action} {label}? This permanently deletes these files and cannot be undone."
        ),
        ..button(id, label, action)
    }
}

fn cache_home() -> PathBuf {
    std::env::var_os("XDG_CACHE_HOME")
        .map(PathBuf::from)
        .filter(|path| path.is_absolute())
        .unwrap_or_else(|| home_dir().join(".cache"))
}

fn cache_entries() -> Result<Vec<(String, u64)>, String> {
    let entries = match std::fs::read_dir(cache_home()) {
        Ok(entries) => entries,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(error) => return Err(error.to_string()),
    };
    let mut caches: Vec<_> = entries
        .flatten()
        .filter_map(|entry| {
            let name = entry.file_name().into_string().ok()?;
            if !entry.file_type().ok()?.is_dir() || !valid_cache_name(&name) {
                return None;
            }
            let bytes = dir_size(&entry.path())?;
            (bytes >= 1024 * 1024).then_some((name, bytes))
        })
        .collect();
    caches.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
    Ok(caches)
}

fn valid_cache_name(name: &str) -> bool {
    !name.is_empty()
        && name != "."
        && name != ".."
        && name.len() <= 255
        && !name.contains(['/', '\\', '\0', '\n', '\t'])
}

fn unused_dependencies() -> Result<Vec<String>, String> {
    let out = Command::new("pacman")
        .arg("-Qdtq")
        .output()
        .map_err(|error| error.to_string())?;
    if !(out.status.success() || out.status.code() == Some(1) && out.stderr.is_empty()) {
        return Err(crate::util::fail_output(
            &out,
            "Reviewing unused dependencies",
        ));
    }
    Ok(String::from_utf8_lossy(&out.stdout)
        .lines()
        .filter(|name| crate::util::valid_pkg_name(name))
        .map(String::from)
        .collect())
}

fn validate_unused(selected: &[String], current: &[String]) -> Result<(), String> {
    if selected.is_empty()
        || selected.len() > 500
        || selected
            .iter()
            .any(|name| !crate::util::valid_pkg_name(name) || !current.contains(name))
    {
        return Err("Review the current unused dependency list before removing packages.".into());
    }
    Ok(())
}

#[cfg(test)]
#[test]
fn unused_removal_requires_confirmation_and_current_valid_selection() {
    let current = vec!["a".into(), "b".into()];
    assert!(validate_unused(&["b".into()], &current).is_ok());
    assert!(validate_unused(&[], &current).is_err());
    assert!(validate_unused(&["installed".into()], &current).is_err());
    assert!(validate_unused(&["--help".into()], &["--help".into()]).is_err());
    assert!(validate_unused(&vec!["a".into(); 501], &current).is_err());
    // A normal row click must return without querying or invoking pacman.
    assert!(storage_action("unused-remove:0", "action").is_ok());
    assert!(storage_action("unused-remove:18446744073709551615", "confirmed").is_err());
}

fn storage_action(id: &str, action: &str) -> Result<(), String> {
    if let Some(package) = id.strip_prefix("unused:").filter(|_| action == "toggle") {
        let mut state = STORAGE.lock().unwrap();
        if state
            .unused
            .as_ref()
            .is_some_and(|list| list.iter().any(|name| name == package))
        {
            if let Some(index) = state.selected.iter().position(|name| name == package) {
                state.selected.remove(index);
            } else {
                state.selected.push(package.to_string());
            }
            state.revision += 1;
        }
        return Ok(());
    }
    if let Some(revision) = id
        .strip_prefix("unused-remove:")
        .filter(|_| action == "confirmed")
    {
        let selected = {
            let state = STORAGE.lock().unwrap();
            if revision.parse::<u64>().ok() != Some(state.revision) {
                return Err("Selection changed. Review the packages again.".into());
            }
            state.selected.clone()
        };
        validate_unused(&selected, &unused_dependencies()?)?;
        let mut args = vec!["pacman", "-R", "--noconfirm", "--"];
        args.extend(selected.iter().map(String::as_str));
        write("pkexec", &args)?;
        *STORAGE_SIZES.lock().unwrap() = None;
        let mut state = STORAGE.lock().unwrap();
        state.selected.clear();
        state.revision += 1;
        state.unused = unused_dependencies().ok();
        return Ok(());
    }
    match (id, action) {
        ("unused", "action") => {
            let packages = unused_dependencies();
            let mut state = STORAGE.lock().unwrap();
            state.selected.clear();
            state.revision += 1;
            state.unused = None;
            state.unused = Some(packages?);
        }
        ("app-cache", "action") => STORAGE.lock().unwrap().caches = Some(cache_entries()?),
        ("breakdown", "action") => {
            let system = ["/usr", "/etc", "/var", "/opt", "/boot"]
                .iter()
                .map(|dir| dir_size(&PathBuf::from(dir)))
                .sum();
            let entries = [
                ("System directories", system),
                ("Your files", dir_size(&home_dir())),
                ("System snapshots", dir_size(&PathBuf::from("/.snapshots"))),
            ];
            STORAGE.lock().unwrap().breakdown = Some(entries);
        }
        ("storage-open" | "cache-open", "action") => {
            Command::new("xdg-open")
                .arg(if id == "storage-open" {
                    home_dir()
                } else {
                    cache_home()
                })
                .spawn()
                .map_err(|error| error.to_string())?;
        }
        ("storage-refresh" | "storage-actions", "action") => {
            let mut state = STORAGE.lock().unwrap();
            if state.caches.is_some() {
                state.caches = Some(cache_entries()?);
            }
        }
        ("storage-actions", "secondary") => {
            Command::new("xdg-open")
                .arg(home_dir())
                .spawn()
                .map_err(|error| error.to_string())?;
        }
        ("package-cache", "confirmed") => write("pkexec", &["paccache", "-r", "-k", "3"])?,
        ("trash", "confirmed") => write("gio", &["trash", "--empty"])?,
        (id, "confirmed") if id.starts_with("cache:") => {
            let name = &id["cache:".len()..];
            if !valid_cache_name(name) {
                return Err("That cache name is not usable".into());
            }
            let path = cache_home().join(name);
            if !std::fs::symlink_metadata(&path)
                .map_err(|error| error.to_string())?
                .is_dir()
            {
                return Err("That cache is no longer a directory".into());
            }
            std::fs::remove_dir_all(path).map_err(|error| error.to_string())?;
            STORAGE.lock().unwrap().caches = Some(cache_entries()?);
        }
        _ => {}
    }
    if action == "confirmed"
        || id == "storage-refresh"
        || (id == "storage-actions" && action == "action")
    {
        *STORAGE_SIZES.lock().unwrap() = None;
    }
    Ok(())
}

fn disk_usage(path: &std::path::Path) -> Option<(String, u64, u64, u64)> {
    let output = run(
        "df",
        &[
            "-B1",
            "--output=source,size,used,avail",
            "--",
            path.to_str()?,
        ],
    )?;
    let mut columns = output.lines().nth(1)?.split_whitespace();
    Some((
        columns.next()?.into(),
        columns.next()?.parse().ok()?,
        columns.next()?.parse().ok()?,
        columns.next()?.parse().ok()?,
    ))
}

pub(crate) fn dir_size(path: &PathBuf) -> Option<u64> {
    let out = Command::new("du").args(["-sb"]).arg(path).output().ok()?;
    let text = String::from_utf8_lossy(&out.stdout);
    text.split_whitespace().next()?.parse().ok()
}

fn size(bytes: Option<u64>) -> String {
    // Storage.svelte's size(): whole MiB under a GiB via toFixed(0)
    // (rounded, not truncated), one decimal GiB above that.
    match bytes {
        None => "Unavailable".into(),
        Some(b) if b < 1024u64.pow(3) => {
            format!("{} MiB", (b as f64 / 1024f64.powi(2)).round() as u64)
        }
        Some(b) => format!("{:.1} GiB", b as f64 / 1024f64.powi(3)),
    }
}

// ----------------------------------------------------------------------- sound

fn pactl_devices(kind: &str) -> Vec<Row> {
    let out = run("pactl", &["list", "short", kind]);
    let mut rows = Vec::new();
    if let Some(text) = out {
        for line in text.lines() {
            let fields: Vec<&str> = line.split('\t').collect();
            if fields.len() < 2 {
                continue;
            }
            let name = fields[1].to_string();
            if name.contains("monitor") {
                continue;
            }
            let desc = pactl_description(kind, &name).unwrap_or_else(|| name.clone());
            rows.push(Row {
                kind: "item".into(),
                id: format!("{kind}:{name}"),
                label: desc,
                hint: "Built-in".into(),
                icon: if kind == "sink" {
                    crate::icons::commands("volume").into()
                } else {
                    crate::icons::commands("mic").into()
                },
                action: "Use".into(),
                ..Row::default()
            });
        }
    }
    if rows.is_empty() {
        rows.push(Row {
            kind: "hint".into(),
            id: format!("{kind}-none"),
            label: "No devices found.".into(),
            ..Row::default()
        });
    }
    rows
}

fn pactl_description(kind: &str, name: &str) -> Option<String> {
    let out = run("pactl", &["list", kind])?;
    let mut current = String::new();
    let mut desc = None;
    for line in out.lines() {
        let t = line.trim();
        if let Some(v) = t.strip_prefix("Name: ") {
            current = v.to_string();
        }
        if let Some(v) = t.strip_prefix("Description: ") {
            if current == name {
                desc = Some(v.to_string());
            }
        }
    }
    desc
}

fn sound() -> Page {
    sound_page(
        crate::sound::devices("sinks"),
        crate::sound::default_device("sinks"),
        crate::sound::devices("sources"),
        crate::sound::default_device("sources"),
        crate::sound::streams(),
        disclosure_open("hidden:sinks", false),
        disclosure_open("hidden:sources", false),
    )
}

/// Builds the Sound page from the PipeWire snapshot. Kept separate from the
/// pactl reads so fixture tests can pin the svelte Sound.svelte layout.
#[allow(clippy::too_many_arguments)]
fn sound_page(
    sinks: Vec<crate::sound::Device>,
    default_sink: Option<String>,
    sources: Vec<crate::sound::Device>,
    default_source: Option<String>,
    streams: Vec<crate::sound::AppStream>,
    sinks_open: bool,
    sources_open: bool,
) -> Page {
    let mut p = page(
        "sound",
        "Devices",
        "Sound",
        "Where sound goes, what it picks up, and how loud each app is.",
    );
    for (kind, title, devices, default, open) in [
        ("sinks", "Output", sinks, default_sink, sinks_open),
        ("sources", "Input", sources, default_source, sources_open),
    ] {
        if devices.is_empty() {
            p = p.rows(
                title,
                vec![Row {
                    kind: "hint".into(),
                    id: format!("none:{kind}"),
                    label: "No devices found.".into(),
                    ..Row::default()
                }],
            );
            continue;
        }
        let mut block = Block {
            kind: "picks".into(),
            title: title.into(),
            ..Block::default()
        };
        let selected = devices
            .iter()
            .position(|device| default.as_deref() == Some(device.name.as_str()))
            .unwrap_or(0);
        let mut visible = 0;
        let mut hidden = Vec::new();
        for (index, device) in devices.iter().enumerate() {
            let in_use = index == selected;
            let (name, location, icon) = sound_friendly(device, kind);
            let is_hidden = device.virtual_device && !in_use;
            let cell = if is_hidden {
                hidden.len() as i32
            } else {
                visible
            };
            let row = Row {
                kind: if is_hidden { "hidden-pick" } else { "pick" }.into(),
                id: format!("pick:{kind}:{}", device.name),
                label: name,
                hint: format!("{location}{}", if in_use { " · in use" } else { "" }),
                icon: crate::icons::commands(icon).into(),
                checked: in_use,
                selected: cell,
                ..Row::default()
            };
            if is_hidden {
                hidden.push(row);
            } else {
                visible += 1;
                block.rows.push(row);
            }
        }
        if !hidden.is_empty() {
            let id = format!("hidden:{kind}");
            block.rows.push(Row {
                kind: "disclosure".into(),
                id: id.clone(),
                label: format!("Monitor and loopback devices ({})", hidden.len()),
                action: if open { "Hide" } else { "Show" }.into(),
                checked: open,
                ..Row::default()
            });
            if open {
                block.rows.extend(hidden);
            }
        }
        if let Some(current) = devices.get(selected) {
            let icon = if current.mute {
                "volume-x"
            } else if kind == "sources" {
                "mic"
            } else {
                "volume"
            };
            block.rows.push(Row {
                kind: "volume".into(),
                id: format!("vol:{kind}"),
                icon: crate::icons::commands(icon).into(),
                value: if current.mute {
                    "Muted".into()
                } else {
                    format!("{}%", current.percent)
                },
                amount: current.percent as f32,
                min: 0.0,
                max: 150.0,
                action: if current.mute { "Unmute" } else { "Mute" }.into(),
                ..Row::default()
            });
        }
        p = p.push(block);
    }
    let mut apps = group("Apps");
    apps.tag = "sound".into();
    apps.hint = if streams.is_empty() {
        "Apps that play sound show up here.".into()
    } else {
        "Volume for each app that is playing sound right now.".into()
    };
    for stream in &streams {
        apps.rows.push(Row {
            kind: "volume".into(),
            id: format!("stream:{}", stream.index),
            label: stream.app.clone(),
            hint: stream.title.clone(),
            value: format!("{}%", stream.percent),
            amount: stream.percent as f32,
            min: 0.0,
            max: 150.0,
            action: if stream.mute { "Muted" } else { "Mute" }.into(),
            ..Row::default()
        });
    }
    apps.rows.push(Row {
        kind: "sound-button".into(),
        id: "mixer".into(),
        action: "Open full mixer".into(),
        ..Row::default()
    });
    p.push(apps)
}

/// The shipping page's short device names and icons from
/// frontend/src/lib/views/Sound.svelte's `friendly()`: kind, description and
/// Bluetooth name determine the name, where it lives, and the lucide glyph.
fn sound_friendly(device: &crate::sound::Device, kind: &str) -> (String, String, &'static str) {
    fn is(pattern: &str, text: &str) -> bool {
        regex::Regex::new(pattern)
            .map(|regex| regex.is_match(text))
            .unwrap_or(false)
    }
    let desc = if device.description.is_empty() {
        device.name.clone()
    } else {
        device.description.clone()
    };
    let bluetooth = device.name.starts_with("bluez");
    let screen = is(r"(?i)hdmi|displayport", &desc);
    let built_in = is(
        r"(?i)HD Audio Controller|Built-in|Analog|Speaker|Digital Microphone|sof-|acp",
        &desc,
    ) && !bluetooth
        && !screen;
    let mut name = desc.clone();
    let mut icon = if kind == "sinks" { "speaker" } else { "mic" };
    if bluetooth {
        if kind == "sinks" {
            icon = "headphones";
        }
    } else if screen {
        name = regex::Regex::new(r"(?i)^.*?(HDMI|DisplayPort)")
            .map(|regex| regex.replace(&desc, "$1").to_string())
            .unwrap_or(desc.clone());
        icon = "monitor";
    } else if is(r"(?i)headphone", &desc) {
        name = "Headphones".into();
        icon = "headphones";
    } else if is(r"(?i)speaker", &desc) {
        name = "Speakers".into();
    } else if is(r"(?i)digital microphone", &desc) {
        name = "Microphone".into();
    } else if is(r"(?i)stereo microphone|headset microphone|mic", &desc) && built_in {
        name = "Headset jack microphone".into();
    }
    let location = if bluetooth {
        "Bluetooth"
    } else if screen {
        "Screen"
    } else if built_in {
        "Built-in"
    } else if device.virtual_device {
        "Virtual"
    } else {
        "External"
    };
    (name, location.into(), icon)
}

fn sound_action(id: &str, action: &str, checked: bool) -> Result<(), String> {
    if id == "mixer" && action == "action" {
        return crate::sound::open_mixer();
    }
    if let Some(kind) = id.strip_prefix("hidden:") {
        if action == "action" {
            let mut state = disclosure_state()
                .lock()
                .unwrap_or_else(|error| error.into_inner());
            let open = !*state.get(id).unwrap_or(&false);
            state.insert(id.to_string(), open);
            let _ = kind;
        }
        return Ok(());
    }
    if let Some(rest) = id.strip_prefix("pick:") {
        if action == "action" {
            if let Some((kind, name)) = rest.split_once(':') {
                return crate::sound::set_default(kind, name);
            }
        }
        return Ok(());
    }
    if let Some(kind) = id.strip_prefix("vol:") {
        if action == "action" {
            let name = crate::sound::default_device(kind)
                .ok_or_else(|| "no default device".to_string())?;
            let muted = crate::sound::devices(kind)
                .into_iter()
                .find(|device| device.name == name)
                .map(|device| device.mute)
                .unwrap_or(false);
            return crate::sound::set_mute(kind, &name, !muted);
        }
        if let Some(percent) = action.strip_prefix("slider:") {
            let name = crate::sound::default_device(kind)
                .ok_or_else(|| "no default device".to_string())?;
            let value: u32 = percent
                .parse()
                .map_err(|_| "volume must be a number".to_string())?;
            return crate::sound::set_volume(kind, &name, value);
        }
        return Ok(());
    }
    if let Some(kind) = id.strip_prefix("mute:") {
        if action == "toggle" {
            let name = crate::sound::default_device(kind)
                .ok_or_else(|| "no default device".to_string())?;
            return crate::sound::set_mute(kind, &name, !checked);
        }
        return Ok(());
    }
    if let Some(index) = id.strip_prefix("stream:") {
        if action == "action" {
            let index: u32 = index.parse().map_err(|_| "bad stream".to_string())?;
            let muted = crate::sound::streams()
                .into_iter()
                .find(|stream| stream.index == index)
                .map(|stream| stream.mute)
                .unwrap_or(false);
            return crate::sound::set_stream_mute(index, !muted);
        }
        if let Some(percent) = action.strip_prefix("slider:") {
            let index: u32 = index.parse().map_err(|_| "bad stream".to_string())?;
            let value: u32 = percent
                .parse()
                .map_err(|_| "volume must be a number".to_string())?;
            return crate::sound::set_stream_volume(index, value);
        }
        return Ok(());
    }
    if let Some(index) = id.strip_prefix("stream-mute:") {
        if action == "toggle" {
            let index: u32 = index.parse().map_err(|_| "bad stream".to_string())?;
            return crate::sound::set_stream_mute(index, !checked);
        }
    }
    Ok(())
}

// ----------------------------------------------------------------------- power

fn power() -> Page {
    let mut p = page(
        "power",
        "Devices",
        "Power & battery",
        "Battery, performance, and what happens when you step away.",
    );
    let info = data_battery();
    let idle = crate::power_settings::get();
    let mut h = hero(&info.headline, &info.detail);
    h.amount = info.percent.unwrap_or(-1.0);
    let (chart, area) = battery_chart();
    h.chart = chart;
    h.chart_area = area;
    h.arc = ring_arc(info.percent.unwrap_or(0.0));
    p = p.push(h);
    let mut performance = group("Performance");
    let automatic = crate::power_settings::automatic_enabled();
    let profiles = power_profiles();
    performance.rows = vec![
        Row {
            kind: "seg".into(),
            id: "power-mode".into(),
            label: "Power mode".into(),
            hint: if automatic {
                "Chosen automatically right now."
            } else {
                ""
            }
            .into(),
            enabled: !automatic,
            options: vec![
                "Battery saver".into(),
                "Balanced".into(),
                "Performance".into(),
            ],
            selected: power_mode_index(),
            ..Row::default()
        },
        Row {
            hint: "Performance when plugged in, Balanced on battery, Battery saver below 20%."
                .into(),
            enabled: ["power-saver", "balanced", "performance"]
                .iter()
                .all(|profile| profiles.iter().any(|listed| listed == profile)),
            ..toggle("auto-power-mode", "Switch automatically", "", automatic)
        },
    ];
    // Same branch as the shipping page: with no profile service there is
    // nothing to pick, so the group holds one setup row instead of a
    // segmented control that cannot do anything.
    if !power_profiles_available() && command_exists("tlp") && !command_exists("tlpctl") {
        performance.rows = vec![Row {
            kind: "line".into(),
            id: "power-setup".into(),
            label: "Power mode".into(),
            hint: "Lets you pick Battery saver, Balanced or Performance. Installs a small helper for TLP and needs your password."
                .into(),
            action: "Set up power modes".into(),
            primary: true,
            ..Row::default()
        }];
    }
    if !power_profiles_available() && !(command_exists("tlp") && !command_exists("tlpctl")) {
        performance.rows = vec![Row {
            kind: "hint".into(),
            id: "power-modes-missing".into(),
            label: "Power modes need a power profile service, and none is installed.".into(),
            ..Row::default()
        }];
    }
    p = p.push(performance);
    if command_exists("brightnessctl") {
        p = p.rows(
            "Screen",
            vec![Row {
                kind: "slider".into(),
                id: "brightness".into(),
                label: "Brightness".into(),
                value: format!("{}%", brightness_percent()),
                amount: brightness_percent() as f32,
                min: 1.0,
                max: 100.0,
                ..Row::default()
            }],
        );
    }
    let protection = crate::power_settings::protection_info();
    let thresholds = crate::power_settings::charge_thresholds();
    if protection.is_some() || thresholds.is_some() {
        let mut battery = Vec::new();
        if let Some(protection) = &protection {
            battery.push(toggle(
                "battery-protect",
                "Protect battery",
                if protection.kind == "thresholds" {
                    "Stops charging at the configured limit and starts again below it, so the battery lasts longer. Needs your password."
                } else {
                    "Stops charging at about 80% so the battery lasts longer. Needs your password."
                },
                protection.enabled,
            ));
        }
        if let Some((start, end)) = thresholds {
            battery.push(disclosure_row("charge-limits", "Exact charge limits"));
            if disclosure_open("charge-limits", false) {
                battery.push(Row {
                    kind: "slider".into(),
                    id: "charge-start".into(),
                    label: "Start charging below".into(),
                    value: format!("{start}%"),
                    amount: start as f32,
                    min: 0.0,
                    max: 100.0,
                    ..Row::default()
                });
                battery.push(Row {
                    kind: "slider".into(),
                    id: "charge-end".into(),
                    label: "Stop charging at".into(),
                    value: format!("{end}%"),
                    amount: end as f32,
                    min: 1.0,
                    max: 100.0,
                    ..Row::default()
                });
            }
        }
        p = p.rows("Battery", battery);
    }
    let mut away = group("When you step away");
    away.rows = [
        ("dim", "Dim the screen after", idle.dim),
        ("screen-off", "Turn off the screen after", idle.screen_off),
        ("lock-after", "Lock after", idle.lock),
        ("sleep-after", "Sleep after", idle.sleep),
    ]
    .into_iter()
    .map(|(id, label, seconds)| {
        let options = timeout_options(seconds);
        Row {
            kind: "choice".into(),
            id: id.into(),
            label: label.into(),
            value: timeout_label(seconds),
            selected: options
                .iter()
                .position(|option| *option == timeout_label(seconds))
                .unwrap_or_default() as i32,
            options,
            ..Row::default()
        }
    })
    .collect();
    away.rows.push(toggle(
        "sleep-on-battery",
        "Sleep only on battery",
        "Stay awake while plugged in.",
        idle.sleep_on_battery,
    ));
    p = p.push(away);
    let mut buttons = group("Buttons and lid");
    buttons.hint = "These two take effect after you restart the computer.".into();
    buttons.rows = vec![
        Row {
            kind: "seg".into(),
            id: "lid".into(),
            label: "When I close the lid".into(),
            options: vec!["Sleep".into(), "Lock".into(), "Do nothing".into()],
            selected: match idle.lid.as_str() {
                "lock" => 1,
                "ignore" => 2,
                _ => 0,
            },
            ..Row::default()
        },
        Row {
            kind: "seg".into(),
            id: "power-button".into(),
            label: "Power button".into(),
            options: vec![
                "Show menu".into(),
                "Sleep".into(),
                "Power off".into(),
                "Do nothing".into(),
            ],
            selected: match idle.power_button.as_str() {
                "suspend" => 1,
                "poweroff" => 2,
                "ignore" => 3,
                _ => 0,
            },
            ..Row::default()
        },
    ];
    p = p.push(buttons);
    p
}

fn timeout_options(current: u32) -> Vec<String> {
    let mut options = vec![
        "Never",
        "1 minute",
        "5 minutes",
        "10 minutes",
        "20 minutes",
        "30 minutes",
        "1 hour",
    ]
    .into_iter()
    .map(String::from)
    .collect::<Vec<_>>();
    // The value already in hypridle.conf stays selectable even when it is not
    // one of the presets, so the dropdown never disagrees with the file.
    let label = timeout_label(current);
    if !options.contains(&label) {
        options.push(label);
    }
    options
}

const TIMEOUTS: [u32; 7] = [0, 60, 300, 600, 1200, 1800, 3600];

fn timeout_label(seconds: u32) -> String {
    match seconds {
        0 => "Never".into(),
        60 => "1 minute".into(),
        300 => "5 minutes".into(),
        600 => "10 minutes".into(),
        1200 => "20 minutes".into(),
        1800 => "30 minutes".into(),
        3600 => "1 hour".into(),
        other if other % 60 == 0 => format!("{} minutes", other / 60),
        other => format!("{other} seconds"),
    }
}

fn power_profiles() -> Vec<String> {
    ["powerprofilesctl", "tlpctl"]
        .iter()
        .find_map(|backend| {
            let out = Command::new(backend).arg("list").output().ok()?;
            if !out.status.success() {
                return None;
            }
            let listed = String::from_utf8_lossy(&out.stdout);
            let profiles: Vec<String> = ["power-saver", "balanced", "performance"]
                .into_iter()
                .filter(|profile| listed.contains(profile))
                .map(String::from)
                .collect();
            (!profiles.is_empty()).then_some(profiles)
        })
        .unwrap_or_default()
}

/// True when a profile backend lists at least one profile, the same check
/// the shipping page's `get_power_modes` makes.
fn power_profiles_available() -> bool {
    !power_profiles().is_empty()
}

fn power_action(id: &str, action: &str) -> Result<(), String> {
    if id == "power-setup" && action == "action" {
        crate::updates::pacman_install(&["tlp-pd".to_string()])?;
        return crate::power_settings::enable_tlp_power_profiles();
    }
    if id == "brightness" && action.starts_with("slider:") {
        let percent = action
            .trim_start_matches("slider:")
            .parse::<i64>()
            .map_err(|_| "Enter a brightness percentage".to_string())?
            .clamp(1, 100);
        return match run("brightnessctl", &[&format!("set {percent}%")]) {
            Some(_) => Ok(()),
            None => Err("Couldn't set the brightness".into()),
        };
    }
    if (id == "charge-start" || id == "charge-end") && action.starts_with("slider:") {
        let percent = action
            .trim_start_matches("slider:")
            .parse::<i64>()
            .map_err(|_| "Enter a percentage".to_string())?;
        return crate::power_settings::set_charge_threshold(
            if id == "charge-start" { "start" } else { "end" },
            percent,
        );
    }
    if id == "power-mode" && action.starts_with("seg:") {
        let index = action
            .strip_prefix("seg:")
            .and_then(|value| value.parse::<usize>().ok())
            .unwrap_or(1);
        let profile = ["power-saver", "balanced", "performance"][index.min(2)];
        return crate::data::set_power_mode(profile);
    }
    if id == "auto-power-mode" && action == "toggle" {
        return crate::power_settings::set_automatic(!crate::power_settings::automatic_enabled());
    }
    if id == "battery-protect" && action == "toggle" {
        let enabled = crate::power_settings::protection_info().is_some_and(|info| info.enabled);
        crate::power_settings::set_battery_protection(!enabled)?;
        return Ok(());
    }
    let mut idle = crate::power_settings::get();
    if id == "sleep-on-battery" && action == "toggle" {
        idle.sleep_on_battery = !idle.sleep_on_battery;
        return crate::power_settings::save(&idle);
    }
    if let Some(text) = action.strip_prefix("seg:") {
        let index = text.parse::<usize>().unwrap_or(0);
        match id {
            "lid" => {
                idle.lid = ["suspend", "lock", "ignore"][index.min(2)].into();
                return crate::power_settings::save(&idle);
            }
            "power-button" => {
                idle.power_button = ["menu", "suspend", "poweroff", "ignore"][index.min(3)].into();
                return crate::power_settings::save(&idle);
            }
            "dim" | "screen-off" | "lock-after" | "sleep-after" => {
                let current = match id {
                    "dim" => idle.dim,
                    "screen-off" => idle.screen_off,
                    "lock-after" => idle.lock,
                    _ => idle.sleep,
                };
                let label = timeout_options(current)
                    .get(index)
                    .cloned()
                    .ok_or("Unknown timeout")?;
                let seconds = TIMEOUTS
                    .into_iter()
                    .chain([current])
                    .find(|value| timeout_label(*value) == label)
                    .ok_or("Unknown timeout")?;
                match id {
                    "dim" => idle.dim = seconds,
                    "screen-off" => idle.screen_off = seconds,
                    "lock-after" => idle.lock = seconds,
                    _ => idle.sleep = seconds,
                }
                return crate::power_settings::save(&idle);
            }
            _ => return Ok(()),
        }
    }
    Ok(())
}

fn hours_minutes(hours: f64) -> String {
    let total = (hours * 60.0).round() as i64;
    let (h, m) = (total / 60, total % 60);
    match (h, m) {
        (0, m) => format!("{m} m"),
        (h, 0) => format!("{h} h"),
        (h, m) => format!("{h} h {m} m"),
    }
}

fn capitalise(s: &str) -> String {
    let mut chars = s.chars();
    match chars.next() {
        Some(c) => c.to_uppercase().collect::<String>() + chars.as_str(),
        None => String::new(),
    }
}

struct BatteryInfo {
    headline: String,
    detail: String,
    percent: Option<f32>,
}

// A 62px hero ring: start at twelve o'clock and sweep for `percent`.
fn ring_arc(percent: f32) -> String {
    let fraction = (percent / 100.0).clamp(0.0, 1.0);
    if fraction <= 0.0 {
        return String::new();
    }
    if fraction >= 0.999 {
        return "M 31 2 A 29 29 0 1 1 31 60 A 29 29 0 1 1 31 2".into();
    }
    let angle = (-90.0 + 360.0 * fraction).to_radians();
    let x = 31.0 + 29.0 * angle.cos();
    let y = 31.0 + 29.0 * angle.sin();
    let large = if fraction > 0.5 { 1 } else { 0 };
    format!("M 31 2 A 29 29 0 {large} 1 {x:.3} {y:.3}")
}

// The shipping hero draws the last 24 hours from UPower's charge history.
fn battery_chart() -> (String, String) {
    let Some(devices) = run("upower", &["-e"]) else {
        return (String::new(), String::new());
    };
    let Some(device) = devices.lines().find(|l| l.contains("battery_")) else {
        return (String::new(), String::new());
    };
    let Some(text) = run(
        "busctl",
        &[
            "--system",
            "--json=short",
            "call",
            "org.freedesktop.UPower",
            device.trim(),
            "org.freedesktop.UPower.Device",
            "GetHistory",
            "suu",
            "charge",
            "86400",
            "100",
        ],
    ) else {
        return (String::new(), String::new());
    };
    let Ok(json) = serde_json::from_str::<serde_json::Value>(&text) else {
        return (String::new(), String::new());
    };
    let Some(rows) = json
        .get("data")
        .and_then(|d| d.get(0))
        .and_then(|d| d.as_array())
    else {
        return (String::new(), String::new());
    };
    let mut points: Vec<(f64, f64)> = rows
        .iter()
        .filter_map(|row| {
            let t = row.get(0)?.as_f64()?;
            let pct = row.get(1)?.as_f64()?;
            Some((t, pct))
        })
        .collect();
    points.sort_by(|a, b| a.0.total_cmp(&b.0));
    if points.len() < 2 {
        return (String::new(), String::new());
    }
    let (t0, t1) = (points[0].0, points[points.len() - 1].0);
    let span = (t1 - t0).max(1.0);
    let mut line = String::new();
    for (i, (t, pct)) in points.iter().enumerate() {
        let x = (t - t0) / span * 200.0;
        let y = 48.0 - pct * 0.48;
        line.push_str(&format!("{}{x:.1} {y:.1}", if i == 0 { "M" } else { " L" }));
    }
    let area = format!("{line} L200 48 L0 48 Z");
    (line, area)
}

fn data_battery() -> BatteryInfo {
    let out = run("upower", &["-e"]).unwrap_or_default();
    let path = out
        .lines()
        .find(|l| l.contains("battery_"))
        .unwrap_or("")
        .trim()
        .to_string();
    if path.is_empty() {
        return BatteryInfo {
            headline: "Plugged in".into(),
            // The shipping page shows its status line here, which reads
            // "Unknown" when upower has no battery to describe.
            detail: "Unknown".into(),
            percent: None,
        };
    }
    let info = run("upower", &["-i", &path]).unwrap_or_default();
    let field = |name: &str| {
        info.lines().find_map(|line| {
            let (k, v) = line.split_once(':')?;
            (k.trim() == name).then(|| v.trim().to_string())
        })
    };
    let percent =
        field("percentage").and_then(|v| v.trim_end_matches('%').trim().parse::<f32>().ok());
    let state = field("state").unwrap_or_default();
    let rate = field("energy-rate")
        .map(|v| {
            v.trim_end_matches(" W")
                .parse::<f32>()
                .map(|w| format!("{w:.1} W"))
                .unwrap_or(v)
        })
        .unwrap_or_default();
    let health = field("capacity").unwrap_or_default();
    let time = match state.as_str() {
        "charging" => field("time to full"),
        _ => field("time to empty"),
    }
    .filter(|s| !s.is_empty());
    let headline = if let Some(t) = time {
        let hours: f64 = t
            .split_whitespace()
            .next()
            .and_then(|v| v.parse().ok())
            .unwrap_or(0.0);
        if state == "charging" {
            format!("Full in {}", hours_minutes(hours))
        } else {
            format!("about {} left", hours_minutes(hours))
        }
    } else if state == "charging" {
        "Charging".into()
    } else {
        "Plugged in".into()
    };
    let mut parts = Vec::new();
    if !state.is_empty() {
        parts.push(capitalise(&state));
    }
    if !rate.is_empty() {
        parts.push(format!("drawing {rate}"));
    }
    if !health.is_empty() {
        let rounded = health
            .trim_end_matches('%')
            .parse::<f32>()
            .map(|v| format!("{v:.0}"))
            .unwrap_or_else(|_| health.clone());
        parts.push(format!("battery health {rounded}%"));
    }
    BatteryInfo {
        headline,
        detail: parts.join(" · "),
        percent,
    }
}

fn power_mode_index() -> i32 {
    let profile = std::fs::read_to_string("/sys/firmware/acpi/platform_profile")
        .map(|s| s.trim().to_string())
        .unwrap_or_default();
    match profile.as_str() {
        "low-power" | "quiet" => 0,
        "performance" => 2,
        _ => 1,
    }
}

fn brightness_percent() -> u32 {
    let out = run("brightnessctl", &["-m"]).unwrap_or_default();
    out.trim()
        .split(',')
        .find_map(|field| {
            field
                .trim()
                .strip_suffix('%')
                .and_then(|v| v.parse::<u32>().ok())
        })
        .unwrap_or(100)
}

// -------------------------------------------------------------------- displays

fn display_selected_cell() -> &'static Mutex<Option<String>> {
    static SELECTED: OnceLock<Mutex<Option<String>>> = OnceLock::new();
    SELECTED.get_or_init(|| Mutex::new(None))
}

fn selected_monitor(layout: &[crate::displays::Monitor]) -> Option<String> {
    let mut selected = display_selected_cell()
        .lock()
        .unwrap_or_else(|e| e.into_inner());
    if let Some(name) = selected
        .as_ref()
        .filter(|name| layout.iter().any(|monitor| monitor.name == **name))
    {
        return Some(name.clone());
    }
    let first = layout.first().map(|monitor| monitor.name.clone());
    *selected = first.clone();
    first
}

fn box_w(monitor: &crate::displays::Monitor) -> u32 {
    if monitor.transform % 2 == 1 {
        monitor.height
    } else {
        monitor.width
    }
}

fn box_h(monitor: &crate::displays::Monitor) -> u32 {
    if monitor.transform % 2 == 1 {
        monitor.width
    } else {
        monitor.height
    }
}

struct MonitorGroup<'a> {
    source: &'a crate::displays::Monitor,
    mirrors: Vec<&'a crate::displays::Monitor>,
}

fn group_monitors(layout: &[crate::displays::Monitor]) -> Vec<MonitorGroup<'_>> {
    let names: std::collections::HashSet<&str> =
        layout.iter().map(|monitor| monitor.name.as_str()).collect();
    let is_mirror = |monitor: &crate::displays::Monitor| {
        !monitor.mirror_of.is_empty()
            && monitor.mirror_of != monitor.name
            && names.contains(monitor.mirror_of.as_str())
    };
    let mut groups: Vec<MonitorGroup> = layout
        .iter()
        .filter(|monitor| !is_mirror(monitor))
        .map(|source| MonitorGroup {
            source,
            mirrors: Vec::new(),
        })
        .collect();
    for monitor in layout.iter().filter(|monitor| is_mirror(monitor)) {
        if let Some(group) = groups
            .iter_mut()
            .find(|group| group.source.name == monitor.mirror_of)
        {
            group.mirrors.push(monitor);
        } else {
            groups.push(MonitorGroup {
                source: monitor,
                mirrors: Vec::new(),
            });
        }
    }
    groups
}

fn mirror_choices(layout: &[crate::displays::Monitor], name: &str) -> Vec<String> {
    if layout.iter().any(|monitor| monitor.mirror_of == name) {
        return Vec::new();
    }
    layout
        .iter()
        .filter(|monitor| monitor.name != name && monitor.mirror_of.is_empty())
        .map(|monitor| monitor.name.clone())
        .collect()
}

fn with_mirror(layout: &mut [crate::displays::Monitor], name: &str, source: String) {
    let Some(index) = layout.iter().position(|monitor| monitor.name == name) else {
        return;
    };
    if source.is_empty() {
        // Stopping a mirror places it beside the other screens, matching
        // withMirror in frontend/src/lib/displayLayout.ts.
        let others: Vec<(i32, i32, u32, u32, u32)> = layout
            .iter()
            .filter(|monitor| monitor.name != name && monitor.mirror_of.is_empty())
            .map(|monitor| {
                (
                    monitor.x,
                    monitor.y,
                    monitor.width,
                    monitor.height,
                    monitor.transform,
                )
            })
            .collect();
        let x = others
            .iter()
            .map(|(x, _, width, height, transform)| {
                x + if transform % 2 == 1 { *height } else { *width } as i32
            })
            .max()
            .unwrap_or(0);
        let y = others.iter().map(|(_, y, ..)| *y).min().unwrap_or(0);
        let monitor = &mut layout[index];
        monitor.mirror_of.clear();
        monitor.x = x;
        monitor.y = y;
    } else {
        layout[index].mirror_of = source;
    }
}

fn mode_label(mode: &str) -> String {
    let trimmed = if mode.len() >= 2 && mode[mode.len() - 2..].eq_ignore_ascii_case("hz") {
        &mode[..mode.len() - 2]
    } else {
        mode
    };
    let Some((res, hz)) = trimmed.split_once('@') else {
        return mode.to_string();
    };
    let Some((w, h)) = res.split_once('x') else {
        return mode.to_string();
    };
    if w.is_empty() || h.is_empty() {
        return mode.to_string();
    }
    let rate = hz.trim().parse::<f64>().unwrap_or(0.0);
    if !rate.is_finite() || rate == 0.0 {
        return format!("{w} × {h}");
    }
    let text = if rate.fract() == 0.0 {
        format!("{rate:.0}")
    } else {
        let rounded = (rate * 100.0).round() / 100.0;
        if rounded.fract() == 0.0 {
            format!("{rounded:.0}")
        } else {
            format!("{rounded}")
        }
    };
    format!("{w} × {h} · {text} Hz")
}

fn parse_mode_parts(mode: &str) -> Option<(u32, u32, f64)> {
    let trimmed = if mode.len() >= 2 && mode[mode.len() - 2..].eq_ignore_ascii_case("hz") {
        &mode[..mode.len() - 2]
    } else {
        mode
    };
    let (size, refresh) = trimmed.split_once('@')?;
    let (width, height) = size.split_once('x')?;
    Some((
        width.parse().ok()?,
        height.parse().ok()?,
        refresh.trim().parse().ok()?,
    ))
}

fn mode_selected_index(monitor: &crate::displays::Monitor) -> usize {
    monitor
        .available_modes
        .iter()
        .position(|mode| {
            parse_mode_parts(mode).is_some_and(|(width, height, refresh)| {
                width == monitor.width.max(1)
                    && height == monitor.height.max(1)
                    && (refresh - monitor.refresh).abs() < 0.005
            })
        })
        .unwrap_or(0)
}

fn mode_fallback(monitor: &crate::displays::Monitor) -> String {
    format!(
        "{}x{} @ {:.0}Hz",
        monitor.width.max(1),
        monitor.height.max(1),
        if monitor.refresh > 1.0 {
            monitor.refresh
        } else {
            60.0
        }
    )
}

const DISPLAY_SCALES: [f64; 4] = [1.0, 1.25, 1.5, 2.0];
const DISPLAY_SCALE_LABELS: [&str; 4] = ["100%", "125%", "150%", "200%"];
const DISPLAY_TURNS: [&str; 4] = ["Landscape", "Right", "Upside down", "Left"];

fn nearest_scale_index(scale: f64) -> usize {
    let mut best = 0;
    let mut best_diff = (DISPLAY_SCALES[0] - scale).abs();
    for (index, candidate) in DISPLAY_SCALES.iter().enumerate().skip(1) {
        let diff = (candidate - scale).abs();
        if diff < best_diff {
            best = index;
            best_diff = diff;
        }
    }
    best
}

fn stage_row(layout: &[crate::displays::Monitor], selected: &str) -> (Row, bool) {
    let groups = group_monitors(layout);
    let mut min_x = f32::INFINITY;
    let mut min_y = f32::INFINITY;
    let mut max_x = f32::NEG_INFINITY;
    let mut max_y = f32::NEG_INFINITY;
    for group in &groups {
        let monitor = group.source;
        min_x = min_x.min(monitor.x as f32);
        min_y = min_y.min(monitor.y as f32);
        max_x = max_x.max((monitor.x + box_w(monitor) as i32) as f32);
        max_y = max_y.max((monitor.y + box_h(monitor) as i32) as f32);
    }
    if groups.is_empty() {
        min_x = 0.0;
        min_y = 0.0;
        max_x = 1.0;
        max_y = 1.0;
    }
    let monitors: Vec<StageMonitor> = groups
        .iter()
        .map(|group| {
            let source = group.source;
            let mut label = crate::displays::plain_name(&source.name);
            for mirror in &group.mirrors {
                label.push_str(" + ");
                label.push_str(&crate::displays::plain_name(&mirror.name));
            }
            StageMonitor {
                name: source.name.clone(),
                label,
                x: source.x as f32,
                y: source.y as f32,
                box_width: box_w(source) as f32,
                box_height: box_h(source) as f32,
                selected: source.name == selected
                    || group.mirrors.iter().any(|mirror| mirror.name == selected),
                mirrored: !group.mirrors.is_empty(),
            }
        })
        .collect();
    let has_mirrors = layout.len() > groups.len();
    (
        Row {
            kind: "monitor-stage".into(),
            id: "arrangement-stage".into(),
            stage: monitors,
            stage_min_x: min_x,
            stage_min_y: min_y,
            stage_bw: (max_x - min_x).max(1.0),
            stage_bh: (max_y - min_y).max(1.0),
            ..Row::default()
        },
        has_mirrors,
    )
}

fn displays() -> Page {
    let layout = crate::displays::load_live();
    let selected = selected_monitor(&layout);
    let pending = crate::displays::status();
    let night = crate::nightlight::load().enabled;
    displays_page(&layout, selected.as_deref(), pending, night)
}

fn displays_page(
    layout: &[crate::displays::Monitor],
    selected: Option<&str>,
    pending: crate::displays::Pending,
    night_enabled: bool,
) -> Page {
    let mut p = page(
        "displays",
        "Devices",
        "Displays",
        "Drag to arrange. Every change can be kept or reverted.",
    );
    if pending.id != 0 {
        let mut block = group("Keep these display settings?");
        block.hint = format!(
            "If you do not choose, BOS goes back to the previous settings. Reverting in about {} seconds.",
            pending.seconds_left
        );
        block.rows = vec![
            Row {
                kind: "leftbutton".into(),
                id: format!("revert:{}", pending.id),
                action: "Revert".into(),
                ..Row::default()
            },
            Row {
                kind: "leftbutton".into(),
                id: format!("keep:{}", pending.id),
                action: "Keep changes".into(),
                primary: true,
                ..Row::default()
            },
        ];
        p = p.push(block);
    }
    let mut arrangement = group("Arrangement");
    if layout.is_empty() {
        arrangement.rows = vec![Row {
            kind: "hint".into(),
            id: "no-monitors".into(),
            label: "No monitors detected.".into(),
            ..Row::default()
        }];
    } else {
        let selected_name = selected
            .filter(|name| layout.iter().any(|monitor| monitor.name == *name))
            .map(str::to_string)
            .unwrap_or_else(|| layout[0].name.clone());
        let (stage, has_mirrors) = stage_row(layout, &selected_name);
        arrangement.rows.push(stage);
        if has_mirrors {
            arrangement.rows.push(Row {
                kind: "hint".into(),
                id: "arrangement-mirrors-hint".into(),
                label: "Mirrored displays show the same picture, so they are drawn as one screen."
                    .into(),
                tag: "plain".into(),
                ..Row::default()
            });
        }
        arrangement.rows.push(Row {
            kind: "hint".into(),
            id: "arrangement-hint".into(),
            label: "Drag a panel. You can keep or revert the change afterwards.".into(),
            tag: "plain".into(),
            ..Row::default()
        });
    }
    p = p.push(arrangement);

    if !layout.is_empty() {
        let selected_name = selected
            .filter(|name| layout.iter().any(|monitor| monitor.name == *name))
            .map(str::to_string)
            .unwrap_or_else(|| layout[0].name.clone());
        let live = layout
            .iter()
            .find(|monitor| monitor.name == selected_name)
            .unwrap_or(&layout[0]);
        let mut block = group(&crate::displays::plain_name(&live.name));
        block.preserve_title = true;
        if layout.len() > 1 {
            block.rows.push(Row {
                kind: "seg".into(),
                id: "display-select".into(),
                label: "Display".into(),
                options: layout
                    .iter()
                    .map(|monitor| crate::displays::plain_name(&monitor.name))
                    .collect(),
                selected: layout
                    .iter()
                    .position(|monitor| monitor.name == live.name)
                    .unwrap_or(0) as i32,
                ..Row::default()
            });
        }
        if live.available_modes.is_empty() {
            block.rows.push(Row {
                kind: "text".into(),
                id: format!("resolution:{}", live.name),
                label: "Resolution".into(),
                value: mode_fallback(live),
                ..Row::default()
            });
        } else {
            let options: Vec<String> = live
                .available_modes
                .iter()
                .enumerate()
                .map(|(index, mode)| {
                    let label = mode_label(mode);
                    if index == 0 {
                        format!("{label} (recommended)")
                    } else {
                        label
                    }
                })
                .collect();
            let selected_index = mode_selected_index(live);
            block.rows.push(Row {
                kind: "choice".into(),
                id: format!("resolution:{}", live.name),
                label: "Resolution".into(),
                value: options.get(selected_index).cloned().unwrap_or_default(),
                options,
                selected: selected_index as i32,
                ..Row::default()
            });
        }
        block.rows.push(Row {
            kind: "seg".into(),
            id: format!("scale:{}", live.name),
            label: "Scale".into(),
            options: DISPLAY_SCALE_LABELS
                .iter()
                .map(|label| label.to_string())
                .collect(),
            selected: nearest_scale_index(live.scale) as i32,
            ..Row::default()
        });
        block.rows.push(Row {
            kind: "seg".into(),
            id: format!("turn:{}", live.name),
            label: "Rotation".into(),
            options: DISPLAY_TURNS
                .iter()
                .map(|label| label.to_string())
                .collect(),
            selected: (live.transform % 4) as i32,
            ..Row::default()
        });
        block.rows.push(toggle(
            &format!("vrr:{}", live.name),
            "Adaptive sync",
            "Smoother games and video on screens that support it.",
            live.vrr > 0,
        ));
        if layout.len() > 1 {
            let live_mirrors: Vec<&crate::displays::Monitor> = layout
                .iter()
                .filter(|monitor| monitor.mirror_of == live.name)
                .collect();
            if !live_mirrors.is_empty() {
                block.rows.push(Row {
                    kind: "seg".into(),
                    id: format!("mirrored-by:{}", live.name),
                    label: "Mirrored by".into(),
                    hint: format!("These displays show the same picture as {}.", live.name),
                    options: live_mirrors
                        .iter()
                        .map(|monitor| format!("Stop mirroring {}", monitor.name))
                        .collect(),
                    selected: -1,
                    ..Row::default()
                });
            } else {
                let choices = mirror_choices(layout, &live.name);
                let mut options = vec!["Use as a separate display".to_string()];
                let mirror =
                    |name: &String| format!("Mirror {}", crate::displays::plain_name(name));
                options.extend(choices.iter().map(mirror));
                let selected_index = if live.mirror_of.is_empty() {
                    0
                } else {
                    choices
                        .iter()
                        .position(|name| *name == live.mirror_of)
                        .map(|index| index + 1)
                        .unwrap_or(0)
                };
                block.rows.push(Row {
                    kind: "choice".into(),
                    id: format!("mirror:{}", live.name),
                    label: if live.mirror_of.is_empty() {
                        "Mirror another display".into()
                    } else {
                        "Mirroring".into()
                    },
                    hint: if live.mirror_of.is_empty() {
                        String::new()
                    } else {
                        format!("Showing the same picture as {}.", live.mirror_of)
                    },
                    value: options.get(selected_index).cloned().unwrap_or_default(),
                    options,
                    selected: selected_index as i32,
                    ..Row::default()
                });
            }
        }
        p = p.push(block);
    }

    let mut night_block = group("NIGHT LIGHT");
    night_block.hint = "A warmer screen after dark helps you wind down.".into();
    night_block.rows = vec![toggle("night-light", "Night light", "", night_enabled)];
    p.push(night_block)
}

fn apply_display_change(layout: Vec<crate::displays::Monitor>) -> Result<(), String> {
    if crate::displays::status().id != 0 {
        return Ok(());
    }
    crate::displays::apply(layout, 15).map(|_| ())
}

fn displays_action(id: &str, action: &str) -> Result<(), String> {
    if action == "toggle" && id == "night-light" {
        let mut cfg = crate::nightlight::load();
        cfg.enabled = !cfg.enabled;
        return crate::nightlight::save(&cfg);
    }
    if id == "arrangement-stage" {
        if let Some(name) = action.strip_prefix("select:") {
            *display_selected_cell()
                .lock()
                .unwrap_or_else(|e| e.into_inner()) = Some(name.to_string());
            return Ok(());
        }
        if let Some(rest) = action.strip_prefix("move:") {
            let mut parts = rest.splitn(3, ':');
            let (Some(name), Some(x), Some(y)) = (parts.next(), parts.next(), parts.next()) else {
                return Ok(());
            };
            let (Ok(x), Ok(y)) = (x.parse::<f64>(), y.parse::<f64>()) else {
                return Ok(());
            };
            let (x, y) = (x.round() as i32, y.round() as i32);
            *display_selected_cell()
                .lock()
                .unwrap_or_else(|e| e.into_inner()) = Some(name.to_string());
            let mut layout = crate::displays::load_live();
            let Some(monitor) = layout.iter_mut().find(|monitor| monitor.name == name) else {
                return Ok(());
            };
            monitor.x = x;
            monitor.y = y;
            return apply_display_change(layout);
        }
        return Ok(());
    }
    if id == "display-select" && action.starts_with("seg:") {
        let index = action
            .trim_start_matches("seg:")
            .parse::<usize>()
            .unwrap_or(0);
        let layout = crate::displays::load_live();
        if let Some(monitor) = layout.get(index) {
            *display_selected_cell()
                .lock()
                .unwrap_or_else(|e| e.into_inner()) = Some(monitor.name.clone());
        }
        return Ok(());
    }
    if let Some(value) = id.strip_prefix("keep:") {
        let number: u64 = value.parse().map_err(|_| "bad change number".to_string())?;
        crate::displays::keep(number)?;
        return Ok(());
    }
    if let Some(value) = id.strip_prefix("revert:") {
        let number: u64 = value.parse().map_err(|_| "bad change number".to_string())?;
        return crate::displays::revert(number);
    }
    let Some((field, name)) = id.split_once(':') else {
        return Ok(());
    };
    let name = name.to_string();
    let mut layout = crate::displays::load_live();
    let Some(index) = layout.iter().position(|monitor| monitor.name == name) else {
        return Ok(());
    };
    match field {
        "resolution" => {
            let modes = layout[index].available_modes.clone();
            if modes.is_empty() {
                return Ok(());
            }
            let selected = match action
                .strip_prefix("seg:")
                .and_then(|v| v.parse::<usize>().ok())
            {
                Some(index) => index % modes.len(),
                None => (mode_selected_index(&layout[index]) + 1) % modes.len(),
            };
            if let Some((width, height, refresh)) =
                modes.get(selected).and_then(|mode| parse_mode_parts(mode))
            {
                let monitor = &mut layout[index];
                monitor.width = width;
                monitor.height = height;
                monitor.refresh = refresh;
            } else {
                return Ok(());
            }
        }
        "scale" => {
            let selected = match action
                .strip_prefix("seg:")
                .and_then(|v| v.parse::<usize>().ok())
            {
                Some(index) => index.min(DISPLAY_SCALES.len() - 1),
                None => (nearest_scale_index(layout[index].scale) + 1) % DISPLAY_SCALES.len(),
            };
            layout[index].scale = DISPLAY_SCALES[selected];
        }
        "turn" => {
            let selected = match action
                .strip_prefix("seg:")
                .and_then(|v| v.parse::<usize>().ok())
            {
                Some(index) => index.min(DISPLAY_TURNS.len() - 1),
                None => (layout[index].transform as usize + 1) % DISPLAY_TURNS.len(),
            };
            layout[index].transform = selected as u32;
        }
        "vrr" if action == "toggle" => {
            layout[index].vrr = if layout[index].vrr > 0 { 0 } else { 1 };
        }
        "mirror" => {
            let choices = mirror_choices(&layout, &name);
            let selected = match action
                .strip_prefix("seg:")
                .and_then(|v| v.parse::<usize>().ok())
            {
                Some(index) => index.min(choices.len()),
                None => {
                    let current = if layout[index].mirror_of.is_empty() {
                        0
                    } else {
                        choices
                            .iter()
                            .position(|choice| *choice == layout[index].mirror_of)
                            .map(|index| index + 1)
                            .unwrap_or(0)
                    };
                    (current + 1) % (choices.len() + 1)
                }
            };
            let source = if selected == 0 {
                String::new()
            } else {
                choices.get(selected - 1).cloned().unwrap_or_default()
            };
            with_mirror(&mut layout, &name, source);
        }
        "mirrored-by" if action.starts_with("seg:") => {
            let index = action
                .trim_start_matches("seg:")
                .parse::<usize>()
                .unwrap_or(0);
            let live_mirrors: Vec<String> = layout
                .iter()
                .filter(|monitor| monitor.mirror_of == name)
                .map(|monitor| monitor.name.clone())
                .collect();
            let Some(mirror_name) = live_mirrors.get(index).cloned() else {
                return Ok(());
            };
            with_mirror(&mut layout, &mirror_name, String::new());
        }
        _ => return Ok(()),
    }
    apply_display_change(layout)
}

// ------------------------------------------------------------------- bluetooth

#[derive(Debug, PartialEq)]
enum SshStep {
    Prompt,
    CancelPrompt,
    Run(Planned),
    Ignore,
}

fn ssh_plan(enable: bool) -> Planned {
    Planned {
        program: "pkexec",
        args: vec![
            "systemctl".into(),
            if enable { "enable" } else { "disable" }.into(),
            "--now".into(),
            "sshd.service".into(),
        ],
    }
}

/// Mirrors Sharing.svelte `ssh(enabled)` and `set_remote_login`: enabling
/// asks first, disabling runs immediately; both go through
/// `pkexec systemctl <enable|disable> --now sshd.service`.
fn sharing_ssh_step(id: &str, action: &str, checked: bool) -> SshStep {
    match (id, action) {
        ("ssh", "toggle") if !checked => SshStep::Prompt,
        ("ssh", "toggle") => SshStep::Run(ssh_plan(false)),
        ("ssh-confirm", "action") => SshStep::Run(ssh_plan(true)),
        ("ssh-confirm", "action2") => SshStep::CancelPrompt,
        _ => SshStep::Ignore,
    }
}

fn sharing_action(id: &str, action: &str, checked: bool) -> Result<Option<String>, String> {
    match sharing_ssh_step(id, action, checked) {
        SshStep::Prompt => {
            SSH_ENABLE_PROMPT.store(true, std::sync::atomic::Ordering::Relaxed);
            return Ok(None);
        }
        SshStep::CancelPrompt => {
            SSH_ENABLE_PROMPT.store(false, std::sync::atomic::Ordering::Relaxed);
            return Ok(None);
        }
        SshStep::Run(planned) => {
            SSH_ENABLE_PROMPT.store(false, std::sync::atomic::Ordering::Relaxed);
            return run_planned(Some(planned)).map(|_| None);
        }
        SshStep::Ignore => {}
    }
    if id == "hostname" && action.starts_with("input:") {
        let name = action.trim_start_matches("input:").trim();
        if name.is_empty() {
            return Ok(None);
        }
        crate::data::set_hostname(name)?;
        return Ok(Some(format!("This computer is now called {name}.")));
    }
    if id == "receive-files" && action == "action" {
        let flatpak = run("flatpak", &["info", "org.localsend.localsend_app"]).is_some();
        let mut command = if which("localsend") {
            Command::new("localsend")
        } else if flatpak {
            let mut command = Command::new("flatpak");
            command.args(["run", "org.localsend.localsend_app"]);
            command
        } else {
            return Err("Install the sharing app first".into());
        };
        command
            .spawn()
            .map(|_| ())
            .map_err(|error| error.to_string())?;
        return Ok(None);
    }
    if id == "phone-link" && action == "action" {
        if !which("kdeconnect-settings") {
            return crate::updates::pacman_install(&["kdeconnect".into()])
                .map(|()| None)
                .map_err(|_| "KDE Connect couldn't be installed.".into());
        }
        return Command::new("kdeconnect-settings")
            .spawn()
            .map(|_| None)
            .map_err(|error| error.to_string());
    }
    if id == "firewall" && action == "action" {
        return Ok(None);
    }
    Ok(None)
}

#[derive(Clone, Debug, Default)]
struct BluetoothView {
    adding: bool,
    found: Option<Vec<crate::bluetooth::Device>>,
    scanning: bool,
    busy: Option<String>,
    pair_error: String,
    notice: String,
    error: String,
}

fn bluetooth_page_from(
    state: &crate::bluetooth::State,
    devices: &[crate::bluetooth::Device],
    view: &BluetoothView,
) -> Page {
    use crate::bluetooth::State;
    let mut p = page(
        "bluetooth",
        "Connect",
        "Bluetooth",
        "Your devices, with battery where they report it.",
    );
    match state {
        State::ServiceOff => {
            let empty = Block {
                kind: "empty".into(),
                icon: crate::icons::commands("bt-off").into(),
                title: "The Bluetooth service is off".into(),
                hint: "This computer has Bluetooth, but the service that runs it isn't started. Starting it asks for your password.".into(),
                action: "Start Bluetooth".into(),
                value: "Check again".into(),
                primary: true,
                ..Block::default()
            };
            p = p.push(empty);
            bluetooth_messages(&mut p, view);
            return p;
        }
        State::NoAdapter => {
            let empty = Block {
                kind: "empty".into(),
                icon: crate::icons::commands("bt-off").into(),
                title: "No Bluetooth adapter found".into(),
                hint: "This computer doesn't have Bluetooth, or it is switched off in the firmware settings.".into(),
                ..Block::default()
            };
            return p.push(empty);
        }
        State::Ready { powered: false } => {
            let mut h = hero(
                "Bluetooth is off",
                "Turn it on to use your headphones, controllers and other devices.",
            );
            h.icon = crate::icons::commands("bt-off").into();
            h.tag = "toggle".into();
            h.on = false;
            p = p.push(h);
            bluetooth_messages(&mut p, view);
            return p;
        }
        State::Ready { powered: true } => {
            let connected = devices.iter().filter(|device| device.connected).count();
            let mut h = hero(
                "Bluetooth is on",
                &format!("{connected} connected · {} paired", devices.len()),
            );
            h.icon = crate::icons::commands("bluetooth").into();
            h.tag = "toggle".into();
            h.on = true;
            h.action = "Add device".into();
            h.action_icon = crate::icons::commands("plus").into();
            h.primary = true;
            p = p.push(h);
            bluetooth_messages(&mut p, view);
        }
    }

    if view.adding {
        let mut block = group("Add a device");
        block.hint = "Put your device in pairing mode. It shows up here.".into();
        match &view.found {
            None => block.rows.push(row("hint", "Looking for devices…")),
            Some(found) => {
                let named: Vec<&crate::bluetooth::Device> =
                    found.iter().filter(|device| device.named).collect();
                let unnamed: Vec<&crate::bluetooth::Device> =
                    found.iter().filter(|device| !device.named).collect();
                if named.is_empty() {
                    block.rows.push(row(
                        "hint",
                        "Nothing found yet. Check the device is in pairing mode, then scan again.",
                    ));
                }
                for device in named {
                    let kind = crate::bluetooth::kind(&device.icon);
                    block.rows.push(Row {
                        kind: "item".into(),
                        id: format!("pair:{}", device.address),
                        label: device.name.clone(),
                        hint: if kind.word.is_empty() {
                            "Device".into()
                        } else {
                            kind.word.into()
                        },
                        icon: crate::icons::commands(kind.icon).into(),
                        action: if view.busy.as_deref() == Some(device.address.as_str()) {
                            "Pairing…".into()
                        } else {
                            "Pair".into()
                        },
                        primary: true,
                        enabled: view.busy.is_none(),
                        ..Row::default()
                    });
                }
                if !unnamed.is_empty() {
                    let open = disclosure_open("bt-unnamed", false);
                    let count = unnamed.len();
                    block.rows.push(Row {
                        kind: "disclosure".into(),
                        id: "bt-unnamed".into(),
                        label: format!(
                            "{} nearby {} share a name",
                            count,
                            if count == 1 {
                                "device doesn't"
                            } else {
                                "devices don't"
                            }
                        ),
                        action: if open { "Hide" } else { "Show" }.into(),
                        ..Row::default()
                    });
                    if open {
                        block.rows.push(row(
                            "hint",
                            "Usually phones, trackers and beacons. Pair one only if you know which it is.",
                        ));
                        for device in unnamed {
                            block.rows.push(Row {
                                kind: "item".into(),
                                id: format!("pair:{}", device.address),
                                label: "Unnamed device".into(),
                                hint: device.address.clone(),
                                action: if view.busy.as_deref() == Some(device.address.as_str()) {
                                    "Pairing…".into()
                                } else {
                                    "Pair".into()
                                },
                                primary: false,
                                enabled: view.busy.is_none(),
                                ..Row::default()
                            });
                        }
                    }
                }
            }
        }
        if !view.pair_error.is_empty() {
            block.rows.push(Row {
                kind: "error".into(),
                id: "bt-pair-error".into(),
                label: view.pair_error.clone(),
                ..Row::default()
            });
        }
        block.rows.push(Row {
            kind: "leftbutton".into(),
            id: "bt-scan".into(),
            action: if view.scanning {
                "Scanning…".into()
            } else {
                "Scan again".into()
            },
            enabled: !view.scanning,
            ..Row::default()
        });
        block.rows.push(Row {
            kind: "leftbutton".into(),
            id: "bt-done".into(),
            action: "Done".into(),
            primary: true,
            ..Row::default()
        });
        p = p.push(block);
    }

    if devices.is_empty() {
        p.push(Block {
            kind: "empty".into(),
            icon: crate::icons::commands("bluetooth").into(),
            title: "No devices yet".into(),
            hint: "Press Add device and put your device in pairing mode.".into(),
            ..Block::default()
        })
    } else {
        let mut block = Block {
            kind: "devgrid".into(),
            ..Block::default()
        };
        let mut counts: HashMap<String, usize> = HashMap::new();
        for device in devices {
            *counts.entry(device.name.clone()).or_default() += 1;
        }
        for device in devices {
            let kind = crate::bluetooth::kind(&device.icon);
            let mut hint = if device.connected {
                "Connected".to_string()
            } else {
                "Not connected".to_string()
            };
            if let Some(battery) = device.battery {
                hint.push_str(&format!(" · {battery}% battery"));
            }
            if counts.get(&device.name).copied().unwrap_or(0) > 1 {
                hint.push_str(&format!(" · {}", short_address(&device.address)));
            }
            block.rows.push(Row {
                kind: "dev".into(),
                id: format!("bt:{}", device.address),
                label: device.name.clone(),
                hint,
                icon: crate::icons::commands(kind.icon).into(),
                action: if view.busy.as_deref() == Some(device.address.as_str()) {
                    if device.connected {
                        "Disconnecting…".into()
                    } else {
                        "Connecting…".into()
                    }
                } else if device.connected {
                    "Disconnect".into()
                } else {
                    "Connect".into()
                },
                value: "Forget".into(),
                tag: "confirm-explicit".into(),
                detail: "You'll need to pair it again to use it.".into(),
                checked: device.connected,
                primary: !device.connected,
                ..Row::default()
            });
        }
        p.push(block)
    }
}

fn bluetooth_messages(p: &mut Page, view: &BluetoothView) {
    if !view.notice.is_empty() {
        p.blocks.push(Block {
            kind: "ok".into(),
            value: view.notice.clone(),
            ..Block::default()
        });
    }
    if !view.error.is_empty() {
        p.blocks.push(Block {
            kind: "error".into(),
            value: view.error.clone(),
            ..Block::default()
        });
    }
}

fn bluetooth() -> Page {
    let state = crate::bluetooth::state();
    let devices = if matches!(state, crate::bluetooth::State::Ready { powered: true }) {
        crate::bluetooth::get_paired_devices()
    } else {
        Vec::new()
    };
    let adding = bluetooth_adding();
    let view = BluetoothView {
        adding,
        found: if adding { bluetooth_found() } else { None },
        scanning: false,
        busy: None,
        pair_error: if adding {
            take_bluetooth_pair_error()
        } else {
            clear_bluetooth_pair_error();
            String::new()
        },
        notice: take_bluetooth_notice(),
        error: String::new(),
    };
    bluetooth_page_from(&state, &devices, &view)
}

fn bluetooth_adding_cell() -> &'static Mutex<bool> {
    static ADDING: OnceLock<Mutex<bool>> = OnceLock::new();
    ADDING.get_or_init(|| Mutex::new(false))
}

fn bluetooth_adding() -> bool {
    *bluetooth_adding_cell()
        .lock()
        .unwrap_or_else(|e| e.into_inner())
}

fn bluetooth_found_cell() -> &'static Mutex<Option<Vec<crate::bluetooth::Device>>> {
    static FOUND: OnceLock<Mutex<Option<Vec<crate::bluetooth::Device>>>> = OnceLock::new();
    FOUND.get_or_init(|| Mutex::new(None))
}

fn bluetooth_found() -> Option<Vec<crate::bluetooth::Device>> {
    bluetooth_found_cell()
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .clone()
}

fn bluetooth_notice_cell() -> &'static Mutex<String> {
    static NOTICE: OnceLock<Mutex<String>> = OnceLock::new();
    NOTICE.get_or_init(|| Mutex::new(String::new()))
}

fn take_bluetooth_notice() -> String {
    let mut notice = bluetooth_notice_cell()
        .lock()
        .unwrap_or_else(|e| e.into_inner());
    std::mem::take(&mut *notice)
}

fn bluetooth_pair_error_cell() -> &'static Mutex<String> {
    static PAIR_ERROR: OnceLock<Mutex<String>> = OnceLock::new();
    PAIR_ERROR.get_or_init(|| Mutex::new(String::new()))
}

fn take_bluetooth_pair_error() -> String {
    let mut error = bluetooth_pair_error_cell()
        .lock()
        .unwrap_or_else(|e| e.into_inner());
    std::mem::take(&mut *error)
}

fn clear_bluetooth_pair_error() {
    bluetooth_pair_error_cell()
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .clear();
}

fn bluetooth_action(id: &str, action: &str, checked: bool) -> Result<(), String> {
    if id == "bt-unnamed" && action == "action" {
        let open = disclosure_open(id, false);
        disclosure_state().lock().unwrap().insert(id.into(), !open);
        return Ok(());
    }
    if id == "bt-start" && action == "action" {
        let message = crate::bluetooth::start_service()?;
        *bluetooth_notice_cell()
            .lock()
            .unwrap_or_else(|e| e.into_inner()) = message;
        return Ok(());
    }
    if id == "bt-check" {
        return Ok(());
    }
    if id == "add-device" && action == "action" {
        clear_bluetooth_pair_error();
        let found = crate::bluetooth::scan();
        *bluetooth_found_cell()
            .lock()
            .unwrap_or_else(|e| e.into_inner()) = Some(found);
        *bluetooth_adding_cell()
            .lock()
            .unwrap_or_else(|e| e.into_inner()) = true;
        return Ok(());
    }
    if id == "bt-scan" && action == "action" {
        clear_bluetooth_pair_error();
        let found = crate::bluetooth::scan();
        *bluetooth_found_cell()
            .lock()
            .unwrap_or_else(|e| e.into_inner()) = Some(found);
        return Ok(());
    }
    if id == "bt-done" {
        *bluetooth_adding_cell()
            .lock()
            .unwrap_or_else(|e| e.into_inner()) = false;
        *bluetooth_found_cell()
            .lock()
            .unwrap_or_else(|e| e.into_inner()) = None;
        return Ok(());
    }
    if let Some(address) = id.strip_prefix("pair:") {
        if action == "action" {
            clear_bluetooth_pair_error();
            if crate::bluetooth::pair(address).is_err() {
                let label = bluetooth_found()
                    .and_then(|found| {
                        found
                            .into_iter()
                            .find(|device| device.address == address)
                            .map(|device| {
                                if device.named {
                                    device.name
                                } else {
                                    "that device".into()
                                }
                            })
                    })
                    .unwrap_or_else(|| "that device".into());
                *bluetooth_pair_error_cell()
                    .lock()
                    .unwrap_or_else(|e| e.into_inner()) = format!(
                    "Couldn't pair {label}. Put it in pairing mode and try again. Devices that ask for a PIN can't be paired here yet."
                );
                return Ok(());
            }
            let _ = crate::bluetooth::connect(address, true);
            *bluetooth_adding_cell()
                .lock()
                .unwrap_or_else(|e| e.into_inner()) = false;
            *bluetooth_found_cell()
                .lock()
                .unwrap_or_else(|e| e.into_inner()) = None;
        }
        return Ok(());
    }
    if let Some(address) = id.strip_prefix("bt:") {
        return match action {
            "confirmed" => crate::bluetooth::forget(address),
            // The card's Forget button only opens the confirmation; it must
            // never execute the removal before the user confirms.
            "action2" => Ok(()),
            _ => crate::bluetooth::connect(address, !checked),
        };
    }
    Ok(())
}

fn short_address(address: &str) -> String {
    let tail: String = address
        .chars()
        .rev()
        .take(5)
        .collect::<Vec<_>>()
        .into_iter()
        .rev()
        .collect();
    format!("…{tail}")
}

// --------------------------------------------------------------------- network

#[derive(Clone, Debug)]
struct NetworkData {
    info: crate::network::Info,
    places: Vec<crate::network::Place>,
    current_place: Option<String>,
    saved: Vec<crate::network::SavedNetwork>,
    vpns: Result<Vec<crate::network::Vpn>, String>,
    advanced: crate::network::Advanced,
    service: crate::network::Service,
}

#[derive(Clone, Debug, Default)]
struct NetworkView {
    scans: Option<Vec<crate::network::Wifi>>,
    scanning: bool,
    pending: Option<String>,
    editing_place: Option<String>,
    saved_edit: Option<String>,
    saved_query: String,
    dns_custom: bool,
    advanced_open: bool,
    saved_open: bool,
}

fn ethernet_up(ethernet: Option<&str>) -> bool {
    const VIRTUAL_IFACE_PREFIXES: [&str; 10] = [
        "veth", "docker", "br-", "virbr", "vnet", "tun", "tap", "vmnet", "podman", "",
    ];
    let Some(ethernet) = ethernet else {
        return false;
    };
    let Some((iface, state)) = ethernet.split_once(": ") else {
        return false;
    };
    if iface.is_empty()
        || VIRTUAL_IFACE_PREFIXES
            .iter()
            .any(|prefix| !prefix.is_empty() && iface.starts_with(prefix))
    {
        return false;
    }
    state == "connected"
}

fn place_icon(name: &str) -> &'static str {
    let lower = name.to_lowercase();
    if lower.contains("home") {
        "home"
    } else if lower.contains("away") || lower.contains("travel") {
        "globe"
    } else {
        "map-pin"
    }
}

fn time_label_seconds(seconds: i64) -> String {
    if seconds < 60 {
        format!("{seconds} seconds")
    } else if seconds == 60 {
        "1 minute".into()
    } else {
        let minutes = seconds as f64 / 60.0;
        format!("{minutes} minute{}", if seconds == 60 { "" } else { "s" })
    }
}

fn time_choice(id: &str, label: &str, presets: [i64; 6], current: i64, minutes: bool) -> Row {
    let choices = time_choices(presets, current);
    Row {
        kind: "choice".into(),
        id: id.into(),
        label: label.into(),
        selected: choices
            .iter()
            .position(|time| *time == current)
            .unwrap_or_default() as i32,
        options: choices
            .iter()
            .map(|time| {
                if minutes {
                    time_label_seconds(*time)
                } else {
                    format!("{time} seconds")
                }
            })
            .collect(),
        ..Row::default()
    }
}

fn unique_push(list: &mut Vec<String>, value: &str) {
    if !value.is_empty() && !list.iter().any(|existing| existing == value) {
        list.push(value.to_string());
    }
}

fn bootstrap_values(
    saved: &[crate::network::SavedNetwork],
    place: &crate::network::Place,
) -> Vec<String> {
    let mut values = vec![String::new()];
    for network in saved {
        if !values.iter().any(|existing| existing == &network.ssid) {
            values.push(network.ssid.clone());
        }
    }
    if !place.bootstrap.is_empty() && !values.iter().any(|existing| existing == &place.bootstrap) {
        values.push(place.bootstrap.clone());
    }
    values
}

fn network_page_from(data: NetworkData, view: NetworkView) -> Page {
    let info = &data.info;
    let scans = view.scans.as_deref();
    let active = scans.and_then(|list| list.iter().find(|net| net.active));
    // NetworkManager's own answer wins over the scan list: a hidden network,
    // or the band the device roamed to, can be missing from a scan.
    let hero_ssid = info
        .ssid
        .clone()
        .or_else(|| active.map(|net| net.ssid.clone()));
    let hero_net = hero_ssid
        .as_ref()
        .and_then(|ssid| scans.and_then(|list| list.iter().find(|net| &net.ssid == ssid)));
    let wired = ethernet_up(info.ethernet.as_deref());

    let mut p = page(
        "network",
        "Connect",
        "Wi-Fi & network",
        "Connected networks, places that switch settings for you, and VPN.",
    );

    let (hero_icon, hero_title, hero_sub) = if let Some(ssid) = &hero_ssid {
        let mut sub = String::from("Connected");
        if let Some(net) = hero_net {
            if net.signal != 0 {
                sub.push_str(&format!(" · {}", crate::network::strength(net.signal)));
            }
            sub.push_str(if net.secured {
                " · secured"
            } else {
                " · open network"
            });
        }
        if let Some(place) = &data.current_place {
            sub.push_str(&format!(" · {place}"));
        }
        ("wifi".to_string(), ssid.clone(), sub)
    } else if wired {
        (
            "cable".to_string(),
            "Wired connection".to_string(),
            format!(
                "Connected by cable{}",
                if info.radio { " · Wi-Fi is on" } else { "" }
            ),
        )
    } else if info.radio && view.scans.is_none() {
        (
            "wifi-off".to_string(),
            "Checking…".to_string(),
            "Looking at your connections.".to_string(),
        )
    } else {
        (
            "wifi-off".to_string(),
            "Not connected".to_string(),
            if info.radio {
                "Pick a network below.".to_string()
            } else {
                "Wi-Fi is off.".to_string()
            },
        )
    };
    let mut h = hero(&hero_title, &hero_sub);
    h.icon = crate::icons::commands(&hero_icon).into();
    h.tag = "toggle".into();
    h.on = info.radio;
    p = p.push(h);

    let default_profile = data.advanced.default_profile.clone();
    let leftovers = crate::network::leftover_places(
        &data.places,
        data.current_place.as_deref(),
        &default_profile,
    );
    let visible = crate::network::visible_places(
        &data.places,
        data.current_place.as_deref(),
        &default_profile,
    );

    let mut places_block = group("Places");
    places_block.hint =
        "A place is a set of networks and rules. BOS picks the right one when it sees a familiar network nearby."
            .into();
    let mut options: Vec<String> = visible.iter().map(|place| place.name.clone()).collect();
    let mut chip_icons: Vec<String> = visible
        .iter()
        .map(|place| crate::icons::commands(place_icon(&place.name)).into())
        .collect();
    options.push("Add a place".into());
    chip_icons.push(crate::icons::commands("plus").into());
    let selected = visible
        .iter()
        .position(|place| Some(place.name.as_str()) == data.current_place.as_deref())
        .map(|index| index as i32)
        .unwrap_or(-1);
    places_block.rows.push(Row {
        kind: "chips".into(),
        id: "place-tabs".into(),
        options,
        chip_icons,
        selected,
        ..Row::default()
    });
    for place in &visible {
        let mut badges = Vec::new();
        if Some(place.name.as_str()) == data.current_place.as_deref() {
            badges.push("In use".into());
        }
        if place.name == default_profile {
            badges.push("Fallback".into());
        }
        places_block.rows.push(Row {
            kind: "place".into(),
            id: format!("place:{}", place.name),
            label: place.name.clone(),
            hint: crate::network::place_sentence(place, &data.advanced.exit_node),
            detail: crate::network::unused_tailscale_bits(place).unwrap_or_default(),
            badges,
            action: "Edit".into(),
            ..Row::default()
        });
    }
    if !leftovers.is_empty() {
        places_block.rows.push(Row {
            kind: "warnbox".into(),
            id: "places-tidy".into(),
            icon: crate::icons::commands("info").into(),
            label: format!(
                "You also have empty {} {} left over from an older version.",
                leftovers.join(", "),
                if leftovers.len() == 1 {
                    "place"
                } else {
                    "places"
                }
            ),
            action: "Tidy up".into(),
            ..Row::default()
        });
    }
    if let Some(editing_name) = &view.editing_place {
        if let Some(place) = data.places.iter().find(|place| &place.name == editing_name) {
            places_block.rows.extend(place_editor_rows(
                place,
                &default_profile,
                &data.saved,
                view.scans.as_deref().unwrap_or(&[]),
                hero_ssid.as_deref(),
                &data.advanced.exit_node,
            ));
        }
    }

    let mut nearby = group(if view.scanning {
        "Nearby networks · scanning…"
    } else {
        "Nearby networks"
    });
    if !info.radio {
        nearby
            .rows
            .push(row("hint", "Turn on Wi-Fi to see networks."));
    } else if let Some(scans) = view.scans.as_deref() {
        let nearby_nets: Vec<&crate::network::Wifi> = scans
            .iter()
            .filter(|net| !net.active && Some(net.ssid.as_str()) != hero_ssid.as_deref())
            .collect();
        if nearby_nets.is_empty() {
            nearby.rows.push(row("hint", "No other networks found."));
        }
        for net in nearby_nets {
            let mut banner = Row {
                kind: "line".into(),
                id: format!("wifi:{}", net.ssid),
                label: net.ssid.clone(),
                // Network.svelte shows only Saved prefix + Secured/Open as
                // text; strength word lives in the bars aria-label and the
                // Slint bars carry the percentage in `amount`.
                hint: format!(
                    "{}{}",
                    if net.known { "Saved · " } else { "" },
                    if net.secured { "Secured" } else { "Open" }
                ),
                action: "Connect".into(),
                tag: "signal".into(),
                amount: net.signal as f32,
                ..Row::default()
            };
            if net.secured {
                banner.icon = crate::icons::commands("lock").into();
            }
            nearby.rows.push(banner);
            if view.pending.as_deref() == Some(net.ssid.as_str()) {
                nearby.rows.push(Row {
                    kind: "input".into(),
                    id: "password".into(),
                    label: format!("Password for {}", net.ssid),
                    action: "Join".into(),
                    ..Row::default()
                });
            }
        }
    } else {
        nearby.rows.push(row("hint", "Looking for networks…"));
    }
    nearby.rows.push(Row {
        kind: "leftbutton".into(),
        id: "scan".into(),
        action: if view.scanning {
            "Scanning…".into()
        } else {
            "Scan again".into()
        },
        enabled: !view.scanning && info.radio,
        ..Row::default()
    });

    nearby.rows.push(Row {
        kind: "disclosure".into(),
        id: "saved-networks".into(),
        label: format!("Saved networks ({})", data.saved.len()),
        action: if view.saved_open { "Hide" } else { "Show" }.into(),
        ..Row::default()
    });
    if view.saved_open {
        let query = view.saved_query.trim().to_lowercase();
        if data.saved.len() > 6 {
            nearby.rows.push(Row {
                kind: "input".into(),
                id: "saved-query".into(),
                label: format!("Search {} saved networks", data.saved.len()),
                value: view.saved_query.clone(),
                ..Row::default()
            });
        }
        for network in data
            .saved
            .iter()
            .filter(|network| network.ssid.to_lowercase().contains(&query))
        {
            nearby.rows.push(Row {
                kind: "line".into(),
                id: format!("saved:{}", network.ssid),
                label: network.ssid.clone(),
                hint: if network.hidden {
                    "Hidden network".into()
                } else {
                    String::new()
                },
                action: "Edit".into(),
                value: "Forget".into(),
                ..Row::default()
            });
        }
        if let Some(editing) = &view.saved_edit {
            if editing.is_empty() {
                nearby.rows.push(Row {
                    kind: "hint".into(),
                    id: "sn-add-lede".into(),
                    label: "For a network that isn't nearby right now, or one that hides its name."
                        .into(),
                    ..Row::default()
                });
                nearby.rows.push(Row {
                    kind: "wifi-add".into(),
                    ..button("sn-add", "Add a network", "Add")
                });
            } else {
                let current = data.saved.iter().find(|network| &network.ssid == editing);
                if let Some(current) = current {
                    nearby.rows.push(Row {
                        kind: "input".into(),
                        id: "sn-password".into(),
                        label: "New password".into(),
                        hint: "Leave empty to keep the current one.".into(),
                        action: "Save".into(),
                        tag: editing.clone(),
                        commit_on_blur: false,
                        ..Row::default()
                    });
                    nearby.rows.push(Row {
                        kind: "line".into(),
                        id: "sn-hidden".into(),
                        label: "Hidden network".into(),
                        hint: "It doesn't announce its name, so BOS asks for it by name.".into(),
                        tag: "toggle".into(),
                        checked: current.hidden,
                        ..Row::default()
                    });
                    nearby.rows.push(Row {
                        kind: "leftbutton".into(),
                        id: "sn-done".into(),
                        action: "Done".into(),
                        primary: true,
                        tag: editing.clone(),
                        ..Row::default()
                    });
                } else {
                    nearby
                        .rows
                        .push(row("hint", "That network is no longer saved."));
                }
            }
        }
        nearby.rows.push(Row {
            kind: "leftbutton".into(),
            id: "add-network".into(),
            action: "Add a network".into(),
            icon: crate::icons::commands("plus").into(),
            ..Row::default()
        });
    }
    p = p.push(nearby);
    p = p.push(places_block);

    let mut vpn = group("VPN");
    match &data.vpns {
        Err(error) => {
            vpn.rows.push(row(
                "hint",
                &format!("Couldn't list VPN connections: {error}"),
            ));
        }
        Ok(vpns) if vpns.is_empty() => {
            vpn.rows.push(row(
                "hint",
                "No VPN yet. Add a WireGuard (.conf) or OpenVPN (.ovpn) file from your provider. Tailscale is set per place, above.",
            ));
        }
        Ok(vpns) => {
            for connection in vpns {
                let kind = match connection.kind.as_str() {
                    "wireguard" => "WireGuard",
                    "vpn" => "VPN",
                    "openvpn" => "OpenVPN",
                    other => other,
                };
                let mut hint = kind.to_string();
                if connection.active {
                    hint.push_str(" · connected");
                }
                if connection.autoconnect {
                    hint.push_str(" · connects by itself");
                }
                vpn.rows.push(Row {
                    kind: "item".into(),
                    id: format!("vpn:{}", connection.name),
                    icon: crate::icons::commands("shield-check").into(),
                    label: connection.name.clone(),
                    hint,
                    tag: "toggle".into(),
                    checked: connection.active,
                    ..Row::default()
                });
            }
        }
    }
    vpn.rows.push(Row {
        kind: "leftbutton".into(),
        id: "add-vpn".into(),
        action: "Add VPN".into(),
        icon: crate::icons::commands("plus").into(),
        ..Row::default()
    });
    p = p.push(vpn);

    let mut advanced_rows = vec![disclosure_row(
        "network-advanced",
        "DNS, Tailscale and connection checks",
    )];
    if !view.advanced_open {
        return p.rows("Advanced network settings", advanced_rows);
    }
    let dns_index = DNS_PRESETS
        .iter()
        .position(|(value, _)| *value == data.advanced.dns);
    advanced_rows.push(Row {
        kind: "seg".into(),
        id: "dns-preset".into(),
        label: "DNS".into(),
        hint: "Which servers look up website names on every network.".into(),
        selected: if view.dns_custom {
            DNS_PRESETS.len() as i32
        } else {
            dns_index.unwrap_or(DNS_PRESETS.len()) as i32
        },
        options: DNS_PRESETS
            .iter()
            .map(|(_, label)| (*label).into())
            .chain(std::iter::once("Custom".into()))
            .collect(),
        ..Row::default()
    });
    if view.dns_custom || dns_index.is_none() {
        advanced_rows.push(Row {
            kind: "input".into(),
            id: "adv-dns".into(),
            label: "DNS servers".into(),
            hint: "Separate several with commas.".into(),
            value: data.advanced.dns.clone(),
            action: "Save".into(),
            ..Row::default()
        });
    }
    advanced_rows.push(Row {
        kind: "input".into(),
        id: "adv-exit-node".into(),
        label: "Tailscale exit node".into(),
        hint: "Used by places that send traffic through Tailscale, unless the place names its own."
            .into(),
        value: data.advanced.exit_node.clone(),
        action: "Save".into(),
        ..Row::default()
    });
    advanced_rows.push(Row {
        kind: "input".into(),
        id: "adv-connectivity".into(),
        label: "Sign-in page check".into(),
        hint: "An address that answers when the internet works, used to spot hotel and school sign-in pages."
            .into(),
        value: data.advanced.connectivity_url.clone(),
        action: "Save".into(),
        ..Row::default()
    });
    advanced_rows.push(Row {
        kind: "input".into(),
        id: "adv-ping".into(),
        label: "Reachability check".into(),
        hint: "An address BOS pings to confirm the connection is alive.".into(),
        value: data.advanced.ping_host.clone(),
        action: "Save".into(),
        ..Row::default()
    });
    advanced_rows.push(time_choice(
        "wait-preset",
        "Give up joining a network after",
        WAIT_PRESETS,
        data.advanced.connect_wait,
        false,
    ));
    advanced_rows.push(time_choice(
        "watch-preset",
        "Check the connection every",
        WATCH_PRESETS,
        data.advanced.watch_interval,
        true,
    ));
    advanced_rows.push(Row {
        kind: "line".into(),
        id: "svc-toggle".into(),
        label: "Automatic network switching".into(),
        hint: format!(
            "{} · {} · breadcrumbs",
            if data.service.active {
                "Running"
            } else {
                "Stopped"
            },
            if data.service.enabled {
                "starts at login"
            } else {
                "doesn't start at login"
            }
        ),
        action: if data.service.active {
            "Stop".into()
        } else {
            "Start".into()
        },
        value: "Logs".into(),
        ..Row::default()
    });
    if data.service.active {
        advanced_rows.push(Row {
            kind: "line".into(),
            id: "svc-restart".into(),
            label: "Restart automatic network switching".into(),
            action: "Restart".into(),
            ..Row::default()
        });
    }
    advanced_rows.push(Row {
        kind: "line".into(),
        id: "advanced-editor".into(),
        label: "More connection settings".into(),
        hint: "IP addresses, proxies, wired and mobile connections.".into(),
        action: "Open".into(),
        ..Row::default()
    });
    p.rows("Advanced network settings", advanced_rows)
}

fn place_editor_rows(
    place: &crate::network::Place,
    default_profile: &str,
    saved: &[crate::network::SavedNetwork],
    scans: &[crate::network::Wifi],
    hero_ssid: Option<&str>,
    global_exit: &str,
) -> Vec<Row> {
    let mut join_options = Vec::new();
    for network in saved {
        unique_push(&mut join_options, &network.ssid);
    }
    for ssid in &place.networks {
        unique_push(&mut join_options, ssid);
    }
    let mut place_ssids = Vec::new();
    if let Some(ssid) = hero_ssid {
        unique_push(&mut place_ssids, ssid);
    }
    for net in scans {
        unique_push(&mut place_ssids, &net.ssid);
    }
    let mut detect_options = Vec::new();
    for ssid in join_options
        .iter()
        .filter(|ssid| saved.iter().any(|network| &network.ssid == *ssid))
    {
        unique_push(&mut detect_options, ssid);
    }
    for ssid in &place_ssids {
        unique_push(&mut detect_options, ssid);
    }
    for ssid in &place.networks {
        unique_push(&mut detect_options, ssid);
    }

    let mut rows = vec![
        Row {
            kind: "input".into(),
            id: "pe-name".into(),
            label: "Name".into(),
            value: place.name.clone(),
            action: "Rename".into(),
            tag: place.name.clone(),
            // Name commits through EditorDraft + focus-lost/Done, not the
            // Backup InputBox commit-on-blur path.
            commit_on_blur: false,
            ..Row::default()
        },
        Row {
            kind: "tags".into(),
            id: "pe-networks".into(),
            label: "Join these networks, in this order".into(),
            options: place.networks.clone(),
            ..Row::default()
        },
    ];
    for ssid in join_options
        .iter()
        .filter(|ssid| !place.networks.iter().any(|existing| existing == *ssid))
    {
        rows.push(button(
            &format!("pe-network-pick:{ssid}"),
            ssid,
            "Join at this place",
        ));
    }
    rows.push(Row {
        kind: "line".into(),
        id: "pe-include".into(),
        label: "Also try any other saved network".into(),
        hint: "When none of the networks above are around.".into(),
        tag: "toggle".into(),
        checked: place.include_all,
        ..Row::default()
    });
    rows.push(Row {
        kind: "tags".into(),
        id: "pe-detect".into(),
        label: "Recognise this place when these are nearby".into(),
        options: place.detect.clone(),
        ..Row::default()
    });
    for ssid in detect_options
        .iter()
        .filter(|ssid| !place.detect.iter().any(|existing| existing == *ssid))
    {
        rows.push(button(&format!("pe-detect-pick:{ssid}"), ssid, "Recognise"));
    }
    rows.push(Row {
        kind: "line".into(),
        id: "pe-tailscale".into(),
        label: "Send traffic through Tailscale".into(),
        hint: "Waits for Tailscale before using the network, for example where sites are filtered."
            .into(),
        tag: "toggle".into(),
        checked: place.tailscale,
        ..Row::default()
    });
    if place.tailscale {
        let exit_hint = if global_exit.is_empty() {
            "Name of a Tailscale exit node".to_string()
        } else {
            format!("{global_exit} (the usual one)")
        };
        rows.push(Row {
            kind: "input".into(),
            id: "pe-exit".into(),
            label: "Exit node".into(),
            hint: exit_hint,
            value: place.exit_node.clone(),
            action: "Save".into(),
            ..Row::default()
        });
        let values = bootstrap_values(saved, place);
        let mut labels = vec!["Nothing, connect directly".to_string()];
        labels.extend(values.iter().skip(1).cloned());
        let selected = values
            .iter()
            .position(|value| *value == place.bootstrap)
            .unwrap_or(0) as i32;
        rows.push(Row {
            kind: "choice".into(),
            id: "pe-bootstrap".into(),
            label: "Sign in through first".into(),
            hint: "A network BOS joins first so Tailscale can start, before it moves to the networks above."
                .into(),
            options: labels,
            selected,
            ..Row::default()
        });
    }
    rows.push(Row {
        kind: "line".into(),
        id: "pe-default".into(),
        label: "Use when no place is recognised".into(),
        hint: "The fallback place.".into(),
        tag: "toggle".into(),
        checked: place.name == default_profile,
        enabled: place.name != default_profile,
        ..Row::default()
    });
    rows.push(Row {
        kind: "line".into(),
        id: "pe-remove".into(),
        label: "Remove place".into(),
        action: "Remove".into(),
        enabled: place.name != default_profile,
        ..Row::default()
    });
    rows.push(Row {
        kind: "leftbutton".into(),
        id: "pe-done".into(),
        action: "Done".into(),
        primary: true,
        tag: place.name.clone(),
        ..Row::default()
    });
    rows
}

fn network() -> Page {
    let info = crate::network::info();
    let (places, current_place) = crate::network::places();
    let scans = if info.radio {
        Some(crate::network::scan())
    } else {
        None
    };
    *last_scan_cell().lock().unwrap_or_else(|e| e.into_inner()) = scans.clone().unwrap_or_default();
    let saved = crate::network::breadcrumbs_networks();
    let vpns = crate::network::vpns();
    let advanced = crate::network::advanced();
    let service = crate::network::breadcrumbs_service();
    let data = NetworkData {
        info,
        places,
        current_place,
        saved,
        vpns,
        advanced,
        service,
    };
    let view = NetworkView {
        scans,
        scanning: false,
        pending: network_pending(),
        editing_place: network_editing(),
        saved_edit: network_saved_edit(),
        saved_query: SAVED_QUERY
            .lock()
            .map(|query| query.clone())
            .unwrap_or_default(),
        dns_custom: disclosure_open("dns-custom", false),
        advanced_open: disclosure_open("network-advanced", false),
        saved_open: disclosure_open("saved-networks", false),
    };
    network_page_from(data, view)
}

fn last_scan_cell() -> &'static Mutex<Vec<crate::network::Wifi>> {
    static SCAN: OnceLock<Mutex<Vec<crate::network::Wifi>>> = OnceLock::new();
    SCAN.get_or_init(|| Mutex::new(Vec::new()))
}

fn network_saved_edit_cell() -> &'static Mutex<Option<String>> {
    static SAVED: OnceLock<Mutex<Option<String>>> = OnceLock::new();
    SAVED.get_or_init(|| Mutex::new(None))
}

fn network_saved_edit() -> Option<String> {
    network_saved_edit_cell()
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .clone()
}

fn network_editing_cell() -> &'static Mutex<Option<String>> {
    static EDITING: OnceLock<Mutex<Option<String>>> = OnceLock::new();
    EDITING.get_or_init(|| Mutex::new(None))
}

fn network_editing() -> Option<String> {
    network_editing_cell()
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .clone()
}

/// Leaving a page answers its open questions with no.
pub fn close_questions() {
    *network_pending_cell()
        .lock()
        .unwrap_or_else(|e| e.into_inner()) = None;
    *SNAPSHOT_PANEL.lock().unwrap_or_else(|e| e.into_inner()) = Default::default();
}

fn network_pending_cell() -> &'static Mutex<Option<String>> {
    static PENDING: OnceLock<Mutex<Option<String>>> = OnceLock::new();
    PENDING.get_or_init(|| Mutex::new(None))
}

fn network_pending() -> Option<String> {
    network_pending_cell()
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .clone()
}

static SAVED_QUERY: Mutex<String> = Mutex::new(String::new());
const DNS_PRESETS: [(&str, &str); 4] = [
    ("", "Automatic"),
    ("1.1.1.1", "Cloudflare"),
    ("9.9.9.9", "Quad9"),
    ("8.8.8.8", "Google"),
];
const WAIT_PRESETS: [i64; 6] = [5, 8, 10, 15, 20, 30];
const WATCH_PRESETS: [i64; 6] = [5, 10, 12, 15, 30, 60];

fn time_choices(presets: [i64; 6], current: i64) -> Vec<i64> {
    let mut choices = presets.to_vec();
    choices.push(current);
    choices.sort_unstable();
    choices.dedup();
    choices
}

fn cached_network(ssid: &str) -> Option<crate::network::Wifi> {
    let cached = last_scan_cell()
        .lock()
        .map(|list| list.clone())
        .unwrap_or_default();
    cached.into_iter().find(|net| net.ssid == ssid).or_else(|| {
        crate::network::scan()
            .into_iter()
            .find(|net| net.ssid == ssid)
    })
}

fn join_wifi(ssid: &str, password: Option<&str>) -> Result<(), String> {
    crate::network::connect(ssid, password).map_err(|error| match password {
        Some(_) => format!("Couldn't join {ssid}. Check the password and try again."),
        None => format!("Couldn't join {ssid}: {error}"),
    })
}

/// Commit the place editor's typed Name. Blank, invalid or duplicate names
/// return an error before editing is cleared so the editor stays open and
/// the page status can surface the validation. `close` is true for Done and
/// false for Enter/Rename/blur commits.
fn commit_place_edit_at(
    path: &std::path::Path,
    editing: &mut Option<String>,
    draft: Option<&str>,
    close: bool,
) -> Result<(), String> {
    let Some(old) = editing.clone() else {
        return Ok(());
    };
    if let Some(raw) = draft {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            return Err("Every place needs a name.".into());
        }
        if trimmed != old {
            crate::network::rename_place_at(path, &old, trimmed)?;
            *editing = Some(trimmed.to_string());
        }
    }
    if close {
        *editing = None;
    }
    Ok(())
}

/// Commit the saved-network editor's typed New password. Empty text keeps
/// the stored password; `close` is true for Done and false for Enter/Save or
/// blur. Cancel paths never call this and clear the editor state directly.
fn commit_saved_password_at(
    path: &std::path::Path,
    editing: &mut Option<String>,
    draft: Option<&str>,
    close: bool,
) -> Result<(), String> {
    let Some(ssid) = editing.clone() else {
        return Ok(());
    };
    if let Some(text) = draft {
        if !text.trim().is_empty() {
            let networks = std::fs::read_to_string(path)
                .map(|text| crate::network::parse_networks(&text))
                .unwrap_or_default();
            let Some(current) = networks.iter().find(|network| network.ssid == ssid) else {
                return Err("That network is no longer saved.".into());
            };
            crate::network::save_network_at(path, &ssid, Some(text), current.hidden, Some(&ssid))?;
        }
    }
    if close {
        *editing = None;
    }
    Ok(())
}

fn network_action(id: &str, action: &str, checked: bool) -> Result<(), String> {
    if matches!(id, "network-advanced" | "saved-networks")
        && (action == "action" || action == "action2")
    {
        let open = disclosure_open(id, false);
        disclosure_state().lock().unwrap().insert(id.into(), !open);
        return Ok(());
    }
    if id == "places-tidy" && (action == "action" || action == "confirmed") {
        return crate::network::tidy_places();
    }
    if let Some(query) = action
        .strip_prefix("input:")
        .filter(|_| id == "saved-query")
    {
        *SAVED_QUERY.lock().unwrap() = query.trim().into();
        return Ok(());
    }
    if let Some(text) = action.strip_prefix("blur-place:") {
        if id == "pe-name" {
            let mut editing = network_editing();
            let result = commit_place_edit_at(
                &crate::network::breadcrumbs_path(),
                &mut editing,
                Some(text),
                false,
            );
            *network_editing_cell()
                .lock()
                .unwrap_or_else(|e| e.into_inner()) = editing;
            return result;
        }
        return Ok(());
    }
    if let Some(text) = action.strip_prefix("blur-password:") {
        if id == "sn-password" {
            let mut editing = network_saved_edit();
            let result = commit_saved_password_at(
                &crate::network::networks_path(),
                &mut editing,
                Some(text),
                false,
            );
            *network_saved_edit_cell()
                .lock()
                .unwrap_or_else(|e| e.into_inner()) = editing;
            return result;
        }
        return Ok(());
    }
    if let Some(index) = action
        .strip_prefix("seg:")
        .and_then(|index| index.parse::<usize>().ok())
    {
        match id {
            "dns-preset" => {
                if let Some((value, _)) = DNS_PRESETS.get(index) {
                    crate::network::save_setting("dns", value)?;
                }
                disclosure_state()
                    .lock()
                    .unwrap()
                    .insert("dns-custom".into(), index == DNS_PRESETS.len());
                return Ok(());
            }
            "wait-preset" | "watch-preset" => {
                let advanced = crate::network::advanced();
                let (key, choices) = if id == "wait-preset" {
                    (
                        "connect_wait",
                        time_choices(WAIT_PRESETS, advanced.connect_wait),
                    )
                } else {
                    (
                        "watch_interval",
                        time_choices(WATCH_PRESETS, advanced.watch_interval),
                    )
                };
                let seconds = choices.get(index).ok_or("Unknown timeout option")?;
                return crate::network::save_setting(key, &seconds.to_string());
            }
            "pe-bootstrap" => {
                let editing = network_editing().ok_or("no place is open")?;
                let place = crate::network::places()
                    .0
                    .into_iter()
                    .find(|place| place.name == editing)
                    .ok_or("That place is no longer saved")?;
                let values = bootstrap_values(&crate::network::breadcrumbs_networks(), &place);
                let value = values.get(index).ok_or("Unknown sign-in network")?;
                return crate::network::set_place_string(&editing, "bootstrap", value);
            }
            _ => {}
        }
    }
    if id == "wifi-radio" && action == "toggle" {
        return crate::network::set_radio(!checked);
    }
    if id == "scan" {
        return Ok(());
    }
    if let Some(ssid) = id.strip_prefix("wifi:") {
        if action == "action" {
            let net = cached_network(ssid);
            if net.as_ref().is_some_and(|net| net.secured && !net.known) {
                *network_pending_cell()
                    .lock()
                    .unwrap_or_else(|e| e.into_inner()) = Some(ssid.to_string());
                return Ok(());
            }
            return join_wifi(ssid, None);
        }
        return Ok(());
    }
    if let Some(ssid) = id.strip_prefix("saved:") {
        if action == "action" {
            *network_saved_edit_cell()
                .lock()
                .unwrap_or_else(|e| e.into_inner()) = Some(ssid.to_string());
        }
        if action == "action2" {
            crate::network::forget_network(ssid)?;
            if network_saved_edit().as_deref() == Some(ssid) {
                *network_saved_edit_cell().lock().unwrap() = None;
            }
        }
        return Ok(());
    }
    if id == "add-network" && action == "action" {
        *network_saved_edit_cell()
            .lock()
            .unwrap_or_else(|e| e.into_inner()) = Some(String::new());
        return Ok(());
    }
    if id == "sn-done" {
        let mut editing = network_saved_edit();
        let draft = action.strip_prefix("done-password:");
        let result =
            commit_saved_password_at(&crate::network::networks_path(), &mut editing, draft, true);
        *network_saved_edit_cell()
            .lock()
            .unwrap_or_else(|e| e.into_inner()) = editing;
        return result;
    }
    if id == "sn-add" {
        if let Some(values) = action.strip_prefix("join:") {
            let mut values = values.splitn(3, '\n');
            let hidden = values.next() == Some("true");
            let name = values.next().ok_or("Enter a network name")?;
            let name = name.trim();
            let password = values.next().unwrap_or_default();
            if name.is_empty() {
                return Ok(());
            }
            crate::network::save_network(name, Some(password), hidden, None)?;
            *network_saved_edit_cell().lock().unwrap() = None;
        } else if action == "cancel" {
            *network_saved_edit_cell().lock().unwrap() = None;
        }
        return Ok(());
    }
    if id.starts_with("sn-") {
        let editing = network_saved_edit().unwrap_or_default();
        let current = crate::network::breadcrumbs_networks()
            .into_iter()
            .find(|network| network.ssid == editing);
        match id {
            "sn-ssid" => {
                if let Some(name) = action.strip_prefix("input:") {
                    crate::network::rename_network(&editing, name)?;
                    *network_saved_edit_cell().lock().unwrap() = Some(name.trim().into());
                }
                return Ok(());
            }
            "sn-remove" if action == "action" => {
                crate::network::forget_network(&editing)?;
                *network_saved_edit_cell()
                    .lock()
                    .unwrap_or_else(|e| e.into_inner()) = None;
                return Ok(());
            }
            "sn-hidden" if action == "toggle" => {
                let hidden = current.as_ref().is_some_and(|network| network.hidden);
                return crate::network::save_network(&editing, None, !hidden, Some(&editing));
            }
            "sn-password" => {
                if let Some(text) = action.strip_prefix("input:") {
                    let mut state = network_saved_edit();
                    let result = commit_saved_password_at(
                        &crate::network::networks_path(),
                        &mut state,
                        Some(text),
                        false,
                    );
                    *network_saved_edit_cell()
                        .lock()
                        .unwrap_or_else(|e| e.into_inner()) = state;
                    return result;
                }
                return Ok(());
            }
            _ => {}
        }
    }
    if id == "password" && action == "cancel" {
        *network_pending_cell()
            .lock()
            .unwrap_or_else(|e| e.into_inner()) = None;
        return Ok(());
    }
    if id == "password" && action.starts_with("input:") {
        let password = action.trim_start_matches("input:");
        let ssid = network_pending().ok_or("no network is waiting for a password")?;
        *network_pending_cell()
            .lock()
            .unwrap_or_else(|e| e.into_inner()) = None;
        return join_wifi(&ssid, Some(password));
    }
    if let Some(name) = id.strip_prefix("vpn:") {
        if action == "toggle" {
            return crate::network::vpn_toggle(name, !checked);
        }
        return Ok(());
    }
    if id == "add-vpn" && action == "action" {
        return match crate::network::import_vpn_dialog() {
            Ok(_) => Ok(()),
            Err(error) if error == "cancelled" => Ok(()),
            Err(error) => Err(error),
        };
    }
    if let Some(name) = id.strip_prefix("place:") {
        if action == "action" {
            *network_editing_cell()
                .lock()
                .unwrap_or_else(|e| e.into_inner()) = Some(name.to_string());
        }
        return Ok(());
    }
    if id == "pe-done" {
        let mut editing = network_editing();
        let draft = action.strip_prefix("done-place:");
        let result = commit_place_edit_at(
            &crate::network::breadcrumbs_path(),
            &mut editing,
            draft,
            true,
        );
        *network_editing_cell()
            .lock()
            .unwrap_or_else(|e| e.into_inner()) = editing;
        return result;
    }
    if id == "pe-remove" && action == "action" {
        let name = network_editing();
        if let Some(name) = name {
            let default = crate::network::advanced().default_profile;
            if name == default {
                return Err("Pick another fallback place first".into());
            }
            crate::network::remove_place(&name)?;
            *network_editing_cell()
                .lock()
                .unwrap_or_else(|e| e.into_inner()) = None;
        }
        return Ok(());
    }
    if id.starts_with("pe-") {
        let Some(place) = network_editing() else {
            return Ok(());
        };
        if action == "action" {
            if let Some(ssid) = id.strip_prefix("pe-detect-pick:") {
                return crate::network::add_place_list(&place, "detect", ssid);
            }
            if let Some(ssid) = id.strip_prefix("pe-network-pick:") {
                return crate::network::add_place_list(&place, "networks", ssid);
            }
        }
        let key = match id {
            "pe-tailscale" => Some(("tailscale", true)),
            "pe-include" => Some(("include_all_known", true)),
            _ => None,
        };
        if let Some((key, _)) = key {
            if action == "toggle" {
                let current = crate::network::places()
                    .0
                    .into_iter()
                    .find(|candidate| candidate.name == place)
                    .map(|candidate| {
                        if key == "tailscale" {
                            candidate.tailscale
                        } else {
                            candidate.include_all
                        }
                    })
                    .unwrap_or(false);
                return crate::network::set_place_bool(&place, key, !current);
            }
        }
        if id == "pe-default" && action == "toggle" {
            let default = crate::network::advanced().default_profile;
            if place != default {
                return crate::network::set_default_place(&place);
            }
            return Ok(());
        }
        if id == "pe-default" && action == "action" {
            return Ok(());
        }
        if let Some(text) = action.strip_prefix("tag-add:") {
            let key = match id {
                "pe-networks" => "networks",
                "pe-detect" => "detect",
                _ => return Ok(()),
            };
            return crate::network::add_place_list(&place, key, text);
        }
        if let Some(index) = action
            .strip_prefix("tag-remove:")
            .and_then(|value| value.parse::<usize>().ok())
        {
            let key = match id {
                "pe-networks" => "networks",
                "pe-detect" => "detect",
                _ => return Ok(()),
            };
            return crate::network::remove_place_list(&place, key, index);
        }
        if let Some(text) = action.strip_prefix("input:") {
            return match id {
                "pe-name" => {
                    let mut state = network_editing();
                    let result = commit_place_edit_at(
                        &crate::network::breadcrumbs_path(),
                        &mut state,
                        Some(text),
                        false,
                    );
                    *network_editing_cell()
                        .lock()
                        .unwrap_or_else(|e| e.into_inner()) = state;
                    result
                }
                "pe-exit" => crate::network::set_place_string(&place, "exit_node", text),
                "pe-bootstrap" => crate::network::set_place_string(&place, "bootstrap", text),
                _ => Ok(()),
            };
        }
    }
    if id == "add-place" && action == "action" {
        let name = crate::network::add_place()?;
        *network_editing_cell()
            .lock()
            .unwrap_or_else(|e| e.into_inner()) = Some(name);
        return Ok(());
    }
    if id == "svc-toggle" && action == "action2" {
        return crate::service::open_logs("breadcrumbs.service");
    }
    if id == "svc-toggle" && action == "action" {
        let active = crate::network::breadcrumbs_service().active;
        return crate::network::service_action(if active { "stop" } else { "start" });
    }
    if id == "svc-restart" && action == "action" {
        return crate::network::service_action("restart");
    }
    if id == "advanced-editor" && action == "action" {
        crate::network::open_editor();
        return Ok(());
    }
    if action.starts_with("input:") {
        let value = action.trim_start_matches("input:");
        let key = match id {
            "adv-dns" => Some("dns"),
            "adv-exit-node" => Some("exit_node"),
            "adv-connectivity" => Some("connectivity_url"),
            "adv-ping" => Some("ping_host"),
            "adv-wait" => Some("connect_wait"),
            "adv-watch" => Some("watch_interval"),
            _ => None,
        };
        if let Some(key) = key {
            return crate::network::save_setting(key, value);
        }
    }
    Ok(())
}

// ----------------------------------------------------------------------- mouse

const FOLLOW_MOUSE_MODES: [(&str, &str); 4] = [
    ("0", "Click to focus"),
    ("1", "Follow mouse"),
    ("2", "Follow, keep focus on click"),
    ("3", "Mouse and keys independent"),
];

/// A setting in hypr/settings.json that this app edits alongside its own
/// managed files. Unknown keys and comments-free JSON siblings are kept.
fn save_hypr_setting(key: &str, value: serde_json::Value) -> Result<(), String> {
    let path = config_dir().join("hypr/settings.json");
    let mut stored = match std::fs::read_to_string(&path) {
        Ok(text) => {
            serde_json::from_str::<serde_json::Value>(&text).map_err(|error| error.to_string())?
        }
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => serde_json::json!({}),
        Err(error) => return Err(error.to_string()),
    };
    stored
        .as_object_mut()
        .ok_or("appearance settings must be a JSON object")?
        .insert(key.into(), value);
    crate::config::atomic_write(
        &path,
        &serde_json::to_string_pretty(&stored).map_err(|error| error.to_string())?,
    )
    .map_err(|error| error.to_string())?;
    crate::util::hypr_reload();
    Ok(())
}

fn follow_mouse() -> i64 {
    std::fs::read_to_string(config_dir().join("hypr/settings.json"))
        .ok()
        .and_then(|text| serde_json::from_str::<serde_json::Value>(&text).ok())
        .and_then(|config| {
            config
                .get("follow_mouse")?
                .as_i64()
                .or_else(|| config.get("follow_mouse")?.as_str()?.parse().ok())
        })
        .unwrap_or(1)
}

fn mouse() -> Page {
    let mut p = page(
        "mouse",
        "Devices",
        "Mouse & touchpad",
        "Pointer speed, scrolling and touchpad gestures.",
    );
    let prefs = desktop_prefs();
    p = p.rows(
        "Pointer",
        vec![Row {
            kind: "slider".into(),
            id: "speed".into(),
            label: "Speed".into(),
            value: if prefs.pointer_speed.abs() < 0.001 {
                "Normal".into()
            } else {
                format!(
                    "{}{:.0}%",
                    if prefs.pointer_speed > 0.0 { "+" } else { "" },
                    prefs.pointer_speed * 100.0
                )
            },
            amount: prefs.pointer_speed as f32,
            min: -1.0,
            max: 1.0,
            ..Row::default()
        }],
    );
    p = p.rows(
        "Touchpad",
        vec![
            toggle("tap", "Tap to click", "", prefs.tap_to_click),
            toggle("natural", "Natural scrolling", "", prefs.natural_scroll),
            toggle(
                "disable-typing",
                "Disable while typing",
                "",
                prefs.disable_while_typing,
            ),
            Row {
                kind: "choice".into(),
                id: "click-method".into(),
                label: "Click method".into(),
                value: if prefs.click_method == "buttonareas" {
                    "Bottom corners".into()
                } else {
                    "Click with fingers".into()
                },
                selected: if prefs.click_method == "buttonareas" {
                    1
                } else {
                    0
                },
                options: vec!["Click with fingers".into(), "Bottom corners".into()],
                ..Row::default()
            },
            Row {
                kind: "slider".into(),
                id: "scroll-factor".into(),
                label: "Scroll speed".into(),
                value: format!("{}%", (prefs.scroll_factor * 100.0).round() as i64),
                amount: prefs.scroll_factor as f32,
                min: 0.1,
                max: 5.0,
                ..Row::default()
            },
        ],
    );
    let focus = follow_mouse();
    p = p.rows(
        "Windows",
        vec![Row {
            kind: "choice".into(),
            id: "follow-mouse".into(),
            label: "Focus".into(),
            hint: "Which window gets your typing.".into(),
            options: FOLLOW_MOUSE_MODES
                .iter()
                .map(|(_, label)| (*label).into())
                .collect(),
            selected: FOLLOW_MOUSE_MODES
                .iter()
                .position(|(value, _)| *value == focus.to_string())
                .unwrap_or(1) as i32,
            ..Row::default()
        }],
    );
    p
}

// ------------------------------------------------------------------------ lock

fn lock_custom_cell() -> &'static Mutex<bool> {
    static CUSTOM: OnceLock<Mutex<bool>> = OnceLock::new();
    CUSTOM.get_or_init(|| Mutex::new(false))
}

fn lock_fonts(current: &str) -> Vec<String> {
    let mut fonts: Vec<String> = Vec::new();
    for font in std::iter::once(current).chain(LOCK_FONTS.iter().copied()) {
        if !font.is_empty() && !fonts.iter().any(|existing| existing == font) {
            fonts.push(font.to_string());
        }
    }
    fonts
}

fn is_custom_clock(format: &str) -> bool {
    !matches!(format, "%H:%M" | "%H:%M:%S" | "%I:%M %p" | "%I:%M:%S %p")
}

fn lock_from(cfg: &LockConf, custom: bool, has_example: bool) -> Page {
    let mut p = page(
        "lock",
        "Personalise",
        "Lock screen",
        "What you see when the screen locks.",
    );
    let mut rows = vec![Row {
        kind: "seg".into(),
        id: "background".into(),
        label: "Background".into(),
        options: vec!["Picture".into(), "Colour".into()],
        selected: match cfg.background_mode.as_str() {
            "image" => 0,
            "color" => 1,
            _ => -1,
        },
        ..Row::default()
    }];
    if cfg.background_mode == "image" {
        rows.push(Row {
            kind: "button".into(),
            id: "lock-browse".into(),
            label: "Picture".into(),
            hint: cfg
                .background_path
                .rsplit('/')
                .next()
                .filter(|name| !name.is_empty())
                .unwrap_or("None chosen")
                .into(),
            action: "Choose…".into(),
            tag: "solid".into(),
            ..Row::default()
        });
    }
    if custom {
        rows.push(Row {
            kind: "input".into(),
            id: "clock-custom".into(),
            label: "Clock".into(),
            hint: "Custom format".into(),
            value: cfg.clock_format.clone(),
            placeholder: "%H:%M".into(),
            action: "Reset".into(),
            tag: "action".into(),
            ..Row::default()
        });
    } else {
        rows.push(Row {
            kind: "seg".into(),
            id: "clock".into(),
            label: "Clock".into(),
            options: vec!["24-hour".into(), "12-hour".into()],
            selected: if cfg.clock_format.contains("%I") {
                1
            } else {
                0
            },
            ..Row::default()
        });
        rows.push(toggle(
            "seconds",
            "Show seconds",
            "",
            cfg.clock_format.contains("%S"),
        ));
    }
    let waits = wait_values(cfg.fail_timeout_ms);
    rows.push(Row {
        kind: "seg".into(),
        id: "fail-timeout".into(),
        label: "After a wrong password, wait".into(),
        options: waits.iter().map(|ms| wait_label(*ms)).collect(),
        selected: waits
            .iter()
            .position(|ms| *ms == cfg.fail_timeout_ms)
            .unwrap_or(0) as i32,
        ..Row::default()
    });
    let fonts = lock_fonts(&cfg.font_family);
    rows.push(Row {
        kind: "choice".into(),
        id: "font".into(),
        label: "Font".into(),
        options: fonts.clone(),
        selected: fonts
            .iter()
            .position(|font| *font == cfg.font_family)
            .unwrap_or(0) as i32,
        ..Row::default()
    });
    p = p.rows("Look", rows);
    p = p.bare(vec![Row {
        kind: "leftbutton".into(),
        id: "lock-now".into(),
        label: "Lock now to preview".into(),
        action: "Lock now to preview".into(),
        icon: crate::icons::commands("lock").into(),
        tag: "regular".into(),
        ..Row::default()
    }]);
    let mut advanced = vec![disclosure_row("lock-advanced", "Advanced")];
    if disclosure_open("lock-advanced", false) {
        advanced.push(Row {
            kind: "line".into(),
            id: "clock-customise".into(),
            label: "Clock format".into(),
            hint: "Write your own, like %A %H:%M for the weekday too.".into(),
            action: "Customise".into(),
            tag: "plain".into(),
            ..Row::default()
        });
        advanced.push(Row {
            kind: "line".into(),
            id: "open-lock-config".into(),
            label: "Settings file".into(),
            hint: "Every lock screen option, in a text editor.".into(),
            action: "Open".into(),
            value: if has_example {
                "Example".into()
            } else {
                String::new()
            },
            ..Row::default()
        });
    }
    p.bare(advanced)
}

fn lock() -> Page {
    let cfg = breadlock_conf();
    let custom = is_custom_clock(&cfg.clock_format)
        || *lock_custom_cell()
            .lock()
            .unwrap_or_else(|error| error.into_inner());
    lock_from(&cfg, custom, example_path().is_some())
}

fn wait_values(current: i64) -> Vec<i64> {
    let mut values = vec![500, 1000, 2000, current];
    values.sort_unstable();
    values.dedup();
    values
}

fn wait_label(ms: i64) -> String {
    match ms {
        0 => "Don't wait".into(),
        500 => "Half a second".into(),
        1000 => "1 second".into(),
        _ => format!("{} seconds", ms as f64 / 1000.0),
    }
}

fn example_path() -> Option<&'static str> {
    [
        "/usr/share/doc/breadlock/breadlock.example.toml",
        "/usr/share/breadlock/breadlock.example.toml",
        "/usr/share/doc/breadlock/examples/breadlock.example.toml",
    ]
    .into_iter()
    .find(|path| std::path::Path::new(path).is_file())
}

type LockConf = crate::lock::Config;

fn breadlock_conf() -> LockConf {
    crate::lock::load().unwrap_or_default()
}

const LOCK_FONTS: [&str; 4] = ["Varela Round", "Outfit", "Inter", "Noto Sans"];

fn privacy() -> Page {
    let mut p = page(
        "privacy",
        "System",
        "Privacy & security",
        "Who can reach this computer, and what apps can do.",
    );
    // The shipping hub stacks every tab's section; it draws no tab strip.
    privacy_bugs(privacy_firewall(p))
}

fn privacy_firewall(mut p: Page) -> Page {
    let mut firewall = group("Firewall");
    let active = crate::firewall::service_active();
    firewall.rows = vec![toggle(
        "firewall-on",
        "Firewall",
        match active {
            Some(true) => "Unknown connections are blocked.",
            Some(false) => "Off. Anything on the network can try to connect.",
            None => "The firewall service could not be checked.",
        },
        active == Some(true),
    )];
    match crate::firewall::status() {
        Some(status) => {
            let allowed_specs: Vec<String> = status
                .rules
                .iter()
                .filter(|(_, text)| text.contains("ALLOW"))
                .filter_map(|(_, text)| text.split_whitespace().next().map(str::to_string))
                .collect();
            for (index, (name, hint, specs)) in [
                (
                    "Remote login (SSH)",
                    "Others can open a terminal on this computer.",
                    &["22/tcp"][..],
                ),
                (
                    "LocalSend",
                    "Receive files from nearby devices.",
                    &["53317/tcp", "53317/udp"][..],
                ),
                (
                    "KDE Connect",
                    "Phone link.",
                    &["1714:1764/tcp", "1714:1764/udp"][..],
                ),
                (
                    "Tailscale",
                    "Faster direct connections on your private network.",
                    &["41641/udp"][..],
                ),
            ]
            .into_iter()
            .enumerate()
            {
                firewall.rows.push(toggle(
                    &format!("firewall-app-{index}"),
                    name,
                    hint,
                    specs
                        .iter()
                        .all(|spec| allowed_specs.iter().any(|rule| rule == spec)),
                ));
            }
            firewall.rows.push(disclosure_row(
                "firewall-advanced",
                "Advanced firewall rules",
            ));
            if disclosure_open("firewall-advanced", false) {
                if status.rules.is_empty() {
                    firewall.rows.push(Row {
                        kind: "hint".into(),
                        id: "firewall-rules".into(),
                        label: if status.active {
                            "No extra rules. Only the defaults apply.".into()
                        } else {
                            "No rules while the firewall is off.".into()
                        },
                        ..Row::default()
                    });
                }
                for (number, text) in status.rules {
                    firewall.rows.push(Row {
                        kind: "line".into(),
                        id: format!("firewall-rule-{number}"),
                        label: text,
                        hint: format!("Rule {number}"),
                        action: "Remove".into(),
                        ..Row::default()
                    });
                }
                firewall.rows.push(Row {
                    kind: "input".into(),
                    id: "firewall-add".into(),
                    label: "Allow a port".into(),
                    hint: "Like 22 or 8080/tcp. Ranges need a protocol.".into(),
                    value: String::new(),
                    action: "Add".into(),
                    ..Row::default()
                });
            }
        }
        None => {
            // Same unchecked state as the shipping page: one row with a
            // Check firewall button instead of a switch, because nothing
            // privileged has been read yet.
            firewall.rows = vec![
                Row {
                    kind: "line".into(),
                    id: "firewall-check".into(),
                    label: "Firewall".into(),
                    hint: match active {
                        Some(true) => "The firewall is on. Rule details haven't been checked yet.",
                        Some(false) => "The firewall is off. Rule details haven't been checked yet.",
                        None => "Not checked yet.",
                    }
                    .into(),
                    action: "Check firewall".into(),
                    ..Row::default()
                },
                Row {
                    kind: "hint".into(),
                    id: "firewall-note".into(),
                    label: "Reading the numbered rules asks for the admin password because ufw only reports them to root. Nothing is checked until you press the button.".into(),
                    ..Row::default()
                },
            ];
        }
    }
    p = p.push(firewall);

    p
}

static DISCARD_QUEUE_PROMPT: std::sync::atomic::AtomicBool =
    std::sync::atomic::AtomicBool::new(false);

fn privacy_bugs(mut p: Page) -> Page {
    let bug = crate::breadbug::load();
    let mut reports = group("Bug reports");
    if !bug.installed {
        // The shipping page shows a centred empty state above the group.
        let mut empty = Block {
            kind: "empty".into(),
            icon: crate::icons::commands("bug").into(),
            title: "breadbug is not installed".into(),
            hint: "Update bread from Updates to get the bug reporter.".into(),
            ..Block::default()
        };
        empty.rows.clear();
        p = p.push(empty);
    }
    reports.rows.extend([
        toggle(
            "bug-upload",
            "Allow sending bug reports",
            "Off by default. Even when on, each report is only sent when you press Send.",
            bug.upload,
        ),
        toggle(
            "bug-notify",
            "Tell me when a bug I reported is fixed",
            "Checks only the reports you sent, once a day, and only while sending is on.",
            bug.notify,
        ),
        Row {
            kind: "line".into(),
            id: "bug-open".into(),
            label: "Report a problem now".into(),
            hint: "The same as pressing Super + Shift + B.".into(),
            action: "Open the reporter".into(),
            enabled: bug.installed,
            ..Row::default()
        },
    ]);
    p = p.push(reports);

    // Turning sending off with reports waiting asks first (BSET-133 logic,
    // BSET-136): the toggle handler holds the save until the user chooses.
    let queued = crate::breadbug::queued();
    if DISCARD_QUEUE_PROMPT.load(std::sync::atomic::Ordering::Relaxed) && queued > 0 {
        p = p.rows(
            "Discard the waiting reports?",
            vec![
                button(
                    "bug-discard-queue",
                    &crate::breadbug::discard_queue_message(queued),
                    "Discard them",
                ),
                button(
                    "bug-keep-queue",
                    "Keep them waiting until sending is turned back on.",
                    "Keep them",
                ),
            ],
        );
    }

    let mut included = group("Apps included in reports");
    let choices = crate::breadbug::app_choices(&bug.excluded);
    if choices.is_empty() {
        included
            .rows
            .push(row("hint", "Apps appear here once they are installed."));
    }
    for choice in &choices {
        included.rows.push(toggle(
            &format!("bug-app-{}", choice.id),
            &choice.id,
            if choice.installed {
                ""
            } else {
                "Not installed"
            },
            !choice.excluded,
        ));
    }
    included.rows.push(row(
        "hint",
        "An app you turn off here has nothing stored about it, and its existing data is deleted.",
    ));
    p = p.push(included);

    let mut contains = group("What a report contains");
    for paragraph in crate::breadbug::CONSENT_TEXT.split("\n\n") {
        let text = paragraph.split_whitespace().collect::<Vec<_>>().join(" ");
        if !text.is_empty() {
            contains.rows.push(row("hint", &text));
        }
    }
    contains.rows.push(Row {
        kind: "line".into(),
        id: "bug-privacy".into(),
        label: "Full privacy statement".into(),
        hint: "What is collected, what is removed, and what happens after you send.".into(),
        action: "Read it".into(),
        ..Row::default()
    });
    p = p.push(contains);

    let mut mine = group("Your reports");
    let reports = crate::breadbug::history();
    if reports.is_empty() {
        mine.rows = vec![row("hint", "No reports sent or saved yet.")];
    } else {
        mine.rows = reports
            .into_iter()
            .take(12)
            .map(|report| {
                let mut detail: Vec<String> = vec![unix_stamp(report.when)];
                if report.kind == "sent" && !report.status.is_empty() {
                    let mut status = report.status.clone();
                    if let Some(fixed) = &report.fixed_in {
                        status.push_str(&format!(" in {fixed}"));
                    }
                    detail.push(status);
                }
                if let Some(path) = &report.path {
                    detail.push(path.clone());
                }
                let can_delete = report.kind == "sent" && report.receipt.is_some();
                Row {
                    kind: "line".into(),
                    id: match &report.receipt {
                        Some(receipt) if can_delete => format!("bug-delete-{receipt}"),
                        _ => format!("bug-report-{}", report.when),
                    },
                    label: format!(
                        "{}: {}",
                        report.app,
                        if report.kind == "sent" {
                            "sent"
                        } else {
                            "saved to a file"
                        }
                    ),
                    hint: detail.join(" · "),
                    action: if can_delete {
                        "Delete from server".into()
                    } else {
                        String::new()
                    },
                    tag: if can_delete {
                        "confirm-explicit".into()
                    } else {
                        String::new()
                    },
                    detail: if can_delete {
                        "Delete this report from the server? This cannot be undone.".into()
                    } else {
                        String::new()
                    },
                    ..Row::default()
                }
            })
            .collect();
    }
    p = p.push(mine);

    let mut local = group("On this computer");
    local.rows = vec![
        Row {
            kind: "line".into(),
            id: "bug-wipe".into(),
            label: "Stored logs and crash information".into(),
            hint: format!(
                "{}. Kept only on this computer until you send a report.",
                size(Some(crate::breadbug::store_bytes()))
            ),
            action: "Delete local data".into(),
            tag: "confirm-explicit".into(),
            detail: crate::breadbug::WIPE_CONFIRM_MESSAGE.into(),
            ..Row::default()
        },
        Row {
            kind: "line".into(),
            id: "bug-folder".into(),
            label: "Saved reports".into(),
            hint: format!(
                "{} stored. ~/.local/state/bread/breadbug",
                size(Some(crate::breadbug::store_bytes()))
            ),
            action: "Open".into(),
            ..Row::default()
        },
        Row {
            kind: "input".into(),
            id: "bug-store-cap".into(),
            label: "Storage cap (MiB)".into(),
            hint: "Older logs are dropped first once the store reaches this size. The default is 32 MiB; deleting local data is the way to free space now.".into(),
            value: (bug.store_cap_bytes >> 20).to_string(),
            ..Row::default()
        },
        Row {
            kind: "line".into(),
            id: "bug-clear".into(),
            label: "Waiting to be sent".into(),
            hint: if queued == 0 {
                "Nothing is waiting.".into()
            } else {
                format!("{queued} report(s) will be retried while sending is on.")
            },
            action: if queued > 0 { "Discard".into() } else { String::new() },
            tag: "confirm-explicit".into(),
            detail: "Discard the reports waiting to be sent?".into(),
            enabled: queued > 0,
            ..Row::default()
        },
    ];
    p = p.push(local);
    p
}

fn firewall_action(id: &str, action: &str) -> Result<(), String> {
    if id == "firewall-advanced" && action == "action" {
        let open = disclosure_open(id, false);
        disclosure_state().lock().unwrap().insert(id.into(), !open);
        return Ok(());
    }
    if id == "firewall-check" && action == "action" {
        return crate::firewall::refresh();
    }
    if let Some(index) = id.strip_prefix("firewall-app-") {
        if action == "toggle" {
            let apps: [&[&str]; 4] = [
                &["22/tcp"],
                &["53317/tcp", "53317/udp"],
                &["1714:1764/tcp", "1714:1764/udp"],
                &["41641/udp"],
            ];
            let specs = apps
                .get(index.parse::<usize>().unwrap_or(99))
                .ok_or("unknown firewall app")?;
            let status = crate::firewall::status().ok_or("Check the firewall first")?;
            let allowed: Vec<String> = status
                .rules
                .iter()
                .filter(|(_, text)| text.contains("ALLOW"))
                .filter_map(|(_, text)| text.split_whitespace().next().map(str::to_string))
                .collect();
            let open = specs
                .iter()
                .all(|spec| allowed.iter().any(|rule| rule == spec));
            for spec in specs.iter() {
                if open {
                    crate::firewall::remove_allow(spec)?;
                } else {
                    crate::firewall::add_rule(spec)?;
                }
            }
            crate::firewall::refresh()?;
        }
        return Ok(());
    }
    if let Some(number) = id.strip_prefix("firewall-rule-") {
        if action == "action" {
            crate::firewall::remove_rule(number)?;
            return crate::firewall::refresh();
        }
    }
    if id == "firewall-add" && action.starts_with("input:") {
        crate::firewall::add_rule(action.trim_start_matches("input:"))?;
        return crate::firewall::refresh();
    }
    if id == "firewall-on" && action == "toggle" {
        let active = crate::firewall::status()
            .ok_or("Check the firewall first")?
            .active;
        crate::firewall::set_enabled(!active)?;
        return crate::firewall::refresh();
    }
    if id == "firewall-state" && action == "action" {
        return crate::firewall::refresh();
    }
    Ok(())
}

// --------------------------------------------------------------------- updates

static UPDATE_CONFIRMATION: std::sync::atomic::AtomicBool =
    std::sync::atomic::AtomicBool::new(false);

/// Firmware.svelte:95-118 "Device firmware" group, shared by the stacked
/// section on Updates and the standalone Firmware page: hardware devices
/// on the main list in fwupd order, Secure Boot certificate lists grouped
/// in a disclosure whose count is the grouped entries, then the foot row
/// with Check for firmware updates and (only when any device is listed,
/// certificates included) the primary Install firmware updates button.
/// Row ids keep the caller's prefix so existing action routing is intact.
fn device_firmware_block(
    devices: &[crate::updates::Firmware],
    prefix: &str,
    disclosure_id: &str,
    foot_id: &str,
) -> Block {
    let (regular, databases) = crate::updates::split_firmware(devices);
    let mut block = group("Device firmware");
    if regular.is_empty() {
        block.rows.push(Row {
            kind: "hint".into(),
            id: format!("{prefix}-none"),
            label: "No parts of this computer can update their firmware from here.".into(),
            ..Row::default()
        });
    }
    for device in &regular {
        block.rows.push(Row {
            kind: "line".into(),
            id: format!("{prefix}-{}", device.name),
            label: device.name.clone(),
            hint: format!("Version {}", device.version),
            ..Row::default()
        });
    }
    if !databases.is_empty() {
        let open = disclosure_open(disclosure_id, false);
        block.rows.push(Row {
            kind: "disclosure".into(),
            id: disclosure_id.into(),
            label: format!("Secure Boot certificate lists ({})", databases.len()),
            action: if open { "Hide" } else { "Show" }.into(),
            ..Row::default()
        });
        if open {
            block.rows.push(Row {
                kind: "hint".into(),
                id: format!("{disclosure_id}-hint"),
                label: "Lists of trusted and revoked boot software. They update together with the firmware.".into(),
                no_separator: true,
                ..Row::default()
            });
            for device in &databases {
                block.rows.push(Row {
                    kind: "line".into(),
                    id: format!("{disclosure_id}-{}", device.name),
                    label: device.name.clone(),
                    hint: format!("Version {}", device.version),
                    ..Row::default()
                });
            }
        }
    }
    block.rows.push(Row {
        kind: "firmware-foot".into(),
        id: foot_id.into(),
        label: "Check for firmware updates".into(),
        value: if devices.is_empty() {
            String::new()
        } else {
            "Install firmware updates".into()
        },
        no_separator: true,
        ..Row::default()
    });
    block
}

/// Channel.svelte:56-71 "Bread apps channel": group hint, the segmented
/// control on its own full-width row (segrow), the current channel's
/// explanatory line under it, then the Update bread apps now button.
/// `current` is the bakery track (stable/beta/dev) or the caller-formatted
/// error text. Unknown track names select nothing and show no blurb,
/// matching BLURBS[track.current] ?? "" in Svelte.
fn channel_block(seg_id: &str, update_id: &str, current: Result<String, String>) -> Block {
    let mut block = group("Bread apps channel");
    block.hint = "How new the bread apps you get are. Nothing changes until you update.".into();
    match current {
        Ok(current) => {
            let selected = match current.as_str() {
                "stable" => 0,
                "beta" => 1,
                "dev" => 2,
                _ => -1,
            };
            block.rows.push(Row {
                kind: "segrow".into(),
                id: seg_id.into(),
                options: vec!["Stable".into(), "Beta".into(), "Development".into()],
                selected,
                no_separator: true,
                ..Row::default()
            });
            let blurb = match current.as_str() {
                "stable" => "Finished releases. The safest choice.",
                "beta" => "Releases being tested before they become stable.",
                "dev" => "Every change as soon as it is made. Newest, and sometimes broken.",
                _ => "",
            };
            if !blurb.is_empty() {
                block.rows.push(Row {
                    kind: "hint".into(),
                    id: format!("{seg_id}-blurb"),
                    label: blurb.into(),
                    tag: "plain".into(),
                    no_separator: true,
                    ..Row::default()
                });
            }
        }
        Err(error) => {
            block.rows.push(Row {
                kind: "hint".into(),
                id: format!("{seg_id}-error"),
                label: error,
                tag: "plain".into(),
                no_separator: true,
                ..Row::default()
            });
        }
    }
    block.rows.push(Row {
        kind: "leftbutton".into(),
        id: update_id.into(),
        action: "Update bread apps now".into(),
        // Firmware/Channel foot buttons in Svelte are .btn.small (surface
        // fill, not ghost); tag "solid" renders the leftbutton that way.
        tag: "solid".into(),
        no_separator: true,
        ..Row::default()
    });
    block
}

/// FirmwareDeviceList.svelte's short(): "0.9.1-dev.20261002094801+63126c4"
/// becomes "Version 0.9.1 (dev build)". The leading digit/dot run is the
/// version even when the rest is not (a drive firmware string starting
/// with a digit shows that digit), exactly as the unanchored regex does.
fn short_version(value: &str) -> String {
    let digits: usize = value
        .chars()
        .take_while(|c| c.is_ascii_digit() || *c == '.')
        .count();
    if digits == 0 {
        return value.to_string();
    }
    let (head, rest) = value.split_at(digits);
    // The regex suffix [.\d]* may match empty, so "-devanything" still
    // captures "dev" as the channel and the rest is ignored.
    for channel in ["dev", "beta", "rc"] {
        if rest
            .strip_prefix('-')
            .is_some_and(|r| r.starts_with(channel))
        {
            return format!("Version {head} ({channel} build)");
        }
    }
    format!("Version {head}")
}

/// Updates.svelte's hero card (heroState in updateHero.ts): a failed check
/// is never "up to date", firmware-only reads as its own headline, and any
/// package total reads ready even when a check also failed. The icon tile
/// follows the same branch: alert for the failed headline, check only for
/// the current headline, download for everything else (checking, ready and
/// firmware-only included). Tag "update-hero" marks the block for the
/// renderer: its Check again button is the ghost small one and the busy
/// states swap the headline copy (Updates.svelte:144-161).
fn updates_hero_block(
    system: usize,
    bread: usize,
    firmware_count: usize,
    system_failed: bool,
    bread_failed: bool,
    kernel: bool,
    snapshot_note: &str,
) -> Block {
    let total = system + bread;
    let failed = system_failed || bread_failed;
    let firmware_sentence = if firmware_count == 0 {
        String::new()
    } else {
        format!(
            " {} firmware {} can be checked on the Firmware page.",
            firmware_count,
            if firmware_count == 1 {
                "device"
            } else {
                "devices"
            }
        )
    };
    let mut h = if total == 0 && failed {
        let mut failed_parts = Vec::new();
        if system_failed {
            failed_parts.push("system packages");
        }
        if bread_failed {
            failed_parts.push("bread apps");
        }
        let parts = failed_parts.join(" and ");
        hero(
            "Couldn't check for updates",
            &format!(
                "BOS couldn't check {parts}. Check your connection and try again. Details are below."
            ),
        )
    } else if total == 0 && firmware_count > 0 {
        hero(
            "No package updates",
            &format!(
                "{} firmware {} can be checked on the Firmware page.",
                firmware_count,
                if firmware_count == 1 {
                    "device"
                } else {
                    "devices"
                }
            ),
        )
    } else if total == 0 {
        hero("You're up to date", "System and bread apps are current.")
    } else {
        hero(
            &format!(
                "{total} {} ready",
                if total == 1 { "update" } else { "updates" }
            ),
            &format!(
                "{}{}{}.{}",
                if system == 0 {
                    String::new()
                } else {
                    format!(
                        "{} system {}",
                        system,
                        if system == 1 { "package" } else { "packages" }
                    )
                },
                if bread == 0 {
                    String::new()
                } else {
                    format!(
                        "{}{} bread {}",
                        if system == 0 { "" } else { " and " },
                        bread,
                        if bread == 1 { "app" } else { "apps" }
                    )
                },
                format!(
                    "{snapshot_note}{}",
                    if kernel {
                        " · includes a new kernel, restart after"
                    } else {
                        ""
                    }
                ),
                firmware_sentence
            ),
        )
    };
    h.icon = crate::icons::commands(if total == 0 && failed {
        "alert"
    } else if total == 0 && firmware_count == 0 {
        "check"
    } else {
        "download"
    })
    .into();
    h.tag = "update-hero".into();
    h.value = "Check again".into();
    if total > 0 || firmware_count > 0 {
        h.action = "Update everything".into();
        h.primary = true;
    }
    h
}

/// One "Bread apps" row from Updates.svelte:189-197. The hint is
/// short(latest), the same Version formatting FirmwareDeviceList uses, not
/// the raw bakery target string (system package rows keep the raw latest,
/// Updates.svelte:204).
fn bakery_update_row(update: &crate::updates::Pending) -> Row {
    Row {
        kind: "line".into(),
        id: format!("upd:bakery:{}", update.name),
        label: update.name.clone(),
        hint: short_version(&update.latest),
        action: "Update".into(),
        ..Row::default()
    }
}

fn updates() -> Page {
    let mut p = page(
        "updates",
        "System",
        "Updates",
        "Keep your system, bread apps and firmware up to date.",
    );
    let pacman = crate::updates::pacman_updates();
    let bakery = crate::updates::bakery_updates();
    let firmware_result = crate::updates::firmware();
    let firmware = firmware_result.as_deref().unwrap_or_default();
    let (pacman, pacman_error) = match pacman {
        Ok(list) => (list, None),
        Err(error) => (Vec::new(), Some(error)),
    };
    let (bakery, bakery_error) = match bakery {
        Ok(list) => (list, None),
        Err(error) => (Vec::new(), Some(error)),
    };
    let total = pacman.len() + bakery.len();
    let kernel = pacman
        .iter()
        .any(|update| update.name == "linux" || update.name.starts_with("linux-"));
    let failed = pacman_error.is_some() || bakery_error.is_some();
    // Mirror Updates.svelte's summary: parts, snapshot note, kernel, then
    // the firmware sentence, with the shipping failed-parts headline.
    let (snapshots_configured, snapshots_live) = crate::backup::snapshot_available();
    let snapshot_note = if snapshots_live {
        " · snapshots aren't available in a live session"
    } else if !snapshots_configured {
        ""
    } else {
        " · a safety snapshot is taken first"
    };
    let h = updates_hero_block(
        pacman.len(),
        bakery.len(),
        firmware.len(),
        pacman_error.is_some(),
        bakery_error.is_some(),
        kernel,
        &snapshot_note,
    );
    p = p.push(h);

    if UPDATE_CONFIRMATION.load(std::sync::atomic::Ordering::Relaxed) {
        // The shipping confirmAction wording for the same gate.
        let (_, live) = crate::backup::snapshot_available();
        let message = if live {
            "Snapshots aren't available in a live session. Continue updating without a system snapshot?"
        } else {
            "No root snapshot configuration was found. Continue updating without a system snapshot?"
        };
        p = p.rows(
            "Update without a snapshot?",
            vec![
                button("update-without-snapshot", message, "Update anyway"),
                button("cancel-update", "Leave the system unchanged", "Cancel"),
            ],
        );
    }

    if let Some(offer) = crate::nvidia::read_offer() {
        let mut graphics = group("Graphics driver");
        graphics.rows = vec![Row {
            kind: "line".into(),
            id: "nvidia-setup".into(),
            label: offer.gpu.clone(),
            hint: if offer.installed {
                "The NVIDIA driver is installed. Restart to use it.".into()
            } else {
                format!(
                    "{} Installs the NVIDIA driver; restart afterwards.",
                    offer.reason
                )
            },
            action: if offer.installed {
                "Set up again"
            } else {
                "Install driver"
            }
            .into(),
            // Updates.svelte:179: the install button is primary until the
            // driver is in; "Set up again" afterwards is a plain small one.
            primary: !offer.installed,
            ..Row::default()
        }];
        p = p.push(graphics);
    }

    // Updates.svelte:184 renders this group only when a list or a check
    // error exists; with everything current there is no group at all.
    let mut what = group("What will update");
    if let Some(error) = &pacman_error {
        what.rows.push(Row {
            kind: "error".into(),
            id: "pacman-error".into(),
            label: format!("Couldn't check system updates: {error}"),
            ..Row::default()
        });
    }
    if let Some(error) = &bakery_error {
        what.rows.push(Row {
            kind: "error".into(),
            id: "bakery-error".into(),
            label: format!("Couldn't check bread app updates: {error}"),
            ..Row::default()
        });
    }
    // No firmware error row: the shipping status treats a failed firmware
    // check as an empty list, and fwupdmgr's raw JSON error (which is what
    // firmware_result carries here) must not be dumped into the page.
    let disclosure = |id: &str, label: String, open: bool| Row {
        kind: "disclosure".into(),
        id: id.into(),
        label,
        action: if open { "Hide" } else { "Show" }.into(),
        ..Row::default()
    };
    if !bakery.is_empty() {
        let open = disclosure_open("upd-bakery", bakery.len() <= 6);
        what.rows.push(disclosure(
            "upd-bakery",
            format!("Bread apps ({})", bakery.len()),
            open,
        ));
        if open {
            for update in &bakery {
                what.rows.push(bakery_update_row(update));
            }
        }
    }
    if !pacman.is_empty() {
        let open = disclosure_open("upd-pacman", false);
        what.rows.push(disclosure(
            "upd-pacman",
            format!(
                "System packages ({}){}",
                pacman.len(),
                if kernel {
                    ", including a new kernel"
                } else {
                    ""
                }
            ),
            open,
        ));
        if open {
            for update in &pacman {
                what.rows.push(Row {
                    kind: "line".into(),
                    id: format!("upd:pacman:{}", update.name),
                    label: update.name.clone(),
                    hint: update.latest.clone(),
                    ..Row::default()
                });
            }
        }
    }
    if !firmware.is_empty() {
        let open = disclosure_open("upd-firmware", false);
        what.rows.push(disclosure(
            "upd-firmware",
            format!("Firmware devices ({})", firmware.len()),
            open,
        ));
        if open {
            for device in firmware {
                what.rows.push(Row {
                    kind: "line".into(),
                    id: format!("firmware-device:{}", device.name),
                    label: device.name.clone(),
                    // FirmwareDeviceList.svelte shows short(version) here,
                    // unlike the Firmware tab's full "Version {version}".
                    hint: short_version(&device.version),
                    ..Row::default()
                });
            }
            // Updates.svelte:213: a plain small "Open Firmware" foot button
            // (tag "solid" keeps the surface fill; navigation rides the
            // open: action the renderer maps to that label).
            what.rows.push(Row {
                tag: "solid".into(),
                ..button("firmware-link", "Firmware", "open:firmware")
            });
        }
    }
    // Updates.svelte:216-223: always present inside the group, its three
    // plain small buttons disabled per empty part (and while busy, which
    // the renderer's locked state adds).
    {
        let open = disclosure_open("upd-one", false);
        what.rows
            .push(disclosure("upd-one", "Update one part only".into(), open));
        if open {
            what.rows.push(Row {
                enabled: !pacman.is_empty(),
                tag: "solid".into(),
                ..button("upd-one-pacman", "System packages", "Update")
            });
            what.rows.push(Row {
                enabled: !bakery.is_empty(),
                tag: "solid".into(),
                ..button("upd-one-bakery", "Bread apps", "Update")
            });
            what.rows.push(Row {
                enabled: !firmware.is_empty(),
                tag: "solid".into(),
                ..button("upd-one-firmware", "Firmware", "open:firmware")
            });
        }
    }
    if total > 0 || !firmware.is_empty() || failed {
        p = p.push(what);
    }

    p = p.rows(
        "If an update breaks something",
        vec![Row {
            kind: "line".into(),
            id: "rollback".into(),
            label: "Go back to before the update".into(),
            hint: match crate::backup::snapshot_available() {
                (_, true) => "Snapshots aren't available in a live session; they start after you install BOS.",
                (false, _) => "Snapshots aren't set up on this system yet, so an update can't be rolled back from one.",
                _ => "Every update takes a snapshot first. Restart and pick it from the boot menu, or choose it in Backup & restore.",
            }.into(),
            action: "open:restore".into(),
            ..Row::default()
        }],
    );

    // The shipping Updates hub stacks its Firmware and Channel sections
    // under Updates (Hub.svelte renders every tab section), so stack them
    // here too instead of linking away to standalone pages.
    let mut fw = device_firmware_block(firmware, "upd-fw", "upd-fwdb", "upd-fw-foot");
    fw.hint =
        "Updates for the computer itself: the BIOS, camera, dock and other parts that support it."
            .into();
    p = p.push(fw);
    // Firmware.svelte's second group stacks here too: the Hub renders the
    // whole Firmware tab, Secure Boot card included.
    p = p.push(secure_boot_block(
        &crate::secureboot::get_secure_boot_status(),
    ));
    p.push(channel_block(
        "upd-channel",
        "upd-channel-update",
        crate::updates::track(),
    ))
}

fn disclosure_state() -> &'static Mutex<HashMap<String, bool>> {
    static STATE: OnceLock<Mutex<HashMap<String, bool>>> = OnceLock::new();
    STATE.get_or_init(|| Mutex::new(HashMap::new()))
}

/// A disclosure's open state: the user's choice, else the page's default.
/// The default is memoized on first read so a later toggle flips the
/// rendered state: without this, a disclosure whose page default is closed
/// (Bread apps with more than six updates) needed two clicks to open,
/// where the shipping <details> toggles on the first.
fn disclosure_open(id: &str, default: bool) -> bool {
    *disclosure_state()
        .lock()
        .unwrap_or_else(|error| error.into_inner())
        .entry(id.to_string())
        .or_insert(default)
}

fn updates_action(id: &str, action: &str) -> Result<(), String> {
    if id == "nvidia-setup" && action == "action" {
        return crate::nvidia::setup();
    }
    // Stacked Firmware and Channel sections on this page (BSET-135): their
    // ids also start with upd-, so handle them before the disclosure toggle.
    if id == "upd-fw-check" && action == "action" {
        return crate::updates::firmware_refresh();
    }
    if id == "upd-fw-install" && action == "action" {
        return crate::updates::update("firmware", "");
    }
    // device_firmware_block foot row: action is Check, secondary is Install.
    if id == "upd-fw-foot" && action == "action" {
        return crate::updates::firmware_refresh();
    }
    if id == "upd-fw-foot" && action == "secondary" {
        return crate::updates::update("firmware", "");
    }
    if id == "upd-channel" && action.starts_with("seg:") {
        let index = action
            .trim_start_matches("seg:")
            .parse::<usize>()
            .unwrap_or(0);
        return crate::updates::set_track(["stable", "beta", "dev"][index.min(2)]);
    }
    if id == "upd-channel-update" && action == "action" {
        return crate::updates::update("bakery", "");
    }
    if id == "secureboot-enable" && action == "action" {
        return crate::secureboot::enable_secure_boot();
    }
    if action == "action" && id.starts_with("upd-") && id != "upd-one-firmware" {
        if id == "upd-one-pacman" {
            return crate::updates::update("pacman", "");
        }
        if id == "upd-one-bakery" {
            return crate::updates::update("bakery", "");
        }
        let default = id == "upd-bakery";
        let mut state = disclosure_state()
            .lock()
            .unwrap_or_else(|error| error.into_inner());
        let open = !*state.get(id).unwrap_or(&default);
        state.insert(id.to_string(), open);
        return Ok(());
    }
    if id == "breadd-logs" && action == "action" {
        return crate::service::open_logs("breadd.service");
    }
    if let Some(name) = id.strip_prefix("upd:bakery:") {
        if action == "action" {
            return crate::updates::update("bakery", name);
        }
        return Ok(());
    }
    if id == "bread-log" && action == "select" {
        let mut cfg = crate::bread::load();
        let levels = ["error", "warn", "info", "debug"];
        let index = levels
            .iter()
            .position(|level| *level == cfg.log_level)
            .map(|index| (index + 1) % levels.len())
            .unwrap_or(0);
        cfg.log_level = levels[index].into();
        return crate::bread::save(&cfg);
    }
    if let Some(field) = id.strip_prefix("bread-") {
        if action != "toggle" {
            return Ok(());
        }
        let mut cfg = crate::bread::load();
        match field {
            "builtin" => cfg.modules_builtin = !cfg.modules_builtin,
            "hyprland" => cfg.adapter_hyprland = !cfg.adapter_hyprland,
            "udev" => cfg.adapter_udev = !cfg.adapter_udev,
            "power" => cfg.adapter_power = !cfg.adapter_power,
            "network" => cfg.adapter_network = !cfg.adapter_network,
            "bluetooth" => cfg.adapter_bluetooth = !cfg.adapter_bluetooth,
            _ => return Ok(()),
        }
        return crate::bread::save(&cfg);
    }
    if id == "track" && action == "select" {
        let current = crate::updates::track().unwrap_or_else(|_| "stable".into());
        let next = match current.as_str() {
            "stable" => "beta",
            "beta" => "dev",
            _ => "stable",
        };
        return crate::updates::set_track(next);
    }
    Ok(())
}

// --------------------------------------------------------------------- restore

fn bread() -> Page {
    let mut p = page(
        "bread",
        "Personalise",
        "Automations",
        "The bread daemon reacts to your devices, screens and network, and runs your automation modules.",
    );
    let active = service_active("breadd.service");
    let mut service = group("Automations");
    service.hint =
        "Bread daemon: the part that watches hardware and runs your automation modules.".into();
    service.rows = vec![
        Row {
            kind: "line".into(),
            id: "breadd-toggle".into(),
            label: if active {
                "Bread daemon is running"
            } else {
                "Bread daemon is stopped"
            }
            .into(),
            action: if active { "Stop" } else { "Start" }.into(),
            ..Row::default()
        },
        Row {
            kind: "line".into(),
            id: "breadd-restart".into(),
            label: "Restart the daemon".into(),
            hint: "Reloads the daemon and its Lua modules.".into(),
            action: "Restart".into(),
            ..Row::default()
        },
        Row {
            kind: "line".into(),
            id: "breadd-logs-page".into(),
            label: "Daemon logs".into(),
            hint: "Follow what the daemon is doing.".into(),
            action: "Open".into(),
            ..Row::default()
        },
        Row {
            kind: "line".into(),
            id: "breadd-config".into(),
            label: "Edit the config file".into(),
            hint: "~/.config/bread/breadd.toml".into(),
            action: "Open".into(),
            ..Row::default()
        },
    ];
    p = p.push(service);

    let cfg = crate::bread::load();
    p = p.rows(
        "Daemon",
        vec![
            Row {
                kind: "select".into(),
                id: "bread-log-level".into(),
                label: "Log level".into(),
                value: cfg.log_level.clone(),
                options: vec![
                    "error".into(),
                    "warn".into(),
                    "info".into(),
                    "debug".into(),
                    "trace".into(),
                ],
                ..Row::default()
            },
            Row {
                kind: "input".into(),
                id: "bread-socket".into(),
                label: "Socket path".into(),
                hint: "Empty uses the XDG runtime directory.".into(),
                value: cfg.socket_path.clone(),
                action: "Save".into(),
                ..Row::default()
            },
            Row {
                kind: "input".into(),
                id: "bread-entry".into(),
                label: "Lua entry point".into(),
                hint: "~/.config/bread/init.lua".into(),
                value: cfg.lua_entry_point.clone(),
                action: "Save".into(),
                ..Row::default()
            },
            Row {
                kind: "input".into(),
                id: "bread-module-path".into(),
                label: "Lua module path".into(),
                hint: "~/.config/bread/modules".into(),
                value: cfg.lua_module_path.clone(),
                action: "Save".into(),
                ..Row::default()
            },
        ],
    );
    let mut modules = group("Modules");
    modules.rows = vec![
        toggle(
            "bread-builtin-page",
            "Load built-in modules",
            "Monitors, devices, workspaces and keybinds.",
            cfg.modules_builtin,
        ),
        Row {
            kind: "input".into(),
            id: "bread-disabled".into(),
            label: "Disabled modules".into(),
            hint: format!(
                "Separate module names with commas. Found: {}",
                crate::bread::modules().join(", ")
            ),
            value: cfg.modules_disable.clone(),
            action: "Save".into(),
            ..Row::default()
        },
    ];
    p = p.push(modules);
    p = p.rows(
        "Adapters",
        vec![
            toggle(
                "bread-hyprland-page",
                "Hyprland",
                "Windows and workspaces.",
                cfg.adapter_hyprland,
            ),
            toggle(
                "bread-udev-page",
                "Devices (udev)",
                "Keyboards, mice and other hardware.",
                cfg.adapter_udev,
            ),
            toggle(
                "bread-power-page",
                "Power",
                "AC and battery changes.",
                cfg.adapter_power,
            ),
            Row {
                kind: "input".into(),
                id: "bread-power-interval".into(),
                label: "Power poll interval (seconds)".into(),
                value: cfg.power_poll_interval_secs.to_string(),
                action: "Save".into(),
                ..Row::default()
            },
            toggle(
                "bread-network-page",
                "Network",
                "Going online and offline.",
                cfg.adapter_network,
            ),
            toggle(
                "bread-bluetooth-page",
                "Bluetooth",
                "Devices pairing and connecting.",
                cfg.adapter_bluetooth,
            ),
        ],
    );
    p = p.rows(
        "Notifications",
        vec![
            Row {
                kind: "input".into(),
                id: "bread-dedup".into(),
                label: "Dedup window (ms)".into(),
                value: cfg.dedup_window_ms.to_string(),
                action: "Save".into(),
                ..Row::default()
            },
            Row {
                kind: "input".into(),
                id: "bread-timeout".into(),
                label: "Default timeout (ms)".into(),
                value: cfg.notif_default_timeout_ms.to_string(),
                action: "Save".into(),
                ..Row::default()
            },
            Row {
                kind: "select".into(),
                id: "bread-urgency".into(),
                label: "Default urgency".into(),
                value: cfg.notif_default_urgency.clone(),
                options: vec!["low".into(), "normal".into(), "critical".into()],
                ..Row::default()
            },
            Row {
                kind: "input".into(),
                id: "bread-notify-path".into(),
                label: "notify-send path".into(),
                hint: "Empty finds it automatically.".into(),
                value: cfg.notif_notify_send_path.clone(),
                action: "Save".into(),
                ..Row::default()
            },
        ],
    );
    p
}

fn bread_service(verb: &str) -> Result<(), String> {
    let out = Command::new("systemctl")
        .args([verb, "breadd.service"])
        .output()
        .map_err(|error| error.to_string())?;
    if out.status.success() {
        Ok(())
    } else {
        Err(String::from_utf8_lossy(&out.stderr).trim().to_string())
    }
}

fn bread_action(id: &str, action: &str) -> Result<(), String> {
    let mut cfg = crate::bread::load();
    match id {
        "breadd-toggle" if action == "action" => {
            return bread_service(if service_active("breadd.service") {
                "stop"
            } else {
                "start"
            })
        }
        "breadd-restart" if action == "action" => return bread_service("restart"),
        "breadd-logs-page" if action == "action" => {
            return crate::service::open_logs("breadd.service")
        }
        "breadd-config" if action == "action" => return spawn_editor(&crate::bread::path()),
        "bread-log-level" if action == "select" => {
            let levels = ["error", "warn", "info", "debug", "trace"];
            let index = levels
                .iter()
                .position(|level| *level == cfg.log_level)
                .map(|index| (index + 1) % levels.len())
                .unwrap_or(0);
            cfg.log_level = levels[index].into();
            return crate::bread::save(&cfg);
        }
        "bread-urgency" if action == "select" => {
            let levels = ["low", "normal", "critical"];
            let index = levels
                .iter()
                .position(|level| *level == cfg.notif_default_urgency)
                .map(|index| (index + 1) % levels.len())
                .unwrap_or(0);
            cfg.notif_default_urgency = levels[index].into();
            return crate::bread::save(&cfg);
        }
        _ => {}
    }
    if action.starts_with("input:") {
        let text = action.trim_start_matches("input:").to_string();
        match id {
            "bread-socket" => cfg.socket_path = text,
            "bread-entry" => cfg.lua_entry_point = text,
            "bread-module-path" => cfg.lua_module_path = text,
            "bread-disabled" => cfg.modules_disable = text,
            "bread-notify-path" => cfg.notif_notify_send_path = text,
            "bread-power-interval" => {
                cfg.power_poll_interval_secs = text
                    .parse()
                    .map_err(|_| "Enter a number of seconds".to_string())?
            }
            "bread-dedup" => {
                cfg.dedup_window_ms = text.parse().map_err(|_| "Enter milliseconds".to_string())?
            }
            "bread-timeout" => {
                cfg.notif_default_timeout_ms =
                    text.parse().map_err(|_| "Enter milliseconds".to_string())?
            }
            _ => return Ok(()),
        }
        return crate::bread::save(&cfg);
    }
    if action == "toggle" {
        match id {
            "bread-builtin-page" => cfg.modules_builtin = !cfg.modules_builtin,
            "bread-hyprland-page" => cfg.adapter_hyprland = !cfg.adapter_hyprland,
            "bread-udev-page" => cfg.adapter_udev = !cfg.adapter_udev,
            "bread-power-page" => cfg.adapter_power = !cfg.adapter_power,
            "bread-network-page" => cfg.adapter_network = !cfg.adapter_network,
            "bread-bluetooth-page" => cfg.adapter_bluetooth = !cfg.adapter_bluetooth,
            _ => return Ok(()),
        }
        return crate::bread::save(&cfg);
    }
    Ok(())
}

fn ime_blocks(status: &crate::ime::Status, packages: &[(&str, bool)]) -> Vec<Block> {
    let mut block = group("fcitx5");
    block.hint = "Starts fcitx5. Running apps need a logout.".into();
    block.rows.push(toggle(
        "ime-enabled",
        "Enable fcitx5 for this session",
        if status.running {
            "fcitx5 is running."
        } else {
            "fcitx5 is not running."
        },
        status.enabled,
    ));
    block.rows.push(Row {
        kind: "leftbutton".into(),
        id: "ime-config".into(),
        label: "Open fcitx5 config".into(),
        action: "Open fcitx5 config".into(),
        tag: "solid".into(),
        ..Row::default()
    });
    let mut packages_block = group("Packages");
    packages_block.hint =
        "fcitx5-im (group) plus GTK/Qt modules and a CJK table (fcitx5-chinese-addons).".into();
    let mut missing = false;
    for (name, installed) in packages {
        if !installed {
            missing = true;
        }
        packages_block.rows.push(Row {
            kind: "value".into(),
            id: format!("ime-package-{name}"),
            label: if *installed {
                (*name).to_string()
            } else {
                format!("{name} (missing)")
            },
            tag: if *installed {
                String::new()
            } else {
                "missing".into()
            },
            ..Row::default()
        });
    }
    if missing {
        packages_block.rows.push(Row {
            kind: "leftbutton".into(),
            id: "ime-install".into(),
            label: "Install missing".into(),
            action: "Install missing".into(),
            tag: "solid".into(),
            primary: true,
            ..Row::default()
        });
    }
    vec![block, packages_block]
}

fn ime_page() -> Page {
    let mut p = page(
        "ime",
        "Devices",
        "Input method",
        "Type Japanese, Chinese or Korean with an input method.",
    );
    let status = crate::ime::status();
    let packages = crate::ime::packages();
    for block in ime_blocks(&status, &packages) {
        p = p.push(block);
    }
    p
}

fn nightlight() -> Page {
    let status = crate::nightlight::status();
    let mut p = page(
        "nightlight",
        "Displays",
        "Night light",
        "A warmer screen after dark helps you wind down.",
    );
    if !status.installed {
        let mut block = group("Night light");
        block.rows.push(Row {
            kind: "hint".into(),
            id: "night-missing".into(),
            label: "hyprsunset is not installed.".into(),
            ..Row::default()
        });
        block.rows.push(Row {
            kind: "line".into(),
            id: "night-install".into(),
            label: "Install hyprsunset".into(),
            action: "Install".into(),
            primary: true,
            ..Row::default()
        });
        return p.push(block);
    }
    let mut block = group("Night light");
    block.rows.push(toggle(
        "night-enabled",
        "Night light",
        if status.running {
            "Running now."
        } else {
            "Starts at login and now."
        },
        status.enabled,
    ));
    if status.enabled {
        let selected = match status.mode.as_str() {
            "sunset" => 1,
            "custom" => 2,
            _ => 0,
        };
        block.rows.push(Row {
            kind: "seg".into(),
            id: "night-mode".into(),
            label: "When".into(),
            options: vec![
                "Always on".into(),
                "Sunset to sunrise".into(),
                "Custom hours".into(),
            ],
            selected,
            ..Row::default()
        });
        match selected {
            1 => block.rows.push(Row {
                kind: "hint".into(),
                id: "night-sun".into(),
                label: match crate::nightlight::todays_sun() {
                    Some(sun) => format!(
                        "Today in {}: on at {}, off at {}. Times come from your time zone.",
                        sun.zone, sun.sunset, sun.sunrise
                    ),
                    None => "Can't work out sunset for this time zone. Use custom hours.".into(),
                },
                ..Row::default()
            }),
            2 => {
                block.rows.push(Row {
                    kind: "input".into(),
                    id: "night-start".into(),
                    label: "From".into(),
                    hint: "24-hour time, like 21:00".into(),
                    value: status.start.clone(),
                    action: "Save".into(),
                    ..Row::default()
                });
                block.rows.push(Row {
                    kind: "input".into(),
                    id: "night-end".into(),
                    label: "To".into(),
                    hint: "24-hour time, like 07:00".into(),
                    value: status.end.clone(),
                    action: "Save".into(),
                    ..Row::default()
                });
            }
            _ => {}
        }
        block.rows.push(Row {
            kind: "slider".into(),
            id: "night-warmth".into(),
            label: "Warmth".into(),
            hint: "Less warm on the left, more warm on the right.".into(),
            amount: status.temperature as f32,
            min: 1000.0,
            max: 6500.0,
            value: format!("{}K", status.temperature),
            ..Row::default()
        });
    }
    p.push(block)
}

fn nightlight_action(id: &str, action: &str) -> Result<(), String> {
    if id == "night-install" && action == "action" {
        return crate::updates::pacman_install(&["hyprsunset".into()]);
    }
    let mut cfg = crate::nightlight::load();
    if id == "night-enabled" && action == "toggle" {
        cfg.enabled = !cfg.enabled;
        return crate::nightlight::save(&cfg);
    }
    if id == "night-mode" && action.starts_with("seg:") {
        let index = action
            .trim_start_matches("seg:")
            .parse::<usize>()
            .unwrap_or(0);
        cfg.mode = ["always", "sunset", "custom"][index.min(2)].into();
        return crate::nightlight::save(&cfg);
    }
    let valid_time = |text: &str| {
        let mut parts = text.split(':');
        let hours: u32 = parts.next().and_then(|v| v.parse().ok()).unwrap_or(99);
        let minutes: u32 = parts.next().and_then(|v| v.parse().ok()).unwrap_or(99);
        parts.next().is_none() && hours < 24 && minutes < 60
    };
    if id == "night-start" && action.starts_with("input:") {
        let value = action.trim_start_matches("input:").trim();
        if !valid_time(value) {
            return Err("Use a time like 21:00".into());
        }
        cfg.start = value.into();
        return crate::nightlight::save(&cfg);
    }
    if id == "night-end" && action.starts_with("input:") {
        let value = action.trim_start_matches("input:").trim();
        if !valid_time(value) {
            return Err("Use a time like 07:00".into());
        }
        cfg.end = value.into();
        return crate::nightlight::save(&cfg);
    }
    if id == "night-warmth" && action.starts_with("slider:") {
        let value: f32 = action
            .trim_start_matches("slider:")
            .parse()
            .map_err(|_| "That warmth is not a number".to_string())?;
        cfg.temperature = crate::nightlight::clamp_temp(value as u32);
        return crate::nightlight::save(&cfg);
    }
    Ok(())
}

fn power_menu() -> Page {
    let mut p = page("power-menu", "Power", "Power", "Choose what happens next.");
    let mut block = group("Power");
    block.rows = vec![
        Row {
            kind: "line".into(),
            id: "power-sleep".into(),
            label: "Sleep".into(),
            action: "action".into(),
            ..Row::default()
        },
        Row {
            kind: "line".into(),
            id: "power-restart".into(),
            label: "Restart".into(),
            action: "action".into(),
            ..Row::default()
        },
        Row {
            kind: "line".into(),
            id: "power-off".into(),
            label: "Power off".into(),
            action: "action".into(),
            ..Row::default()
        },
        Row {
            kind: "line".into(),
            id: "power-cancel".into(),
            label: "Cancel".into(),
            action: "open:home".into(),
            ..Row::default()
        },
    ];
    p.push(block)
}

fn hub(id: &str, title: &str, lede: &str, tabs: &[(&str, &str)]) -> Page {
    let mut p = page(id, "Settings", title, lede);
    let mut block = group(title);
    for (page_id, label) in tabs {
        block.rows.push(Row {
            kind: "line".into(),
            id: format!("hub-{page_id}"),
            label: (*label).into(),
            action: format!("open:{page_id}"),
            ..Row::default()
        });
    }
    p.push(block)
}

fn systemhub() -> Page {
    hub(
        "systemhub",
        "Updates & backup",
        "Updates, snapshots, and backups.",
        &[
            ("updates", "Updates"),
            ("packages", "Packages"),
            ("aur", "AUR"),
            ("firmware", "Firmware"),
            ("snapshots", "Snapshots"),
            ("backup", "Backup"),
            ("channel", "Channel"),
        ],
    )
}

fn inputhub() -> Page {
    hub(
        "inputhub",
        "Keyboard & mouse",
        "Shortcuts, input method, and accessibility.",
        &[("keyboard", "Shortcuts"), ("a11y", "Accessibility")],
    )
}

fn appshub() -> Page {
    hub(
        "appshub",
        "Default apps",
        "Browser, files, terminal, and extras.",
        &[
            ("defaults", "Defaults"),
            ("getapps", "Extras"),
            ("printers", "Printing"),
        ],
    )
}

fn restore_page() -> Page {
    let mut p = page(
        "restore",
        "System",
        "Backup & restore",
        "Go back to an earlier system, or bring back your files.",
    );
    p.blocks.extend(snapshot_page().blocks);
    p.blocks.extend(file_backup_page().blocks);
    p
}

#[derive(Clone, Default)]
struct SnapshotPanel {
    picked: Option<String>,
    sheet_error: String,
    delete_confirm: Option<String>,
}

static SNAPSHOT_PANEL: std::sync::LazyLock<Mutex<SnapshotPanel>> =
    std::sync::LazyLock::new(|| Mutex::new(SnapshotPanel::default()));

struct SnapshotFixture {
    availability: crate::backup::SnapshotAvailability,
    snapshots: Result<Vec<crate::backup::Snapshot>, String>,
    today: String,
    show_all: bool,
    more_open: bool,
    picked: Option<String>,
    sheet_error: String,
    delete_confirm: Option<String>,
}

fn snapshot_error_hint(error: &str) -> String {
    let lower = error.to_lowercase();
    if lower.contains("no permission") {
        "This user is not in ALLOW_USERS for snapper.".into()
    } else if lower.contains("unknown config") || lower.contains("no such file") {
        "No snapper config exists for root yet, so nothing is being snapshotted. This should be set up automatically at install.".into()
    } else {
        error.to_string()
    }
}

fn timeline_rows(rows: &mut Vec<Row>, label: &str, hint: &str, current: bool) {
    rows.push(Row {
        kind: "timeline".into(),
        id: "snap-now".into(),
        label: label.into(),
        hint: hint.into(),
        tag: if current {
            "current".into()
        } else {
            String::new()
        },
        no_separator: true,
        ..Row::default()
    });
}

fn snapshot_page_with(fixture: &SnapshotFixture) -> Page {
    use crate::backup::{
        snapshot_label, snapshot_restore_confirmation, snapshot_when, SnapshotState,
    };
    let p = page("snapshots", "System", "Snapshots", "");
    let mut timeline = group("System snapshots");
    timeline.hint = match fixture.availability.state {
        SnapshotState::LiveSession => {
            "Snapshots aren't available in a live session. They start after you install BOS."
        }
        SnapshotState::NoConfig => "Snapshots aren't set up on this system yet.",
        _ => "BOS saves the system before every update. If something breaks, go back to one of these.",
    }
    .into();
    match fixture.availability.state {
        SnapshotState::LiveSession => {
            timeline.rows.push(Row {
                kind: "muted".into(),
                id: "snap-state".into(),
                label: "Snapshots are not available in a live session. They start after you install BOS.".into(),
                no_separator: true,
                ..Row::default()
            });
            return p.push(timeline);
        }
        SnapshotState::NoConfig => {
            timeline.rows.push(Row {
                kind: "muted".into(),
                id: "snap-state".into(),
                label:
                    "Snapshots aren't set up on this system yet. They start after you install BOS."
                        .into(),
                no_separator: true,
                ..Row::default()
            });
            return p.push(timeline);
        }
        SnapshotState::Error => {
            timeline.rows.push(Row {
                kind: "errorline".into(),
                id: "snap-state".into(),
                label: format!(
                    "Couldn't read snapshots. {}",
                    fixture.availability.error.clone().unwrap_or_default()
                ),
                no_separator: true,
                ..Row::default()
            });
            return p.push(timeline);
        }
        SnapshotState::Available => {}
    }
    match &fixture.snapshots {
        Err(error) => timeline.rows.push(Row {
            kind: "errorline".into(),
            id: "snap-state".into(),
            label: format!("Couldn't read snapshots. {}", snapshot_error_hint(error)),
            no_separator: true,
            ..Row::default()
        }),
        Ok(snapshots) if snapshots.is_empty() => timeline.rows.push(Row {
            kind: "muted".into(),
            id: "snap-state".into(),
            label: "No snapshots yet. One is taken before every update.".into(),
            no_separator: true,
            ..Row::default()
        }),
        Ok(snapshots) => {
            timeline_rows(&mut timeline.rows, "Now", "Current system", true);
            let shown = if fixture.show_all {
                snapshots.len()
            } else {
                snapshots.len().min(5)
            };
            for snapshot in snapshots.iter().rev().take(shown) {
                let number = &snapshot.number;
                let label = {
                    let readable = snapshot_label(&snapshot.description, &snapshot.kind);
                    if readable.is_empty() {
                        format!("Snapshot {number}")
                    } else {
                        readable
                    }
                };
                timeline.rows.push(Row {
                    kind: "timeline".into(),
                    id: format!("snap-pick:{number}"),
                    label,
                    hint: format!(
                        "{} · #{number}",
                        snapshot_when(&snapshot.date, &fixture.today)
                    ),
                    action: "Restore…".into(),
                    no_separator: true,
                    ..Row::default()
                });
            }
            if snapshots.len() > 5 && !fixture.show_all {
                timeline.rows.push(Row {
                    kind: "older".into(),
                    id: "snap-older".into(),
                    action: format!("Show {} older", snapshots.len() - 5),
                    no_separator: true,
                    ..Row::default()
                });
            }
        }
    }
    timeline.rows.push(Row {
        kind: "disclosure".into(),
        id: "snap-more".into(),
        label: "More".into(),
        action: "action".into(),
        no_separator: true,
        ..Row::default()
    });
    if fixture.more_open {
        timeline.rows.push(Row {
            kind: "uiitem".into(),
            id: "snap-create".into(),
            label: "Take a snapshot now".into(),
            hint: "Handy before you change something by hand.".into(),
            action: "Take snapshot".into(),
            no_separator: true,
            ..Row::default()
        });
        timeline.rows.push(Row {
            kind: "uiitem".into(),
            id: "snap-count".into(),
            label: "How many are kept".into(),
            hint: "Up to 20 automatic snapshots and 10 important ones, fewer when the disk is getting full.".into(),
            ..Row::default()
        });
    }
    if fixture.availability.state == SnapshotState::Available {
        if let Ok(snapshots) = &fixture.snapshots {
            if let Some(number) = &fixture.picked {
                if let Some(snapshot) = snapshots.iter().find(|snap| &snap.number == number) {
                    let mut sheet = Vec::new();
                    sheet.push(Row {
                        kind: "sheet-title".into(),
                        id: "snap-sheet-title".into(),
                        label: format!("Restore snapshot #{number}?"),
                        no_separator: true,
                        ..Row::default()
                    });
                    sheet.push(Row {
                        kind: "muted".into(),
                        id: "snap-sheet-lede".into(),
                        label: snapshot_restore_confirmation(number),
                        no_separator: true,
                        ..Row::default()
                    });
                    let readable = snapshot_label(&snapshot.description, &snapshot.kind);
                    sheet.push(Row {
                        kind: "muted".into(),
                        id: "snap-sheet-desc".into(),
                        label: format!(
                            "{} · {}",
                            if readable.is_empty() {
                                snapshot.description.as_str()
                            } else {
                                readable.as_str()
                            },
                            snapshot_when(&snapshot.date, &fixture.today)
                        ),
                        no_separator: true,
                        ..Row::default()
                    });
                    if !fixture.sheet_error.is_empty() {
                        sheet.push(Row {
                            kind: "errorline".into(),
                            id: "snap-sheet-error".into(),
                            label: fixture.sheet_error.clone(),
                            no_separator: true,
                            ..Row::default()
                        });
                    }
                    if fixture.delete_confirm.as_deref() == Some(number.as_str()) {
                        sheet.push(Row {
                            kind: "delete-confirm".into(),
                            id: format!("snap-delete:{number}"),
                            label: format!("Delete snapshot #{number}?"),
                            hint: "This can't be undone.".into(),
                            action: "Delete".into(),
                            no_separator: true,
                            ..Row::default()
                        });
                    } else {
                        sheet.push(Row {
                            kind: "snapshot-actions".into(),
                            id: format!("snap-actions:{number}"),
                            label: "Delete snapshot".into(),
                            value: "Cancel".into(),
                            action: "Restore and restart".into(),
                            no_separator: true,
                            ..Row::default()
                        });
                    }
                    let id = format!("snap-pick:{number}");
                    let under = timeline.rows.iter().position(|row| row.id == id);
                    let at = under.map_or(timeline.rows.len(), |index| index + 1);
                    timeline.rows.splice(at..at, sheet);
                }
            }
        }
    }
    p.push(timeline)
}

fn snapshot_page() -> Page {
    use crate::backup::SnapshotState;
    let availability = crate::backup::snapshot_availability();
    let snapshots = if availability.state == SnapshotState::Available {
        crate::backup::snapshots()
    } else {
        Ok(Vec::new())
    };
    let ui = SNAPSHOT_PANEL.lock().unwrap().clone();
    snapshot_page_with(&SnapshotFixture {
        availability,
        snapshots,
        today: crate::backup::today_local(),
        show_all: disclosure_open("snap-older", false),
        more_open: disclosure_open("snap-more", false),
        picked: ui.picked,
        sheet_error: ui.sheet_error,
        delete_confirm: ui.delete_confirm,
    })
}

#[derive(Clone, Default)]
struct BackupPanel {
    ssh: Option<bool>,
    repo: Option<String>,
    snapshots: Option<Result<Vec<crate::backup::ResticSnapshot>, String>>,
    snapshot_repo: String,
    snapshot: Option<String>,
    target: Option<String>,
    last_auto_target: String,
    revision: u64,
    output: String,
    message: String,
    failed: bool,
    restore_open: bool,
}

static BACKUP_PANEL: std::sync::LazyLock<Mutex<BackupPanel>> =
    std::sync::LazyLock::new(|| Mutex::new(BackupPanel::default()));

struct BackupFixture {
    restic_installed: bool,
    cfg: crate::backup::Config,
    home: Option<String>,
    schedule: String,
    ssh: bool,
    repo: String,
    restore_open: bool,
    snapshots: Option<Result<Vec<crate::backup::ResticSnapshot>, String>>,
    snapshot: Option<String>,
    target: Option<String>,
    message: String,
    failed: bool,
    output: String,
    details_open: bool,
}

fn restore_target_is_home_with(target: &str, home: &str) -> bool {
    !home.is_empty() && (target == home || target == format!("{home}/"))
}

fn restore_target_is_home(target: &str) -> bool {
    restore_target_is_home_with(target, &crate::backup::home_dir_string())
}

fn backup_effective_target_with_home(
    target: Option<&str>,
    snapshot: Option<&str>,
    home: &str,
) -> String {
    if let Some(target) = target.map(str::trim).filter(|target| !target.is_empty()) {
        return target.to_string();
    }
    if !home.is_empty() {
        return format!("{home}/bos-restore-{}", snapshot.unwrap_or("latest"));
    }
    crate::backup::default_restore_dir(snapshot.unwrap_or("latest"))
}

fn backup_effective_target(target: Option<&str>, snapshot: Option<&str>) -> String {
    backup_effective_target_with_home(target, snapshot, &crate::backup::home_dir_string())
}

fn file_backup_page_with(fixture: &BackupFixture) -> Page {
    let mut rows = vec![Row {
        kind: "warnbox".into(),
        id: "backup-warning".into(),
        label: "Snapshots protect the system, not your home folder. Backups keep copies of your files somewhere else.".into(),
        no_separator: true,
        ..Row::default()
    }];
    if !fixture.restic_installed {
        rows.push(Row {
            kind: "uiitem".into(),
            id: "backup-install".into(),
            label: "Set up file backups".into(),
            hint: "Installs the backup tool (restic). Needs your password.".into(),
            action: "Set up".into(),
            primary: true,
            no_separator: true,
            ..Row::default()
        });
    } else {
        rows.push(Row {
            kind: "seg".into(),
            id: "backup-kind".into(),
            label: "Back up to".into(),
            options: vec!["A folder or drive".into(), "Another computer".into()],
            selected: i32::from(fixture.ssh),
            no_separator: true,
            ..Row::default()
        });
        if fixture.ssh {
            rows.push(Row {
                kind: "input".into(),
                id: "backup-repo".into(),
                label: "Computer and folder".into(),
                hint: "Over SSH, like you@server:/backups/laptop".into(),
                value: fixture.repo.trim_start_matches("sftp:").into(),
                placeholder: "you@server:/backups/laptop".into(),
                commit_on_blur: true,
                ..Row::default()
            });
        } else {
            rows.push(Row {
                kind: "filefield".into(),
                id: "backup-repo".into(),
                label: "Folder".into(),
                value: fixture.repo.clone(),
                // Shortened per user live-test preference (deviates from
                // Backup.svelte's longer copy): the full sentence overflowed
                // this 190px FileField box in Slint.
                placeholder: "Pick a folder…".into(),
                icon: crate::icons::commands("folder").into(),
                commit_on_blur: true,
                ..Row::default()
            });
        }
        rows.push(Row {
            kind: "password".into(),
            id: "backup-password".into(),
            label: if fixture.cfg.has_password {
                "Backup password (saved)".into()
            } else {
                "Backup password".into()
            },
            commit_on_blur: true,
            ..Row::default()
        });
        rows.push(Row {
            kind: "muted".into(),
            id: "backup-password-hint".into(),
            label: "Backups are encrypted with this password. Keep it somewhere safe: without it they can't be read.".into(),
            no_separator: true,
            ..Row::default()
        });
        let schedule = match fixture.schedule.as_str() {
            "daily" => 1,
            "weekly" => 2,
            _ => 0,
        };
        rows.push(Row {
            kind: "seg".into(),
            id: "backup-schedule".into(),
            label: "How often".into(),
            hint: "Missed backups run when you next log in.".into(),
            options: vec![
                "Only when I ask".into(),
                "Every day".into(),
                "Every week".into(),
            ],
            selected: schedule,
            no_separator: true,
            ..Row::default()
        });
        let repo_without_sftp = fixture.repo.trim_start_matches("sftp:");
        rows.push(Row {
            kind: "backup-foot".into(),
            id: "backup-now".into(),
            action: "Back up now".into(),
            value: "Restore files…".into(),
            enabled: !repo_without_sftp.trim().is_empty(),
            secondary_enabled: !fixture.repo.trim().is_empty(),
            no_separator: true,
            ..Row::default()
        });
        if !fixture.message.is_empty() {
            rows.push(Row {
                kind: "muted".into(),
                id: "backup-message".into(),
                label: fixture.message.clone(),
                tag: if fixture.failed {
                    "bad".into()
                } else {
                    String::new()
                },
                no_separator: true,
                ..Row::default()
            });
        }
    }
    if !fixture.output.is_empty() {
        rows.push(Row {
            kind: "disclosure".into(),
            id: "backup-details".into(),
            label: "Details".into(),
            action: "action".into(),
            no_separator: true,
            ..Row::default()
        });
        if fixture.details_open {
            rows.push(Row {
                kind: "log".into(),
                id: "backup-log".into(),
                label: fixture.output.clone(),
                no_separator: true,
                ..Row::default()
            });
        }
    }
    let mut p = page("backup", "System", "Backup", "");
    p = p.rows("Back up your files", rows);
    if fixture.restore_open && fixture.restic_installed {
        let home = fixture
            .home
            .clone()
            .unwrap_or_else(crate::backup::home_dir_string);
        let target_display = backup_effective_target_with_home(
            fixture.target.as_deref(),
            fixture.snapshot.as_deref(),
            &home,
        );
        let mut restore: Vec<Row> = Vec::new();
        let mut complete = false;
        match &fixture.snapshots {
            None => {}
            Some(Err(_)) => {}
            Some(Ok(snapshots)) if snapshots.is_empty() => {}
            Some(Ok(snapshots)) => {
                complete = true;
                let selected = fixture.snapshot.clone();
                for snapshot in snapshots {
                    restore.push(Row {
                        kind: "pick".into(),
                        id: format!("restic-pick:{}", snapshot.id),
                        label: crate::backup::restic_time_label(&snapshot.time),
                        hint: snapshot.paths.join(", "),
                        checked: selected.as_deref() == Some(snapshot.id.as_str()),
                        action: "action".into(),
                        no_separator: true,
                        ..Row::default()
                    });
                }
                restore.push(Row {
                    kind: "filefield".into(),
                    id: "restic-target".into(),
                    label: "Put them in".into(),
                    value: target_display.clone(),
                    icon: crate::icons::commands("folder").into(),
                    commit_on_blur: true,
                    no_separator: true,
                    ..Row::default()
                });
                let target = target_display.clone();
                let home_blocked = restore_target_is_home_with(&target, &home);
                restore.push(Row {
                    kind: "sheet-actions".into(),
                    id: "restic-actions".into(),
                    label: "Cancel".into(),
                    action: "Preview".into(),
                    value: "Restore".into(),
                    detail: if home_blocked {
                        String::new()
                    } else {
                        format!("Copy the files from this backup into {target}?")
                    },
                    confirm_label: "Restore".into(),
                    tag: if home_blocked {
                        "home-blocked".into()
                    } else {
                        "confirm-explicit".into()
                    },
                    enabled: !snapshots.is_empty(),
                    no_separator: true,
                    ..Row::default()
                });
            }
        }
        if !complete {
            let message = match &fixture.snapshots {
                Some(Err(error)) => error.clone(),
                _ => {
                    if fixture.message.is_empty() {
                        "Looking for backups…".into()
                    } else {
                        fixture.message.clone()
                    }
                }
            };
            restore.push(Row {
                kind: "muted".into(),
                id: "restic-message".into(),
                label: message,
                no_separator: true,
                ..Row::default()
            });
        }
        let mut block = group("Restore files");
        block.hint =
            "Files are copied into a new folder, so nothing in your home folder is overwritten."
                .into();
        block.rows = restore;
        p = p.push(block);
    }
    p
}

fn file_backup_page() -> Page {
    let cfg = crate::backup::load();
    let restic_installed = command_exists("restic");
    let state = BACKUP_PANEL.lock().unwrap().clone();
    let ssh = state.ssh.unwrap_or_else(|| cfg.repo.starts_with("sftp:"));
    let repo = state.repo.clone().unwrap_or_else(|| cfg.repo.clone());
    file_backup_page_with(&BackupFixture {
        restic_installed,
        cfg,
        home: None,
        schedule: crate::backup::schedule(),
        ssh,
        repo,
        restore_open: state.restore_open,
        snapshots: state.snapshots,
        snapshot: state.snapshot,
        target: state.target,
        message: state.message,
        failed: state.failed,
        output: state.output,
        details_open: disclosure_open("backup-details", false),
    })
}

fn save_backup_repo(repo: &str, password: Option<&str>) -> Result<(), String> {
    crate::backup::save(repo, password)?;
    let mut state = BACKUP_PANEL.lock().unwrap();
    let revision = state.revision + 1;
    *state = BackupPanel {
        revision,
        ..BackupPanel::default()
    };
    Ok(())
}

fn backup_now() -> Result<(), String> {
    let outcome = crate::backup::restic_backup();
    let mut state = BACKUP_PANEL.lock().unwrap();
    state.output.clear();
    match outcome {
        Ok((output, initialized)) => {
            state.output = output;
            state.message = if initialized {
                "Backed up. Future backups only copy what changed.".into()
            } else {
                "Backed up.".into()
            };
            state.failed = false;
        }
        Err(error) => {
            state.output = error;
            state.message = "The backup didn't finish. Open Details to see why.".into();
            state.failed = true;
        }
    }
    if state.snapshots.is_some() {
        state.snapshots = Some(crate::backup::restic_snapshots());
    }
    Ok(())
}

fn open_restore_files() {
    let cfg = crate::backup::load();
    let snapshots = crate::backup::restic_snapshots();
    let mut state = BACKUP_PANEL.lock().unwrap();
    state.restore_open = true;
    state.message.clear();
    state.output.clear();
    state.failed = false;
    state.revision += 1;
    match &snapshots {
        Ok(list) => {
            state.snapshot = list.last().map(|snapshot| snapshot.id.clone());
            let target = state
                .snapshot
                .as_deref()
                .map(crate::backup::default_restore_dir);
            state.target = target.clone();
            state.last_auto_target = target.unwrap_or_default();
            if list.is_empty() {
                state.message = "No snapshots in this repo yet.".into();
            }
        }
        Err(error) => {
            state.message = error.clone();
            state.snapshot = None;
            state.target = None;
            state.last_auto_target.clear();
        }
    }
    state.snapshots = Some(snapshots);
    state.snapshot_repo = cfg.repo;
}

fn backup_panel_action(id: &str, action: &str) -> Result<Option<String>, String> {
    use crate::backup;
    if matches!(id, "snap-more" | "backup-details") && action == "action" {
        let open = disclosure_open(id, false);
        disclosure_state().lock().unwrap().insert(id.into(), !open);
    } else if id == "snap-older" && action == "action" {
        disclosure_state()
            .lock()
            .unwrap()
            .insert("snap-older".into(), true);
    } else if id == "snap-create" && action == "action" {
        backup::create_manual_snapshot()?;
    } else if let Some(number) = id.strip_prefix("snap-pick:").filter(|_| action == "action") {
        let mut panel = SNAPSHOT_PANEL.lock().unwrap();
        panel.picked = Some(number.into());
        panel.sheet_error.clear();
        panel.delete_confirm = None;
    } else if let Some(number) = id.strip_prefix("snap-actions:") {
        match action {
            "restore" => match backup::restore_snapshot(number) {
                Ok(()) => SNAPSHOT_PANEL.lock().unwrap().sheet_error.clear(),
                Err(error) => {
                    SNAPSHOT_PANEL.lock().unwrap().sheet_error =
                        format!("Couldn't restore: {error}")
                }
            },
            "delete" => {
                SNAPSHOT_PANEL.lock().unwrap().delete_confirm = Some(number.into());
            }
            "action2" => {
                let mut panel = SNAPSHOT_PANEL.lock().unwrap();
                panel.picked = None;
                panel.sheet_error.clear();
                panel.delete_confirm = None;
            }
            _ => {}
        }
    } else if let Some(number) = id.strip_prefix("snap-delete:") {
        match action {
            "action" => match backup::delete_snapshot(number) {
                Ok(()) => {
                    let mut panel = SNAPSHOT_PANEL.lock().unwrap();
                    panel.picked = None;
                    panel.sheet_error.clear();
                    panel.delete_confirm = None;
                }
                Err(error) => {
                    let mut panel = SNAPSHOT_PANEL.lock().unwrap();
                    panel.sheet_error = format!("Couldn't delete it: {error}");
                    panel.delete_confirm = None;
                }
            },
            "action2" => {
                SNAPSHOT_PANEL.lock().unwrap().delete_confirm = None;
            }
            _ => {}
        }
    } else if id == "backup-kind" && matches!(action, "seg:0" | "seg:1") {
        let ssh = action == "seg:1";
        let configured = backup::load();
        let mut state = BACKUP_PANEL.lock().unwrap();
        if state
            .ssh
            .unwrap_or_else(|| configured.repo.starts_with("sftp:"))
            != ssh
        {
            let revision = state.revision + 1;
            *state = BackupPanel {
                ssh: Some(ssh),
                repo: Some(if ssh { "sftp:".into() } else { String::new() }),
                revision,
                ..BackupPanel::default()
            };
        }
    } else if id == "backup-install" && action == "action" {
        crate::updates::pacman_install(&["restic".into()])?;
    } else if let Some(path) = action
        .strip_prefix("input:")
        .filter(|_| id == "backup-repo")
    {
        let configured = backup::load();
        let ssh = BACKUP_PANEL
            .lock()
            .unwrap()
            .ssh
            .unwrap_or_else(|| configured.repo.starts_with("sftp:"));
        let repo = if ssh {
            format!("sftp:{}", path.trim().trim_start_matches("sftp:"))
        } else {
            path.trim().into()
        };
        save_backup_repo(&repo, None)?;
    } else if id == "backup-repo" && matches!(action, "browse" | "action") {
        if let Some(folder) = crate::util::choose_folder("Choose a backup folder")? {
            save_backup_repo(&folder, None)?;
        }
    } else if let Some(password) = action
        .strip_prefix("input:")
        .filter(|_| id == "backup-password")
    {
        let cfg = backup::load();
        let repo = BACKUP_PANEL
            .lock()
            .unwrap()
            .repo
            .clone()
            .unwrap_or(cfg.repo);
        save_backup_repo(&repo, Some(password))?;
    } else if let Some(value) = action
        .strip_prefix("seg:")
        .filter(|_| id == "backup-schedule")
    {
        let schedule = match value {
            "0" => "off",
            "1" => "daily",
            "2" => "weekly",
            _ => return Err("Unknown backup schedule".into()),
        };
        let draft = BACKUP_PANEL.lock().unwrap().repo.clone();
        if let Some(repo) = draft.filter(|repo| backup::valid_repo(repo)) {
            save_backup_repo(&repo, None)?;
        }
        backup::set_schedule(schedule)?;
    } else if id == "backup-now" && action == "action" {
        backup_now()?;
    } else if id == "backup-now" && action == "action2" {
        open_restore_files();
    } else if let Some(snapshot) = id
        .strip_prefix("restic-pick:")
        .filter(|_| action == "action")
    {
        let mut state = BACKUP_PANEL.lock().unwrap();
        let auto = backup::default_restore_dir(snapshot);
        if state.target.as_deref().unwrap_or("").is_empty()
            || state.target.as_deref() == Some(state.last_auto_target.as_str())
        {
            state.target = Some(auto.clone());
            state.last_auto_target = auto;
        }
        state.snapshot = Some(snapshot.into());
        state.revision += 1;
    } else if let Some(path) = action
        .strip_prefix("input:")
        .filter(|_| id == "restic-target")
    {
        let mut state = BACKUP_PANEL.lock().unwrap();
        state.target = Some(path.trim().to_string());
        state.revision += 1;
    } else if id == "restic-target" && matches!(action, "browse" | "action") {
        if let Some(target) = crate::util::choose_folder("Choose a new or empty restore folder")? {
            let mut state = BACKUP_PANEL.lock().unwrap();
            state.target = Some(target);
            state.revision += 1;
        }
    } else if id == "restic-actions" && action == "cancel" {
        let mut state = BACKUP_PANEL.lock().unwrap();
        state.restore_open = false;
        state.snapshots = None;
        state.snapshot = None;
        state.target = None;
        state.last_auto_target.clear();
        state.revision += 1;
    } else if id == "restic-actions" && action == "home-blocked" {
        let mut state = BACKUP_PANEL.lock().unwrap();
        state.message =
            "Pick a new folder, not your home folder itself, so nothing gets overwritten.".into();
    } else if id == "restic-actions" && matches!(action, "action" | "confirmed") {
        let dry_run = action == "action";
        let mut state = BACKUP_PANEL.lock().unwrap();
        let snapshot = state.snapshot.clone().unwrap_or_else(|| "latest".into());
        let target = backup_effective_target(state.target.as_deref(), Some(&snapshot));
        if !dry_run && restore_target_is_home(&target) {
            state.message =
                "Pick a new folder, not your home folder itself, so nothing gets overwritten."
                    .into();
            return Ok(None);
        }
        state.output.clear();
        drop(state);
        let result = backup::restic_restore(&snapshot, &target, dry_run);
        let mut state = BACKUP_PANEL.lock().unwrap();
        match result {
            Ok(output) => {
                state.output = output;
                state.failed = false;
                if dry_run {
                    state.message =
                        "Preview done. Open Details to see what would be copied.".into();
                } else {
                    state.message = format!("Restored into {target}.");
                    state.restore_open = false;
                }
            }
            Err(error) => {
                state.output = error;
                state.message = "The restore didn't finish. Open Details to see why.".into();
                state.failed = true;
            }
        }
        if !dry_run {
            state.revision += 1;
        }
    }
    Ok(None)
}

// ---------------------------------------------------------------------- memory

const MEMORY_ACTIONS: [(&str, &str); 6] = [
    ("cgroup_soft_limit", "Soft memory limits"),
    ("reclaim_protection", "Reclaim protection"),
    ("unload_idle_model", "Unload idle models"),
    ("sleep_model", "Sleep model backends"),
    ("reduce_job_concurrency", "Reduce job workers"),
    ("queue_background_job", "Delay background jobs"),
];

fn memory_profile_index(cfg: &crate::breadram::Config) -> i32 {
    if cfg.mode.as_deref() == Some("monitor") {
        return 0;
    }
    if cfg
        .allowed_actions
        .iter()
        .any(|action| action == "queue_background_job")
    {
        return 2;
    }
    if cfg.mode.is_some() {
        return 1;
    }
    -1
}

fn json_u64(value: Option<&serde_json::Value>) -> Option<u64> {
    value.and_then(|v| v.as_u64())
}

fn json_text(value: Option<&serde_json::Value>) -> String {
    value
        .and_then(|v| v.as_str())
        .unwrap_or("unknown")
        .to_string()
}

fn remember_bytes(bytes: Option<u64>) -> String {
    let Some(bytes) = bytes else {
        return "unknown".into();
    };
    if bytes >= 1024 * 1024 * 1024 {
        format!("{:.1} GiB", bytes as f64 / 1024.0 / 1024.0 / 1024.0)
    } else if bytes >= 1024 * 1024 {
        format!("{} MiB", bytes / 1024 / 1024)
    } else {
        format!("{} KiB", bytes / 1024)
    }
}

fn memory_history_row(record: &serde_json::Value) -> Row {
    let kind = json_text(record.get("kind"));
    let scope = json_text(record.get("scope"));
    let state = json_text(record.get("state"));
    let delta = |key: &str| {
        record
            .get(key)
            .and_then(|v| v.as_i64())
            .map(|v| {
                if v < 0 {
                    format!("freed {}", remember_bytes(Some((-v) as u64)))
                } else {
                    format!("used {}", remember_bytes(Some(v as u64)))
                }
            })
            .unwrap_or_else(|| "not measured".into())
    };
    Row {
        kind: "line".into(),
        id: format!("history:{scope}:{kind}"),
        label: format!("{kind} · {scope}"),
        hint: json_text(record.get("reason")),
        value: format!(
            "{state} · expected {} · measured {}",
            delta("requested_host_ram_delta"),
            delta("observed_host_ram_delta")
        ),
        ..Row::default()
    }
}

fn memory() -> Page {
    let mut p = page("memory", "System", "Memory", "");
    let live = crate::breadram::status();
    let actions = crate::breadram::actions();
    let present = live
        .get("present")
        .and_then(|v| v.as_bool())
        .unwrap_or(false);

    let mut right = group("Right now");
    right.hint = "How much memory is free, and whether Bread OS is freeing some up for you.".into();
    if present {
        let memory = live.get("memory");
        let device = memory
            .and_then(|m| m.get("vram_bytes"))
            .and_then(|v| v.as_u64())
            .map(|v| remember_bytes(Some(v)))
            .or_else(|| {
                memory
                    .and_then(|m| m.get("gtt_used_bytes"))
                    .and_then(|v| v.as_u64())
                    .map(|used| {
                        format!(
                            "{} shared of {}",
                            remember_bytes(Some(used)),
                            remember_bytes(json_u64(memory.and_then(|m| m.get("gtt_total_bytes"))))
                        )
                    })
            })
            .unwrap_or_else(|| "nothing measured it".into());
        let mode = json_text(live.get("mode"));
        let paused = mode == "monitor";
        right.rows = vec![
            Row {
                kind: "value".into(),
                id: "pressure".into(),
                label: "Pressure".into(),
                value: json_text(live.get("pressure").and_then(|v| v.get("state"))),
                ..Row::default()
            },
            Row {
                kind: "value".into(),
                id: "live-mode".into(),
                label: "Mode".into(),
                value: mode.clone(),
                ..Row::default()
            },
            Row {
                kind: "value".into(),
                id: "available".into(),
                label: "Available".into(),
                value: format!(
                    "{} of {}",
                    remember_bytes(json_u64(memory.and_then(|m| m.get("ram_available_bytes")))),
                    remember_bytes(json_u64(memory.and_then(|m| m.get("ram_total_bytes"))))
                ),
                ..Row::default()
            },
            Row {
                kind: "value".into(),
                id: "device".into(),
                label: "Device memory".into(),
                value: device,
                ..Row::default()
            },
            Row {
                kind: "value".into(),
                id: "version".into(),
                label: "Memory manager version".into(),
                value: json_text(live.get("version")),
                ..Row::default()
            },
            Row {
                kind: "button".into(),
                id: "pause".into(),
                label: "Pause".into(),
                hint: "Stops automatic changes now without saving anything. A restart goes back to the saved mode.".into(),
                action: if paused { "Resume".into() } else { "Pause".into() },
                primary: !paused,
                ..Row::default()
            },
        ];
    } else {
        right.rows = vec![Row {
            kind: "value".into(),
            id: "daemon".into(),
            label: "Memory manager".into(),
            hint: "It is not running. You can still change the settings below.".into(),
            value: "Off".into(),
            ..Row::default()
        }];
    }
    p = p.push(right);

    let cfg = match crate::breadram::load() {
        Ok(cfg) => cfg,
        Err(error) => {
            p.status = format!("Could not read the breadram config: {error}");
            return p.push(note(
                "The memory settings stay closed until that file parses again. Nothing was written.",
            ));
        }
    };

    let mut start = group("Starting point");
    start.hint =
        "Named setups that fill in the settings below. You can still change anything afterwards."
            .into();
    start.rows = vec![Row {
        kind: "buttons".into(),
        id: "profile".into(),
        label: "Profile".into(),
        hint: "Watch only never changes anything. The other two free up memory by themselves."
            .into(),
        options: vec!["Watch only".into(), "Desktop".into(), "Server".into()],
        selected: memory_profile_index(&cfg),
        ..Row::default()
    }];
    p = p.push(start);

    let mut automation = group("Automation");
    automation.hint =
        "What the daemon may do on its own. Unticked actions never run automatically.".into();
    let mut rows = vec![Row {
        kind: "select".into(),
        id: "mode".into(),
        label: "Mode".into(),
        hint: "Monitor watches and explains. Automatic acts within the ticked actions.".into(),
        value: match cfg.mode.as_deref() {
            Some("automatic") => "Automatic".into(),
            _ => "Monitor".into(),
        },
        options: vec!["Monitor".into(), "Automatic".into()],
        selected: if cfg.mode.as_deref() == Some("automatic") {
            1
        } else {
            0
        },
        ..Row::default()
    }];
    for (code, label) in MEMORY_ACTIONS {
        let on = cfg.allowed_actions.iter().any(|action| action == code);
        rows.push(Row {
            kind: "check".into(),
            id: code.into(),
            label: label.into(),
            hint: if on {
                "Allowed.".into()
            } else {
                "Off. The daemon will not do this.".into()
            },
            checked: on,
            ..Row::default()
        });
    }
    rows.push(Row {
        kind: "tags".into(),
        id: "never-touch".into(),
        label: "Never touch".into(),
        options: cfg.protected.clone(),
        ..Row::default()
    });
    automation.rows = rows;
    p = p.push(automation);

    let mut backends = group("Model backends");
    backends.hint = "Extra programs the daemon may ask to release memory. Each one only watches the workload scope you name.".into();
    for (index, provider) in cfg.providers.iter().enumerate() {
        let reload_note = match provider.kind.as_str() {
            "ollama" => " Release keeps the model unloaded until something asks for it; the next request pays a cold load.",
            // The shipping app keys this table by the stored kind value
            // and daemon configs store llama_cpp, not its llamacpp key,
            // so that backend shows no note there; match that lookup.
            "llamacpp" => " Unload drops the model; the router reloads it on the next request.",
            "vllm" => " Sleep keeps weights staged and wakes faster than a cold load.",
            "breadsearch" => " Unload drops the embedding session; the next search reloads it on demand.",
            "hook" => " Release and reload mean whatever the hook program does.",
            _ => "",
        };
        backends.rows.push(Row {
            kind: "provider".into(),
            id: format!("provider:{}", provider.name),
            label: if provider.name.is_empty() {
                format!("Backend {}", index + 1)
            } else {
                provider.name.clone()
            },
            hint: format!("{}{}", provider.url, reload_note),
            value: provider.url.clone(),
            detail: provider.scope.clone(),
            tag: provider.name.clone(),
            action: "Remove".into(),
            checked: provider.allow_automation,
            options: vec![match provider.kind.as_str() {
                "llama_cpp" | "llamacpp" => "llama.cpp".into(),
                "ollama" => "Ollama".into(),
                "vllm" => "vLLM".into(),
                "breadsearch" => "Breadsearch".into(),
                "hook" => "Custom hook".into(),
                other => other.to_string(),
            }],
            ..Row::default()
        });
    }
    if backends.rows.is_empty() {
        backends.rows.push(Row {
            kind: "hint".into(),
            id: "no-providers".into(),
            label: "No model backends configured.".into(),
            ..Row::default()
        });
    }
    let mut add = row("leftbutton", "");
    add.id = "add-provider".into();
    add.action = "Add backend".into();
    add.icon = crate::icons::commands("plus").into();
    add.primary = true;
    backends.rows.push(add);
    p = p.push(backends);

    let mut jobs = group("Background jobs");
    jobs.hint = "Queued programs the daemon may run when memory allows. Only a supervised job carries a hard reservation, taken from its estimate.".into();
    jobs.rows = vec![
        toggle(
            "jobs-enabled",
            "Let the daemon run queued jobs",
            "",
            cfg.jobs_enabled.unwrap_or(false),
        ),
        Row {
            kind: "input".into(),
            id: "jobs-total".into(),
            label: "Total memory for jobs (GiB)".into(),
            value: format!("{}", cfg.jobs_total_budget_gib.unwrap_or(8.0)),
            ..Row::default()
        },
        Row {
            kind: "input".into(),
            id: "jobs-estimate".into(),
            label: "Guess per job (GiB)".into(),
            value: format!("{}", cfg.jobs_default_estimate_gib.unwrap_or(2.0)),
            ..Row::default()
        },
        toggle(
            "jobs-auto",
            "Start the next job on its own",
            "",
            cfg.jobs_auto_launch.unwrap_or(false),
        ),
    ];
    p = p.push(jobs);

    let mut effective = group("What the daemon thinks");
    effective.hint =
        "The settings actually in force, and why. File changes apply when the daemon restarts."
            .into();
    let rules = live.get("rules").filter(|v| !v.is_null());
    if present && rules.is_some() {
        let rules = rules.unwrap();
        let list = |key: &str| {
            rules
                .get(key)
                .and_then(|v| v.as_array())
                .map(|items| {
                    items
                        .iter()
                        .filter_map(|v| v.as_str())
                        .collect::<Vec<_>>()
                        .join(", ")
                })
                .filter(|text| !text.is_empty())
                .unwrap_or_else(|| "none".into())
        };
        effective.rows.push(Row {
            kind: "value".into(),
            id: "rules-mode".into(),
            label: "Mode in force".into(),
            value: json_text(rules.get("mode")),
            ..Row::default()
        });
        effective.rows.push(Row {
            kind: "value".into(),
            id: "rules-actions".into(),
            label: "Actions in force".into(),
            value: list("allowed_actions"),
            ..Row::default()
        });
        effective.rows.push(Row {
            kind: "value".into(),
            id: "rules-protected".into(),
            label: "Protected in force".into(),
            value: list("protected"),
            ..Row::default()
        });
        if let Some(budgets) = rules.get("budgets").and_then(|v| v.as_array()) {
            for budget in budgets {
                effective.rows.push(Row {
                    kind: "value".into(),
                    id: format!("budget:{}", json_text(budget.get("scope"))),
                    label: format!("Budget {}", json_text(budget.get("scope"))),
                    value: remember_bytes(json_u64(budget.get("max_bytes"))),
                    ..Row::default()
                });
            }
        }
        effective.rows.push(Row {
            kind: "value".into(),
            id: "config-path".into(),
            label: "Config file".into(),
            value: json_text(live.get("config_path")),
            ..Row::default()
        });
    } else {
        effective.rows.push(Row {
            kind: "value".into(),
            id: "effective".into(),
            label: "Effective settings".into(),
            hint: "Start the daemon to compare the file against what is running.".into(),
            value: "Daemon unavailable".into(),
            ..Row::default()
        });
    }
    p = p.push(effective);

    let mut capabilities = group("What this host can do");
    capabilities.hint = "Each capability the daemon probed, and why anything unavailable stays off. A workload is observation-only when its controls are missing here.".into();
    let entries = live
        .get("capabilities")
        .and_then(|v| v.get("capabilities"))
        .and_then(|v| v.as_array());
    if present && entries.map(|e| !e.is_empty()).unwrap_or(false) {
        for entry in entries.unwrap() {
            let state = json_text(entry.get("state"));
            let reason = entry
                .get("reason")
                .and_then(|v| v.as_str())
                .map(|v| format!(": {v}"))
                .unwrap_or_default();
            capabilities.rows.push(Row {
                kind: "value".into(),
                id: format!("cap:{}", json_text(entry.get("name"))),
                label: json_text(entry.get("name")),
                value: if state == "available" {
                    "Available".into()
                } else {
                    format!("{state}{reason}")
                },
                ..Row::default()
            });
        }
    } else {
        capabilities.rows.push(Row {
            kind: "value".into(),
            id: "cap-none".into(),
            label: "Capabilities".into(),
            hint: "Start the daemon to probe this host.".into(),
            value: "Daemon unavailable".into(),
            ..Row::default()
        });
    }
    p = p.push(capabilities);

    let mut recent = group("Recent changes");
    recent.hint =
        "Newest first. Expected is the plan's guess, measured is what the daemon saw.".into();
    if actions
        .get("present")
        .and_then(|v| v.as_bool())
        .unwrap_or(false)
    {
        let payload = actions.get("actions");
        if let Some(plan) = payload.and_then(|p| p.get("plan")) {
            let explanation = plan
                .get("explanation")
                .and_then(|v| v.as_array())
                .map(|lines| {
                    lines
                        .iter()
                        .take(3)
                        .filter_map(|v| v.as_str())
                        .collect::<Vec<_>>()
                        .join(" ")
                })
                .filter(|text| !text.is_empty())
                .unwrap_or_else(|| "Nothing proposed.".into());
            recent.rows.push(Row {
                kind: "value".into(),
                id: "plan".into(),
                label: format!("Plan ({})", json_text(plan.get("state"))),
                value: explanation,
                ..Row::default()
            });
        }
        if let Some(history) = payload
            .and_then(|p| p.get("history"))
            .and_then(|v| v.as_array())
        {
            for record in history.iter().take(20) {
                recent.rows.push(memory_history_row(record));
            }
        }
    }
    if recent.rows.len() <= 1 {
        recent.rows.push(Row {
            kind: "value".into(),
            id: "history-none".into(),
            label: "History".into(),
            hint: "Nothing recorded yet, or the daemon is unavailable.".into(),
            value: "Empty".into(),
            ..Row::default()
        });
    }
    p.push(recent)
}

const KEYBOARD_LAYOUTS: [(&str, &str); 30] = [
    ("us", "English (US)"),
    ("gb", "English (UK)"),
    ("de", "German"),
    ("fr", "French"),
    ("es", "Spanish"),
    ("it", "Italian"),
    ("pt", "Portuguese"),
    ("nl", "Dutch"),
    ("se", "Swedish"),
    ("no", "Norwegian"),
    ("dk", "Danish"),
    ("fi", "Finnish"),
    ("pl", "Polish"),
    ("cz", "Czech"),
    ("sk", "Slovak"),
    ("hu", "Hungarian"),
    ("ro", "Romanian"),
    ("gr", "Greek"),
    ("tr", "Turkish"),
    ("ru", "Russian"),
    ("ua", "Ukrainian"),
    ("jp", "Japanese"),
    ("kr", "Korean"),
    ("cn", "Chinese"),
    ("br", "Portuguese (Brazil)"),
    ("ca", "English (Canada)"),
    ("ch", "German (Switzerland)"),
    ("be", "Belgian"),
    ("at", "German (Austria)"),
    ("ie", "English (Ireland)"),
];

fn configured_keyboard_layout() -> String {
    std::fs::read_to_string(config_dir().join("hypr/settings.json"))
        .ok()
        .and_then(|text| serde_json::from_str::<serde_json::Value>(&text).ok())
        .and_then(|config| config.get("kb_layout")?.as_str().map(String::from))
        .or_else(|| {
            run("hyprctl", &["getoption", "input:kb_layout"]).and_then(|text| {
                text.strip_prefix("str: ")
                    .map(|value| value.trim().to_string())
            })
        })
        .unwrap_or_else(|| "us".into())
}

fn keyboard_layout_choices(current: &str) -> Vec<(&str, &str)> {
    let mut choices = KEYBOARD_LAYOUTS.to_vec();
    if !choices.iter().any(|(key, _)| *key == current) {
        choices.push((current, current));
    }
    choices
}

fn keyboard_action(id: &str, action: &str, checked: bool) -> Result<(), String> {
    if id.starts_with("shortcut-") {
        return crate::shortcuts::action(id, action);
    }
    if let Some(index) = action
        .strip_prefix("seg:")
        .filter(|_| id == "layout")
        .and_then(|index| index.parse::<usize>().ok())
    {
        let current = configured_keyboard_layout();
        let choices = keyboard_layout_choices(&current);
        let (next, _) = choices.get(index).ok_or("Unknown keyboard layout")?;
        let path = config_dir().join("hypr/settings.json");
        let mut stored = match std::fs::read_to_string(&path) {
            Ok(text) => serde_json::from_str::<serde_json::Value>(&text)
                .map_err(|error| error.to_string())?,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => serde_json::json!({}),
            Err(error) => return Err(error.to_string()),
        };
        let object = stored
            .as_object_mut()
            .ok_or("appearance settings must be a JSON object")?;
        object.insert(
            "kb_layout".into(),
            serde_json::Value::String((*next).into()),
        );
        crate::config::atomic_write(
            &path,
            &serde_json::to_string_pretty(&stored).map_err(|error| error.to_string())?,
        )
        .map_err(|error| error.to_string())?;
        crate::util::hypr_reload();
        return Ok(());
    }
    if action == "action" && id == "ime-config" {
        return std::process::Command::new("fcitx5-configtool")
            .spawn()
            .map(|_| ())
            .map_err(|error| error.to_string());
    }
    if action == "toggle" && id == "ime-enabled" {
        return crate::ime::set_enabled(!checked);
    }
    if action == "action" && id == "ime-install" {
        return crate::ime::install_missing();
    }
    Ok(())
}

fn breadhelp_entry() -> Option<PathBuf> {
    let dir = config_dir().join("autostart");
    for entry in std::fs::read_dir(dir).ok()?.flatten() {
        let path = entry.path();
        if path.extension().and_then(|ext| ext.to_str()) != Some("desktop") {
            continue;
        }
        let text = std::fs::read_to_string(&path).unwrap_or_default();
        if text.lines().any(|line| {
            line.trim()
                .strip_prefix("Exec=")
                .is_some_and(|exec| exec.trim().starts_with("breadhelp"))
        }) {
            return Some(path);
        }
    }
    None
}

fn breadhelp_login() -> bool {
    breadhelp_entry()
        .and_then(|path| std::fs::read_to_string(path).ok())
        .map(|text| !text.lines().any(|line| line.trim() == "Hidden=true"))
        .unwrap_or(false)
}

fn parse_i64(action: &str, min: i64, max: i64, unit: &str) -> Result<i64, String> {
    let value: i64 = action
        .trim_start_matches("input:")
        .trim()
        .parse()
        .map_err(|_| format!("use a whole number of {unit}"))?;
    if !(min..=max).contains(&value) {
        return Err(format!("use between {min} and {max} {unit}"));
    }
    Ok(value)
}

fn desktop_action(id: &str, action: &str) -> Result<(), String> {
    if action == "action" && id.starts_with("box-edit:") {
        let open = disclosure_open(id, false);
        disclosure_state().lock().unwrap().insert(id.into(), !open);
        return Ok(());
    }
    if action == "action"
        && matches!(
            id,
            "bar-shape"
                | "box-more"
                | "css"
                | "shot-advanced"
                | "notes-advanced"
                | "search-more"
                | "automation-advanced"
        )
    {
        let open = disclosure_open(id, false);
        disclosure_state().lock().unwrap().insert(id.into(), !open);
        return Ok(());
    }
    for (prefix, unit) in [
        ("box", "breadbox-sync.service"),
        ("search", "breadmill.service"),
    ] {
        if action == "action" && id == format!("{prefix}-restart") {
            return crate::service::action(unit, "restart");
        }
        if action == "action" && id == format!("{prefix}-logs") {
            return crate::service::open_logs(unit);
        }
    }
    if let Some(previous) = id.strip_prefix("box-name:") {
        if let Some(name) = action.strip_prefix("input:") {
            let name = name.trim();
            let mut contexts = crate::breadbox::load();
            if name.is_empty()
                || name.contains(['\n', '\r'])
                || contexts
                    .iter()
                    .any(|ctx| ctx.name == name && ctx.name != previous)
            {
                return Err("Choose a unique context name".into());
            }
            let context = contexts
                .iter_mut()
                .find(|ctx| ctx.name == previous)
                .ok_or("This context has changed")?;
            if context.name != "default" {
                context.name = name.into();
            }
            return crate::breadbox::save(&contexts);
        }
    }
    if action == "action"
        && matches!(
            id,
            "shot-browse" | "search-roots-browse" | "search-excludes-browse"
        )
    {
        let Some(path) = crate::util::choose_folder("Choose a folder")? else {
            return Ok(());
        };
        if id == "shot-browse" {
            let mut shot = crate::breadshot::load();
            shot.save_dir = path;
            return crate::breadshot::save(&shot);
        }
        let mut config = crate::breadsearch::load();
        let folders = if id == "search-roots-browse" {
            &mut config.index_roots
        } else {
            &mut config.index_excludes
        };
        if !folders.contains(&path) {
            folders.push(path);
        }
        return crate::breadsearch::save(&config);
    }
    if let Some(css) = action.strip_prefix("input:").filter(|_| id == "css-all") {
        return crate::breadbar::save_css(css).map(|_| ());
    }
    if id == "font" {
        if let Some(index) = action
            .strip_prefix("seg:")
            .and_then(|v| v.parse::<usize>().ok())
        {
            let fonts = BAR_FONTS;
            let mut style = crate::breadbar::load();
            if let Some(font) = fonts.get(index) {
                style.font_family = font.to_string();
                crate::breadbar::save(&style)?;
            }
            return Ok(());
        }
    }
    if let Some(text) = action.strip_prefix("slider:") {
        let number: f64 = text.parse().map_err(|_| "bad value".to_string())?;
        let mut style = crate::breadbar::load();
        match id {
            "text-size" => style.font_size = number.round().clamp(8.0, 32.0) as u32,
            "workspace-size" => style.workspace_font_size = number.round().clamp(8.0, 40.0) as u32,
            "inactive" => style.workspace_inactive_opacity = number.clamp(0.0, 1.0),
            "bar-radius" => style.bar_border_radius = number.round().clamp(0.0, 40.0) as u32,
            "bar-padding" => style.bar_padding = number.round().clamp(0.0, 40.0) as u32,
            "stat-gap" => style.stat_gap = number.round().clamp(0.0, 40.0) as u32,
            "tray-icon" => style.tray_icon_size = number.round().clamp(8.0, 32.0) as u32,
            "notif-radius" => {
                style.notification_border_radius = number.round().clamp(0.0, 24.0) as u32
            }
            _ => return Ok(()),
        }
        crate::breadbar::save(&style)?;
        return Ok(());
    }
    if id == "shot-notify" && action == "toggle" {
        let mut shot = crate::breadshot::load();
        shot.silent = !shot.silent;
        return crate::breadshot::save(&shot);
    }
    if id == "shot-freeze" && action == "toggle" {
        let mut shot = crate::breadshot::load();
        shot.freeze = !shot.freeze;
        return crate::breadshot::save(&shot);
    }
    if id == "shot-dir" {
        if let Some(text) = action.strip_prefix("input:") {
            let mut shot = crate::breadshot::load();
            shot.save_dir = text.trim().to_string();
            return crate::breadshot::save(&shot);
        }
    }
    if action.starts_with("input:") && matches!(id, "shot-timeout" | "shot-format") {
        let mut cfg = crate::breadshot::load();
        let text = action.trim_start_matches("input:").trim().to_string();
        match id {
            "shot-timeout" => {
                cfg.notif_timeout = text.parse().map_err(|_| "Enter milliseconds".to_string())?
            }
            "shot-format" => cfg.date_format = text,
            _ => return Ok(()),
        }
        return crate::breadshot::save(&cfg);
    }
    if id == "shot-now" && action == "action" {
        return crate::breadshot::region_to_clipboard();
    }
    if id == "shot-keyboard" && action == "action2" {
        return crate::breadshot::region_to_clipboard();
    }
    if id == "shot-timeout" {
        if let Some(picked) = action
            .strip_prefix("seg:")
            .and_then(|v| v.parse::<usize>().ok())
        {
            let mut cfg = crate::breadshot::load();
            let mut timeouts = vec![2000, 3000, 5000, 10000];
            if !timeouts.contains(&cfg.notif_timeout) {
                timeouts.push(cfg.notif_timeout);
            }
            timeouts.sort_unstable();
            let ms = timeouts
                .get(picked)
                .cloned()
                .ok_or("Choose a notification duration")?;
            cfg.notif_timeout = ms;
            return crate::breadshot::save(&cfg);
        }
    }
    if id == "box-service" && action == "action2" {
        return crate::service::open_logs("breadbox-sync.service");
    }
    if id == "help-login" && action == "toggle" {
        let rows = autostart_rows();
        if let Some(index) = rows
            .iter()
            .position(|entry| entry.command.trim().starts_with("breadhelp"))
        {
            return startup_action(&format!("startup-json:{index}"), "toggle");
        }
        return startup_add("breadhelp --autostart");
    }
    if (id == "help-open" || id == "help-guide" || id == "help-shortcuts") && action == "action" {
        return Command::new("breadhelp")
            .spawn()
            .map(|_| ())
            .map_err(|error| error.to_string());
    }
    if id == "box-add" && action == "action" {
        let mut contexts = crate::breadbox::load();
        let mut name = "work".to_string();
        let mut n = 2;
        while contexts.iter().any(|ctx| ctx.name == name) {
            name = format!("work {n}");
            n += 1;
        }
        contexts.push(crate::breadbox::Context {
            name,
            priority: Vec::new(),
        });
        return crate::breadbox::save(&contexts);
    }
    if id == "box-service" && action == "action" {
        let active = service_active("breadbox-sync.service");
        return systemctl_user(
            if active { "stop" } else { "start" },
            "breadbox-sync.service",
        );
    }
    if let Some(name) = id.strip_prefix("box-remove:") {
        if action == "action" {
            let mut contexts = crate::breadbox::load();
            contexts.retain(|ctx| ctx.name != name);
            return crate::breadbox::save(&contexts);
        }
    }
    if let Some(name) = id.strip_prefix("box:") {
        if let Some(text) = action.strip_prefix("input:") {
            let mut contexts = crate::breadbox::load();
            let priority = crate::breadbox::split_list(text);
            match contexts.iter_mut().find(|ctx| ctx.name == name) {
                Some(ctx) => ctx.priority = priority,
                None => contexts.push(crate::breadbox::Context {
                    name: name.to_string(),
                    priority,
                }),
            }
            return crate::breadbox::save(&contexts);
        }
    }
    if id.starts_with("notes-") {
        if id == "notes-folder" && action == "action" {
            let dir = home_dir().join("Documents/Notes");
            let _ = std::fs::create_dir_all(&dir);
            return Command::new("xdg-open")
                .arg(dir)
                .spawn()
                .map(|_| ())
                .map_err(|error| error.to_string());
        }
        let mut cfg = crate::breadpad::load();
        match (id, action) {
            ("notes-type", _) if action.starts_with("seg:") => {
                let index = action
                    .strip_prefix("seg:")
                    .and_then(|value| value.parse::<usize>().ok())
                    .unwrap_or(0);
                cfg.default_type = match index {
                    1 => "reminder",
                    2 => "task",
                    _ => "note",
                }
                .into();
            }
            ("notes-workspace-tag", "toggle") => cfg.workspace_tag = !cfg.workspace_tag,
            ("notes-ollama", "toggle") => cfg.ollama_enabled = !cfg.ollama_enabled,
            ("notes-calendar", "toggle") => cfg.calendar_enabled = !cfg.calendar_enabled,
            ("notes-snooze", _) if action.starts_with("input:") => {
                let list = crate::breadbox::split_list(action.trim_start_matches("input:"));
                if list.is_empty() {
                    return Err("add at least one snooze choice".into());
                }
                cfg.snooze_options = list;
            }
            ("notes-archive", _) if action.starts_with("input:") => {
                cfg.archive_after_days = parse_i64(action, 0, 3650, "days")?;
            }
            ("notes-confidence", _) if action.starts_with("input:") => {
                let value: f64 = action
                    .trim_start_matches("input:")
                    .trim()
                    .parse()
                    .map_err(|_| "use a number between 0 and 1".to_string())?;
                if !(0.0..=1.0).contains(&value) {
                    return Err("use a number between 0 and 1".into());
                }
                cfg.ollama_confidence_threshold = value;
            }
            ("notes-morning", _) if action.starts_with("input:") => {
                let text = action.trim_start_matches("input:").trim();
                if !crate::breadpad::valid_morning_time(text) {
                    return Err("use 24-hour time like 08:00".into());
                }
                cfg.reminders_default_morning = text.into();
            }
            ("notes-grace", _) if action.starts_with("input:") => {
                cfg.reminders_missed_grace_minutes = parse_i64(action, 0, 1440, "minutes")?;
            }
            ("notes-endpoint", _) if action.starts_with("input:") => {
                cfg.ollama_endpoint = action.trim_start_matches("input:").trim().into();
            }
            ("notes-model", _) if action.starts_with("input:") => {
                cfg.ollama_model = action.trim_start_matches("input:").trim().into();
            }
            ("notes-model-path", _) if action.starts_with("input:") => {
                cfg.model_path = action.trim_start_matches("input:").trim().into();
            }
            ("notes-tokenizer", _) if action.starts_with("input:") => {
                cfg.tokenizer_path = action.trim_start_matches("input:").trim().into();
            }
            ("notes-cal-url", _) if action.starts_with("input:") => {
                cfg.calendar_url = action.trim_start_matches("input:").trim().into();
            }
            ("notes-cal-user", _) if action.starts_with("input:") => {
                cfg.calendar_username = action.trim_start_matches("input:").trim().into();
            }
            ("notes-cal-password", _) if action.starts_with("input:") => {
                cfg.calendar_password = action.trim_start_matches("input:").trim().into();
            }
            _ => return Ok(()),
        }
        return crate::breadpad::save(&cfg);
    }
    if id == "search-index" && action == "toggle" {
        let mut cfg = crate::breadsearch::load();
        cfg.power_enabled = !cfg.power_enabled;
        return crate::breadsearch::save(&cfg);
    }
    if id == "search-battery" && action == "toggle" {
        let mut cfg = crate::breadsearch::load();
        cfg.run_on_battery = !cfg.run_on_battery;
        return crate::breadsearch::save(&cfg);
    }
    if id == "search-backend" {
        if let Some(index) = action
            .strip_prefix("seg:")
            .and_then(|v| v.parse::<usize>().ok())
        {
            let mut cfg = crate::breadsearch::load();
            if let Some((code, _)) = crate::breadsearch::BACKENDS.get(index) {
                cfg.backend = (*code).into();
                return crate::breadsearch::save(&cfg);
            }
        }
        return Ok(());
    }
    if id == "search-service" && action == "action" {
        let active = service_active("breadmill.service");
        return systemctl_user(if active { "stop" } else { "start" }, "breadmill.service");
    }
    if let Some(text) = action.strip_prefix("input:") {
        let mut cfg = crate::breadsearch::load();
        match id {
            "search-roots" => cfg.index_roots = crate::breadsearch::split_list(text),
            "search-excludes" => cfg.index_excludes = crate::breadsearch::split_list(text),
            "search-extensions" => cfg.index_extensions = crate::breadsearch::split_list(text),
            "search-max" => {
                let value: f64 = text
                    .trim()
                    .parse()
                    .map_err(|_| "use a size in megabytes".to_string())?;
                if !(0.1..=500.0).contains(&value) {
                    return Err("use a size between 0.1 and 500 MB".into());
                }
                cfg.max_file_mb = value;
            }
            "search-limit" => {
                cfg.search_limit = parse_i64(action, 1, 100, "results")?;
            }
            "search-snippet" => {
                cfg.snippet_len = parse_i64(action, 20, 2000, "characters")?;
            }
            _ => return Ok(()),
        }
        return crate::breadsearch::save(&cfg);
    }
    if action != "action" {
        return Ok(());
    }
    match id {
        "clip-history" => Command::new("breadclip")
            .spawn()
            .map(|_| ())
            .map_err(|error| error.to_string()),
        "notes-folder" => {
            let dir = home_dir().join("Documents/Notes");
            let _ = std::fs::create_dir_all(&dir);
            Command::new("xdg-open")
                .arg(dir)
                .spawn()
                .map(|_| ())
                .map_err(|error| error.to_string())
        }
        "clip-service" => {
            let active = service_active("breadclipd.service");
            systemctl_user(if active { "stop" } else { "start" }, "breadclipd.service")
        }
        _ => Ok(()),
    }
}

fn service_active(unit: &str) -> bool {
    Command::new("systemctl")
        .args(["--user", "is-active", "--quiet", unit])
        .output()
        .map(|out| out.status.success())
        .unwrap_or(false)
}

/// The shipping ServiceControl summary line: running state plus whether
/// the unit starts at login. Enabled is read from the wants symlink as
/// well as systemctl, so it stays correct where the user bus is absent.
fn service_summary(unit: &str) -> String {
    let active = service_active(unit);
    let config = crate::config::config_dir();
    let enabled = ["default.target.wants", "multi-user.target.wants"]
        .iter()
        .any(|dir| config.join(format!("systemd/user/{dir}/{unit}")).exists())
        || crate::service::status(unit)
            .map(|s| s.enabled)
            .unwrap_or(false);
    format!(
        "{} \u{00b7} {}",
        if active { "Running" } else { "Stopped" },
        if enabled {
            "starts at login"
        } else {
            "doesn't start at login"
        }
    )
}

fn systemctl_user(verb: &str, unit: &str) -> Result<(), String> {
    let out = Command::new("systemctl")
        .args(["--user", verb, unit])
        .output()
        .map_err(|error| error.to_string())?;
    if out.status.success() {
        Ok(())
    } else {
        let stderr = String::from_utf8_lossy(&out.stderr).trim().to_string();
        Err(if stderr.is_empty() {
            format!("systemctl --user {verb} {unit} failed")
        } else {
            stderr
        })
    }
}

fn unix_stamp(seconds: u64) -> String {
    Command::new("date")
        .args(["-d", &format!("@{seconds}"), "+%Y-%m-%d %H:%M"])
        .output()
        .ok()
        .map(|out| String::from_utf8_lossy(&out.stdout).trim().to_string())
        .filter(|text| !text.is_empty())
        .unwrap_or_else(|| format!("@{seconds}"))
}

fn privacy_action(id: &str, action: &str) -> Result<(), String> {
    use std::sync::atomic::Ordering::Relaxed;
    if action == "toggle" {
        let prefs = crate::breadbug::load();
        if id == "bug-upload" {
            let next = !prefs.upload;
            // On-to-off transition with reports queued: ask first and hold
            // the save until the user chooses (BSET-133 logic, BSET-136).
            if crate::breadbug::discard_prompt_needed(prefs.upload, next, crate::breadbug::queued())
            {
                DISCARD_QUEUE_PROMPT.store(true, Relaxed);
                return Ok(());
            }
            DISCARD_QUEUE_PROMPT.store(false, Relaxed);
            return crate::breadbug::save(next, prefs.notify);
        }
        if id == "bug-notify" {
            return crate::breadbug::save(prefs.upload, !prefs.notify);
        }
        if let Some(app) = id.strip_prefix("bug-app-") {
            let mut excluded = prefs.excluded.clone();
            if excluded.iter().any(|entry| entry == app) {
                excluded.retain(|entry| entry != app);
            } else {
                excluded.push(app.to_string());
            }
            return crate::breadbug::save_exclusions(&excluded);
        }
        return Ok(());
    }
    if action == "action" && id == "bug-discard-queue" {
        let notify = crate::breadbug::load().notify;
        crate::breadbug::clear_queue();
        DISCARD_QUEUE_PROMPT.store(false, Relaxed);
        return crate::breadbug::save(false, notify);
    }
    if action == "action" && id == "bug-keep-queue" {
        let notify = crate::breadbug::load().notify;
        DISCARD_QUEUE_PROMPT.store(false, Relaxed);
        return crate::breadbug::save(false, notify);
    }
    if matches!(action, "action" | "confirmed") {
        if let Some(receipt) = id.strip_prefix("bug-delete-") {
            crate::breadbug::delete_report(receipt)?;
            return Ok(());
        }
    }
    if action == "action" && id == "bug-folder" {
        let dir = crate::breadbug::state_dir();
        let _ = std::fs::create_dir_all(&dir);
        return std::process::Command::new("xdg-open")
            .arg(dir)
            .spawn()
            .map(|_| ())
            .map_err(|error| error.to_string());
    }
    if matches!(action, "action" | "confirmed") && id == "bug-clear" {
        crate::breadbug::clear_queue();
        DISCARD_QUEUE_PROMPT.store(false, Relaxed);
        return Ok(());
    }
    if matches!(action, "action" | "confirmed") && id == "bug-wipe" {
        return crate::breadbug::wipe_local();
    }
    if action == "action" && id == "bug-open" {
        return crate::breadbug::open_reporter();
    }
    if action == "action" && id == "bug-privacy" {
        return crate::breadbug::open_breadbug_privacy();
    }
    if id == "bug-store-cap" {
        if let Some(text) = action.strip_prefix("input:") {
            let bytes = text
                .trim()
                .parse::<u64>()
                .ok()
                .and_then(|mib| mib.checked_mul(1 << 20))
                .ok_or("Enter a whole number of MiB")?;
            return crate::breadbug::save_store_cap(bytes);
        }
    }
    Ok(())
}

fn notifications_action(id: &str, action: &str) -> Result<(), String> {
    if action.starts_with("input:") && (id == "notif-start" || id == "notif-end") {
        let value = action.trim_start_matches("input:").trim();
        let valid = value.len() == 5
            && value.as_bytes()[2] == b':'
            && value[..2].parse::<u32>().is_ok_and(|hour| hour < 24)
            && value[3..].parse::<u32>().is_ok_and(|minute| minute < 60);
        if !valid {
            return Err("use 24-hour time like 22:00".into());
        }
        let mut prefs = crate::notifications::load()?;
        let key = if id == "notif-start" { "start" } else { "end" };
        if let Some(object) = prefs.as_object_mut() {
            object.insert(key.into(), serde_json::Value::String(value.into()));
        }
        return crate::notifications::save(&prefs);
    }
    if action == "toggle" {
        let key = match id {
            "dnd" => "dnd",
            "schedule" => "schedule",
            "lock-screen" => "lock_screen",
            "sound" => "sound",
            _ => return Ok(()),
        };
        return crate::notifications::toggle(key);
    }
    if action == "select" || action.starts_with("seg:") {
        if let Some(name) = id.strip_prefix("app:") {
            // The dropdown lists every policy; the cycling writer is also
            // kept for the older select control.
            if let Some(index) = action
                .strip_prefix("seg:")
                .and_then(|index| index.parse::<usize>().ok())
            {
                return crate::notifications::set_app_policy(
                    name,
                    ["all", "banners", "history", "off"]
                        .get(index)
                        .copied()
                        .ok_or("Unknown notification policy")?,
                );
            }
            return crate::notifications::cycle_app(name);
        }
    }
    if action == "action" && id == "history" {
        let out = Command::new("breadbar")
            .arg("--history")
            .output()
            .map_err(|error| error.to_string())?;
        return if out.status.success() {
            Ok(())
        } else {
            Err(String::from_utf8_lossy(&out.stderr).trim().to_string())
        };
    }
    Ok(())
}

fn startup_add_app(app: &str) -> Result<(), String> {
    if !app.ends_with(".desktop")
        || !app
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'_' | b'-'))
    {
        return Err("Enter an app id ending in .desktop".into());
    }
    let text = applications_dirs()
        .iter()
        .find_map(|dir| std::fs::read_to_string(dir.join(app)).ok())
        .ok_or("No such app is installed")?;
    let name = text
        .lines()
        .find_map(|line| line.trim().strip_prefix("Name="))
        .unwrap_or(app.trim_end_matches(".desktop"))
        .to_string();
    let mut rows = autostart_rows();
    rows.push(AutostartRow {
        command: format!("gtk-launch {app}"),
        label: name,
        enabled: true,
    });
    save_autostart_rows(&rows)?;
    *startup_form()
        .lock()
        .unwrap_or_else(|error| error.into_inner()) = None;
    Ok(())
}

fn startup_action(id: &str, action: &str) -> Result<(), String> {
    if id == "startup-unlock" && action == "confirmed" {
        *startup_unlocked_cell().lock().unwrap() = true;
        return Ok(());
    }
    if id == "startup-pick-app" {
        if let Some(index) = action
            .strip_prefix("seg:")
            .and_then(|index| index.parse::<usize>().ok())
        {
            let apps = installed_apps();
            let (desktop, _) = apps.get(index).ok_or("That app is no longer installed")?;
            return startup_add_app(desktop);
        }
        return Ok(());
    }
    if id == "startup-services" && action == "action" {
        let mut state = disclosure_state()
            .lock()
            .unwrap_or_else(|error| error.into_inner());
        let open = !*state.get(id).unwrap_or(&false);
        state.insert(id.to_string(), open);
        return Ok(());
    }
    if action == "action" && (id == "startup-add-app" || id == "startup-add-command") {
        *startup_form()
            .lock()
            .unwrap_or_else(|error| error.into_inner()) = Some(if id == "startup-add-app" {
            "app"
        } else {
            "command"
        });
        return Ok(());
    }
    if id == "startup-new-command" && action.starts_with("input:") {
        let command = action.trim_start_matches("input:").trim();
        if command.is_empty() || command.contains(['\n', '\r']) {
            return Err("Enter a single command".into());
        }
        let mut rows = autostart_rows();
        rows.push(AutostartRow {
            label: startup_app_name(command),
            command: command.into(),
            enabled: true,
        });
        save_autostart_rows(&rows)?;
        *startup_form()
            .lock()
            .unwrap_or_else(|error| error.into_inner()) = None;
        return Ok(());
    }
    if id == "startup-new-app" && action.starts_with("input:") {
        return startup_add_app(action.trim_start_matches("input:").trim());
    }
    let Some(index) = id.strip_prefix("startup-json:") else {
        return Ok(());
    };
    let index: usize = index.parse().map_err(|_| "bad startup entry".to_string())?;
    let mut rows = autostart_rows();
    let entry = rows.get_mut(index).ok_or("that startup entry is gone")?;
    if action == "toggle" {
        if is_system_startup(&entry.command) && !startup_unlocked() {
            return Err("Confirm changing desktop services first".into());
        }
        entry.enabled = !entry.enabled;
        return save_autostart_rows(&rows);
    }
    if action == "action" {
        return std::process::Command::new("xdg-open")
            .arg(autostart_json_path())
            .spawn()
            .map(|_| ())
            .map_err(|error| error.to_string());
    }
    Ok(())
}

fn spawn_editor(path: &std::path::Path) -> Result<(), String> {
    let editor = std::env::var("EDITOR").unwrap_or_else(|_| "nano".into());
    Command::new("kitty")
        .args(["-e", &editor])
        .arg(path)
        .spawn()
        .map(|_| ())
        .map_err(|error| error.to_string())
}

fn open_lock_example() -> Result<(), String> {
    let candidates = [
        "/usr/share/doc/breadlock/breadlock.example.toml",
        "/usr/share/breadlock/breadlock.example.toml",
        "/usr/share/doc/breadlock/examples/breadlock.example.toml",
    ];
    if let Some(path) = candidates
        .iter()
        .find(|path| std::path::Path::new(path).is_file())
    {
        return spawn_editor(std::path::Path::new(path));
    }
    Err("no example file is installed".into())
}

fn lock_action(id: &str, action: &str) -> Result<(), String> {
    if id == "lock-advanced" && action == "action" {
        let open = disclosure_open(id, false);
        disclosure_state()
            .lock()
            .unwrap_or_else(|error| error.into_inner())
            .insert(id.to_string(), !open);
        return Ok(());
    }
    if id == "clock-customise" && action == "action" {
        *lock_custom_cell()
            .lock()
            .unwrap_or_else(|error| error.into_inner()) = true;
        return Ok(());
    }
    let mut cfg = crate::lock::load()?;
    if let Some(index) = action
        .strip_prefix("seg:")
        .and_then(|v| v.parse::<usize>().ok())
    {
        match id {
            "background" => {
                cfg.background_mode = if index == 0 { "image" } else { "color" }.into();
                return crate::lock::save(&cfg);
            }
            "clock" => {
                let seconds = cfg.clock_format.contains("%S");
                cfg.clock_format = crate::lock::clock_format(index == 1, seconds).into();
                return crate::lock::save(&cfg);
            }
            "font" => {
                let fonts = lock_fonts(&cfg.font_family);
                if let Some(font) = fonts.get(index) {
                    cfg.font_family = font.clone();
                    return crate::lock::save(&cfg);
                }
                return Ok(());
            }
            "fail-timeout" => {
                cfg.fail_timeout_ms = *wait_values(cfg.fail_timeout_ms)
                    .get(index)
                    .ok_or("Unknown wait time")?;
                return crate::lock::save(&cfg);
            }
            _ => {}
        }
    }
    if action == "toggle" && id == "seconds" {
        let twelve = cfg.clock_format.contains("%I");
        let seconds = !cfg.clock_format.contains("%S");
        cfg.clock_format = crate::lock::clock_format(twelve, seconds).into();
        return crate::lock::save(&cfg);
    }
    if action == "action" && id == "lock-browse" {
        if let Some(path) = crate::util::choose_file("Choose a lock screen picture", "png")? {
            cfg.background_path = path;
            return crate::lock::save(&cfg);
        }
        return Ok(());
    }
    if action == "action" && (id == "clock-reset" || id == "clock-custom") {
        cfg.clock_format = "%H:%M".into();
        return crate::lock::save(&cfg);
    }
    if let Some(format) = action
        .strip_prefix("input:")
        .filter(|_| id == "clock-custom")
    {
        let format = format.trim();
        if format.is_empty() || format.contains(['\n', '\0']) {
            return Err("Enter a clock format like %H:%M".into());
        }
        cfg.clock_format = format.into();
        return crate::lock::save(&cfg);
    }
    if action == "toggle" && id == "background-blur" {
        cfg.background_blur = !cfg.background_blur;
        return crate::lock::save(&cfg);
    }
    if action.starts_with("input:") && id == "background-path" {
        cfg.background_path = action.trim_start_matches("input:").trim().to_string();
        return crate::lock::save(&cfg);
    }
    if action == "action" && id == "lock-now" {
        let _ = Command::new("loginctl").arg("lock-session").spawn();
        return Ok(());
    }
    if id == "open-lock-config" && action == "action" {
        return spawn_editor(&crate::lock::path());
    }
    if (id == "open-lock-config" && action == "action2")
        || (id == "open-lock-example" && action == "action")
    {
        return open_lock_example();
    }
    Ok(())
}

fn preferences_action(page: &str, id: &str, action: &str) -> Result<(), String> {
    let mut prefs = crate::prefs::load();
    match page {
        "mouse" => {
            if let Some(value) = action.strip_prefix("slider:") {
                let value: f64 = value.parse().map_err(|_| "enter a number")?;
                match id {
                    "speed" => prefs.pointer_speed = value,
                    "scroll-factor" => prefs.scroll_factor = value,
                    _ => return Ok(()),
                }
                return crate::desktop::save_preferences(&prefs);
            }
            if action == "toggle" {
                match id {
                    "tap" => prefs.tap_to_click = !prefs.tap_to_click,
                    "natural" => prefs.natural_scroll = !prefs.natural_scroll,
                    "disable-typing" => prefs.disable_while_typing = !prefs.disable_while_typing,
                    _ => return Ok(()),
                }
                return crate::desktop::save_preferences(&prefs);
            }
            if action == "select" && id == "click-method" {
                prefs.click_method = if prefs.click_method == "clickfinger" {
                    "buttonareas".into()
                } else {
                    "clickfinger".into()
                };
                return crate::desktop::save_preferences(&prefs);
            }
            if let Some(index) = action
                .strip_prefix("seg:")
                .and_then(|value| value.parse::<usize>().ok())
            {
                match id {
                    "click-method" => {
                        prefs.click_method = if index == 1 {
                            "buttonareas"
                        } else {
                            "clickfinger"
                        }
                        .into();
                        return crate::desktop::save_preferences(&prefs);
                    }
                    "follow-mouse" => {
                        let (value, _) =
                            FOLLOW_MOUSE_MODES.get(index).ok_or("Unknown focus mode")?;
                        let number: i64 = value.parse().map_err(|_| "Unknown focus mode")?;
                        return save_hypr_setting("follow_mouse", serde_json::json!(number));
                    }
                    _ => {}
                }
            }
        }
        "a11y" => {
            if action == "toggle" {
                match id {
                    "stronger-borders" => prefs.stronger_borders = !prefs.stronger_borders,
                    "reduce-motion" => prefs.reduce_motion = !prefs.reduce_motion,
                    "zoom" => {
                        let zoom = hypr_option("cursor:zoom_factor").unwrap_or(1.0);
                        if zoom > 1.0 {
                            *last_zoom().lock().unwrap() = zoom as f64;
                            return set_zoom(1.0);
                        }
                        return set_zoom(last_zoom().lock().unwrap().max(1.5));
                    }
                    "orca" => {
                        let running = Command::new("pgrep")
                            .args(["-x", "orca"])
                            .output()
                            .map(|out| out.status.success())
                            .unwrap_or(false);
                        if !running && !crate::util::command_exists("orca") {
                            crate::updates::pacman_install(&["orca".into()])?;
                        }
                        let mut command = Command::new("orca");
                        if running {
                            command.arg("--quit");
                        }
                        return command
                            .spawn()
                            .map(|_| ())
                            .map_err(|error| error.to_string());
                    }
                    _ => return Ok(()),
                }
                return crate::desktop::save_preferences(&prefs);
            }
            if action == "action" && id == "kmag" {
                return Command::new("kmag")
                    .spawn()
                    .map(|_| ())
                    .map_err(|error| error.to_string());
            }
            if action == "action" && id == "kmag-install" {
                return crate::updates::pacman_install(&["kmag".into()]);
            }
            if id == "zoom-level" {
                if let Some(value) = action.strip_prefix("slider:") {
                    let factor: f64 = value.parse().map_err(|_| "bad zoom".to_string())?;
                    *last_zoom().lock().unwrap() = factor;
                    return set_zoom(factor);
                }
            }
            if let Some(index) = action
                .strip_prefix("seg:")
                .and_then(|v| v.parse::<usize>().ok())
            {
                match id {
                    "text-size" => {
                        prefs.text_size = [14, 16, 18].get(index).copied().unwrap_or(14);
                        return crate::desktop::save_preferences(&prefs);
                    }
                    "cursor-size" => {
                        prefs.cursor_size = [24, 32, 48].get(index).copied().unwrap_or(24);
                        return crate::desktop::save_preferences(&prefs);
                    }
                    _ => return Ok(()),
                }
            }
        }
        _ => {}
    }
    Ok(())
}

fn memory_action(id: &str, action: &str) -> Result<(), String> {
    memory_action_at(&crate::breadram::path(), id, action)
}

fn memory_action_at(path: &std::path::Path, id: &str, action: &str) -> Result<(), String> {
    let mut cfg = crate::breadram::load_from(path)?;
    if action == "select" && id == "mode" {
        cfg.mode = Some(if cfg.mode.as_deref() == Some("automatic") {
            "monitor".to_string()
        } else {
            "automatic".to_string()
        });
        return crate::breadram::save_to(path, &cfg);
    }
    if action == "action" && id == "pause" {
        let live = crate::breadram::status();
        if live.get("present").and_then(|v| v.as_bool()) != Some(true) {
            return Err("the daemon could not be reached".into());
        }
        let paused = live.get("mode").and_then(|v| v.as_str()) == Some("monitor");
        crate::breadram::set_mode(if paused { "automatic" } else { "monitor" }, false)?;
        return Ok(());
    }
    if action == "toggle" {
        if id == "jobs-enabled" {
            cfg.jobs_enabled = Some(!cfg.jobs_enabled.unwrap_or(false));
            return crate::breadram::save_to(path, &cfg);
        }
        if id == "jobs-auto" {
            cfg.jobs_auto_launch = Some(!cfg.jobs_auto_launch.unwrap_or(false));
            return crate::breadram::save_to(path, &cfg);
        }
        if !MEMORY_ACTIONS.iter().any(|(code, _)| *code == id) {
            return Ok(());
        }
        if let Some(index) = cfg.allowed_actions.iter().position(|code| code == id) {
            cfg.allowed_actions.remove(index);
        } else {
            cfg.allowed_actions.push(id.to_string());
        }
        return crate::breadram::save_to(path, &cfg);
    }
    if let Some(index) = action.strip_prefix("seg:").and_then(|v| v.parse().ok()) {
        if id == "profile" {
            let profile = match index {
                0 => "monitor",
                1 => "desktop",
                2 => "headless-server",
                _ => return Ok(()),
            };
            return crate::breadram::apply_profile_to(path, profile);
        }
    }
    if let Some(index) = action
        .strip_prefix("tag-remove:")
        .and_then(|v| v.parse::<usize>().ok())
    {
        if cfg.protected.get(index).is_some() {
            cfg.protected.remove(index);
            return crate::breadram::save_to(path, &cfg);
        }
    }
    if action == "action" {
        if id == "add-provider" {
            cfg.providers.push(crate::breadram::Provider {
                name: "New backend".into(),
                kind: "ollama".into(),
                url: "http://127.0.0.1:11434".into(),
                scope: String::new(),
                allow_automation: false,
            });
            return crate::breadram::save_to(path, &cfg);
        }
        if let Some(name) = id.strip_prefix("provider:") {
            cfg.providers.retain(|provider| provider.name != name);
            return crate::breadram::save_to(path, &cfg);
        }
    }
    if let Some(text) = action.strip_prefix("tag-add:") {
        let text = text.trim();
        if !text.is_empty() && !cfg.protected.iter().any(|scope| scope == text) {
            cfg.protected.push(text.to_string());
            return crate::breadram::save_to(path, &cfg);
        }
    }
    if let Some(text) = action.strip_prefix("input:") {
        let text = text.trim();
        match id {
            "jobs-total" => {
                cfg.jobs_total_budget_gib =
                    Some(text.parse().map_err(|_| "enter a number of GiB")?);
                return crate::breadram::save_to(path, &cfg);
            }
            "jobs-estimate" => {
                cfg.jobs_default_estimate_gib =
                    Some(text.parse().map_err(|_| "enter a number of GiB")?);
                return crate::breadram::save_to(path, &cfg);
            }
            _ => {}
        }
    }
    if let Some(name) = id.strip_prefix("provider:") {
        let Some(provider) = cfg
            .providers
            .iter_mut()
            .find(|provider| provider.name == name)
        else {
            return Ok(());
        };
        if let Some(text) = action.strip_prefix("provider-name:") {
            let text = text.trim();
            if text.is_empty() {
                return Err("a backend needs a name".into());
            }
            provider.name = text.to_string();
            return crate::breadram::save_to(path, &cfg);
        }
        if let Some(text) = action.strip_prefix("provider-url:") {
            provider.url = text.trim().to_string();
            return crate::breadram::save_to(path, &cfg);
        }
        if let Some(text) = action.strip_prefix("provider-scope:") {
            provider.scope = text.trim().to_string();
            return crate::breadram::save_to(path, &cfg);
        }
        if action == "provider-kind" {
            let kinds = ["ollama", "llamacpp", "vllm", "breadsearch", "hook"];
            let current = kinds
                .iter()
                .position(|kind| {
                    *kind == provider.kind || (*kind == "llamacpp" && provider.kind == "llama_cpp")
                })
                .unwrap_or(0);
            provider.kind = kinds[(current + 1) % kinds.len()].to_string();
            return crate::breadram::save_to(path, &cfg);
        }
        if action == "provider-automation" {
            provider.allow_automation = !provider.allow_automation;
            return crate::breadram::save_to(path, &cfg);
        }
    }
    Ok(())
}

// --------------------------------------------------------------------- getapps

#[derive(Clone, Default)]
struct AppSearch {
    query: String,
    source: String,
    results: Vec<crate::apps::App>,
    errors: Vec<String>,
    searched: bool,
}

const APP_SOURCES: [(&str, &str); 4] = [
    ("", "All"),
    ("repository", "BOS repositories"),
    ("flathub", "Flathub"),
    ("aur", "AUR"),
];
const APP_CATEGORIES: [(&str, &str); 5] = [
    ("chat", "Communication"),
    ("video", "Media"),
    ("game", "Games"),
    ("graphics", "Creativity"),
    ("editor", "Development"),
];

fn app_results_cell() -> &'static Mutex<AppSearch> {
    static RESULTS: OnceLock<Mutex<AppSearch>> = OnceLock::new();
    RESULTS.get_or_init(|| Mutex::new(AppSearch::default()))
}

fn aur_results_cell() -> &'static Mutex<(String, Vec<crate::apps::App>, Vec<String>)> {
    static CELL: OnceLock<Mutex<(String, Vec<crate::apps::App>, Vec<String>)>> = OnceLock::new();
    CELL.get_or_init(|| Mutex::new((String::new(), Vec::new(), Vec::new())))
}

fn aur() -> Page {
    let mut p = page(
        "aur",
        "System",
        "AUR",
        "Packages built by the community. Review the PKGBUILD before you confirm.",
    );
    let (query, results, errors) = aur_results_cell()
        .lock()
        .unwrap_or_else(|error| error.into_inner())
        .clone();
    p = p.rows(
        "Search",
        vec![Row {
            kind: "input".into(),
            id: "aur-search".into(),
            label: "Search the AUR".into(),
            hint: "Type a name and press Enter.".into(),
            value: query.clone(),
            ..Row::default()
        }],
    );
    let mut block = group("Results");
    for error in &errors {
        block.rows.push(Row {
            kind: "hint".into(),
            id: "aur-error".into(),
            label: error.clone(),
            ..Row::default()
        });
    }
    if results.is_empty() {
        block.rows.push(Row {
            kind: "hint".into(),
            id: "aur-empty".into(),
            label: if query.is_empty() {
                "Search for a package to see results here.".into()
            } else {
                "No results.".into()
            },
            ..Row::default()
        });
    }
    for app in results.iter().filter(|app| app.source == "aur") {
        block.rows.push(Row {
            kind: "line".into(),
            id: format!("aur-install-{}", app.id),
            label: app.name.clone(),
            hint: format!("{} · {}", app.version, app.description),
            action: if app.installed {
                "Installed"
            } else {
                "Install"
            }
            .into(),
            enabled: !app.installed,
            ..Row::default()
        });
    }
    p.push(block)
}

fn packages_blocks() -> Vec<Block> {
    let mut blocks = Vec::new();
    let installed = crate::apps::bakery_packages();
    let outdated: Vec<String> = crate::updates::bakery_updates()
        .map(|pending| pending.into_iter().map(|item| item.name).collect())
        .unwrap_or_default();
    if installed.is_empty() {
        blocks.push(group("Bread ecosystem (bakery)"));
        blocks[0].rows.push(Row {
            kind: "hint".into(),
            id: "packages-empty".into(),
            label: "No bakery packages found. ~/.local/state/bakery/installed.json is missing or empty.".into(),
            ..Row::default()
        });
    } else {
        let mut block = group("Bread ecosystem (bakery)");
        for (name, version) in &installed {
            let can_update = outdated.iter().any(|outdated| outdated == name);
            block.rows.push(Row {
                kind: "line".into(),
                id: format!("package-update-{name}"),
                label: name.clone(),
                hint: version.clone(),
                action: if can_update { "Update" } else { "" }.into(),
                enabled: can_update,
                ..Row::default()
            });
        }
        block.rows.push(Row {
            kind: "line".into(),
            id: "packages-update-all".into(),
            label: "Update all".into(),
            hint: "Updates every bread app with bakery.".into(),
            action: "Run".into(),
            ..Row::default()
        });
        blocks.push(block);
    }
    let mut system = group("System packages (pacman)");
    system.hint = "Official repositories. Needs your password.".into();
    system.rows = vec![Row {
        kind: "line".into(),
        id: "packages-system".into(),
        label: "Update system (pacman -Syu)".into(),
        action: "Run".into(),
        ..Row::default()
    }];
    blocks.push(system);
    blocks
}

fn packages() -> Page {
    let mut p = page(
        "packages",
        "System",
        "Packages",
        "Bread apps installed with bakery, and the system packages below them.",
    );
    for block in packages_blocks() {
        p = p.push(block);
    }
    p
}

fn packages_action(id: &str, action: &str) -> Result<(), String> {
    if action != "action" {
        return Ok(());
    }
    if let Some(name) = id.strip_prefix("package-update-") {
        return crate::updates::update("bakery", name);
    }
    if id == "packages-update-all" {
        return crate::updates::update("bakery", "");
    }
    if id == "packages-system" {
        return crate::updates::update("pacman", "");
    }
    Ok(())
}

fn firmware() -> Page {
    let result = crate::updates::firmware();
    let devices = result.as_deref().unwrap_or_default();
    let secure_boot = crate::secureboot::get_secure_boot_status();
    firmware_page(devices, &secure_boot)
}

fn firmware_page(
    devices: &[crate::updates::Firmware],
    secure_boot: &crate::secureboot::SecureBootStatus,
) -> Page {
    let mut p = page(
        "firmware",
        "System",
        "Firmware",
        "Updates for the computer itself: the BIOS, camera, dock and other parts that support it.",
    );
    // The shipping get_updatable_firmware returns an empty list on any
    // failure, so a failed check reads as "no parts" here too; fwupdmgr's
    // raw JSON error must not be dumped into the page (BSET-135). The
    // group itself is shared with the Updates page stacked section:
    // hardware rows, the certificate-lists disclosure, and the foot row
    // whose Install button is present only when devices are listed
    // (Firmware.svelte:114-117; busy disabling is the spec actions lock).
    let block = device_firmware_block(devices, "firmware", "firmware-databases", "firmware-foot");
    p = p.push(block);
    p.push(secure_boot_block(secure_boot))
}

fn secure_boot_block(status: &crate::secureboot::SecureBootStatus) -> Block {
    let mut block = group("Secure Boot");
    block.rows.push(Row {
        kind: "hint".into(),
        id: "secureboot-state".into(),
        label: crate::secureboot::plain_language(status),
        ..Row::default()
    });
    if status.state == "off" {
        for (index, step) in crate::secureboot::OFF_GUIDANCE_STEPS.iter().enumerate() {
            block.rows.push(Row {
                kind: "hint".into(),
                id: format!("secureboot-step-{index}"),
                label: (*step).to_string(),
                ..Row::default()
            });
        }
    }
    let note = crate::secureboot::hint_note(status);
    if !note.is_empty() {
        block.rows.push(Row {
            kind: "hint".into(),
            id: "secureboot-hint".into(),
            label: note,
            ..Row::default()
        });
    }
    if status.state == "unknown" && !status.error.is_empty() {
        block.rows.push(Row {
            kind: "hint".into(),
            id: "secureboot-error".into(),
            label: format!("Could not check Secure Boot: {}", status.error),
            ..Row::default()
        });
    }
    // Firmware.svelte:133-135: a bare primary small foot button under the
    // state paragraph, no label or hint row of its own. The renderer's
    // locked state adds the busy half of its disabled expression.
    block.rows.push(Row {
        kind: "leftbutton".into(),
        id: "secureboot-enable".into(),
        action: "Enable Secure Boot".into(),
        enabled: status.can_enable,
        primary: true,
        ..Row::default()
    });
    block
}

fn channel() -> Page {
    let p = page(
        "channel",
        "System",
        "Update channel",
        "How new the bread apps you get are. Nothing changes until you update.",
    );
    // Same block as the stacked Channel section on Updates (Channel.svelte
    // is one tab component in both presentations): wide segmented row,
    // per-channel explanatory line under it, Update bread apps now below.
    // A failed track read keeps its longer standalone error wording.
    let current = crate::updates::track()
        .map_err(|error| format!("Couldn't read the update channel: {error}"));
    p.push(channel_block("channel", "channel-update", current))
}

fn getapps_from(
    search: &AppSearch,
    optional: &[crate::apps::Optional],
    recommended_open: bool,
    packages_open: bool,
    packages_content: Vec<Block>,
) -> Page {
    let mut p = page(
        "getapps",
        "Apps",
        "Get apps",
        "Apps from Flathub, the BOS repositories and the AUR, in one place.",
    );
    p = p.push(panel_block(vec![Row {
        kind: "inline-input".into(),
        id: "app-search".into(),
        label: "Search apps".into(),
        placeholder: "Search for an app".into(),
        value: search.query.clone(),
        action: "Search".into(),
        primary: true,
        tag: "require-input".into(),
        native_input: true,
        ..Row::default()
    }]));
    p = p.bare(vec![Row {
        kind: "chips".into(),
        id: "app-category".into(),
        options: APP_CATEGORIES
            .iter()
            .map(|(_, label)| (*label).into())
            .collect(),
        tag: "buttons".into(),
        ..Row::default()
    }]);
    p = p.bare(vec![Row {
        kind: "chips".into(),
        id: "app-source".into(),
        label: "App sources".into(),
        options: APP_SOURCES
            .iter()
            .map(|(_, label)| (*label).into())
            .collect(),
        selected: APP_SOURCES
            .iter()
            .position(|(source, _)| *source == search.source)
            .unwrap_or(0) as i32,
        tag: "buttons primary".into(),
        ..Row::default()
    }, Row {
        kind: "hint".into(),
        id: "app-source-help".into(),
        label: "BOS repositories are checked and updated with the system. Flathub has most well-known apps. AUR is shared by the community, so only install what you trust.".into(),
        tag: "plain".into(),
        ..Row::default()
    }]);
    if search.searched {
        let mut block = group("Results");
        for app in search
            .results
            .iter()
            .filter(|app| search.source.is_empty() || app.source == search.source)
        {
            let source = match app.source.as_str() {
                "aur" => "AUR · Community",
                "flathub" => "Flathub",
                _ => "BOS repositories",
            };
            let hint = format!(
                "{}{}",
                app.description,
                app.votes
                    .map(|votes| format!(" · {votes} votes"))
                    .unwrap_or_default()
            );
            block.rows.push(Row {
                kind: "app".into(),
                id: format!("install:{}:{}", app.source, app.id),
                label: app.name.clone(),
                hint,
                detail: source.into(),
                avatar: app
                    .name
                    .chars()
                    .next()
                    .map(|ch| ch.to_uppercase().collect::<String>())
                    .unwrap_or_default(),
                action: if app.installed {
                    "Installed".into()
                } else {
                    "Install".into()
                },
                tag: if app.source == "aur" && !app.installed {
                    "confirm-aur".into()
                } else {
                    String::new()
                },
                enabled: !app.installed,
                ..Row::default()
            });
        }
        if block.rows.is_empty() {
            block.rows.push(row("hint", "No matching apps found."));
        }
        p = p.push(block);
    }
    for error in &search.errors {
        p = p.bare(vec![Row {
            kind: "hint".into(),
            id: "app-error".into(),
            label: error.clone(),
            tag: "plain".into(),
            ..Row::default()
        }]);
    }
    if recommended_open {
        let mut recommended = Block {
            kind: "foldgroup".into(),
            action: "Recommended apps".into(),
            value: "recommended-apps".into(),
            tag: "open".into(),
            ..group("")
        };
        recommended.hint = "Popular extras that aren't installed by default.".into();
        for item in optional {
            recommended.rows.push(Row {
                kind: "optional".into(),
                id: format!("optional:{}", item.id),
                label: item.title.clone(),
                hint: item.detail.clone(),
                action: if item.installed {
                    "Installed".into()
                } else {
                    "Install".into()
                },
                primary: !item.installed,
                enabled: !item.installed,
                tag: "plain".into(),
                ..Row::default()
            });
        }
        p = p.push(recommended);
    } else {
        let mut summary = disclosure_row("recommended-apps", "Recommended apps");
        summary.tag = "summary-plain".into();
        p = p.bare(vec![summary]);
    }
    let mut packages_summary = disclosure_row(
        "link-packages",
        "Installed packages and advanced management",
    );
    packages_summary.tag = "summary-plain".into();
    p = p.bare(vec![packages_summary]);
    if packages_open {
        for block in packages_content {
            p = p.push(block);
        }
    }
    p
}

fn getapps() -> Page {
    let search = app_results_cell()
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .clone();
    let recommended_open = disclosure_open("recommended-apps", !search.searched);
    let packages_open = disclosure_open("link-packages", false);
    let packages_content = if packages_open {
        packages_blocks()
    } else {
        Vec::new()
    };
    getapps_from(
        &search,
        &crate::apps::optional(),
        recommended_open,
        packages_open,
        packages_content,
    )
}

/// Shared UI gate for require-input rows (spec.slint mirrors this with
/// trimmed text): whitespace-only text does not count as input.
pub(crate) fn require_input_ready(tag: &str, text: &str) -> bool {
    tag != "require-input" || !text.trim().is_empty()
}

fn getapps_action(id: &str, action: &str) -> Result<(), String> {
    if action == "action" && matches!(id, "recommended-apps" | "link-packages") {
        let search = app_results_cell().lock().unwrap_or_else(|e| e.into_inner());
        let default = id == "recommended-apps" && !search.searched;
        drop(search);
        let open = disclosure_open(id, default);
        disclosure_state()
            .lock()
            .unwrap_or_else(|error| error.into_inner())
            .insert(id.to_string(), !open);
        return Ok(());
    }
    if id.starts_with("package-update-") || id == "packages-update-all" || id == "packages-system" {
        return packages_action(id, action);
    }
    if id == "app-category" {
        if let Some((query, _)) = action
            .strip_prefix("chip:")
            .and_then(|value| value.parse::<usize>().ok())
            .and_then(|index| APP_CATEGORIES.get(index))
        {
            search_apps(query);
        }
        return Ok(());
    }
    let query = if id == "app-search" {
        action.strip_prefix("input:")
    } else {
        None
    };
    if let Some(query) = query {
        if require_input_ready("require-input", query) {
            search_apps(query);
        }
        return Ok(());
    }
    if id == "app-source" {
        if let Some((source, _)) = action
            .strip_prefix("chip:")
            .and_then(|value| value.parse::<usize>().ok())
            .and_then(|index| APP_SOURCES.get(index))
        {
            app_results_cell().lock().unwrap().source = (*source).into();
        }
        return Ok(());
    }
    if let Some(rest) = id.strip_prefix("install:") {
        if action == "action" || action == "confirmed" {
            if let Some((source, app)) = rest.split_once(':') {
                crate::apps::install(app, source)?;
                if source != "aur" {
                    let query = app_results_cell().lock().unwrap().query.clone();
                    search_apps(&query);
                }
                return Ok(());
            }
        }
        return Ok(());
    }
    if let Some(app) = id.strip_prefix("optional:") {
        if action == "action" {
            return crate::apps::install_optional(app);
        }
    }
    Ok(())
}

fn search_apps(query: &str) {
    let query = query.trim();
    let (results, errors) = crate::apps::search(query);
    let mut search = app_results_cell().lock().unwrap();
    search.query = query.into();
    search.results = results;
    search.errors = errors;
    search.searched = true;
}

// --------------------------------------------------------------------- desktop

const BAR_FONTS: [&str; 5] = [
    "Varela Round",
    "Outfit",
    "Inter",
    "Noto Sans",
    "JetBrains Mono",
];

fn disclosure_row(id: &str, label: &str) -> Row {
    Row {
        kind: "disclosure".into(),
        ..button(
            id,
            label,
            if disclosure_open(id, false) {
                "Hide"
            } else {
                "Show"
            },
        )
    }
}

fn desktop_disclosure(rows: &mut Vec<Row>, after: usize, id: &str, label: &str) {
    if !disclosure_open(id, false) {
        rows.truncate(after);
    }
    rows.insert(after, disclosure_row(id, label));
}

fn desktop() -> Page {
    let mut p = page(
        "desktop",
        "Personalise",
        "Desktop & bar",
        "Bar, launcher, screenshots and desktop tools.",
    );

    let bar_style = crate::breadbar::load();
    let mut fonts: Vec<String> = BAR_FONTS.iter().map(|font| font.to_string()).collect();
    if !fonts.contains(&bar_style.font_family) {
        fonts.push(bar_style.font_family.clone());
    }
    let mut bar = group("Bar");
    bar.rows = vec![
        Row {
            kind: "choice".into(),
            id: "font".into(),
            label: "Font".into(),
            value: bar_style.font_family.clone(),
            options: fonts.clone(),
            selected: fonts
                .iter()
                .position(|f| *f == bar_style.font_family)
                .unwrap_or(0) as i32,
            ..Row::default()
        },
        Row {
            kind: "slider".into(),
            id: "text-size".into(),
            label: "Text size".into(),
            value: format!("{} px", bar_style.font_size),
            amount: bar_style.font_size as f32,
            min: 8.0,
            max: 32.0,
            ..Row::default()
        },
        Row {
            kind: "slider".into(),
            id: "workspace-size".into(),
            label: "Workspace number size".into(),
            value: format!("{} px", bar_style.workspace_font_size),
            amount: bar_style.workspace_font_size as f32,
            min: 8.0,
            max: 40.0,
            ..Row::default()
        },
        Row {
            kind: "slider".into(),
            id: "inactive".into(),
            label: "Inactive workspaces".into(),
            hint: "How visible the numbers of workspaces you're not on are.".into(),
            value: format!("{:.0}%", bar_style.workspace_inactive_opacity * 100.0),
            amount: bar_style.workspace_inactive_opacity as f32,
            min: 0.0,
            max: 1.0,
            ..Row::default()
        },
        Row {
            kind: "slider".into(),
            id: "bar-radius".into(),
            label: "Corner rounding".into(),
            value: format!("{} px", bar_style.bar_border_radius),
            amount: bar_style.bar_border_radius as f32,
            min: 0.0,
            max: 40.0,
            ..Row::default()
        },
        Row {
            kind: "slider".into(),
            id: "bar-padding".into(),
            label: "Inner padding".into(),
            value: format!("{} px", bar_style.bar_padding),
            amount: bar_style.bar_padding as f32,
            min: 0.0,
            max: 40.0,
            ..Row::default()
        },
        Row {
            kind: "slider".into(),
            id: "stat-gap".into(),
            label: "Gap between status items".into(),
            value: format!("{} px", bar_style.stat_gap),
            amount: bar_style.stat_gap as f32,
            min: 0.0,
            max: 40.0,
            ..Row::default()
        },
        Row {
            kind: "slider".into(),
            id: "tray-icon".into(),
            label: "Tray icon size".into(),
            value: format!("{} px", bar_style.tray_icon_size),
            amount: bar_style.tray_icon_size as f32,
            min: 8.0,
            max: 32.0,
            ..Row::default()
        },
        Row {
            kind: "slider".into(),
            id: "notif-radius".into(),
            label: "Notification corner rounding".into(),
            value: format!("{} px", bar_style.notification_border_radius),
            amount: bar_style.notification_border_radius as f32,
            min: 0.0,
            max: 24.0,
            ..Row::default()
        },
    ];
    desktop_disclosure(&mut bar.rows, 4, "bar-shape", "Shape and spacing");
    p = p.push(bar);

    let mut style = group("Bar style sheet");
    style.hint = "The CSS file behind the settings above, for changes they don't cover.".into();
    style.rows = vec![disclosure_row("css", "Edit the CSS")];
    if disclosure_open("css", false) {
        style.rows.push(Row {
            kind: "multiline".into(),
            id: "css-all".into(),
            label: "Replace the whole style sheet".into(),
            value: crate::breadbar::get_css(),
            action: "Save CSS".into(),
            ..Row::default()
        });
    }
    p = p.push(style);

    let contexts = crate::breadbox::load();
    let mut launcher = group("Launcher");
    launcher.hint = "Apps and categories the launcher lists first.".into();
    let shown_first = |ctx: &crate::breadbox::Context| -> Row {
        Row {
            kind: "line".into(),
            id: format!("box-edit:{}", ctx.name),
            label: if ctx.name == "default" {
                "Shown first".into()
            } else {
                format!("Shown first in {}", ctx.name)
            },
            hint: if ctx.priority.is_empty() {
                "Nothing yet".into()
            } else {
                ctx.priority.join(", ")
            },
            action: "Edit".into(),
            ..Row::default()
        }
    };
    if contexts.is_empty() {
        launcher.rows.push(shown_first(&crate::breadbox::Context {
            name: "default".into(),
            priority: Vec::new(),
        }));
    }
    for ctx in &contexts {
        launcher.rows.push(shown_first(ctx));
    }
    for ctx in &contexts {
        if !disclosure_open(&format!("box-edit:{}", ctx.name), false) {
            continue;
        }
        if ctx.name != "default" {
            launcher.rows.push(Row {
                kind: "input".into(),
                id: format!("box-name:{}", ctx.name),
                label: "Context name".into(),
                value: ctx.name.clone(),
                action: "Save".into(),
                ..Row::default()
            });
        }
        launcher.rows.push(Row {
            kind: "input".into(),
            id: format!("box:{}", ctx.name),
            label: "Apps and categories".into(),
            hint: "App names or categories, in order, separated by commas.".into(),
            value: ctx.priority.join(", "),
            action: "Save".into(),
            ..Row::default()
        });
        if ctx.name != "default" {
            launcher.rows.push(Row {
                kind: "line".into(),
                id: format!("box-remove:{}", ctx.name),
                label: format!("Remove the {} list", ctx.name),
                action: "Remove".into(),
                ..Row::default()
            });
        }
    }
    if contexts.is_empty() && disclosure_open("box-edit:default", false) {
        launcher.rows.push(Row {
            kind: "input".into(),
            id: "box:default".into(),
            label: "Apps and categories".into(),
            hint: "App names or categories, in order, separated by commas.".into(),
            value: String::new(),
            action: "Save".into(),
            ..Row::default()
        });
    }
    launcher.rows.push(disclosure_row("box-more", "More"));
    if disclosure_open("box-more", false) {
        launcher.rows.push(Row {
            kind: "line".into(),
            id: "box-add".into(),
            label: "Another list".into(),
            hint: "A separate list for a launcher context, if your setup switches between them."
                .into(),
            action: "Add".into(),
            ..Row::default()
        });
        let sync_active = service_active("breadbox-sync.service");
        launcher.rows.push(Row {
            kind: "line".into(),
            id: "box-service".into(),
            label: "Launcher app list sync".into(),
            hint: service_summary("breadbox-sync.service"),
            action: if sync_active {
                "Stop".into()
            } else {
                "Start".into()
            },
            value: "Logs".into(),
            ..Row::default()
        });
        if sync_active {
            launcher
                .rows
                .push(button("box-restart", "Launcher app list sync", "Restart"));
        }
        launcher.rows.push(row(
            "hint",
            "Changes here save straight away. Restart it to pick them up.",
        ));
    }
    p = p.push(launcher);

    let mut shots = group("Screenshots");
    let shot = crate::breadshot::load();
    let binds = crate::breadshot::binds();
    shots.rows = vec![
        Row {
            kind: "line".into(),
            id: "shot-browse".into(),
            label: "Save to".into(),
            hint: if shot.save_dir.is_empty() {
                "~/Pictures/Screenshots".into()
            } else {
                shot.save_dir.clone()
            },
            action: "Change".into(),
            ..Row::default()
        },
        toggle(
            "shot-notify",
            "Show a notification",
            "With a preview after each screenshot.",
            !shot.silent,
        ),
        toggle(
            "shot-freeze",
            "Freeze the screen while selecting",
            "Handy for menus and videos that would change.",
            shot.freeze,
        ),
        Row {
            kind: "line".into(),
            id: "shot-keyboard".into(),
            label: "Shortcuts".into(),
            hint: if binds.is_empty() {
                "Change them in Keyboard.".into()
            } else {
                format!("{} set up. Change them in Keyboard.", binds.len())
            },
            action: "open:keyboard".into(),
            value: "Take one now".into(),
            ..Row::default()
        },
    ];
    desktop_disclosure(&mut shots.rows, 4, "shot-advanced", "Advanced");
    if disclosure_open("shot-advanced", false) {
        if !shot.silent {
            let mut timeouts = vec![2000, 3000, 5000, 10000];
            if !timeouts.contains(&shot.notif_timeout) {
                timeouts.push(shot.notif_timeout);
            }
            timeouts.sort_unstable();
            shots.rows.push(Row {
                kind: "choice".into(),
                id: "shot-timeout".into(),
                label: "Notification stays for".into(),
                options: timeouts
                    .iter()
                    .map(|ms| {
                        if *ms % 1000 == 0 {
                            format!("{} seconds", *ms / 1000)
                        } else {
                            format!("{} seconds", *ms as f64 / 1000.0)
                        }
                    })
                    .collect(),
                selected: timeouts
                    .iter()
                    .position(|ms| *ms == shot.notif_timeout)
                    .unwrap_or(0) as i32,
                ..Row::default()
            });
        }
        shots.rows.push(Row {
            kind: "input".into(),
            id: "shot-format".into(),
            label: "File name".into(),
            hint: run("date", &[&format!("+{}_breadshot.png", shot.date_format)])
                .map(|value| format!("Looks like {}", value.trim()))
                .unwrap_or_default(),
            value: shot.date_format.clone(),
            action: "Save".into(),
            ..Row::default()
        });
        for (shortcut, command) in &binds {
            shots.rows.push(Row {
                kind: "value".into(),
                id: format!("shot-bind:{shortcut}"),
                label: shortcut.clone(),
                value: command.clone(),
                ..Row::default()
            });
        }
    }
    p = p.push(shots);

    let mut clip = group("Clipboard");
    clip.rows = vec![
        Row {
            kind: "line".into(),
            id: "clip-history".into(),
            label: "Clipboard history".into(),
            hint: "Super + V shows what you copied recently.".into(),
            action: "Open".into(),
            ..Row::default()
        },
        Row {
            kind: "line".into(),
            id: "clip-service".into(),
            label: "Keep clipboard history".into(),
            hint: service_summary("breadclipd.service"),
            action: if service_active("breadclipd.service") {
                "Stop".into()
            } else {
                "Start".into()
            },
            value: "Logs".into(),
            ..Row::default()
        },
    ];
    p = p.push(clip);

    let pad = crate::breadpad::load();
    let mut notes = group("Quick notes");
    notes.hint = "Super + U opens a note. BOS sorts it into a note, reminder or task.".into();
    let kinds = ["Note", "Reminder", "Task"];
    notes.rows = vec![
        Row {
            kind: "line".into(),
            id: "notes-folder".into(),
            label: "Notes folder".into(),
            hint: "~/Documents/Notes".into(),
            action: "Open".into(),
            ..Row::default()
        },
        Row {
            kind: "choice".into(),
            id: "notes-type".into(),
            label: "New notes start as".into(),
            value: capitalise(&pad.default_type),
            options: kinds.iter().map(|kind| kind.to_string()).collect(),
            selected: kinds
                .iter()
                .position(|kind| kind.eq_ignore_ascii_case(&pad.default_type))
                .unwrap_or(0) as i32,
            ..Row::default()
        },
        toggle(
            "notes-workspace-tag",
            "Tag notes with the workspace",
            "",
            pad.workspace_tag,
        ),
        Row {
            kind: "input".into(),
            id: "notes-snooze".into(),
            label: "Snooze choices".into(),
            hint: "Separate them with commas.".into(),
            value: pad.snooze_options.join(", "),
            action: "Save".into(),
            ..Row::default()
        },
        Row {
            kind: "input".into(),
            id: "notes-archive".into(),
            label: "Archive finished notes after (days)".into(),
            value: pad.archive_after_days.to_string(),
            action: "Save".into(),
            ..Row::default()
        },
    ];
    notes.rows.push(disclosure_row("notes-advanced", "More"));
    p = p.push(notes);

    if disclosure_open("notes-advanced", false) {
        let mut model = group("Notes model");
        model.hint = "Local model that sorts notes into a type.".into();
        model.rows = vec![
            toggle("notes-ollama", "Use Ollama", "", pad.ollama_enabled),
            Row {
                kind: "input".into(),
                id: "notes-endpoint".into(),
                label: "Ollama address".into(),
                value: pad.ollama_endpoint.clone(),
                action: "Save".into(),
                ..Row::default()
            },
            Row {
                kind: "input".into(),
                id: "notes-model".into(),
                label: "Ollama model".into(),
                value: pad.ollama_model.clone(),
                action: "Save".into(),
                ..Row::default()
            },
            Row {
                kind: "input".into(),
                id: "notes-confidence".into(),
                label: "Minimum confidence".into(),
                value: format!("{:.2}", pad.ollama_confidence_threshold),
                action: "Save".into(),
                ..Row::default()
            },
            Row {
                kind: "input".into(),
                id: "notes-model-path".into(),
                label: "Model file".into(),
                value: pad.model_path.clone(),
                action: "Save".into(),
                ..Row::default()
            },
            Row {
                kind: "input".into(),
                id: "notes-tokenizer".into(),
                label: "Tokenizer file".into(),
                value: pad.tokenizer_path.clone(),
                action: "Save".into(),
                ..Row::default()
            },
        ];
        p = p.push(model);

        let mut reminders = group("Reminders");
        reminders.rows = vec![
            Row {
                kind: "input".into(),
                id: "notes-morning".into(),
                label: "Tomorrow morning means".into(),
                hint: "24-hour time, like 08:00.".into(),
                value: pad.reminders_default_morning.clone(),
                action: "Save".into(),
                ..Row::default()
            },
            Row {
                kind: "input".into(),
                id: "notes-grace".into(),
                label: "Count as missed after (minutes)".into(),
                value: pad.reminders_missed_grace_minutes.to_string(),
                action: "Save".into(),
                ..Row::default()
            },
        ];
        p = p.push(reminders);

        let mut calendar = group("Calendar");
        calendar.hint = "Notes with a date show up here, and on the bar.".into();
        calendar.rows = vec![
            toggle(
                "notes-calendar",
                "Connect a calendar",
                "",
                pad.calendar_enabled,
            ),
            Row {
                kind: "input".into(),
                id: "notes-cal-url".into(),
                label: "Calendar address".into(),
                value: pad.calendar_url.clone(),
                action: "Save".into(),
                ..Row::default()
            },
            Row {
                kind: "input".into(),
                id: "notes-cal-user".into(),
                label: "Username".into(),
                value: pad.calendar_username.clone(),
                action: "Save".into(),
                ..Row::default()
            },
            Row {
                kind: "input".into(),
                id: "notes-cal-password".into(),
                label: "Password".into(),
                hint: "Leave empty to keep the saved one.".into(),
                value: String::new(),
                action: "Save".into(),
                ..Row::default()
            },
        ];
        if !pad.calendar_enabled {
            calendar.rows.truncate(1);
        }
        p = p.push(calendar);
    }

    let search_cfg = crate::breadsearch::load();
    let mut search = group("File search");
    search.hint = "Lets the launcher find files by what's inside them, not only by name.".into();
    search.rows = vec![toggle(
        "search-index",
        "Add new and changed files",
        if search_cfg.power_enabled {
            "Reads files in the folders below so their contents can be found."
        } else {
            "Paused. Search still finds what was already read."
        },
        search_cfg.power_enabled,
    )];
    if search_cfg.power_enabled {
        search.rows.push(toggle(
            "search-battery",
            "Keep going on battery",
            "Reading files uses a lot of power, so it waits for the charger by default.",
            search_cfg.run_on_battery,
        ));
    }
    search.rows.push(Row {
        kind: "input".into(),
        id: "search-roots".into(),
        label: "Folders to search".into(),
        hint: "Separate them with commas. / searches everything.".into(),
        value: search_cfg.index_roots.join(", "),
        action: "Save".into(),
        ..Row::default()
    });
    search.rows.push(button(
        "search-roots-browse",
        "Add a folder to search",
        "Browse",
    ));
    let search_basic = search.rows.len();
    search.rows.push(Row {
        kind: "input".into(),
        id: "search-excludes".into(),
        label: "Skip these folders".into(),
        hint: "Even when they are inside a folder above.".into(),
        value: search_cfg.index_excludes.join(", "),
        action: "Save".into(),
        ..Row::default()
    });
    search.rows.push(button(
        "search-excludes-browse",
        "Add a folder to skip",
        "Browse",
    ));
    search.rows.push(Row {
        kind: "input".into(),
        id: "search-extensions".into(),
        label: "File types".into(),
        hint: "Leave empty for every text file.".into(),
        value: search_cfg.index_extensions.join(", "),
        action: "Save".into(),
        ..Row::default()
    });
    search.rows.push(Row {
        kind: "choice".into(),
        id: "search-backend".into(),
        label: "Speed up with".into(),
        hint: "Which chip does the indexing work.".into(),
        value: crate::breadsearch::BACKENDS
            .iter()
            .find(|(code, _)| *code == search_cfg.backend)
            .map(|(_, label)| label.to_string())
            .unwrap_or_else(|| search_cfg.backend.clone()),
        options: crate::breadsearch::BACKENDS
            .iter()
            .map(|(_, label)| label.to_string())
            .collect(),
        selected: crate::breadsearch::BACKENDS
            .iter()
            .position(|(code, _)| *code == search_cfg.backend)
            .unwrap_or(0) as i32,
        ..Row::default()
    });
    search.rows.push(Row {
        kind: "input".into(),
        id: "search-max".into(),
        label: "Skip files bigger than (MB)".into(),
        value: format!("{}", search_cfg.max_file_mb),
        action: "Save".into(),
        ..Row::default()
    });
    search.rows.push(Row {
        kind: "input".into(),
        id: "search-limit".into(),
        label: "Results to show".into(),
        value: search_cfg.search_limit.to_string(),
        action: "Save".into(),
        ..Row::default()
    });
    search.rows.push(Row {
        kind: "input".into(),
        id: "search-snippet".into(),
        label: "Preview length (characters)".into(),
        value: search_cfg.snippet_len.to_string(),
        action: "Save".into(),
        ..Row::default()
    });
    search.rows.push(Row {
        kind: "line".into(),
        id: "search-service".into(),
        label: "Search indexer".into(),
        hint: if service_active("breadmill.service") {
            "Running.".into()
        } else {
            "Stopped.".into()
        },
        action: if service_active("breadmill.service") {
            "Stop".into()
        } else {
            "Start".into()
        },
        ..Row::default()
    });
    search.rows.extend([
        button("search-restart", "Search indexer", "Restart"),
        button("search-logs", "Search indexer", "Logs"),
    ]);
    desktop_disclosure(&mut search.rows, search_basic, "search-more", "More");
    p = p.push(search);

    let mut auto = group("Automations");
    auto.hint = "Rules that run when something happens.".into();
    auto.rows = vec![
        Row {
            kind: "hint".into(),
            id: "auto-none".into(),
            label: "No automations yet.".into(),
            ..Row::default()
        },
        Row {
            kind: "leftbutton".into(),
            id: "auto-add".into(),
            action: "Add an automation".into(),
            ..Row::default()
        },
    ];
    auto.rows
        .push(disclosure_row("automation-advanced", "Advanced"));
    auto.rows.push(button(
        "automation-settings",
        "All automation settings",
        "open:bread",
    ));
    p = p.push(auto);

    if disclosure_open("automation-advanced", false) {
        let mut daemon = group("Daemon");
        daemon.rows = vec![
            toggle("breadd", "Run in the background", "", true),
            Row {
                kind: "line".into(),
                id: "breadd-restart".into(),
                label: "Restart the daemon".into(),
                hint: "Reloads every module and rule.".into(),
                action: "Restart".into(),
                ..Row::default()
            },
        ];
        p = p.push(daemon);

        let mut lua = group("Lua");
        lua.rows = vec![Row {
            kind: "line".into(),
            id: "lua-entry".into(),
            label: "Entry point".into(),
            hint: "~/.config/bread/init.lua".into(),
            action: "Edit".into(),
            ..Row::default()
        }];
        p = p.push(lua);

        let mut modules = group("Modules");
        modules.rows = vec![Row {
            kind: "line".into(),
            id: "modules".into(),
            label: "Loaded modules".into(),
            hint: "From ~/.config/bread/modules".into(),
            action: "Open".into(),
            ..Row::default()
        }];
        p = p.push(modules);

        let mut adapters = group("Adapters");
        adapters.rows = vec![
            toggle("adapter-hyprland", "Hyprland", "", true),
            toggle("adapter-udev", "Devices", "", true),
            toggle("adapter-power", "Power", "", true),
            toggle("adapter-network", "Network", "", true),
            toggle("adapter-bluetooth", "Bluetooth", "", true),
        ];
        p = p.push(adapters);

        let mut events = group("Events");
        events.rows = vec![Row {
            kind: "select".into(),
            id: "dedup".into(),
            label: "Ignore repeats within".into(),
            value: "250 ms".into(),
            options: vec![
                "100 ms".into(),
                "250 ms".into(),
                "500 ms".into(),
                "1 s".into(),
            ],
            ..Row::default()
        }];
        p = p.push(events);

        let mut notifications = group("Notifications");
        notifications.rows = vec![toggle(
            "breadd-notify",
            "Show a desktop notification",
            "When an automation runs.",
            false,
        )];
        p = p.push(notifications);
    }

    let mut help = group("Help");
    help.hint = "How the desktop fits together, and where to ask.".into();
    help.rows = vec![
        Row {
            kind: "line".into(),
            id: "help-open".into(),
            label: "BOS Help".into(),
            hint: "Guides for getting started and fixing common problems.".into(),
            action: "Open".into(),
            ..Row::default()
        },
        Row {
            kind: "line".into(),
            id: "help-guide".into(),
            label: "Desktop guide".into(),
            hint: "Bar, launcher, screenshots and automations.".into(),
            action: "Open".into(),
            ..Row::default()
        },
        Row {
            kind: "line".into(),
            id: "help-shortcuts".into(),
            label: "Keyboard shortcuts".into(),
            action: "Open".into(),
            ..Row::default()
        },
        toggle(
            "help-login",
            "Show the welcome guide at login",
            "",
            breadhelp_login(),
        ),
    ];
    p.push(help)
}

// -------------------------------------------------------------------- keyboard

fn keyboard_from(layout: &str, shortcut_blocks: Vec<Block>, ime: Vec<Block>) -> Page {
    let mut p = page(
        "keyboard",
        "Devices",
        "Keyboard",
        "Layouts, shortcuts and input methods.",
    );
    let choices = keyboard_layout_choices(layout);
    p = p.rows(
        "Keyboard layout",
        vec![Row {
            kind: "choice".into(),
            id: "layout".into(),
            label: "Keyboard layout".into(),
            options: choices.iter().map(|(_, label)| (*label).into()).collect(),
            selected: choices
                .iter()
                .position(|(code, _)| *code == layout)
                .unwrap_or_default() as i32,
            ..Row::default()
        }],
    );
    for block in shortcut_blocks {
        p = p.push(block);
    }
    for block in ime {
        p = p.push(block);
    }
    p
}

fn keyboard() -> Page {
    let layout = configured_keyboard_layout();
    let status = crate::ime::status();
    let packages = crate::ime::packages();
    keyboard_from(
        &layout,
        crate::shortcuts::blocks(),
        ime_blocks(&status, &packages),
    )
}

/// Turns page data into Slint models, moving strings and vectors instead of
/// cloning them: the whole page is transient, so peak memory is one copy.
/// Headings are written as sentences, whatever the page data uses.
fn sentence(title: &str) -> String {
    let shouted = title.chars().any(char::is_alphabetic) && title == title.to_uppercase();
    let text = if shouted {
        title
            .split(' ')
            .map(|word| match word {
                "VPN" | "USB" | "AUR" | "DNS" | "SSH" | "BOS" | "CSS" => word.to_string(),
                other => other.to_lowercase(),
            })
            .collect::<Vec<_>>()
            .join(" ")
    } else {
        title.to_string()
    };
    let mut chars = text.chars();
    chars.next().map_or_else(String::new, |first| {
        first.to_uppercase().collect::<String>() + chars.as_str()
    })
}

pub fn spec_blocks(blocks: Vec<Block>) -> Vec<crate::SpecBlock> {
    blocks
        .into_iter()
        .map(|block| {
            let title: slint::SharedString =
                if (block.kind == "group" && !block.preserve_title) || block.kind == "picks" {
                    sentence(&block.title).into()
                } else {
                    block.title.into()
                };
            crate::SpecBlock {
                kind: block.kind.into(),
                title,
                advanced: false,
                literal: block.preserve_title,
                hint: block.hint.into(),
                icon: block.icon.into(),
                value: block.value.into(),
                action: block.action.into(),
                tag: block.tag.into(),
                on: block.on,
                primary: block.primary,
                amount: block.amount,
                chart: block.chart.into(),
                chart_area: block.chart_area.into(),
                arc: block.arc.into(),
                action_icon: block.action_icon.into(),
                chip_icons: slint::ModelRc::new(slint::VecModel::from(
                    block
                        .chip_icons
                        .into_iter()
                        .map(slint::SharedString::from)
                        .collect::<Vec<_>>(),
                )),
                rows: slint::ModelRc::new(slint::VecModel::from(
                    block
                        .rows
                        .into_iter()
                        .map(|r| {
                            let app_icon = if r.image_path.is_empty() {
                                None
                            } else {
                                crate::startup::load_icon_image(
                                    std::path::Path::new(&r.image_path),
                                    48,
                                )
                            };
                            let has_app_icon = app_icon.is_some();
                            crate::SpecRow {
                                kind: r.kind.into(),
                                id: r.id.into(),
                                label: r.label.into(),
                                hint: r.hint.into(),
                                value: r.value.into(),
                                detail: r.detail.into(),
                                icon: r.icon.into(),
                                app_icon: app_icon.unwrap_or_default(),
                                has_app_icon,
                                no_separator: r.no_separator,
                                action: r.action.into(),
                                tag: r.tag.into(),
                                avatar: r.avatar.into(),
                                badges: slint::ModelRc::new(slint::VecModel::from(
                                    r.badges
                                        .into_iter()
                                        .map(slint::SharedString::from)
                                        .collect::<Vec<_>>(),
                                )),
                                chip_icons: slint::ModelRc::new(slint::VecModel::from(
                                    r.chip_icons
                                        .into_iter()
                                        .map(slint::SharedString::from)
                                        .collect::<Vec<_>>(),
                                )),
                                checked: r.checked,
                                primary: r.primary,
                                enabled: r.enabled,
                                amount: r.amount,
                                min: r.min,
                                max: r.max,
                                options: slint::ModelRc::new(slint::VecModel::from(
                                    r.options
                                        .into_iter()
                                        .map(slint::SharedString::from)
                                        .collect::<Vec<_>>(),
                                )),
                                selected: r.selected,
                                placeholder: r.placeholder.into(),
                                no_submit: r.no_submit,
                                native_input: r.native_input,
                                secondary_enabled: r.secondary_enabled,
                                confirm_label: r.confirm_label.into(),
                                commit_on_blur: r.commit_on_blur,
                                stage: slint::ModelRc::new(slint::VecModel::from(
                                    r.stage
                                        .into_iter()
                                        .map(|m| crate::StageMonitor {
                                            name: m.name.into(),
                                            label: m.label.into(),
                                            x: m.x,
                                            y: m.y,
                                            box_width: m.box_width,
                                            box_height: m.box_height,
                                            selected: m.selected,
                                            mirrored: m.mirrored,
                                        })
                                        .collect::<Vec<_>>(),
                                )),
                                stage_min_x: r.stage_min_x,
                                stage_min_y: r.stage_min_y,
                                stage_bw: r.stage_bw,
                                stage_bh: r.stage_bh,
                            }
                        })
                        .collect::<Vec<_>>(),
                )),
                chips: slint::ModelRc::new(slint::VecModel::from(
                    block
                        .chips
                        .into_iter()
                        .map(slint::SharedString::from)
                        .collect::<Vec<_>>(),
                )),
                chip: block.chip,
            }
        })
        .collect()
}

// ---- Actions -------------------------------------------------------------
// Filled in page by page; a page reload always reflects what the write left
// on disk, the same way the shipping views re-read after a command.

#[derive(Debug, PartialEq)]
struct Planned {
    program: &'static str,
    args: Vec<String>,
}

fn planned_row(page: &str, id: &str, checked: bool, action: &str) -> Option<Planned> {
    match page {
        "sound" if action == "action" => {
            let (kind, name) = id.split_once(':')?;
            let target = match kind {
                "sink" => "set-default-sink",
                "source" => "set-default-source",
                _ => return None,
            };
            Some(Planned {
                program: "pactl",
                args: vec![target.to_string(), name.to_string()],
            })
        }
        "bluetooth" => {
            let address = id.strip_prefix("bt:")?;
            let command = match action {
                "confirmed" => "remove",
                "action2" => return None,
                _ if checked => "disconnect",
                _ => "connect",
            };
            Some(Planned {
                program: "bluetoothctl",
                args: vec![command.to_string(), address.to_string()],
            })
        }
        "network" if action == "toggle" => {
            let name = id.strip_prefix("vpn:")?;
            Some(Planned {
                program: "nmcli",
                args: [
                    "connection",
                    if checked { "down" } else { "up" },
                    "id",
                    name,
                ]
                .into_iter()
                .map(str::to_string)
                .collect(),
            })
        }
        "power" if id == "brightness" && action.starts_with("slider:") => {
            let percent = action.strip_prefix("slider:")?.parse::<f32>().ok()?.round() as u32;
            Some(Planned {
                program: "brightnessctl",
                args: vec!["set".into(), format!("{percent}%")],
            })
        }
        "power" if id == "power-mode" && action.starts_with("seg:") => {
            let index = action.strip_prefix("seg:")?.parse::<usize>().ok()?;
            let profile = match index {
                0 => "power-saver",
                2 => "performance",
                _ => "balanced",
            };
            Some(Planned {
                program: "powerprofilesctl",
                args: vec!["set".into(), profile.into()],
            })
        }
        _ => None,
    }
}

fn planned_block(page: &str, on: bool, action: &str) -> Option<Planned> {
    // Only the hero switch toggles the radio. Add device, Add a place and
    // Add VPN share the hero action buttons and must never change radio state.
    if action != "toggle" {
        return None;
    }
    match page {
        "network" => Some(Planned {
            program: "nmcli",
            args: vec![
                "radio".into(),
                "wifi".into(),
                if on { "off" } else { "on" }.into(),
            ],
        }),
        "bluetooth" => Some(Planned {
            program: "bluetoothctl",
            args: vec!["power".into(), if on { "off" } else { "on" }.into()],
        }),
        _ => None,
    }
}

fn run_planned(planned: Option<Planned>) -> Result<(), String> {
    let Some(planned) = planned else {
        return Ok(());
    };
    let args: Vec<&str> = planned.args.iter().map(String::as_str).collect();
    write(planned.program, &args)
}

/// Runs the write behind one row control, then reloads the page so the shown
/// state comes from the system again. Errors are returned in Page.status.
pub fn apply_action(
    page: &str,
    block: usize,
    row: usize,
    expected_id: Option<&str>,
    action: &str,
) -> Page {
    let mut current = load(page);
    if let Some(expected_id) = expected_id {
        let matching = current
            .blocks
            .get(block)
            .and_then(|block| block.rows.get(row));
        if matching.is_none_or(|matching| matching.id != expected_id || !matching.enabled) {
            current.status =
                "This setting changed. Check the refreshed page before trying again.".into();
            return current;
        }
    }
    dispatch_action(page, block, row, action, current)
}

fn dispatch_action(page: &str, block: usize, row: usize, action: &str, current: Page) -> Page {
    if page == "network" {
        if let Some(index) = action
            .strip_prefix("chip:")
            .and_then(|value| value.parse::<usize>().ok())
        {
            return select_chip(page, block, index);
        }
        if action == "toggle" {
            if let Some(hero) = current.blocks.get(block).filter(|b| b.kind == "hero") {
                let error = crate::network::set_radio(!hero.on).err();
                let mut reloaded = load(page);
                if let Some(message) = error {
                    reloaded.status = format!("Could not apply that setting: {message}");
                }
                return reloaded;
            }
        }
        let id = current
            .blocks
            .get(block)
            .and_then(|b| b.rows.get(row))
            .map(|r| r.id.clone())
            .unwrap_or_default();
        let checked = current
            .blocks
            .get(block)
            .and_then(|b| b.rows.get(row))
            .map(|r| r.checked)
            .unwrap_or(false);
        let error = network_action(&id, action, checked).err();
        let mut reloaded = load(page);
        if let Some(message) = error {
            // Network/Places actions already build the shipping message
            // (join errors, place validation); show it verbatim in status.
            reloaded.status = message;
        }
        return reloaded;
    }
    if page == "getapps" {
        let id = current
            .blocks
            .get(block)
            .and_then(|b| b.rows.get(row))
            .map(|r| r.id.clone())
            .unwrap_or_default();
        let error = getapps_action(&id, action).err();
        let mut reloaded = load(page);
        if let Some(message) = error {
            reloaded.status = format!("Could not install that: {message}");
        }
        return reloaded;
    }
    if page == "defaults" {
        let id = current
            .blocks
            .get(block)
            .and_then(|b| b.rows.get(row))
            .map(|r| r.id.clone())
            .unwrap_or_default();
        let error = defaults_action(&id, action).err();
        let mut reloaded = load(page);
        if let Some(message) = error {
            reloaded.status = format!("Could not set the default app: {message}");
        }
        return reloaded;
    }
    if page == "printers" {
        let id = current
            .blocks
            .get(block)
            .and_then(|b| b.rows.get(row))
            .map(|r| r.id.clone())
            .unwrap_or_default();
        let action_name = action.to_string();
        let error = (|| -> Result<(), String> {
            if let Some(name) = id.strip_prefix("printer:") {
                if action_name == "action" {
                    // System default, not this user's lpoptions override;
                    // lpadmin needs privilege, so fall back to pkexec.
                    let out = Command::new("lpadmin")
                        .args(["-d", name])
                        .output()
                        .map_err(|error| error.to_string())?;
                    if !out.status.success() {
                        let out = Command::new("pkexec")
                            .args(["lpadmin", "-d", name])
                            .output()
                            .map_err(|error| error.to_string())?;
                        if !out.status.success() {
                            return Err(crate::util::fail_output(&out, "lpadmin"));
                        }
                    }
                }
                return Ok(());
            }
            if id == "printer-add" && action_name.starts_with("input:") {
                let raw = action_name.trim_start_matches("input:").trim();
                if raw.is_empty() || raw.contains(char::is_whitespace) {
                    return Err("Enter the printer's address".into());
                }
                let uri = if raw.contains("://") {
                    raw.to_string()
                } else {
                    format!("ipp://{raw}/ipp/print")
                };
                if !(uri.starts_with("ipp://")
                    || uri.starts_with("ipps://")
                    || uri.starts_with("socket://")
                    || uri.starts_with("usb://")
                    || uri.starts_with("dnssd://"))
                {
                    return Err(
                        "Use an ipp://, ipps://, socket://, usb:// or dnssd:// address".into(),
                    );
                }
                let host = uri
                    .split("://")
                    .nth(1)
                    .unwrap_or("printer")
                    .split(['/', ':'])
                    .next()
                    .unwrap_or("printer");
                let name: String = format!("Printer_{host}")
                    .chars()
                    .map(|ch| {
                        if ch.is_ascii_alphanumeric() || ch == '_' || ch == '-' {
                            ch
                        } else {
                            '_'
                        }
                    })
                    .collect();
                if !crate::util::valid_printer_name(&name) {
                    return Err("That address does not give a usable printer name".into());
                }
                return add_printer(&name, &uri);
            }
            if id == "printer-address" && action_name == "action" {
                let open = disclosure_open(&id, false);
                disclosure_state().lock().unwrap().insert(id.clone(), !open);
                return Ok(());
            }
            if id == "find" && action_name == "action" {
                Command::new("system-config-printer")
                    .spawn()
                    .map(|_| ())
                    .map_err(|error| error.to_string())?;
            }
            Ok(())
        })()
        .err();
        let mut reloaded = load(page);
        if let Some(message) = error {
            reloaded.status = format!("Could not change the printer: {message}");
        }
        return reloaded;
    }
    if matches!(page, "keyboard" | "ime") {
        let id = current
            .blocks
            .get(block)
            .and_then(|b| b.rows.get(row))
            .map(|r| r.id.clone())
            .unwrap_or_default();
        let checked = current
            .blocks
            .get(block)
            .and_then(|b| b.rows.get(row))
            .map(|r| r.checked)
            .unwrap_or(false);
        let error = keyboard_action(&id, action, checked).err();
        let mut reloaded = load(page);
        if let Some(message) = error {
            reloaded.status = format!("Could not change the keyboard: {message}");
        }
        return reloaded;
    }
    if page == "sound" {
        let id = current
            .blocks
            .get(block)
            .and_then(|b| b.rows.get(row))
            .map(|r| r.id.clone())
            .unwrap_or_default();
        let checked = current
            .blocks
            .get(block)
            .and_then(|b| b.rows.get(row))
            .map(|r| r.checked)
            .unwrap_or(false);
        let error = sound_action(&id, action, checked).err();
        let mut reloaded = load(page);
        if let Some(message) = error {
            reloaded.status = format!("Could not change the sound: {message}");
        }
        return reloaded;
    }
    if page == "sharing" {
        let id = current
            .blocks
            .get(block)
            .and_then(|b| b.rows.get(row))
            .map(|r| r.id.clone())
            .unwrap_or_default();
        let checked = current
            .blocks
            .get(block)
            .and_then(|b| b.rows.get(row))
            .map(|r| r.checked)
            .unwrap_or(false);
        let outcome = sharing_action(&id, action, checked);
        let mut reloaded = load(page);
        match outcome {
            Ok(Some(message)) => reloaded.status = message,
            Ok(None) => {}
            Err(message) if id == "hostname" => {
                reloaded.status = format!("Couldn't rename it: {message}");
            }
            Err(message) => reloaded.status = message,
        }
        return reloaded;
    }
    if page == "bluetooth" {
        if action == "toggle" {
            if let Some(hero) = current.blocks.get(block).filter(|b| b.kind == "hero") {
                let error = crate::bluetooth::set_power(!hero.on).err();
                let mut reloaded = load(page);
                if let Some(message) = error {
                    reloaded.status = format!("Could not apply that setting: {message}");
                }
                return reloaded;
            }
        }
        if action == "action" {
            if let Some(hero) = current.blocks.get(block).filter(|b| b.kind == "hero") {
                if hero.action == "Add device" {
                    let error = bluetooth_action("add-device", "action", false).err();
                    let mut reloaded = load(page);
                    if let Some(message) = error {
                        reloaded.status = format!("Could not scan: {message}");
                    }
                    return reloaded;
                }
            }
        }
        let id = current
            .blocks
            .get(block)
            .and_then(|b| b.rows.get(row))
            .map(|r| r.id.clone())
            .unwrap_or_default();
        let checked = current
            .blocks
            .get(block)
            .and_then(|b| b.rows.get(row))
            .map(|r| r.checked)
            .unwrap_or(false);
        let error = bluetooth_action(&id, action, checked).err();
        let mut reloaded = load(page);
        if let Some(message) = error {
            reloaded.status = format!("Could not apply that setting: {message}");
        }
        return reloaded;
    }
    if page == "desktop" {
        let id = current
            .blocks
            .get(block)
            .and_then(|b| b.rows.get(row))
            .map(|r| r.id.clone())
            .unwrap_or_default();
        let error = desktop_action(&id, action).err();
        let mut reloaded = load(page);
        if let Some(message) = error {
            reloaded.status = format!("Could not open that: {message}");
        }
        return reloaded;
    }
    if page == "privacy" {
        let id = current
            .blocks
            .get(block)
            .and_then(|b| b.rows.get(row))
            .map(|r| r.id.clone())
            .unwrap_or_default();
        let error = firewall_action(&id, action)
            .and_then(|_| privacy_action(&id, action))
            .err();
        let mut reloaded = load(page);
        if let Some(message) = error {
            reloaded.status = format!("Could not save that setting: {message}");
        }
        return reloaded;
    }
    if matches!(page, "packages" | "aur" | "firmware" | "channel") {
        let id = current
            .blocks
            .get(block)
            .and_then(|b| b.rows.get(row))
            .map(|r| r.id.clone())
            .unwrap_or_default();
        let error = match page {
            "packages" => {
                if action == "action" {
                    if let Some(name) = id.strip_prefix("package-update-") {
                        crate::updates::update("bakery", name).err()
                    } else if id == "packages-update-all" {
                        crate::updates::update("bakery", "").err()
                    } else if id == "packages-system" {
                        crate::updates::update("pacman", "").err()
                    } else {
                        None
                    }
                } else {
                    None
                }
            }
            "aur" => {
                if id == "aur-search" && action.starts_with("input:") {
                    let query = action.trim_start_matches("input:").trim().to_string();
                    let (results, errors) = crate::apps::search(&query);
                    *aur_results_cell()
                        .lock()
                        .unwrap_or_else(|error| error.into_inner()) = (query, results, errors);
                    None
                } else if let Some(name) = id.strip_prefix("aur-install-") {
                    crate::apps::install(name, "aur").err()
                } else {
                    None
                }
            }
            "firmware" => {
                if id == "firmware-check" || (id == "firmware-foot" && action == "action") {
                    crate::updates::firmware_refresh().err()
                } else if id == "firmware-install"
                    || (id == "firmware-foot" && action == "secondary")
                {
                    crate::updates::update("firmware", "").err()
                } else if id == "firmware-databases" && action == "action" {
                    let mut state = disclosure_state()
                        .lock()
                        .unwrap_or_else(|error| error.into_inner());
                    let open = !*state.get(id.as_str()).unwrap_or(&false);
                    state.insert(id.to_string(), open);
                    None
                } else if id == "secureboot-enable" && action == "action" {
                    crate::secureboot::enable_secure_boot().err()
                } else {
                    None
                }
            }
            "channel" => {
                if id == "channel" && action.starts_with("seg:") {
                    let index = action
                        .trim_start_matches("seg:")
                        .parse::<usize>()
                        .unwrap_or(0);
                    crate::updates::set_track(["stable", "beta", "dev"][index.min(2)]).err()
                } else if id == "channel-update" {
                    crate::updates::update("bakery", "").err()
                } else {
                    None
                }
            }
            _ => None,
        };
        let mut reloaded = load(page);
        if let Some(message) = error {
            reloaded.status = message;
        }
        return reloaded;
    }
    if page == "bread" {
        let id = current
            .blocks
            .get(block)
            .and_then(|b| b.rows.get(row))
            .map(|r| r.id.clone())
            .unwrap_or_default();
        let error = bread_action(&id, action).err();
        let mut reloaded = load(page);
        if let Some(message) = error {
            reloaded.status = message;
        }
        return reloaded;
    }
    if page == "nightlight" {
        let id = current
            .blocks
            .get(block)
            .and_then(|b| b.rows.get(row))
            .map(|r| r.id.clone())
            .unwrap_or_default();
        let error = nightlight_action(&id, action).err();
        let mut reloaded = load(page);
        if let Some(message) = error {
            reloaded.status = message;
        }
        return reloaded;
    }
    if page == "power-menu" {
        let id = current
            .blocks
            .get(block)
            .and_then(|b| b.rows.get(row))
            .map(|r| r.id.clone())
            .unwrap_or_default();
        let error = match id.as_str() {
            "power-sleep" => crate::power_settings::run_power_action("sleep").err(),
            "power-restart" => crate::power_settings::run_power_action("restart").err(),
            "power-off" => crate::power_settings::run_power_action("power-off").err(),
            _ => None,
        };
        let mut reloaded = load(page);
        if let Some(message) = error {
            reloaded.status = message;
        }
        return reloaded;
    }
    if matches!(page, "snapshots" | "backup" | "restore" | "restorehub") {
        let id = current
            .blocks
            .get(block)
            .and_then(|b| b.rows.get(row))
            .map(|r| r.id.clone())
            .unwrap_or_default();
        let status = backup_panel_action(&id, action);
        let mut reloaded = load(page);
        reloaded.status = match status {
            Ok(message) => message.unwrap_or_default(),
            Err(message) => message,
        };
        return reloaded;
    }
    if page == "power" {
        let id = current
            .blocks
            .get(block)
            .and_then(|b| b.rows.get(row))
            .map(|r| r.id.clone())
            .unwrap_or_default();
        let error = power_action(&id, action).err();
        let mut reloaded = load(page);
        if let Some(message) = error {
            reloaded.status = format!("Could not change the power setting: {message}");
        }
        return reloaded;
    }
    if page == "users" {
        let id = current
            .blocks
            .get(block)
            .and_then(|b| b.rows.get(row))
            .map(|r| r.id.clone())
            .unwrap_or_default();
        let error = users_action(&id, action).err();
        let mut reloaded = load(page);
        if let Some(message) = error {
            reloaded.status = format!("Could not change the account: {message}");
        }
        return reloaded;
    }
    if page == "storage" {
        let id = current
            .blocks
            .get(block)
            .and_then(|b| b.rows.get(row))
            .map(|r| r.id.clone())
            .unwrap_or_default();
        let error = storage_action(&id, action).err();
        let mut reloaded = load(page);
        if let Some(message) = error {
            reloaded.status = format!("Could not clean that up: {message}");
        }
        return reloaded;
    }
    if page == "notifications" {
        let id = current
            .blocks
            .get(block)
            .and_then(|b| b.rows.get(row))
            .map(|r| r.id.clone())
            .unwrap_or_default();
        let error = notifications_action(&id, action).err();
        let mut reloaded = load(page);
        if let Some(message) = error {
            reloaded.status = format!("Could not save that setting: {message}");
        }
        return reloaded;
    }
    if page == "displays" {
        let id = current
            .blocks
            .get(block)
            .and_then(|b| b.rows.get(row))
            .map(|r| r.id.clone())
            .unwrap_or_default();
        let error = displays_action(&id, action).err();
        let mut reloaded = load(page);
        if let Some(message) = error {
            reloaded.status = format!("Could not apply that setting: {message}");
        }
        return reloaded;
    }
    if page == "datetime" {
        let id = current
            .blocks
            .get(block)
            .and_then(|b| b.rows.get(row))
            .map(|r| r.id.clone())
            .unwrap_or_default();
        let checked = current
            .blocks
            .get(block)
            .and_then(|b| b.rows.get(row))
            .map(|r| r.checked)
            .unwrap_or(false);
        let error = datetime_action(&id, action, checked).err();
        let mut reloaded = load(page);
        if let Some(message) = error {
            reloaded.status = format!("Could not change the date or language: {message}");
        }
        return reloaded;
    }
    if page == "updates" {
        use std::sync::atomic::Ordering::Relaxed;
        let selected = current.blocks.get(block);
        let id = selected
            .and_then(|group| group.rows.get(row))
            .map(|row| row.id.as_str())
            .unwrap_or_default();
        let start =
            selected.is_some_and(|hero| hero.kind == "hero" && hero.action == "Update everything");
        if action == "action" && id == "cancel-update" {
            UPDATE_CONFIRMATION.store(false, Relaxed);
            crate::updates::fail_first_step();
            let mut reloaded = load(page);
            reloaded.status = "Update cancelled.".into();
            return reloaded;
        }
        if action == "action" && (start || id == "update-without-snapshot") {
            let confirmed =
                id == "update-without-snapshot" && UPDATE_CONFIRMATION.swap(false, Relaxed);
            let status = match crate::updates::update_all(confirmed) {
                Ok(crate::updates::UpdateAll::NeedsConfirmation) => {
                    UPDATE_CONFIRMATION.store(true, Relaxed);
                    String::new()
                }
                Ok(crate::updates::UpdateAll::Complete) => {
                    "Updates complete. Firmware may require a restart.".into()
                }
                Err(message) => message,
            };
            let mut reloaded = load(page);
            reloaded.status = status;
            return reloaded;
        }
        let error = updates_action(id, action).err();
        let mut reloaded = load(page);
        if let Some(message) = error {
            reloaded.status = format!("Could not update: {message}");
        }
        return reloaded;
    }
    if page == "startup" {
        let row_data = current.blocks.get(block).and_then(|b| b.rows.get(row));
        // The side-by-side footer row holds two buttons: action is the first
        // (row.id) and secondary is the second (row.tag, the old
        // startup-add-command id).
        let (id, action_name) = if action == "secondary" {
            (
                row_data.map(|r| r.tag.clone()).unwrap_or_default(),
                "action".to_string(),
            )
        } else {
            (
                row_data.map(|r| r.id.clone()).unwrap_or_default(),
                action.to_string(),
            )
        };
        let error = startup_action(&id, &action_name).err();
        let mut reloaded = load(page);
        if let Some(message) = error {
            reloaded.status = message;
        }
        return reloaded;
    }
    if page == "lock" {
        let id = current
            .blocks
            .get(block)
            .and_then(|b| b.rows.get(row))
            .map(|r| r.id.clone())
            .unwrap_or_default();
        let error = lock_action(&id, action).err();
        let mut reloaded = load(page);
        if let Some(message) = error {
            reloaded.status = format!("Could not save that setting: {message}");
        }
        return reloaded;
    }
    if page == "memory" {
        let id = current
            .blocks
            .get(block)
            .and_then(|b| b.rows.get(row))
            .map(|r| r.id.clone())
            .unwrap_or_default();
        let error = memory_action(&id, action).err();
        let mut reloaded = load(page);
        if let Some(message) = error {
            reloaded.status = format!("Could not save that setting: {message}");
        }
        return reloaded;
    }
    if page == "mouse" || page == "a11y" {
        let id = current
            .blocks
            .get(block)
            .and_then(|b| b.rows.get(row))
            .map(|r| r.id.clone())
            .unwrap_or_default();
        let error = preferences_action(page, &id, action).err();
        let mut reloaded = load(page);
        if let Some(message) = error {
            reloaded.status = format!("Could not save that setting: {message}");
        }
        return reloaded;
    }
    let planned = current
        .blocks
        .get(block)
        .and_then(|b| b.rows.get(row))
        .and_then(|r| planned_row(page, &r.id, r.checked, action));
    if planned.is_none() {
        let mut current = current;
        current.status = "This control is not implemented in the Slint frontend yet.".into();
        return current;
    }
    let error = run_planned(planned).err();
    let mut reloaded = load(page);
    if let Some(message) = error {
        reloaded.status = format!("Could not apply that setting: {message}");
    }
    reloaded
}

/// Hero toggles change radio state rather than a row, so they look at the
/// block's current value to decide which way to switch.
pub fn apply_block_action(page: &str, block: usize, action: &str) -> Page {
    let current = load(page);
    if page == "getapps" {
        let id = current
            .blocks
            .get(block)
            .filter(|block| block.kind == "foldgroup")
            .map(|block| block.value.clone());
        if let Some(id) = id {
            let error = getapps_action(&id, action).err();
            let mut reloaded = load(page);
            if let Some(message) = error {
                reloaded.status = format!("Could not install that: {message}");
            }
            return reloaded;
        }
    }
    if page == "updates" && action == "again" {
        return current;
    }
    if page == "bluetooth" {
        let target = current.blocks.get(block);
        let hero_add =
            action == "action" && target.is_some_and(|hero| hero.kind == "hero" && hero.on);
        let empty_action = target.is_some_and(|empty| empty.kind == "empty")
            && matches!(action, "action" | "again");
        if action == "toggle" && target.is_some_and(|hero| hero.kind == "hero") {
            let status = crate::bluetooth::set_power(!target.unwrap().on).err();
            let mut reloaded = load(page);
            if let Some(error) = status {
                reloaded.status = format!("Could not apply that setting: {error}");
            }
            return reloaded;
        }
        if hero_add || empty_action {
            let status = if hero_add {
                bluetooth_action("add-device", "action", false)
            } else if action == "action" {
                bluetooth_action("bt-start", "action", false)
            } else {
                bluetooth_action("bt-check", "action", false)
            };
            let mut reloaded = load(page);
            if let Err(error) = status {
                reloaded.status = error;
            }
            return reloaded;
        }
    }
    if page == "updates" && action == "action" {
        return dispatch_action(page, block, usize::MAX, action, current);
    }
    let planned = current
        .blocks
        .get(block)
        .and_then(|b| planned_block(page, b.on, action));
    let error = run_planned(planned).err();
    let mut reloaded = load(page);
    if let Some(message) = error {
        reloaded.status = format!("Could not apply that setting: {message}");
    }
    reloaded
}

pub fn select_chip(page: &str, _block: usize, chip: usize) -> Page {
    if page == "network" {
        let (places, current) = crate::network::places();
        let default = crate::network::advanced().default_profile;
        let visible = crate::network::visible_places(&places, current.as_deref(), &default);
        let error = if chip < visible.len() {
            let name = visible[chip].name.as_str();
            if current.as_deref() == Some(name) {
                None
            } else {
                crate::network::switch_place(name).err()
            }
        } else {
            match crate::network::add_place() {
                Ok(name) => {
                    *network_editing_cell()
                        .lock()
                        .unwrap_or_else(|e| e.into_inner()) = Some(name);
                    None
                }
                Err(error) => Some(error),
            }
        };
        let mut reloaded = load(page);
        if let Some(message) = error {
            reloaded.status = format!("Could not switch place: {message}");
        }
        return reloaded;
    }
    load(page)
}

#[cfg(test)]
mod action_tests {
    use super::{planned_block, planned_row, Planned};

    fn plan(page: &str, id: &str, checked: bool, action: &str) -> Option<Planned> {
        planned_row(page, id, checked, action)
    }

    #[test]
    fn sound_use_switches_the_default_device() {
        assert_eq!(
            plan("sound", "sink:alsa_output.hdmi", false, "action"),
            Some(Planned {
                program: "pactl",
                args: vec!["set-default-sink".into(), "alsa_output.hdmi".into()],
            })
        );
        assert_eq!(
            plan("sound", "source:alsa_input.mic", false, "action"),
            Some(Planned {
                program: "pactl",
                args: vec!["set-default-source".into(), "alsa_input.mic".into()],
            })
        );
        assert_eq!(plan("sound", "mixer", false, "action"), None);
    }

    #[test]
    fn bluetooth_actions_use_the_address() {
        assert_eq!(
            plan("bluetooth", "bt:AC:80:0A:C9:E6", true, "action"),
            Some(Planned {
                program: "bluetoothctl",
                args: vec!["disconnect".into(), "AC:80:0A:C9:E6".into()],
            })
        );
        assert_eq!(
            plan("bluetooth", "bt:AC:80:0A:C9:E6", false, "action"),
            Some(Planned {
                program: "bluetoothctl",
                args: vec!["connect".into(), "AC:80:0A:C9:E6".into()],
            })
        );
        assert_eq!(
            plan("bluetooth", "bt:AC:80:0A:C9:E6", true, "action2"),
            None,
            "the Forget button only opens the confirmation"
        );
        assert_eq!(
            plan("bluetooth", "bt:AC:80:0A:C9:E6", true, "confirmed"),
            Some(Planned {
                program: "bluetoothctl",
                args: vec!["remove".into(), "AC:80:0A:C9:E6".into()],
            })
        );
    }

    #[test]
    fn vpn_toggle_reflects_the_shown_state() {
        assert_eq!(
            plan("network", "vpn:wg0", true, "toggle"),
            Some(Planned {
                program: "nmcli",
                args: vec![
                    "connection".into(),
                    "down".into(),
                    "id".into(),
                    "wg0".into()
                ],
            })
        );
        assert_eq!(
            plan("network", "vpn:wg0", false, "toggle"),
            Some(Planned {
                program: "nmcli",
                args: vec!["connection".into(), "up".into(), "id".into(), "wg0".into()],
            })
        );
    }

    #[test]
    fn power_slider_and_profile_map_to_their_tools() {
        assert_eq!(
            plan("power", "brightness", false, "slider:42"),
            Some(Planned {
                program: "brightnessctl",
                args: vec!["set".into(), "42%".into()],
            })
        );
        assert_eq!(
            plan("power", "power-mode", false, "seg:0"),
            Some(Planned {
                program: "powerprofilesctl",
                args: vec!["set".into(), "power-saver".into()],
            })
        );
        assert_eq!(
            plan("power", "power-mode", false, "seg:2"),
            Some(Planned {
                program: "powerprofilesctl",
                args: vec!["set".into(), "performance".into()],
            })
        );
    }

    #[test]
    fn write_reports_a_missing_command() {
        assert!(super::write("bos-no-such-command", &[]).is_err());
    }

    #[test]
    fn breadbug_queue_prompt_and_exclusion_toggles_round_trip() {
        use std::sync::atomic::Ordering::Relaxed;
        // Serialise env mutation: the fixture lives in HOME/XDG dirs.
        static ENV_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());
        let _guard = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let dir = std::env::temp_dir().join(format!(
            "bos-settings-slint-bug-dispatch-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        let home = dir.join("home");
        let config = home.join(".config");
        let state = home.join(".local/state");
        std::fs::create_dir_all(config.join("bread")).unwrap();
        std::fs::create_dir_all(state.join("bread/breadbug/queue")).unwrap();
        std::fs::write(
            config.join("bread/breadbug.toml"),
            "upload_enabled = true\nnotify_fixed = false\nexcluded_apps = [\"search\"]\n",
        )
        .unwrap();
        for name in ["a.meta", "b.meta"] {
            std::fs::write(state.join("bread/breadbug/queue").join(name), "").unwrap();
        }
        let saved: Vec<(&str, Option<std::ffi::OsString>)> =
            ["HOME", "XDG_CONFIG_HOME", "XDG_STATE_HOME"]
                .iter()
                .map(|key| (*key, std::env::var_os(key)))
                .collect();
        std::env::set_var("HOME", &home);
        std::env::set_var("XDG_CONFIG_HOME", &config);
        std::env::set_var("XDG_STATE_HOME", &state);
        let finish = |dir: &std::path::Path| {
            for (key, value) in &saved {
                match value {
                    Some(value) => std::env::set_var(key, value),
                    None => std::env::remove_var(key),
                }
            }
            let _ = std::fs::remove_dir_all(dir);
        };

        // Turning sending off with a queue holds the save and asks first.
        super::privacy_action("bug-upload", "toggle").unwrap();
        assert!(super::DISCARD_QUEUE_PROMPT.load(Relaxed));
        assert!(
            crate::breadbug::load().upload,
            "save held while prompt pending"
        );
        assert_eq!(crate::breadbug::queued(), 2);

        // Keep them: sending goes off, the queue survives.
        super::privacy_action("bug-keep-queue", "action").unwrap();
        assert!(!super::DISCARD_QUEUE_PROMPT.load(Relaxed));
        assert!(!crate::breadbug::load().upload);
        assert_eq!(crate::breadbug::queued(), 2);

        // Discard them: sending goes off and the queue is emptied.
        crate::breadbug::save(true, false).unwrap();
        super::privacy_action("bug-upload", "toggle").unwrap();
        assert!(super::DISCARD_QUEUE_PROMPT.load(Relaxed));
        super::privacy_action("bug-discard-queue", "action").unwrap();
        assert!(!crate::breadbug::load().upload);
        assert_eq!(crate::breadbug::queued(), 0);

        // Per-app exclusion toggles add and remove ids in the saved list.
        super::privacy_action("bug-app-clip", "toggle").unwrap();
        assert_eq!(crate::breadbug::load().excluded, ["clip", "search"]);
        super::privacy_action("bug-app-clip", "toggle").unwrap();
        assert_eq!(crate::breadbug::load().excluded, ["search"]);

        finish(&dir);
    }

    #[test]
    fn radios_toggle_against_the_shown_state() {
        assert_eq!(
            planned_block("network", true, "toggle"),
            Some(Planned {
                program: "nmcli",
                args: vec!["radio".into(), "wifi".into(), "off".into()],
            })
        );
        assert_eq!(
            planned_block("bluetooth", false, "toggle"),
            Some(Planned {
                program: "bluetoothctl",
                args: vec!["power".into(), "on".into()],
            })
        );
        assert_eq!(planned_block("updates", false, "toggle"), None);
    }

    #[test]
    fn keyboard_layout_choices_keep_the_configured_custom_value() {
        let options = super::keyboard_layout_choices("gb,us");
        assert!(options.contains(&("gb", "English (UK)")));
        assert_eq!(options.last(), Some(&("gb,us", "gb,us")));
        assert_eq!(
            super::keyboard_layout_choices("us").len(),
            super::KEYBOARD_LAYOUTS.len()
        );
    }

    #[test]
    fn timeout_choices_keep_the_configured_custom_value() {
        assert_eq!(super::timeout_options(300).len(), 7);
        assert_eq!(
            super::timeout_options(470).last().map(String::as_str),
            Some("470 seconds")
        );
        assert_eq!(super::timeout_label(480), "8 minutes");
    }

    #[test]
    fn locale_choice_moves_every_regional_key_together() {
        let args = super::locale_args("en_GB.UTF-8", "en_AU.UTF-8");
        assert_eq!(args[0], "LANG=en_GB.UTF-8");
        for key in ["LC_TIME", "LC_NUMERIC", "LC_MONETARY", "LC_MEASUREMENT"] {
            assert_eq!(
                args.iter()
                    .filter(|arg| arg.starts_with(&format!("{key}=")))
                    .count(),
                1
            );
            assert!(args
                .iter()
                .all(|arg| !arg.starts_with(&format!("{key}=")) || arg.ends_with("en_AU.UTF-8")));
        }
    }

    #[test]
    fn locale_labels_match_the_svelte_display_names() {
        // frontend/src/lib/localeNames.ts (Intl.DisplayNames "en").
        assert_eq!(
            super::locale_label("en_US.UTF-8"),
            "English (United States)"
        );
        assert_eq!(super::locale_label("en_US.utf8"), "English (United States)");
        assert_eq!(super::locale_label("de_DE.UTF-8"), "German (Germany)");
        assert_eq!(super::locale_label("fr_FR.UTF-8"), "French (France)");
        assert_eq!(super::locale_label("zh_CN.UTF-8"), "Chinese (China)");
        // Legacy glibc codes Intl canonicalizes.
        assert_eq!(super::locale_label("iw_IL.UTF-8"), "Hebrew (Israel)");
        assert_eq!(super::locale_label("in_ID.UTF-8"), "Indonesian (Indonesia)");
        // @modifiers are stripped before naming, as in localeNames.ts.
        assert_eq!(super::locale_label("sr_RS.UTF-8@latin"), "Serbian (Serbia)");
        // Unknown language: Intl synthesizes "xx (YY)".
        assert_eq!(super::locale_label("xx_YY.UTF-8"), "xx (YY)");
        // Structurally invalid tags fall back to the raw id.
        assert_eq!(super::locale_label("e_US.UTF-8"), "e_US.UTF-8");
        // C and POSIX edges from localeNames.ts line 4.
        assert_eq!(super::locale_label("C"), "Computer default (C)");
        assert_eq!(super::locale_label("C.UTF-8"), "Computer default (C)");
        assert_eq!(super::locale_label("POSIX"), "POSIX");
    }

    #[test]
    fn locale_options_follow_the_svelte_inventory_order() {
        // DateTime.svelte: dedup([...locales, current]) through a Set keeps
        // `locale -a` order and appends a missing current value at the end.
        let installed: Vec<String> = ["en_US.utf8", "de_DE.UTF-8", "C", "POSIX"]
            .iter()
            .map(|s| s.to_string())
            .collect();
        assert_eq!(super::locale_options(&installed, "de_DE.UTF-8"), installed);
        let mut with_current = installed.clone();
        with_current.push("fr_FR.UTF-8".into());
        assert_eq!(
            super::locale_options(&installed, "fr_FR.UTF-8"),
            with_current
        );
        // Labels line up 1:1 with the ids the set-locale action indexes.
        let labels: Vec<String> = super::locale_options(&installed, "de_DE.UTF-8")
            .iter()
            .map(|id| super::locale_label(id))
            .collect();
        assert_eq!(
            labels,
            vec![
                "English (United States)",
                "German (Germany)",
                "Computer default (C)",
                "POSIX"
            ]
        );
        // Backend canonicalization: configured spelling need not match the
        // installed spelling byte for byte.
        assert_eq!(
            super::canonical_locale("en_US.UTF-8", &installed).as_deref(),
            Some("en_US.utf8")
        );
        assert_eq!(super::canonical_locale("fr_FR.UTF-8", &installed), None);
    }

    #[test]
    fn formats_preview_matches_the_svelte_sample() {
        // DateTime.svelte sample(): toLocaleDateString(tag) and
        // (1234.56).toLocaleString(tag) with default options.
        assert_eq!(
            super::format_sample_preview("en_US.UTF-8", 2026, 12, 19),
            "12/19/2026 · 1,234.56"
        );
        assert_eq!(
            super::format_sample_preview("en_GB.UTF-8", 2026, 12, 19),
            "19/12/2026 · 1,234.56"
        );
        assert_eq!(
            super::format_sample_preview("de_DE.UTF-8", 2026, 12, 19),
            "19.12.2026 · 1.234,56"
        );
        assert_eq!(
            super::format_sample_preview("fr_FR.UTF-8", 2026, 12, 19),
            "19/12/2026 · 1\u{202f}234,56"
        );
        assert_eq!(
            super::format_sample_preview("ja_JP.UTF-8", 2026, 12, 19),
            "2026/12/19 · 1,234.56"
        );
        // Intl rejects "C" (and tags still carrying an @modifier, which
        // sample() does not strip), so Svelte shows its fallback text.
        let fallback = "Dates, numbers, currency and measurements.";
        assert_eq!(
            super::format_sample_preview("C.UTF-8", 2026, 12, 19),
            fallback
        );
        assert_eq!(
            super::format_sample_preview("de_DE@euro", 2026, 12, 19),
            fallback
        );
        // Intl accepts "POSIX" and formats it like en-US.
        assert_eq!(
            super::format_sample_preview("POSIX", 2026, 12, 19),
            "12/19/2026 · 1,234.56"
        );
    }

    #[test]
    fn memory_actions_write_the_real_config_shape() {
        let dir = std::env::temp_dir().join(format!(
            "bos-settings-slint-memory-actions-{}",
            std::process::id()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("breadram.toml");
        std::fs::write(
            &path,
            "mode = \"monitor\"\n\n[automation]\nallowed_actions = [\"reclaim_protection\"]\n\n[protection]\nprotected = [\"exe:Hyprland\", \"unit:logind.service\"]\n\n[[providers]]\nname = \"llama-server\"\nkind = \"llama_cpp\"\nurl = \"http://127.0.0.1:7301\"\nscope = \"unit:llamacpp.service\"\nallow_automation = true\ncommand = [\"/usr/bin/hook\"]\n",
        )
        .unwrap();
        super::memory_action_at(&path, "mode", "select").unwrap();
        assert_eq!(
            crate::breadram::load_from(&path).unwrap().mode.as_deref(),
            Some("automatic")
        );
        super::memory_action_at(&path, "cgroup_soft_limit", "toggle").unwrap();
        let cfg = crate::breadram::load_from(&path).unwrap();
        assert!(cfg
            .allowed_actions
            .contains(&"cgroup_soft_limit".to_string()));
        super::memory_action_at(&path, "reclaim_protection", "toggle").unwrap();
        let cfg = crate::breadram::load_from(&path).unwrap();
        assert!(!cfg
            .allowed_actions
            .contains(&"reclaim_protection".to_string()));
        super::memory_action_at(&path, "never-touch", "tag-remove:0").unwrap();
        let cfg = crate::breadram::load_from(&path).unwrap();
        assert_eq!(cfg.protected, vec!["unit:logind.service".to_string()]);
        super::memory_action_at(&path, "profile", "seg:2").unwrap();
        let cfg = crate::breadram::load_from(&path).unwrap();
        assert_eq!(cfg.mode.as_deref(), Some("automatic"));
        assert!(cfg
            .allowed_actions
            .contains(&"queue_background_job".to_string()));
        super::memory_action_at(&path, "never-touch", "tag-add:unit:foo.service").unwrap();
        let cfg = crate::breadram::load_from(&path).unwrap();
        assert!(cfg.protected.contains(&"unit:foo.service".to_string()));
        super::memory_action_at(&path, "jobs-total", "input:12.5").unwrap();
        let cfg = crate::breadram::load_from(&path).unwrap();
        assert_eq!(cfg.jobs_total_budget_gib, Some(12.5));
        super::memory_action_at(
            &path,
            "provider:llama-server",
            "provider-url:http://127.0.0.1:7401",
        )
        .unwrap();
        let cfg = crate::breadram::load_from(&path).unwrap();
        assert_eq!(cfg.providers[0].url, "http://127.0.0.1:7401");
        super::memory_action_at(&path, "provider:llama-server", "provider-kind").unwrap();
        let cfg = crate::breadram::load_from(&path).unwrap();
        assert_eq!(cfg.providers[0].kind, "vllm");
        super::memory_action_at(&path, "add-provider", "action").unwrap();
        let cfg = crate::breadram::load_from(&path).unwrap();
        assert_eq!(cfg.providers.len(), 2);
        super::memory_action_at(&path, "provider:llama-server", "action").unwrap();
        let cfg = crate::breadram::load_from(&path).unwrap();
        assert_eq!(cfg.providers.len(), 1);
        assert_eq!(cfg.providers[0].name, "New backend");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn hero_add_buttons_do_not_touch_the_radio() {
        for page in ["network", "bluetooth"] {
            assert_eq!(
                planned_block(page, true, "action"),
                None,
                "{page} Add action must not toggle"
            );
            assert_eq!(
                planned_block(page, false, "again"),
                None,
                "{page} second Add action must not toggle"
            );
        }
        assert!(planned_block("network", true, "toggle").is_some());
    }
}

#[cfg(test)]
mod sound_tests {
    //! Fixture checks against the svelte Sound view source:
    //! frontend/src/lib/views/Sound.svelte:25-39 (friendly name/where/Icon),
    //! :80 (Output/Input titles), :151-156 (device card), :158-191
    //! (sectionCard: empty state, .devgrid.picks, disclosure, .vol),
    //! :192-212 (ViewScaffold and Apps group), :214-226 (Sound.svelte
    //! styles); frontend/src/lib/components/Group.svelte:34-63 (uppercase
    //! title, padding), Row.svelte:28-63 (.field-row/.control), and
    //! frontend/src/lib/styles/app.css:160-168 (.devgrid/.dev-card/.ico).

    use crate::icons::commands;
    use crate::sound::{AppStream, Device};

    fn device(
        name: &str,
        description: &str,
        mute: bool,
        percent: u32,
        virtual_device: bool,
    ) -> Device {
        Device {
            name: name.into(),
            description: description.into(),
            mute,
            percent,
            virtual_device,
        }
    }

    fn stream(index: u32, app: &str, title: &str, mute: bool, percent: u32) -> AppStream {
        AppStream {
            index,
            app: app.into(),
            title: title.into(),
            mute,
            percent,
        }
    }

    struct Fixtures {
        sinks: Vec<Device>,
        default_sink: Option<String>,
        sources: Vec<Device>,
        default_source: Option<String>,
        streams: Vec<AppStream>,
    }

    fn fixture_devices() -> Fixtures {
        let sinks = vec![
            device("alsa_output.all_buds", "All Buds", false, 53, false),
            device(
                "alsa_output.pci-0000_00_1f.3.analog-stereo",
                "Ryzen HD Audio Controller Speaker",
                false,
                100,
                false,
            ),
            device(
                "alsa_output.usb-dell-dock",
                "Dell Universal Dock D6000 Digital Stereo (IEC958)",
                false,
                100,
                false,
            ),
            device(
                "bluez_output.CMF_Buds_Pro_2.1",
                "CMF Buds Pro 2",
                false,
                53,
                false,
            ),
            device("alsa_output.monitor", "Monitor of Output", false, 100, true),
        ];
        let sources = vec![
            device(
                "alsa_input.usb-jarvis",
                "Jarvis Microphone (DC blocked)",
                false,
                94,
                false,
            ),
            device(
                "alsa_input.headset",
                "Headset jack microphone Analog",
                false,
                100,
                false,
            ),
            device(
                "alsa_input.digital",
                "Digital Microphone",
                false,
                100,
                false,
            ),
            device(
                "alsa_input.usb-dell-dock",
                "Dell Universal Dock D6000 Digital Stereo (IEC958)",
                false,
                100,
                false,
            ),
            device(
                "alsa_input.loopback",
                "Loopback of Output",
                false,
                100,
                true,
            ),
            device("alsa_input.null", "Null Input", false, 100, true),
        ];
        let streams = vec![stream(42, "equibop", "Playback", false, 100)];
        Fixtures {
            sinks,
            default_sink: Some("bluez_output.CMF_Buds_Pro_2.1".into()),
            sources,
            default_source: Some("alsa_input.usb-jarvis".into()),
            streams,
        }
    }

    fn pick_rows(block: &super::Block) -> Vec<&super::Row> {
        block
            .rows
            .iter()
            .filter(|row| row.kind == "pick" || row.kind == "hidden-pick")
            .collect()
    }

    #[test]
    fn sound_page_matches_the_svelte_device_cards_and_volume_rows() {
        let f = fixture_devices();
        let page = super::sound_page(
            f.sinks,
            f.default_sink,
            f.sources,
            f.default_source,
            f.streams,
            false,
            false,
        );
        assert_eq!(page.id, "sound");
        assert_eq!(page.crumb, "Devices");
        assert_eq!(page.title, "Sound");
        assert_eq!(
            page.lede,
            "Where sound goes, what it picks up, and how loud each app is."
        );

        // Group.svelte:47 uppercases `.title`; spec_blocks applies that to
        // every group-style card, including Sound's picks sections.
        let rendered = super::spec_blocks(page.blocks.clone());
        assert_eq!(
            rendered
                .iter()
                .map(|block| block.title.to_string())
                .collect::<Vec<_>>(),
            vec!["Output", "Input", "Apps"]
        );
        assert_eq!(
            page.blocks
                .iter()
                .map(|block| block.title.as_str())
                .collect::<Vec<_>>(),
            vec!["Output", "Input", "Apps"]
        );

        let output = &page.blocks[0];
        assert_eq!(output.kind, "picks");
        // Sound.svelte:163-167 .devgrid.picks plus the 4px icon rule at
        // Sound.svelte:25-39. Expectation table: (label, hint, icon key,
        // in use, grid cell).
        let out_table = [
            (
                "alsa_output.all_buds",
                "All Buds",
                "External",
                "speaker",
                false,
                0,
            ),
            (
                "alsa_output.pci-0000_00_1f.3.analog-stereo",
                "Speakers",
                "Built-in",
                "speaker",
                false,
                1,
            ),
            (
                "alsa_output.usb-dell-dock",
                "Dell Universal Dock D6000 Digital Stereo (IEC958)",
                "External",
                "speaker",
                false,
                2,
            ),
            (
                "bluez_output.CMF_Buds_Pro_2.1",
                "CMF Buds Pro 2",
                "Bluetooth · in use",
                "headphones",
                true,
                3,
            ),
        ];
        let out_picks = pick_rows(output);
        assert_eq!(out_picks.len(), out_table.len());
        for (row, (id, label, hint, icon, in_use, cell)) in out_picks.iter().zip(out_table.iter()) {
            assert_eq!(row.kind, "pick", "svelte Sound.svelte:164 visible grid");
            assert_eq!(row.id, format!("pick:sinks:{id}"));
            assert_eq!(row.label.as_str(), *label);
            assert_eq!(row.hint.as_str(), *hint);
            assert_eq!(row.icon.as_str(), commands(icon));
            assert_eq!(row.checked, *in_use);
            assert_eq!(row.selected, *cell);
        }
        assert_eq!(
            output
                .rows
                .iter()
                .map(|row| row.kind.as_str())
                .collect::<Vec<_>>(),
            vec!["pick", "pick", "pick", "pick", "disclosure", "volume"]
        );
        let disclosure = &output.rows[4];
        // Sound.svelte:168-176: hidden virtual/loopback devices stay behind
        // the disclosure closed by default.
        assert_eq!(disclosure.label, "Monitor and loopback devices (1)");
        assert_eq!(disclosure.action, "Show");
        let volume = &output.rows[5];
        // Sound.svelte:177-188: current selected device volume, Volume2 icon
        // for an unmuted sink, percent text and 0..150 range.
        assert_eq!(volume.id, "vol:sinks");
        assert_eq!(volume.icon.as_str(), commands("volume"));
        assert_eq!(volume.value, "53%");
        assert_eq!(volume.amount, 53.0);
        assert_eq!((volume.min, volume.max), (0.0, 150.0));
        assert_eq!(volume.action, "Mute");

        let input = &page.blocks[1];
        assert_eq!(input.kind, "picks");
        let in_table = [
            (
                "alsa_input.usb-jarvis",
                "Jarvis Microphone (DC blocked)",
                "External · in use",
                "mic",
                true,
                0,
            ),
            (
                "alsa_input.headset",
                "Headset jack microphone",
                "Built-in",
                "mic",
                false,
                1,
            ),
            (
                "alsa_input.digital",
                "Microphone",
                "Built-in",
                "mic",
                false,
                2,
            ),
            (
                "alsa_input.usb-dell-dock",
                "Dell Universal Dock D6000 Digital Stereo (IEC958)",
                "External",
                "mic",
                false,
                3,
            ),
        ];
        let in_picks = pick_rows(input);
        assert_eq!(in_picks.len(), in_table.len());
        for (row, (id, label, hint, icon, in_use, cell)) in in_picks.iter().zip(in_table.iter()) {
            assert_eq!(row.kind, "pick");
            assert_eq!(row.id, format!("pick:sources:{id}"));
            assert_eq!(row.label.as_str(), *label);
            assert_eq!(row.hint.as_str(), *hint);
            assert_eq!(row.icon.as_str(), commands(icon));
            assert_eq!(row.checked, *in_use);
            assert_eq!(row.selected, *cell);
        }
        assert_eq!(
            input
                .rows
                .iter()
                .map(|row| row.kind.as_str())
                .collect::<Vec<_>>(),
            vec!["pick", "pick", "pick", "pick", "disclosure", "volume"]
        );
        let disclosure = &input.rows[4];
        assert_eq!(disclosure.label, "Monitor and loopback devices (2)");
        assert_eq!(disclosure.action, "Show");
        let volume = &input.rows[5];
        // Sound.svelte:181: unmuted source volume button uses the Mic glyph.
        assert_eq!(volume.icon.as_str(), commands("mic"));
        assert_eq!(volume.value, "94%");
        assert_eq!(volume.amount, 94.0);
        assert_eq!(volume.action, "Mute");

        let apps = &page.blocks[2];
        assert_eq!(apps.kind, "group");
        assert_eq!(apps.title, "Apps");
        // Sound.svelte:200: hint changes when an app stream exists.
        assert_eq!(
            apps.hint,
            "Volume for each app that is playing sound right now."
        );
        assert_eq!(
            apps.rows
                .iter()
                .map(|row| row.kind.as_str())
                .collect::<Vec<_>>(),
            vec!["volume", "sound-button"]
        );
        let app = &apps.rows[0];
        assert_eq!(app.id, "stream:42");
        assert_eq!(app.label, "equibop");
        assert_eq!(app.hint, "Playback");
        assert_eq!(app.value, "100%");
        assert_eq!(app.amount, 100.0);
        assert_eq!((app.min, app.max), (0.0, 150.0));
        assert_eq!(app.action, "Mute");
        // Sound.svelte:203: button text is Mute/Muted.
        assert_eq!(apps.rows[1].id, "mixer");
        assert_eq!(apps.rows[1].action, "Open full mixer");
    }

    #[test]
    fn sound_page_hidden_picks_move_under_the_open_disclosure() {
        let f = fixture_devices();
        let open = super::sound_page(
            f.sinks,
            f.default_sink,
            f.sources,
            f.default_source,
            f.streams,
            true,
            true,
        );
        let output = &open.blocks[0];
        let kinds = output
            .rows
            .iter()
            .map(|row| row.kind.as_str())
            .collect::<Vec<_>>();
        // Sound.svelte:168-175 renders a second .devgrid.picks with the
        // hidden devices inside <details> once opened.
        assert_eq!(
            kinds,
            vec![
                "pick",
                "pick",
                "pick",
                "pick",
                "disclosure",
                "hidden-pick",
                "volume"
            ]
        );
        let disclosure = &output.rows[4];
        assert_eq!(disclosure.action, "Hide");
        assert!(disclosure.checked);
        let hidden = &output.rows[5];
        assert_eq!(hidden.id, "pick:sinks:alsa_output.monitor");
        assert_eq!(hidden.label, "Monitor of Output");
        assert_eq!(hidden.hint, "Virtual");
        assert_eq!(hidden.icon.as_str(), commands("speaker"));
        assert!(!hidden.checked);
        assert_eq!(hidden.selected, 0);

        let input = &open.blocks[1];
        let hidden_inputs: Vec<_> = input
            .rows
            .iter()
            .filter(|row| row.kind == "hidden-pick")
            .collect();
        assert_eq!(hidden_inputs.len(), 2);
        assert_eq!(hidden_inputs[0].label, "Loopback of Output");
        assert_eq!(hidden_inputs[1].label, "Null Input");
        assert_eq!(hidden_inputs[0].selected, 0);
        assert_eq!(hidden_inputs[1].selected, 1);
        assert_eq!(hidden_inputs[0].icon.as_str(), commands("mic"));
        assert_eq!(
            input
                .rows
                .iter()
                .map(|row| row.kind.as_str())
                .collect::<Vec<_>>(),
            vec![
                "pick",
                "pick",
                "pick",
                "pick",
                "disclosure",
                "hidden-pick",
                "hidden-pick",
                "volume"
            ]
        );

        // A virtual device that is currently selected stays in the main grid
        // (Sound.svelte:120 shown()).
        let selected_virtual = super::sound_page(
            vec![
                device("bluez_output.CMF", "CMF Buds Pro 2", false, 50, false),
                device(
                    "alsa_output.loopback",
                    "Loopback of Output",
                    false,
                    100,
                    true,
                ),
            ],
            Some("alsa_output.loopback".into()),
            vec![],
            None,
            vec![],
            false,
            false,
        );
        let picks = pick_rows(&selected_virtual.blocks[0]);
        assert_eq!(picks.len(), 2);
        assert_eq!(picks[0].kind, "pick");
        assert_eq!(picks[1].kind, "pick");
        assert_eq!(picks[1].label, "Loopback of Output");
        assert_eq!(picks[1].hint, "Virtual · in use");
        assert!(picks[1].checked);
    }

    #[test]
    fn sound_friendly_matches_svelte_kind_icon_and_name_rules() {
        // Sound.svelte:25-39 friendly() table.
        let cases = [
            (
                device("bluez_output.buds", "CMF Buds Pro 2", true, 75, false),
                "sinks",
                "CMF Buds Pro 2",
                "Bluetooth",
                "headphones",
            ),
            (
                device("bluez_input.buds", "CMF Buds Pro 2", false, 50, false),
                "sources",
                "CMF Buds Pro 2",
                "Bluetooth",
                "mic",
            ),
            (
                device(
                    "alsa_output.hdmi",
                    "Built-in Audio HDMI 0",
                    false,
                    100,
                    false,
                ),
                "sinks",
                "HDMI 0",
                "Screen",
                "monitor",
            ),
            (
                device("alsa_input.hdmi", "DisplayPort Input", false, 100, false),
                "sources",
                "DisplayPort Input",
                "Screen",
                "monitor",
            ),
            (
                device("alsa_output.usb", "USB Headphones", false, 100, false),
                "sinks",
                "Headphones",
                "External",
                "headphones",
            ),
            (
                device("alsa_output.dac", "External DAC", false, 100, false),
                "sinks",
                "External DAC",
                "External",
                "speaker",
            ),
            (
                device(
                    "alsa_input.analog",
                    "Analog Headphones Mic",
                    false,
                    100,
                    false,
                ),
                "sources",
                "Headphones",
                "Built-in",
                "headphones",
            ),
        ];
        for (device, kind, name, location, icon) in cases {
            let (got_name, got_location, got_icon) = super::sound_friendly(&device, kind);
            assert_eq!(
                (got_name.as_str(), got_location.as_str(), got_icon),
                (name, location, icon),
                "device {} ({kind})",
                device.name
            );
        }
    }

    #[test]
    fn sound_page_muted_volume_and_stream_rows_use_muted_states() {
        let page = super::sound_page(
            vec![device("alsa_output.speakers", "Speakers", true, 0, false)],
            None,
            vec![],
            None,
            vec![stream(7, "equibop", "Playback", true, 100)],
            false,
            false,
        );
        let output = &page.blocks[0];
        let volume = output.rows.last().expect("volume row");
        // Sound.svelte:181-186: muted sink uses VolumeX and "Muted".
        assert_eq!(volume.icon.as_str(), commands("volume-x"));
        assert_eq!(volume.value, "Muted");
        assert_eq!(volume.action, "Unmute");
        assert_eq!(volume.amount, 0.0);
        assert_eq!(volume.min, 0.0);
        assert_eq!(volume.max, 150.0);

        // Sound.svelte:203: muted stream button reads "Muted".
        let apps = &page.blocks[2];
        assert_eq!(apps.rows[0].action, "Muted");
        assert_eq!(apps.rows[0].value, "100%");

        // Empty section branch: Sound.svelte:160-162 renders only the muted
        // "No devices found." paragraph (no slider or disclosure).
        let input = &page.blocks[1];
        assert_eq!(input.kind, "group");
        assert_eq!(input.rows.len(), 1);
        assert_eq!(input.rows[0].kind, "hint");
        assert_eq!(input.rows[0].label, "No devices found.");
    }

    #[test]
    fn sound_page_empty_state_matches_svelte() {
        let page = super::sound_page(vec![], None, vec![], None, vec![], false, false);
        assert_eq!(page.blocks.len(), 3);
        for (index, title) in ["Output", "Input"].into_iter().enumerate() {
            let block = &page.blocks[index];
            assert_eq!(block.kind, "group");
            assert_eq!(block.title, title);
            assert_eq!(block.rows.len(), 1);
            assert_eq!(block.rows[0].label, "No devices found.");
        }
        // Apps empty hint from Sound.svelte:200; the action stays put.
        let apps = &page.blocks[2];
        assert_eq!(apps.hint, "Apps that play sound show up here.");
        assert_eq!(
            apps.rows
                .iter()
                .map(|row| (row.kind.as_str(), row.action.as_str()))
                .collect::<Vec<_>>(),
            vec![("sound-button", "Open full mixer")]
        );
        let rendered = super::spec_blocks(page.blocks);
        assert_eq!(
            rendered
                .iter()
                .map(|block| block.title.to_string())
                .collect::<Vec<_>>(),
            vec!["Output", "Input", "Apps"]
        );
    }
}

#[cfg(test)]
mod startup_tests {
    #[test]
    fn autostart_entries_round_trip_with_their_state() {
        let text = r#"{"extra": [
            {"command": "gtk-launch org.gnome.Nautilus.desktop", "label": "Files", "enabled": true},
            {"command": "breadhelp --autostart", "label": "Bread help", "enabled": false}
        ]}"#;
        let rows = super::parse_autostart(text);
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0].label, "Files");
        assert!(rows[0].enabled);
        assert!(!rows[1].enabled);
        let body = super::autostart_body(&rows).unwrap();
        let again = super::parse_autostart(&body);
        assert_eq!(again.len(), 2);
        assert_eq!(again[0].command, rows[0].command);
        assert_eq!(again[1].enabled, false);
        assert!(super::parse_autostart("not json").is_empty());
    }

    use std::path::{Path, PathBuf};
    use std::sync::atomic::{AtomicUsize, Ordering};

    static FIXTURE_NEXT: AtomicUsize = AtomicUsize::new(0);
    const FIXTURE_SVG: &str = "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"48\" height=\"48\"><rect width=\"48\" height=\"48\" fill=\"#ff0000\"/></svg>";

    fn fixture_root(name: &str) -> PathBuf {
        let root = std::env::temp_dir().join(format!(
            "bos-settings-startup-page-{name}-{}-{}",
            std::process::id(),
            FIXTURE_NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        root
    }

    fn write_fixture(root: &Path, relative: &str, content: &str) -> PathBuf {
        let path = root.join(relative);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, content).unwrap();
        path
    }

    fn fixture_resolver(
        root: &Path,
        with_generic: bool,
    ) -> (crate::startup::IconResolver, PathBuf) {
        let icons = root.join("icons");
        write_fixture(
            &icons,
            "fixture-theme/index.theme",
            "[Icon Theme]\nName=Fixture\nDirectories=48x48/apps,48x48/mimetypes\n",
        );
        let themed = write_fixture(
            &icons,
            "fixture-theme/48x48/apps/themed-app.svg",
            FIXTURE_SVG,
        );
        if with_generic {
            write_fixture(
                &icons,
                "fixture-theme/48x48/mimetypes/application-x-executable.svg",
                FIXTURE_SVG,
            );
        }
        let apps = root.join("applications");
        write_fixture(
            &apps,
            "themed.desktop",
            "[Desktop Entry]\nName=Themed\nExec=themed-bin\nIcon=themed-app\n",
        );
        let abs_icon = write_fixture(root, "abs-icon.png", "fixture path sentinel");
        write_fixture(
            &apps,
            "abs.desktop",
            &format!(
                "[Desktop Entry]\nName=Absolute\nExec=abs-bin\nIcon={}\n",
                abs_icon.display()
            ),
        );
        write_fixture(
            &apps,
            "missing.desktop",
            "[Desktop Entry]\nName=Missing\nExec=missing-bin\n",
        );
        write_fixture(
            &apps,
            "bogus.desktop",
            "[Desktop Entry]\nName=Bogus\nExec=bogus-bin\nIcon=no-such-themed-icon\n",
        );
        let autostart = root.join("autostart");
        write_fixture(
            &autostart,
            "xdg.desktop",
            "[Desktop Entry]\nName=Xdg\nExec=xdg-tool --slow %U\nIcon=themed-app\n",
        );
        let sources = crate::startup::IconSources {
            applications_dirs: vec![apps],
            autostart_dirs: vec![autostart],
            icon_roots: vec![icons.clone()],
            pixmap_dirs: vec![root.join("pixmaps")],
            theme: "fixture-theme".into(),
        };
        (crate::startup::IconResolver::new(sources), themed)
    }

    fn generic_fixture(root: &Path) -> PathBuf {
        root.join("icons/fixture-theme/48x48/mimetypes/application-x-executable.svg")
    }

    #[test]
    fn startup_rows_follow_the_svelte_inventory_and_footer_order() {
        let root = fixture_root("inventory");
        let (icons, themed) = fixture_resolver(&root, true);
        let generic = generic_fixture(&root);
        let rows = super::parse_autostart(
            r#"{"extra": [
                {"command": "breadbar", "label": "Bar (breadbar)", "enabled": true},
                {"command": "gtk-launch themed.desktop", "label": "Files", "enabled": true},
                {"command": "custom --flag", "label": "Sync notes", "enabled": false},
                {"command": "breadhelp --autostart", "label": "BOS Help", "enabled": true}
            ]}"#,
        );
        // Anchors: frontend/src/lib/views/Autostart.svelte:59 ViewScaffold;
        // :61 Group "Your apps"; :62-70 ui-item (label, Opens at login/Off,
        // Edit, Switch); :72-75 .foot (Add an app, Add a command);
        // :78-80 Desktop services and Started by BOS count.
        let page = super::build_startup(&rows, false, false, &icons);
        assert_eq!(page.id, "startup");
        assert_eq!(page.crumb, "Apps");
        assert_eq!(page.title, "Startup");
        assert_eq!(page.lede, "Apps that open when you log in.");
        let titles: Vec<&str> = page.blocks.iter().map(|b| b.title.as_str()).collect();
        assert_eq!(titles, ["Your apps", "Desktop services"]);

        let yours = &page.blocks[0];
        let inventory: Vec<(&str, &str, &str, &str)> = yours
            .rows
            .iter()
            .map(|row| {
                (
                    row.kind.as_str(),
                    row.label.as_str(),
                    row.hint.as_str(),
                    row.action.as_str(),
                )
            })
            .collect();
        assert_eq!(
            inventory,
            vec![
                ("item", "Files", "Opens at login", "Edit"),
                ("item", "Sync notes", "Off", "Edit"),
                ("foot", "Add an app", "", ""),
            ]
        );
        assert_eq!(yours.rows[0].tag, "toggle");
        assert!(yours.rows[0].checked);
        assert_eq!(yours.rows[1].tag, "toggle");
        assert!(!yours.rows[1].checked);
        let foot = &yours.rows[2];
        assert_eq!(foot.value, "Add a command");
        assert_eq!(foot.id, "startup-add-app");
        assert_eq!(foot.tag, "startup-add-command");
        assert_eq!(foot.icon, crate::icons::commands("plus"));
        assert!(foot.no_separator);
        assert_eq!(yours.rows[0].image_path, themed.to_string_lossy());
        assert_eq!(
            yours.rows[0].icon,
            crate::icons::commands(crate::startup::FALLBACK_GLYPH)
        );
        assert_eq!(yours.rows[1].image_path, generic.to_string_lossy());
        assert_eq!(yours.rows[1].id, "startup-json:2");

        let services = &page.blocks[1];
        assert_eq!(services.rows.len(), 1);
        assert_eq!(services.rows[0].kind, "disclosure");
        assert_eq!(services.rows[0].id, "startup-services");
        assert_eq!(services.rows[0].label, "Started by BOS (2)");
        assert_eq!(services.rows[0].action, "Show");
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn startup_empty_state_and_services_details_match_svelte() {
        let root = fixture_root("empty-open");
        let (icons, _themed) = fixture_resolver(&root, true);
        let generic = generic_fixture(&root);
        let rows = super::parse_autostart(
            r#"{"extra": [
                {"command": "breadbar", "label": "Bar (breadbar)", "enabled": true},
                {"command": "breadhelp --autostart", "label": "BOS Help", "enabled": false}
            ]}"#,
        );
        let note = "These run the bar, locking, screenshots and other parts of the desktop. Leave them on unless you are replacing one.";
        let closed = super::build_startup(&rows, false, false, &icons);
        let yours = &closed.blocks[0];
        // Autostart.svelte:71 p.empty, then :72-75 .foot.
        let empty_order: Vec<(&str, &str)> = yours
            .rows
            .iter()
            .map(|row| (row.kind.as_str(), row.label.as_str()))
            .collect();
        assert_eq!(
            empty_order,
            vec![
                ("empty-note", "Nothing opens at login yet."),
                ("foot", "Add an app"),
            ]
        );
        assert!(yours.rows[0].no_separator);
        let closed_services = &closed.blocks[1];
        assert_eq!(closed_services.rows.len(), 1);
        assert_eq!(closed_services.rows[0].label, "Started by BOS (2)");
        assert_eq!(closed_services.rows[0].action, "Show");

        // Autostart.svelte:79-94 open <details>: summary, note, rows and
        // (while editSystem is off) the Change these… foot button.
        let locked = super::build_startup(&rows, true, false, &icons);
        let services = &locked.blocks[1];
        let kinds: Vec<&str> = services.rows.iter().map(|row| row.kind.as_str()).collect();
        assert_eq!(
            kinds,
            ["disclosure", "empty-note", "item", "item", "footbutton"]
        );
        assert_eq!(services.rows[0].action, "Hide");
        assert_eq!(services.rows[1].label, note);
        assert_eq!(services.rows[2].label, "Bar (breadbar)");
        assert_eq!(services.rows[2].hint, "Runs at login");
        assert_eq!(services.rows[2].tag, "");
        assert!(services.rows[2].no_separator);
        assert_eq!(services.rows[3].label, "BOS Help");
        assert_eq!(services.rows[3].hint, "Turned off");
        assert!(!services.rows[3].no_separator);
        assert_eq!(services.rows[2].image_path, generic.to_string_lossy());
        assert_eq!(services.rows[3].image_path, generic.to_string_lossy());
        let change = &services.rows[4];
        assert_eq!(change.id, "startup-unlock");
        assert_eq!(change.label, "Change these…");
        assert_eq!(change.action, "Change them");
        assert_eq!(change.tag, "confirm-explicit");
        assert_eq!(
            change.detail,
            "Turning one off can stop locking, screenshots, the wallpaper or other parts of the desktop."
        );
        assert!(change.no_separator);

        let unlocked = super::build_startup(&rows, true, true, &icons);
        let services = &unlocked.blocks[1];
        let kinds: Vec<&str> = services.rows.iter().map(|row| row.kind.as_str()).collect();
        assert_eq!(kinds, ["disclosure", "empty-note", "item", "item"]);
        assert_eq!(services.rows[2].tag, "toggle");
        assert_eq!(services.rows[3].tag, "toggle");
        assert!(services.rows[2].checked);
        assert!(!services.rows[3].checked);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn startup_icon_resolution_keeps_every_desktop_entry_and_falls_back() {
        let root = fixture_root("icons");
        let (icons, themed) = fixture_resolver(&root, true);
        let generic = generic_fixture(&root);
        let rows = super::parse_autostart(
            r#"{"extra": [
                {"command": "gtk-launch themed.desktop", "label": "Themed", "enabled": true},
                {"command": "gtk-launch abs.desktop", "label": "Absolute", "enabled": true},
                {"command": "gtk-launch missing.desktop", "label": "Missing icon", "enabled": true},
                {"command": "gtk-launch bogus.desktop", "label": "Bogus icon", "enabled": true},
                {"command": "xdg-tool --slow", "label": "Xdg autostart", "enabled": true},
                {"command": "unknown-cmd --x", "label": "Unknown", "enabled": true}
            ]}"#,
        );
        let page = super::build_startup(&rows, false, false, &icons);
        let items: Vec<&super::Row> = page.blocks[0]
            .rows
            .iter()
            .filter(|row| row.kind == "item")
            .collect();
        assert_eq!(items.len(), 6, "every autostart entry stays enumerated");
        let labels: Vec<&str> = items.iter().map(|row| row.label.as_str()).collect();
        assert_eq!(
            labels,
            [
                "Themed",
                "Absolute",
                "Missing icon",
                "Bogus icon",
                "Xdg autostart",
                "Unknown"
            ]
        );
        let abs_icon = root.join("abs-icon.png");
        let expected = [
            themed.to_string_lossy().into_owned(),
            abs_icon.to_string_lossy().into_owned(),
            generic.to_string_lossy().into_owned(),
            generic.to_string_lossy().into_owned(),
            themed.to_string_lossy().into_owned(),
            generic.to_string_lossy().into_owned(),
        ];
        for (row, path) in items.iter().zip(expected) {
            assert_eq!(row.image_path, path, "unexpected icon for {}", row.label);
            assert_eq!(
                row.icon,
                crate::icons::commands(crate::startup::FALLBACK_GLYPH),
                "the built-in glyph must always be set for {}",
                row.label
            );
            assert!(!row.icon.is_empty());
        }
        assert_eq!(page.blocks[0].rows.last().unwrap().kind, "foot");

        // Without a themed generic icon, missing/bogus/unknown tiles fall back
        // to the built-in glyph (empty image_path, non-empty icon commands).
        std::fs::remove_file(&generic).unwrap();
        let (icons, themed_without_generic) = fixture_resolver(&root, false);
        assert_eq!(themed_without_generic, themed);
        let page = super::build_startup(&rows, false, false, &icons);
        let items: Vec<&super::Row> = page.blocks[0]
            .rows
            .iter()
            .filter(|row| row.kind == "item")
            .collect();
        assert_eq!(items.len(), 6);
        assert_eq!(items[0].image_path, themed.to_string_lossy());
        assert_eq!(items[1].image_path, abs_icon.to_string_lossy());
        for index in [2, 3, 5] {
            assert!(items[index].image_path.is_empty(), "{}", items[index].label);
            assert_eq!(
                items[index].icon,
                crate::icons::commands(crate::startup::FALLBACK_GLYPH)
            );
        }
        assert_eq!(items[4].image_path, themed.to_string_lossy());
        let _ = std::fs::remove_dir_all(&root);
    }
}

#[cfg(test)]
mod display_tests {
    use super::*;
    use crate::displays::{parse_monitors, Monitor, Pending};

    // Ground truth read from the shipping Svelte source:
    //   DisplaysHub.svelte: Layout (Display.svelte) then Night light.
    //   Display.svelte: Arrangement canvas (300px stage, drag footer hint),
    //   one monitor card per selected output titled with preserveTitleCase:
    //     Display seg (only when monitors.length > 1)
    //     Resolution select, options modeLabel(mode) with " (recommended)"
    //       on the first, fallback span live.mode when modes are empty
    //     Scale ui-seg 100% 125% 150% 200%
    //     Rotation ui-seg Landscape Right Upside down Left
    //     Adaptive sync SwitchField, hint "Smoother games and video on
    //       screens that support it." (one toggle, not two)
    //     when monitors.length > 1: Mirrored by seg (Stop mirroring ...) with
    //       hint "These displays show the same picture as <name>." OR
    //       Mirroring / Mirror another display select with hint "Showing the
    //       same picture as <mirror_of>." and option "Use as a separate
    //       display" plus "Mirror <name>"
    //   NightLight.svelte: NIGHT LIGHT card with the Night light toggle.
    // There is no "Use this display", Layout/Apply/Discard block, position
    // fields or second Adaptive sync row in Display.svelte.
    fn fixture(json: &str) -> Vec<Monitor> {
        let value: serde_json::Value = serde_json::from_str(json).unwrap();
        parse_monitors(&value)
    }

    fn single_monitor() -> Vec<Monitor> {
        fixture(
            r#"[{
                "id": 0, "name": "eDP-1", "x": 0, "y": 0,
                "width": 1920, "height": 1080, "refreshRate": 60.0,
                "scale": 1.0, "transform": 0, "vrr": false, "mirrorOf": "none",
                "disabled": false,
                "availableModes": ["1920x1080@60.00Hz", "1280x720@60.00Hz", "1920x1080@60.00Hz"]
            }]"#,
        )
    }

    fn two_monitors() -> Vec<Monitor> {
        fixture(
            r#"[{
                "id": 0, "name": "eDP-1", "x": 0, "y": 0,
                "width": 1920, "height": 1080, "refreshRate": 60.0,
                "scale": 1.0, "transform": 0, "vrr": false, "mirrorOf": "none",
                "disabled": false,
                "availableModes": ["1920x1080@60.00Hz", "1280x720@60.00Hz"]
            }, {
                "id": 1, "name": "HDMI-A-1", "x": 1920, "y": 0,
                "width": 2560, "height": 1440, "refreshRate": 60.0,
                "scale": 1.0, "transform": 0, "vrr": true, "mirrorOf": "none",
                "disabled": false,
                "availableModes": ["2560x1440@60.00Hz"]
            }]"#,
        )
    }

    #[test]
    fn displays_page_matches_the_svelte_displays_tab_structure() {
        let page = super::displays();
        assert_eq!(page.id, "displays");
        assert_eq!(page.crumb, "Devices");
        assert_eq!(page.title, "Displays");
        assert_eq!(
            page.lede,
            "Drag to arrange. Every change can be kept or reverted."
        );
        for block in &page.blocks {
            assert!(
                !matches!(
                    block.title.as_str(),
                    "Screen comfort" | "Advanced" | "Graphics driver"
                ),
                "unexpected card on Displays: {}",
                block.title
            );
            for row in &block.rows {
                assert!(
                    !matches!(
                        row.id.as_str(),
                        "link-nightlight" | "edit-hyprland" | "show-keybinds" | "nvidia-setup"
                    ),
                    "unexpected control on Displays: {}",
                    row.id
                );
            }
        }
        let night = page.blocks.last().expect("Night light card");
        assert_eq!(night.title, "NIGHT LIGHT");
        assert_eq!(
            night.hint,
            "A warmer screen after dark helps you wind down."
        );
        assert_eq!(night.rows.len(), 1);
        assert_eq!(night.rows[0].id, "night-light");
        assert_eq!(night.rows[0].label, "Night light");
    }

    #[test]
    fn displays_no_monitor_branch_stays_as_pr_162_left_it() {
        let page = displays_page(&[], None, Pending::default(), false);
        let titles: Vec<&str> = page.blocks.iter().map(|b| b.title.as_str()).collect();
        assert_eq!(titles, ["Arrangement", "NIGHT LIGHT"]);
        let arrangement = &page.blocks[0];
        assert_eq!(arrangement.rows.len(), 1);
        assert_eq!(arrangement.rows[0].kind, "hint");
        assert_eq!(arrangement.rows[0].id, "no-monitors");
        assert_eq!(arrangement.rows[0].label, "No monitors detected.");
        let night = &page.blocks[1];
        assert_eq!(
            night.hint,
            "A warmer screen after dark helps you wind down."
        );
        assert_eq!(night.rows[0].id, "night-light");
        assert_eq!(night.rows[0].label, "Night light");
        assert!(!night.rows[0].checked);

        let spec = super::spec_blocks(page.blocks.clone());
        assert_eq!(spec[0].title, "Arrangement");
        assert_eq!(spec[1].title, "Night light");
    }

    #[test]
    fn displays_single_monitor_fixture_matches_svelte_inventory() {
        let layout = single_monitor();
        assert_eq!(layout.len(), 1);
        // parse_monitors dedupes Hyprland's repeated mode entries like the
        // Svelte get_live_monitors path.
        assert_eq!(layout[0].available_modes.len(), 2);
        let page = displays_page(&layout, Some("eDP-1"), Pending::default(), false);
        let titles: Vec<&str> = page.blocks.iter().map(|b| b.title.as_str()).collect();
        assert_eq!(titles, ["Arrangement", "Built-in screen", "NIGHT LIGHT"]);

        let arrangement = &page.blocks[0];
        assert_eq!(arrangement.kind, "group");
        assert_eq!(arrangement.rows.len(), 2);
        let stage = &arrangement.rows[0];
        assert_eq!(stage.kind, "monitor-stage");
        assert_eq!(stage.id, "arrangement-stage");
        assert_eq!(stage.stage.len(), 1);
        let panel = &stage.stage[0];
        assert_eq!(panel.name, "eDP-1");
        assert_eq!(panel.label, "Built-in screen");
        assert_eq!((panel.x as i32, panel.y as i32), (0, 0));
        assert_eq!(
            (panel.box_width as u32, panel.box_height as u32),
            (1920, 1080)
        );
        assert!(panel.selected);
        assert!(!panel.mirrored);
        assert_eq!((stage.stage_min_x as i32, stage.stage_min_y as i32), (0, 0));
        assert_eq!((stage.stage_bw as u32, stage.stage_bh as u32), (1920, 1080));
        let footer = &arrangement.rows[1];
        assert_eq!(footer.kind, "hint");
        assert_eq!(footer.id, "arrangement-hint");
        assert_eq!(
            footer.label,
            "Drag a panel. You can keep or revert the change afterwards."
        );
        assert_eq!(footer.tag, "plain");

        let display = &page.blocks[1];
        assert_eq!(display.kind, "group");
        assert_eq!(display.title, "Built-in screen");
        assert!(display.preserve_title);
        assert_eq!(display.hint, "", "no monitor size subline in Svelte");
        let rows = &display.rows;
        assert_eq!(rows.len(), 4, "single-monitor card has four rows");
        assert_eq!(
            rows.iter()
                .filter(|row| row.label == "Adaptive sync")
                .count(),
            1,
            "Svelte has one Adaptive sync toggle, not the Slint duplicate"
        );
        assert_eq!(rows[0].kind, "choice");
        assert_eq!(rows[0].id, "resolution:eDP-1");
        assert_eq!(rows[0].label, "Resolution");
        assert_eq!(rows[0].value, "1920 × 1080 · 60 Hz (recommended)");
        assert_eq!(
            rows[0].options,
            ["1920 × 1080 · 60 Hz (recommended)", "1280 × 720 · 60 Hz"]
        );
        assert_eq!(rows[0].selected, 0);
        assert_eq!(rows[1].kind, "seg");
        assert_eq!(rows[1].id, "scale:eDP-1");
        assert_eq!(rows[1].label, "Scale");
        assert_eq!(rows[1].options, ["100%", "125%", "150%", "200%"]);
        assert_eq!(rows[1].selected, 0);
        assert_eq!(rows[2].kind, "seg");
        assert_eq!(rows[2].id, "turn:eDP-1");
        assert_eq!(rows[2].label, "Rotation");
        assert_eq!(
            rows[2].options,
            ["Landscape", "Right", "Upside down", "Left"]
        );
        assert_eq!(rows[2].selected, 0);
        assert_eq!(rows[3].kind, "toggle");
        assert_eq!(rows[3].id, "vrr:eDP-1");
        assert_eq!(rows[3].label, "Adaptive sync");
        assert_eq!(
            rows[3].hint,
            "Smoother games and video on screens that support it."
        );
        assert!(!rows[3].checked);
        for old in [
            "on:eDP-1",
            "sync:eDP-1",
            "x:eDP-1",
            "y:eDP-1",
            "mirror:eDP-1",
        ] {
            assert!(
                rows.iter().all(|row| row.id != old),
                "unexpected Slint-only control {old}"
            );
        }
        assert!(rows.iter().all(|row| row.label != "Use this display"));
        assert!(rows.iter().all(|row| row.action != "Apply layout"));
        assert!(rows.iter().all(|row| row.action != "Discard changes"));
        assert_eq!(page.blocks.len(), 3, "no Layout card in Svelte");

        let night = &page.blocks[2];
        assert_eq!(night.title, "NIGHT LIGHT");
        assert_eq!(
            night.hint,
            "A warmer screen after dark helps you wind down."
        );
        assert_eq!(night.rows.len(), 1);
        assert_eq!(night.rows[0].id, "night-light");
        assert_eq!(night.rows[0].label, "Night light");

        let spec = super::spec_blocks(page.blocks.clone());
        use slint::Model;
        assert_eq!(spec[0].title, "Arrangement");
        assert_eq!(spec[1].title, "Built-in screen");
        assert!(spec[1].literal);
        let stage = spec[0].rows.row_data(0).expect("stage row");
        assert_eq!(stage.kind, "monitor-stage");
        assert_eq!(stage.stage.row_count(), 1);
        assert_eq!(
            stage.stage.row_data(0).expect("stage panel").label,
            "Built-in screen"
        );
        assert_eq!(spec[2].title, "Night light");
    }

    #[test]
    fn displays_multiple_monitors_follow_svelte_selection_and_mirror_rows() {
        let layout = two_monitors();
        let page = displays_page(&layout, Some("eDP-1"), Pending::default(), false);
        let display = &page.blocks[1];
        assert_eq!(display.title, "Built-in screen");
        let labels: Vec<&str> = display.rows.iter().map(|r| r.label.as_str()).collect();
        assert_eq!(
            labels,
            [
                "Display",
                "Resolution",
                "Scale",
                "Rotation",
                "Adaptive sync",
                "Mirror another display"
            ]
        );
        assert_eq!(display.rows[0].kind, "seg");
        assert_eq!(display.rows[0].options, ["Built-in screen", "HDMI 1"]);
        assert_eq!(display.rows[0].selected, 0);
        assert_eq!(display.rows[5].kind, "choice");
        assert_eq!(
            display.rows[5].options,
            ["Use as a separate display", "Mirror HDMI 1"]
        );
        assert_eq!(display.rows[5].value, "Use as a separate display");
        assert_eq!(display.rows[5].selected, 0);
        assert_eq!(display.rows[5].hint, "");
        assert_eq!(
            display
                .rows
                .iter()
                .filter(|r| r.label == "Adaptive sync")
                .count(),
            1
        );
        let stage = &page.blocks[0].rows[0];
        assert_eq!(stage.stage.len(), 2);
        assert!(stage.stage[0].selected);
        assert!(!stage.stage[1].selected);
        assert_eq!(stage.stage_bw as u32, 4480);

        // A mirror shows Mirroring and the source shows Mirrored by.
        let mut mirrored = layout.clone();
        mirrored[1].name = "HDMI-A-1".into();
        mirrored[1].mirror_of = "eDP-1".into();
        let page = displays_page(&mirrored, Some("eDP-1"), Pending::default(), false);
        let arrangement = &page.blocks[0];
        let hint_ids: Vec<&str> = arrangement
            .rows
            .iter()
            .filter(|r| r.kind == "hint")
            .map(|r| r.id.as_str())
            .collect();
        assert_eq!(hint_ids, ["arrangement-mirrors-hint", "arrangement-hint"]);
        let stage = &arrangement.rows[0];
        assert_eq!(stage.stage.len(), 1);
        assert_eq!(stage.stage[0].label, "Built-in screen + HDMI 1");
        assert!(stage.stage[0].mirrored);
        let source = &page.blocks[1];
        let row = source.rows.last().expect("mirror row");
        assert_eq!(row.label, "Mirrored by");
        assert_eq!(row.hint, "These displays show the same picture as eDP-1.");
        assert_eq!(row.options, ["Stop mirroring HDMI-A-1"]);
        assert_eq!(row.selected, -1);

        let page = displays_page(&mirrored, Some("HDMI-A-1"), Pending::default(), false);
        let mirror = &page.blocks[1];
        assert_eq!(mirror.title, "HDMI 1");
        let row = mirror.rows.last().expect("mirror row");
        assert_eq!(row.label, "Mirroring");
        assert_eq!(row.hint, "Showing the same picture as eDP-1.");
        assert_eq!(row.value, "Mirror Built-in screen");
        assert_eq!(row.selected, 1);
    }
}

#[cfg(test)]
mod users_tests {
    use super::*;

    // Mirrors frontend/src/lib/views/Users.svelte rows 112-126 and the
    // account rules in src/src/commands/users.rs:
    //   Users.svelte:38-42  subtitle parts: role, username, "you"
    //   Users.svelte:115    avatar initial from full_name || username
    //   Users.svelte:121-122 Change password, Remove only for non-current
    //   Users.svelte:125    Add a person button with a 15px Plus icon
    //   Users.svelte:157-172 card/row/avatar/button CSS
    //   commands/users.rs:85-123 list_accounts_from
    const PASSWD: &str = "root:x:0:0:root:/root:/bin/bash\n\
systemd-network:x:990:990::/:/usr/bin/nologin\n\
svc:x:1005:1005:Service:/home/svc:/usr/bin/nologin\n\
ghost:x:1006:1006:Ghost:/:/bin/bash\n\
alice:x:1000:1000:Alice Adams:/home/alice:/bin/zsh\n\
bob:x:1001:1001:Bob Brown:/home/bob:/bin/bash\n\
carol:x:1002:1002:Carol Clark:/home/carol:/bin/bash\n\
dave:x:1003:1003::/home/dave:/bin/bash\n\
nobody:x:65534:65534:nobody:/:/usr/bin/nologin\n";
    const GROUP: &str = "root:x:0:\n\
wheel:x:998:alice\n\
sudo:x:27:bob\n\
extra:x:1000:carol\n";

    fn rows_for(current: &str) -> Vec<Row> {
        let page = super::users_from(PASSWD, GROUP, current);
        assert_eq!(page.id, "users");
        assert_eq!(page.crumb, "System");
        assert_eq!(page.title, "Users");
        assert_eq!(page.lede, "People who can log in to this computer.");
        assert_eq!(page.blocks.len(), 1);
        assert_eq!(page.blocks[0].kind, "usercard");
        page.blocks[0].rows.clone()
    }

    fn assert_user_row(row: &Row, id: &str, label: &str, hint: &str, avatar: &str, tag: &str) {
        assert_eq!(row.kind, "user");
        assert_eq!(row.id, id);
        assert_eq!(row.label, label);
        assert_eq!(row.hint, hint);
        assert_eq!(row.avatar, avatar);
        assert_eq!(row.tag, tag, "Remove only for non-current users");
        assert_eq!(row.action, "Change password");
        assert_eq!(row.detail, id.strip_prefix("user:").unwrap());
    }

    fn assert_add_row(row: &Row) {
        assert_eq!(row.kind, "user-add");
        assert_eq!(row.id, "add-user");
        assert_eq!(row.label, "Add a person");
        assert_eq!(row.action, "Add a person");
        assert_eq!(row.icon.as_str(), crate::icons::commands("plus"));
        assert_eq!(row.tag, "");
    }

    #[test]
    fn current_admin_and_additional_users_match_the_svelte_inventory() {
        let rows = rows_for("alice");
        let labels: Vec<(&str, &str)> = rows
            .iter()
            .map(|row| (row.kind.as_str(), row.label.as_str()))
            .collect();
        assert_eq!(
            labels,
            vec![
                ("user", "Alice Adams"),
                ("user", "Bob Brown"),
                ("user", "Carol Clark"),
                ("user", "dave"),
                ("user-add", "Add a person"),
            ],
            "passwd order, current user marked you, service accounts filtered"
        );
        assert_user_row(
            &rows[0],
            "user:alice",
            "Alice Adams",
            "Administrator · alice · you",
            "A",
            "",
        );
        assert_user_row(
            &rows[1],
            "user:bob",
            "Bob Brown",
            "Administrator · bob",
            "B",
            "Remove",
        );
        assert_user_row(
            &rows[2],
            "user:carol",
            "Carol Clark",
            "Standard account · carol",
            "C",
            "Remove",
        );
        assert_user_row(
            &rows[3],
            "user:dave",
            "dave",
            "Standard account",
            "D",
            "Remove",
        );
        assert_add_row(&rows[4]);
    }

    #[test]
    fn current_standard_account_matches_the_svelte_inventory() {
        let rows = rows_for("carol");
        assert_eq!(rows.len(), 5);
        assert_user_row(
            &rows[0],
            "user:alice",
            "Alice Adams",
            "Administrator · alice",
            "A",
            "Remove",
        );
        assert_user_row(
            &rows[1],
            "user:bob",
            "Bob Brown",
            "Administrator · bob",
            "B",
            "Remove",
        );
        assert_user_row(
            &rows[2],
            "user:carol",
            "Carol Clark",
            "Standard account · carol · you",
            "C",
            "",
        );
        assert_user_row(
            &rows[3],
            "user:dave",
            "dave",
            "Standard account",
            "D",
            "Remove",
        );
        assert_add_row(&rows[4]);
    }

    #[test]
    fn current_user_missing_from_passwd_is_appended_like_svelte() {
        let rows = rows_for("parity");
        assert_eq!(
            rows.iter().map(|row| row.id.as_str()).collect::<Vec<_>>(),
            vec![
                "user:alice",
                "user:bob",
                "user:carol",
                "user:dave",
                "user:parity",
                "add-user",
            ]
        );
        assert_user_row(
            &rows[4],
            "user:parity",
            "parity",
            "Standard account · you",
            "P",
            "",
        );
        assert_add_row(&rows[5]);

        let admin_group = "wheel:x:998:alice,parity\n";
        let rows = super::users_from(PASSWD, admin_group, "parity").blocks[0]
            .rows
            .clone();
        assert_user_row(
            &rows[4],
            "user:parity",
            "parity",
            "Administrator · you",
            "P",
            "",
        );
    }

    #[test]
    fn avatar_shape_and_row_tokens_match_the_svelte_css() {
        let spec = include_str!("../ui/spec.slint");
        let avatar = spec
            .split("component AvatarTile inherits Rectangle {")
            .nth(1)
            .expect("AvatarTile component")
            .split("\n}\n")
            .next()
            .unwrap();
        for token in [
            "width: 40px;",
            "height: 40px;",
            "border-radius: 20px;",
            "source: Theme.avatar;",
            "color: #ffffff;",
            "font-size: 16px;",
        ] {
            assert!(
                avatar.contains(token),
                "AvatarTile missing {token}: {avatar}"
            );
        }
        // Users.svelte:158 `.row { gap:12px; padding:11px 16px }`; add row
        // uses the same .row padding instead of the old user-add 12px block.
        let user_start = spec
            .split("if data.kind == \"user\": HorizontalLayout {")
            .nth(1)
            .unwrap();
        let user = user_start
            .split("if data.kind == \"user-add\"")
            .next()
            .unwrap();
        for token in [
            "padding-top: 11px;",
            "padding-bottom: 11px;",
            "padding-left: 16px;",
            "padding-right: 16px;",
            "spacing: 12px;",
        ] {
            assert!(user.contains(token), "user row missing {token}");
        }
        let add_start = spec
            .split("if data.kind == \"user-add\": HorizontalLayout {")
            .nth(1)
            .unwrap();
        let add = add_start.split("if root.editing-account").next().unwrap();
        for token in [
            "padding-top: 11px;",
            "padding-bottom: 11px;",
            "padding-left: 16px;",
            "padding-right: 16px;",
        ] {
            assert!(add.contains(token), "add row missing {token}");
        }
        assert!(add.contains("text: data.label;"));
        assert!(add.contains("icon: data.icon;"));
    }
}

#[cfg(test)]
mod page_sweep_tests {
    use super::*;
    use serde_json::json;

    fn disclosure(id: &str, open: bool) {
        disclosure_state()
            .lock()
            .unwrap()
            .insert(id.to_string(), open);
    }

    fn forget_disclosure(id: &str) {
        disclosure_state().lock().unwrap().remove(id);
    }

    // Printers.svelte: Group "Your printers" (printer .ui-item rows with the
    // Printer icon, state "Ready · default printer", Make default only when
    // another printer exists) then Group "Add a printer" (Find a printer
    // row, Open primary, OLD hint copy, Add by address disclosure).
    #[test]
    fn printers_page_matches_the_svelte_inventory() {
        let text = "printer Canon-TS6360a is idle.  enabled since Mon 10 Aug 2026\n\
printer Office-HP is disabled since yesterday\n\
system default destination: Canon-TS6360a\n";
        let entries = parse_printers(text);
        assert_eq!(entries.len(), 2);
        assert_eq!(entries[0].name, "Canon-TS6360a");
        assert!(entries[0].is_default);
        assert!(entries[0].enabled);
        assert!(!entries[1].enabled);
        assert!(!entries[1].is_default);

        forget_disclosure("printer-address");
        let page = printers_from(entries, None);
        assert_eq!(page.title, "Printers");
        assert_eq!(
            page.lede,
            "Printers on your network usually show up on their own."
        );
        assert_eq!(page.blocks.len(), 2);
        assert_eq!(page.blocks[0].title, "Your printers");
        let rows = &page.blocks[0].rows;
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0].kind, "item");
        assert_eq!(rows[0].id, "printer:Canon-TS6360a");
        assert_eq!(rows[0].label, "Canon TS6360a");
        assert_eq!(rows[0].hint, "Ready · default printer");
        assert_eq!(rows[0].icon, crate::icons::commands("printer"));
        assert!(rows[0].action.is_empty());
        assert_eq!(rows[1].kind, "item");
        assert_eq!(rows[1].id, "printer:Office-HP");
        assert_eq!(rows[1].label, "Office HP");
        assert_eq!(rows[1].hint, "Turned off");
        assert_eq!(rows[1].icon, crate::icons::commands("printer"));
        assert_eq!(rows[1].action, "Make default");

        let add = &page.blocks[1];
        assert_eq!(add.title, "Add a printer");
        assert_eq!(add.rows.len(), 2);
        assert_eq!(add.rows[0].kind, "item");
        assert_eq!(add.rows[0].id, "find");
        assert_eq!(add.rows[0].label, "Find a printer");
        assert_eq!(
            add.rows[0].hint,
            "Looks on your network and USB, and installs drivers."
        );
        assert_eq!(add.rows[0].action, "Open");
        assert!(add.rows[0].primary);
        // Amendment: keep the slot geometry and draw a real glyph rather
        // than an empty tile. Svelte's Find row has no icon; search is the
        // appropriate glyph for finding a printer.
        assert_eq!(add.rows[0].icon, crate::icons::commands("search"));
        assert!(!add.rows[0].icon.is_empty());
        assert_eq!(add.rows[1].kind, "disclosure");
        assert_eq!(add.rows[1].label, "Add by address");

        disclosure("printer-address", true);
        let opened = printers_from(parse_printers(text), None);
        let rows = &opened.blocks[1].rows;
        assert_eq!(rows.len(), 4);
        assert_eq!(rows[2].kind, "inline-input");
        assert_eq!(rows[2].id, "printer-add");
        assert_eq!(
            rows[2].placeholder,
            "192.168.1.20 or ipp://printer.local/ipp/print"
        );
        assert_eq!(rows[2].action, "Add");
        assert_eq!(rows[2].tag, "require-input");
        assert!(rows[2].no_submit);
        assert!(!rows[2].native_input);
        assert!(!require_input_ready(&rows[2].tag, ""));
        assert!(!require_input_ready(&rows[2].tag, "   "));
        assert!(require_input_ready(&rows[2].tag, "192.168.1.20"));
        assert_eq!(rows[3].kind, "hint");
        assert_eq!(
            rows[3].label,
            "For printers that aren't found by themselves. Works with most printers made after 2015."
        );
        forget_disclosure("printer-address");

        // A lone default printer hides Make default, matching the
        // status.printers.length > 1 guard in Printing.svelte.
        let lone = printers_from(
            parse_printers(
                "printer Office is idle.  enabled\nsystem default destination: Office\n",
            ),
            None,
        );
        assert_eq!(lone.blocks[0].rows.len(), 1);
        assert!(lone.blocks[0].rows[0].action.is_empty());
        assert_eq!(lone.blocks[0].rows[0].hint, "Ready · default printer");

        let empty = printers_from(
            Vec::new(),
            Some(("No printers configured yet. Add one below.", false)),
        );
        assert_eq!(empty.blocks[0].rows.len(), 1);
        assert_eq!(empty.blocks[0].rows[0].kind, "hint");
        assert_eq!(
            empty.blocks[0].rows[0].label,
            "No printers configured yet. Add one below."
        );
        let failed = printers_from(
            Vec::new(),
            Some(("The printing service isn't answering.", true)),
        );
        assert_eq!(failed.blocks[0].rows[0].kind, "error");
        assert_eq!(
            failed.blocks[0].rows[0].label,
            "The printing service isn't answering."
        );
    }

    fn lock_config() -> LockConf {
        LockConf {
            background_mode: "image".into(),
            background_path: "/home/breadway/Pictures/Wall/Gojo.png".into(),
            background_blur: false,
            clock_format: "%H:%M".into(),
            font_family: "Inter".into(),
            fail_timeout_ms: 500,
        }
    }

    // Breadlock.svelte LOOK card: Background seg, Picture row (Choose… with
    // the filename as hint), Clock seg + Show seconds, wait seg, Font
    // select; HTML details are closed by default; below the card the Lock
    // now button and Advanced details sit directly on the page.
    #[test]
    fn lock_page_matches_the_svelte_picture_and_colour_modes() {
        forget_disclosure("lock-advanced");
        let cfg = lock_config();
        let page = lock_from(&cfg, false, true);
        assert_eq!(page.title, "Lock screen");
        assert_eq!(page.lede, "What you see when the screen locks.");
        assert_eq!(page.blocks.len(), 3);
        assert_eq!(page.blocks[0].kind, "group");
        assert_eq!(page.blocks[0].title, "Look");
        let rows = &page.blocks[0].rows;
        let ids: Vec<&str> = rows.iter().map(|row| row.id.as_str()).collect();
        assert_eq!(
            ids,
            vec![
                "background",
                "lock-browse",
                "clock",
                "seconds",
                "fail-timeout",
                "font"
            ]
        );
        assert_eq!(rows[0].kind, "seg");
        assert_eq!(rows[0].label, "Background");
        assert_eq!(rows[0].options, ["Picture", "Colour"]);
        assert_eq!(rows[0].selected, 0);
        assert_eq!(rows[1].kind, "button");
        assert_eq!(rows[1].label, "Picture");
        assert_eq!(rows[1].hint, "Gojo.png");
        assert_eq!(rows[1].action, "Choose…");
        assert_eq!(rows[2].kind, "seg");
        assert_eq!(rows[2].options, ["24-hour", "12-hour"]);
        assert_eq!(rows[3].kind, "toggle");
        assert_eq!(rows[3].label, "Show seconds");
        assert_eq!(rows[4].kind, "seg");
        assert_eq!(rows[4].label, "After a wrong password, wait");
        assert_eq!(rows[4].options, ["Half a second", "1 second", "2 seconds"]);
        assert_eq!(rows[4].selected, 0);
        assert_eq!(rows[5].kind, "choice");
        assert_eq!(rows[5].label, "Font");
        assert_eq!(
            rows[5].options,
            ["Inter", "Varela Round", "Outfit", "Noto Sans"]
        );
        assert_eq!(rows[5].selected, 0);

        assert_eq!(page.blocks[1].kind, "bare");
        assert_eq!(page.blocks[1].title, "");
        assert_eq!(page.blocks[1].rows.len(), 1);
        assert_eq!(page.blocks[1].rows[0].kind, "leftbutton");
        assert_eq!(page.blocks[1].rows[0].id, "lock-now");
        assert_eq!(page.blocks[1].rows[0].action, "Lock now to preview");
        assert_eq!(page.blocks[1].rows[0].label, "Lock now to preview");
        assert_eq!(page.blocks[1].rows[0].tag, "regular");
        assert_eq!(page.blocks[1].rows[0].icon, crate::icons::commands("lock"));

        assert_eq!(page.blocks[2].kind, "bare");
        assert_eq!(page.blocks[2].rows.len(), 1);
        assert_eq!(page.blocks[2].rows[0].kind, "disclosure");
        assert_eq!(page.blocks[2].rows[0].label, "Advanced");

        disclosure("lock-advanced", true);
        let opened = lock_from(&cfg, false, true);
        let advanced = &opened.blocks[2].rows;
        assert_eq!(advanced.len(), 3);
        assert_eq!(advanced[1].id, "clock-customise");
        assert_eq!(advanced[1].label, "Clock format");
        assert_eq!(
            advanced[1].hint,
            "Write your own, like %A %H:%M for the weekday too."
        );
        assert_eq!(advanced[1].action, "Customise");
        assert_eq!(advanced[2].id, "open-lock-config");
        assert_eq!(advanced[2].label, "Settings file");
        assert_eq!(
            advanced[2].hint,
            "Every lock screen option, in a text editor."
        );
        assert_eq!(advanced[2].action, "Open");
        assert_eq!(advanced[2].value, "Example");
        forget_disclosure("lock-advanced");

        // Colour mode: only Background remains from the picture branch.
        let mut colour = lock_config();
        colour.background_mode = "color".into();
        colour.clock_format = "%I:%M:%S %p".into();
        let colour_page = lock_from(&colour, false, false);
        let rows = &colour_page.blocks[0].rows;
        let ids: Vec<&str> = rows.iter().map(|row| row.id.as_str()).collect();
        assert_eq!(
            ids,
            vec!["background", "clock", "seconds", "fail-timeout", "font"]
        );
        assert_eq!(rows[0].selected, 1);
        assert_eq!(rows[1].selected, 1);
        assert!(rows[2].checked);
        assert_eq!(colour_page.blocks[2].rows.len(), 1);

        // Unexpected background mode values follow Svelte's === "image"
        // guard: no Picture row and neither segment selected.
        let mut unknown = lock_config();
        unknown.background_mode = "solid".into();
        let unknown_page = lock_from(&unknown, false, false);
        let rows = &unknown_page.blocks[0].rows;
        assert_eq!(rows[0].selected, -1);
        assert!(rows.iter().all(|row| row.id != "lock-browse"));

        // Custom clock branch: the Clock seg and Show seconds are replaced
        // by the bound format input and its Reset button.
        let mut custom = lock_config();
        custom.clock_format = "%A %H:%M".into();
        let custom_page = lock_from(&custom, true, false);
        let rows = &custom_page.blocks[0].rows;
        let ids: Vec<&str> = rows.iter().map(|row| row.id.as_str()).collect();
        assert_eq!(
            ids,
            vec![
                "background",
                "lock-browse",
                "clock-custom",
                "fail-timeout",
                "font"
            ]
        );
        assert_eq!(rows[2].kind, "input");
        assert_eq!(rows[2].label, "Clock");
        assert_eq!(rows[2].hint, "Custom format");
        assert_eq!(rows[2].placeholder, "%H:%M");
        assert_eq!(rows[2].value, "%A %H:%M");
        assert_eq!(rows[2].action, "Reset");
        assert_eq!(rows[2].tag, "action");
        assert!(!ids.contains(&"seconds"));
        assert!(!ids.contains(&"clock"));

        assert_eq!(wait_values(800), vec![500, 800, 1000, 2000]);
        assert_eq!(
            wait_values(800)
                .iter()
                .map(|ms| wait_label(*ms))
                .collect::<Vec<_>>(),
            vec!["Half a second", "0.8 seconds", "1 second", "2 seconds"]
        );
        assert_eq!(wait_label(0), "Don't wait");
    }

    fn app_fixture(
        id: &str,
        name: &str,
        description: &str,
        source: &str,
        installed: bool,
        votes: Option<u64>,
    ) -> crate::apps::App {
        crate::apps::App {
            id: id.into(),
            name: name.into(),
            version: "1.0".into(),
            description: description.into(),
            source: source.into(),
            installed,
            votes,
        }
    }

    fn optional_fixture(
        id: &str,
        title: &str,
        detail: &str,
        installed: bool,
    ) -> crate::apps::Optional {
        crate::apps::Optional {
            id: id.into(),
            title: title.into(),
            detail: detail.into(),
            installed,
        }
    }

    // GetAppsHub.svelte + Optional.svelte + Packages.svelte: search form
    // (Enter submits and the primary Search button is in the DOM), chips
    // outside it, Results group, Recommended apps details with the
    // Optional "Recommended" group inside, and the installed-packages
    // details.
    #[test]
    fn getapps_page_matches_the_svelte_search_chips_and_recommended_inventory() {
        let search = AppSearch {
            query: "firefox".into(),
            source: String::new(),
            results: vec![
                app_fixture(
                    "firefox",
                    "Firefox",
                    "Web browser",
                    "repository",
                    false,
                    Some(42),
                ),
                app_fixture(
                    "org.mozilla.firefox",
                    "Firefox Flatpak",
                    "Browser from Flathub",
                    "flathub",
                    true,
                    None,
                ),
                app_fixture(
                    "firefox-aur",
                    "Firefox AUR",
                    "Community build",
                    "aur",
                    false,
                    Some(7),
                ),
            ],
            errors: vec![],
            searched: true,
        };
        let optional = vec![
            optional_fixture(
                "breadcast",
                "Breadcast",
                "A bread app that isn't installed by default.",
                false,
            ),
            optional_fixture(
                "flatpak",
                "Flathub apps",
                "Lets you install apps from Flathub, the biggest Linux app store.",
                true,
            ),
        ];
        forget_disclosure("recommended-apps");
        forget_disclosure("link-packages");
        let page = getapps_from(&search, &optional, false, false, Vec::new());
        assert_eq!(page.title, "Get apps");
        assert_eq!(
            page.lede,
            "Apps from Flathub, the BOS repositories and the AUR, in one place."
        );
        assert_eq!(page.blocks.len(), 6);
        assert_eq!(page.blocks[0].kind, "panel");
        let search_row = &page.blocks[0].rows[0];
        assert_eq!(search_row.kind, "inline-input");
        assert_eq!(search_row.id, "app-search");
        assert_eq!(search_row.label, "Search apps");
        assert_eq!(search_row.placeholder, "Search for an app");
        assert_eq!(search_row.value, "firefox");
        assert_eq!(search_row.action, "Search");
        assert!(search_row.primary);
        assert!(search_row.enabled);
        assert!(!search_row.no_submit);
        assert!(search_row.native_input);

        assert_eq!(page.blocks[1].kind, "bare");
        let categories = &page.blocks[1].rows[0];
        assert_eq!(categories.kind, "chips");
        assert_eq!(categories.id, "app-category");
        assert_eq!(
            categories.options,
            [
                "Communication",
                "Media",
                "Games",
                "Creativity",
                "Development"
            ]
        );
        assert_eq!(categories.selected, -1);
        assert_eq!(categories.tag, "buttons");

        assert_eq!(page.blocks[2].kind, "bare");
        let sources = &page.blocks[2].rows[0];
        assert_eq!(sources.kind, "chips");
        assert_eq!(sources.id, "app-source");
        assert_eq!(
            sources.options,
            ["All", "BOS repositories", "Flathub", "AUR"]
        );
        assert_eq!(sources.selected, 0);
        assert_eq!(sources.tag, "buttons primary");

        assert_eq!(page.blocks[3].title, "Results");
        let results = &page.blocks[3].rows;
        assert_eq!(results.len(), 3);
        assert_eq!(results[0].kind, "app");
        assert_eq!(results[0].id, "install:repository:firefox");
        assert_eq!(results[0].label, "Firefox");
        assert_eq!(results[0].detail, "BOS repositories");
        assert_eq!(results[0].hint, "Web browser · 42 votes");
        assert_eq!(results[0].avatar, "F");
        assert_eq!(results[0].action, "Install");
        assert!(results[0].enabled);
        assert_eq!(results[1].action, "Installed");
        assert!(!results[1].enabled);
        assert_eq!(results[1].detail, "Flathub");
        assert_eq!(results[1].hint, "Browser from Flathub");
        assert_eq!(results[2].action, "Install");
        assert_eq!(results[2].detail, "AUR · Community");
        assert_eq!(results[2].tag, "confirm-aur");

        assert_eq!(page.blocks[4].kind, "bare");
        assert_eq!(page.blocks[4].rows[0].kind, "disclosure");
        assert_eq!(page.blocks[4].rows[0].label, "Recommended apps");
        assert_eq!(page.blocks[5].kind, "bare");
        assert_eq!(page.blocks[5].rows[0].kind, "disclosure");
        assert_eq!(
            page.blocks[5].rows[0].label,
            "Installed packages and advanced management"
        );

        // Open Recommended apps details: Optional.svelte's Recommended group
        // with its own hint and Install (primary) / Installed rows, headed by
        // the details summary in the same block.
        let opened = getapps_from(&search, &optional, true, false, Vec::new());
        assert_eq!(opened.blocks.len(), 6);
        let fold = &opened.blocks[4];
        assert_eq!(fold.kind, "foldgroup");
        assert_eq!(fold.title, "");
        assert_eq!(fold.action, "Recommended apps");
        assert_eq!(fold.value, "recommended-apps");
        assert_eq!(fold.tag, "open");
        assert_eq!(
            fold.hint,
            "Popular extras that aren't installed by default."
        );
        let rec = &fold.rows;
        assert_eq!(rec.len(), 2);
        assert_eq!(rec[0].kind, "optional");
        assert_eq!(rec[0].id, "optional:breadcast");
        assert_eq!(rec[0].label, "Breadcast");
        assert_eq!(rec[0].hint, "A bread app that isn't installed by default.");
        assert_eq!(rec[0].action, "Install");
        assert!(rec[0].primary);
        assert!(rec[0].enabled);
        assert_eq!(rec[0].tag, "plain");
        assert_eq!(rec[1].action, "Installed");
        assert!(!rec[1].enabled);

        // Before the first search, Recommended apps is open by default and
        // the Results group is absent; errors are bare status paragraphs.
        let mut initial = search.clone();
        initial.searched = false;
        initial.query = String::new();
        initial.results.clear();
        initial.errors = vec!["Flathub search is not available.".into()];
        let initial_page = getapps_from(
            &initial,
            &optional,
            true,
            true,
            vec![group("Bread ecosystem (bakery)")],
        );
        let titles: Vec<&str> = initial_page
            .blocks
            .iter()
            .map(|block| block.title.as_str())
            .collect();
        assert!(!titles.contains(&"Results"));
        assert!(initial_page.blocks[0].rows[0].enabled);
        let error_row = initial_page
            .blocks
            .iter()
            .flat_map(|block| block.rows.iter())
            .find(|row| row.id == "app-error")
            .expect("error hint row");
        assert_eq!(error_row.kind, "hint");
        assert_eq!(error_row.label, "Flathub search is not available.");
        assert_eq!(
            initial_page.blocks.last().unwrap().title,
            "Bread ecosystem (bakery)"
        );

        // Source filter keeps only matching app rows.
        let mut filtered = search.clone();
        filtered.source = "flathub".into();
        let filtered_page = getapps_from(&filtered, &optional, false, false, Vec::new());
        let results = &filtered_page.blocks[3].rows;
        assert_eq!(results.len(), 1);
        assert_eq!(results[0].id, "install:flathub:org.mozilla.firefox");
        forget_disclosure("recommended-apps");
        forget_disclosure("link-packages");
    }

    #[test]
    fn getapps_search_action_ready_tracks_trimmed_typed_text() {
        let blank = getapps_from(&AppSearch::default(), &[], true, false, Vec::new());
        let row = &blank.blocks[0].rows[0];
        assert_eq!(row.tag, "require-input");
        assert!(
            row.enabled,
            "row stays enabled so the spec binding can gate live"
        );
        assert!(!require_input_ready(&row.tag, ""));
        assert!(!require_input_ready(&row.tag, "   "));
        assert!(require_input_ready(&row.tag, "fire"));
        assert!(require_input_ready(&row.tag, "firefox"));
        assert!(!require_input_ready(&row.tag, ""));
    }

    // Keybinds.svelte + KeyboardLayout.svelte + InputMethod.svelte (via
    // KeyboardHub's stacked tabs): layout group, Find a shortcut, Defaults
    // or Layout, bind groups with chips/Options/Remove/Add bind, then the
    // fcitx5 and Packages groups.
    #[test]
    fn keyboard_page_matches_the_svelte_shortcuts_and_input_method_inventory() {
        let root = json!({
            "default_mods": ["SUPER"],
            "bindings": [
                {"label": "Open breadbug", "action": "exec", "command": "breadbug", "key": "B", "mods": ["SUPER", "SHIFT"]},
                {"label": "Open breadhelp", "action": "exec", "command": "breadhelp", "key": "slash"}
            ]
        });
        let blocks = crate::shortcuts::blocks_from(&root, "", "", &|_| false);
        let titles: Vec<&str> = blocks.iter().map(|block| block.title.as_str()).collect();
        assert_eq!(titles, vec!["Find a shortcut", "Defaults", "Shortcuts"]);
        let find = &blocks[0].rows;
        assert_eq!(find.len(), 2);
        assert_eq!(find[0].kind, "input");
        assert_eq!(find[0].id, "shortcut-search");
        assert_eq!(find[0].label, "Search shortcuts");
        assert_eq!(find[0].placeholder, "Action or key combination");
        assert_eq!(find[0].tag, "textfield");
        assert_eq!(find[0].amount, 237.0);
        assert_eq!(find[1].kind, "choice");
        assert_eq!(find[1].id, "shortcut-category");
        assert_eq!(find[1].label, "Group");
        assert_eq!(
            find[1].options,
            ["All shortcuts", "Applications", "Windows", "Media"]
        );
        let defaults = &blocks[1].rows;
        assert_eq!(defaults.len(), 1);
        assert_eq!(defaults[0].id, "shortcut-default");
        assert_eq!(defaults[0].label, "Main modifier key");
        assert_eq!(
            defaults[0].hint,
            "Used by every shortcut that doesn't name its own."
        );
        assert_eq!(
            defaults[0].options,
            ["Super", "Alt", "Ctrl", "Super + Shift"]
        );
        let bindings = &blocks[2].rows;
        assert_eq!(bindings[0].kind, "shortcut-key");
        assert_eq!(bindings[0].label, "Open breadbug");
        assert_eq!(bindings[0].options, ["Super", "Shift", "B"]);
        assert_eq!(bindings[0].action, "Remove");
        assert_eq!(bindings[0].tag, "confirm-explicit");
        assert_eq!(bindings[1].kind, "shortcut-options");
        assert_eq!(bindings[1].label, "Options");
        assert_eq!(bindings[2].kind, "shortcut-key");
        assert_eq!(bindings[2].label, "Open breadhelp");
        assert_eq!(bindings[2].options, ["Super", "/"]);
        assert_eq!(bindings[3].label, "Options");
        assert_eq!(bindings[4].kind, "leftbutton");
        assert_eq!(bindings[4].label, "Add a shortcut");
        assert_eq!(bindings[4].action, "Add a shortcut");

        // Query and group filters hide non-matching binds and show the
        // svelte empty line inside the group.
        let filtered = crate::shortcuts::blocks_from(&root, "breadbug", "", &|_| false);
        let bindings = &filtered[2].rows;
        assert_eq!(
            bindings
                .iter()
                .filter(|row| row.kind == "shortcut-key")
                .count(),
            1
        );
        assert_eq!(bindings[0].label, "Open breadbug");

        let media = crate::shortcuts::blocks_from(&root, "", "Media", &|_| false);
        let bindings = &media[2].rows;
        assert!(bindings
            .iter()
            .any(|row| row.kind == "hint" && row.label == "No matching shortcuts."));
        assert!(bindings
            .iter()
            .any(|row| row.kind == "leftbutton" && row.label == "Add a shortcut"));

        // Options disclosure adds the editing rows under the option summary.
        let opened = crate::shortcuts::blocks_from(&root, "", "", &|_| true);
        let bindings = &opened[2].rows;
        assert!(bindings.iter().any(|row| row.label == "Modifiers"));
        assert!(bindings.iter().any(|row| row.label == "Action"));
        assert!(bindings.iter().any(|row| row.label == "Action and options"));

        // Multi-layout schema: Layout, Media and function keys, In every
        // layout, each Layout: name, then Add layout last.
        let multi = json!({
            "active_layout": "us",
            "default_mods": ["SUPER"],
            "globals": [{"label": "Mute", "action": "exec", "command": "wpctl set-mute @DEFAULT_AUDIO_SINK@ 1", "key": "XF86AudioMute"}],
            "common": [{"label": "Terminal", "action": "exec", "command": "kitty", "key": "T"}],
            "layouts": {"us": [{"label": "Browser", "action": "exec", "command": "zen-browser", "key": "B"}]}
        });
        let multi_blocks = crate::shortcuts::blocks_from(&multi, "", "", &|_| false);
        let titles: Vec<&str> = multi_blocks
            .iter()
            .map(|block| block.title.as_str())
            .collect();
        assert_eq!(
            titles,
            vec![
                "Find a shortcut",
                "Layout",
                "Media and function keys",
                "In every layout",
                "Layout: us",
                "Add layout"
            ]
        );
        assert_eq!(multi_blocks[1].rows[0].id, "shortcut-active");
        assert_eq!(multi_blocks[1].rows[0].label, "Active layout");
        let remove_layout = &multi_blocks[4].rows[0];
        assert_eq!(remove_layout.kind, "dangerbutton");
        assert_eq!(remove_layout.label, "Remove layout");
        assert_eq!(remove_layout.action, "Remove layout");
        assert_eq!(remove_layout.tag, "confirm-explicit");
        let add_layout = &multi_blocks[5].rows[0];
        assert_eq!(add_layout.kind, "inline-input");
        assert_eq!(add_layout.placeholder, "new layout name");
        assert_eq!(add_layout.action, "Add layout");

        let status = crate::ime::Status {
            enabled: true,
            running: false,
            installed: true,
        };
        let ime = ime_blocks(&status, &[("fcitx5-im", true), ("fcitx5-gtk", false)]);
        let page = keyboard_from("us", blocks, ime);
        let titles: Vec<&str> = page
            .blocks
            .iter()
            .map(|block| block.title.as_str())
            .collect();
        assert_eq!(
            titles,
            vec![
                "Keyboard layout",
                "Find a shortcut",
                "Defaults",
                "Shortcuts",
                "fcitx5",
                "Packages"
            ]
        );
        let layout = &page.blocks[0].rows[0];
        assert_eq!(layout.kind, "choice");
        assert_eq!(layout.id, "layout");
        assert_eq!(layout.label, "Keyboard layout");
        assert!(layout.options.contains(&"English (US)".to_string()));
        assert_eq!(layout.selected, 0);
        assert_eq!(
            page.blocks[4].hint,
            "Starts fcitx5. Running apps need a logout."
        );
        assert_eq!(
            page.blocks[4].rows[0].label,
            "Enable fcitx5 for this session"
        );
        assert_eq!(page.blocks[4].rows[0].hint, "fcitx5 is not running.");
        assert_eq!(page.blocks[4].rows[1].kind, "leftbutton");
        assert_eq!(page.blocks[4].rows[1].label, "Open fcitx5 config");
        assert_eq!(page.blocks[4].rows[1].action, "Open fcitx5 config");
        assert_eq!(
            page.blocks[5].hint,
            "fcitx5-im (group) plus GTK/Qt modules and a CJK table (fcitx5-chinese-addons)."
        );
        assert_eq!(page.blocks[5].rows[0].label, "fcitx5-im");
        assert_eq!(page.blocks[5].rows[0].tag, "");
        assert_eq!(page.blocks[5].rows[1].label, "fcitx5-gtk (missing)");
        assert_eq!(page.blocks[5].rows[1].tag, "missing");
        assert_eq!(page.blocks[5].rows[2].kind, "leftbutton");
        assert_eq!(page.blocks[5].rows[2].label, "Install missing");
        assert_eq!(page.blocks[5].rows[2].action, "Install missing");
        assert!(page.blocks[5].rows[2].primary);
    }
}

#[cfg(test)]
mod link_tests {
    use std::collections::HashSet;

    fn page_ids() -> HashSet<String> {
        let src = include_str!("pagedata.rs");
        let mut ids = HashSet::new();
        let mut inside = false;
        for line in src.lines() {
            if line.starts_with("fn load_any(id: &str)") {
                inside = true;
                continue;
            }
            if inside && line == "}" {
                break;
            }
            if !inside {
                continue;
            }
            let trimmed = line.trim();
            if let Some(rest) = trimmed.strip_prefix('\"') {
                if let Some(end) = rest.find("\" =>") {
                    ids.insert(rest[..end].to_string());
                }
            }
        }
        ids
    }

    #[test]
    fn every_open_link_names_a_real_page() {
        let ids = page_ids();
        let full = include_str!("pagedata.rs");
        let src = &full[..full.find("\nmod link_tests").unwrap_or(full.len())];
        let mut linked = Vec::new();
        for part in src.split("open:").skip(1) {
            let end = part
                .find(|c: char| !c.is_ascii_alphanumeric() && c != '-')
                .unwrap_or(0);
            if end == 0 {
                continue;
            }
            linked.push(&part[..end]);
        }
        for target in &linked {
            // Home, Appearance and About are custom pages built in main.rs.
            assert!(
                ids.contains(*target) || matches!(*target, "home" | "appearance" | "about"),
                "open:{target} has no page"
            );
        }
        // power-menu is a registry-only view in the shipping app, with no
        // link to it from anywhere, so it is not required here either.
        // nightlight is the second Displays tab in the shipping app, so
        // Slint keeps it as a standalone page reachable from settings search
        // rather than a link row on the Displays page.
        // KeyboardHub embeds InputMethod inline and GetAppsHub embeds
        // Packages inline, matching Svelte; ime, packages and aur stay real
        // pages reachable from settings search, without an open: row here.
        for id in ["ime", "packages", "aur"] {
            assert!(ids.contains(id), "{id} is not a page");
        }
        assert!(linked.contains(&"bread"), "no link reaches bread");
        assert!(ids.contains("nightlight"), "nightlight is not a page");
    }
}

#[cfg(test)]
mod connect_parity_tests {
    use super::*;
    use crate::bluetooth::{Device as BtDevice, Kind, State as BtState};
    use crate::network::{Advanced, Info, Place, SavedNetwork, Service, Vpn, Wifi};

    fn wifi(ssid: &str, signal: i32, secured: bool, active: bool, known: bool) -> Wifi {
        Wifi {
            ssid: ssid.to_string(),
            signal,
            secured,
            active,
            known,
        }
    }

    fn place(
        name: &str,
        networks: &[&str],
        detect: &[&str],
        include_all: bool,
        tailscale: bool,
    ) -> Place {
        Place {
            name: name.to_string(),
            networks: networks.iter().map(|value| value.to_string()).collect(),
            detect: detect.iter().map(|value| value.to_string()).collect(),
            include_all,
            tailscale,
            ..Place::default()
        }
    }

    fn saved(ssid: &str, hidden: bool) -> SavedNetwork {
        SavedNetwork {
            ssid: ssid.to_string(),
            hidden,
            has_password: false,
        }
    }

    fn network_data() -> NetworkData {
        NetworkData {
            info: Info {
                radio: true,
                ethernet: Some("eno1: connected".into()),
                ssid: Some("NCC".into()),
            },
            places: vec![
                place("Away", &["Totally NCC"], &[], true, false),
                place(
                    "Home",
                    &["Totally NCC", "NetComm 4887_5G", "NetComm 4887"],
                    &["NetComm 4887", "NetComm 4887_5G"],
                    false,
                    false,
                ),
                place("School", &["NCC"], &["NCC"], false, false),
                place("work", &[], &[], false, false),
            ],
            current_place: Some("School".into()),
            saved: vec![saved("NCC", false), saved("Totally NCC", true)],
            vpns: Ok(vec![Vpn {
                name: "wg0".into(),
                kind: "wireguard".into(),
                active: true,
                autoconnect: true,
            }]),
            advanced: Advanced {
                default_profile: "Away".into(),
                dns: "1.1.1.1".into(),
                exit_node: "Home Exit".into(),
                connectivity_url: "http://connectivitycheck.gstatic.com/generate_204".into(),
                ping_host: "1.1.1.1".into(),
                connect_wait: 8,
                watch_interval: 12,
            },
            service: Service {
                active: true,
                enabled: true,
            },
        }
    }

    fn network_view(scans: Vec<Wifi>) -> NetworkView {
        NetworkView {
            scans: Some(scans),
            ..NetworkView::default()
        }
    }

    fn block<'a>(page: &'a Page, title: &str) -> &'a Block {
        page.blocks
            .iter()
            .find(|block| block.title == title || block.kind == title)
            .unwrap_or_else(|| {
                panic!(
                    "missing block {title} in {:?}",
                    page.blocks
                        .iter()
                        .map(|b| (&b.kind, &b.title))
                        .collect::<Vec<_>>()
                )
            })
    }

    #[test]
    fn network_page_inventory_and_copy_match_svelte() {
        let data = network_data();
        let page = network_page_from(
            data,
            network_view(vec![
                wifi("NCC", 70, true, true, true),
                wifi("Cafe", 55, false, false, false),
                wifi("NetComm 4887_5G", 54, true, false, true),
            ]),
        );
        assert_eq!(page.id, "network");
        assert_eq!(page.crumb, "Connect");
        assert_eq!(page.title, "Wi-Fi & network");
        assert_eq!(
            page.lede,
            "Connected networks, places that switch settings for you, and VPN."
        );
        assert_eq!(
            page.blocks
                .iter()
                .map(|block| block.title.as_str())
                .collect::<Vec<_>>(),
            vec![
                "NCC",
                "Nearby networks",
                "Places",
                "VPN",
                "Advanced network settings"
            ]
        );

        let hero_block = &page.blocks[0];
        assert_eq!(hero_block.kind, "hero");
        assert_eq!(hero_block.icon, crate::icons::commands("wifi"));
        assert_eq!(hero_block.title, "NCC");
        assert_eq!(
            hero_block.hint,
            "Connected · good signal · secured · School"
        );
        assert_eq!(hero_block.tag, "toggle");
        assert!(hero_block.on);

        let places = block(&page, "Places");
        assert_eq!(
            places.hint,
            "A place is a set of networks and rules. BOS picks the right one when it sees a familiar network nearby."
        );
        let chips = &places.rows[0];
        assert_eq!(chips.kind, "chips");
        assert_eq!(chips.options, vec!["Away", "Home", "School", "Add a place"]);
        assert_eq!(
            chips.chip_icons,
            vec![
                crate::icons::commands("globe").to_string(),
                crate::icons::commands("home").to_string(),
                crate::icons::commands("map-pin").to_string(),
                crate::icons::commands("plus").to_string(),
            ]
        );
        assert_eq!(chips.selected, 2);

        let away = places
            .rows
            .iter()
            .find(|row| row.id == "place:Away")
            .unwrap();
        assert_eq!(away.kind, "place");
        assert_eq!(away.hint, "Join Totally NCC, or any other saved network.");
        assert_eq!(away.badges, vec!["Fallback"]);
        assert_eq!(away.action, "Edit");
        let home = places
            .rows
            .iter()
            .find(|row| row.id == "place:Home")
            .unwrap();
        assert_eq!(
            home.hint,
            "Join Totally NCC, NetComm 4887_5G or NetComm 4887. Recognised when NetComm 4887 or NetComm 4887_5G is nearby."
        );
        assert!(home.badges.is_empty());
        let school = places
            .rows
            .iter()
            .find(|row| row.id == "place:School")
            .unwrap();
        assert_eq!(school.hint, "Join NCC. Recognised when NCC is nearby.");
        assert_eq!(school.badges, vec!["In use"]);
        assert!(
            !places.rows.iter().any(|row| row.id == "place:work"),
            "leftover place rows are not shown above the notice"
        );
        let warn = places
            .rows
            .iter()
            .find(|row| row.id == "places-tidy")
            .unwrap();
        assert_eq!(warn.kind, "warnbox");
        assert_eq!(
            warn.label,
            "You also have empty work place left over from an older version."
        );
        assert_eq!(warn.action, "Tidy up");
        assert_eq!(warn.icon, crate::icons::commands("info"));

        let nearby = block(&page, "Nearby networks");
        let password_free: Vec<_> = nearby
            .rows
            .iter()
            .filter(|row| row.kind == "line" && row.id.starts_with("wifi:"))
            .collect();
        assert_eq!(password_free.len(), 2);
        assert_eq!(password_free[0].label, "Cafe");
        assert_eq!(password_free[0].id, "wifi:Cafe");
        assert_eq!(password_free[0].hint, "Open");
        assert_eq!(password_free[0].action, "Connect");
        assert_eq!(password_free[0].tag, "signal");
        assert_eq!(password_free[0].amount, 55.0);
        assert!(
            password_free[0].icon.is_empty(),
            "open networks have no lock glyph"
        );
        assert_eq!(password_free[1].label, "NetComm 4887_5G");
        assert_eq!(password_free[1].hint, "Saved · Secured");
        assert_eq!(password_free[1].icon, crate::icons::commands("lock"));
        assert!(
            !nearby.rows.iter().any(|row| row.id == "wifi:NCC"),
            "the connected SSID stays out of Nearby"
        );
        let scan = nearby.rows.iter().find(|row| row.id == "scan").unwrap();
        assert_eq!(scan.kind, "leftbutton");
        assert_eq!(scan.action, "Scan again");
        assert!(scan.enabled);
        let disclosure = nearby
            .rows
            .iter()
            .find(|row| row.id == "saved-networks")
            .unwrap();
        assert_eq!(disclosure.kind, "disclosure");
        assert_eq!(disclosure.label, "Saved networks (2)");

        let vpn = block(&page, "VPN");
        let wg = vpn.rows.iter().find(|row| row.id == "vpn:wg0").unwrap();
        assert_eq!(wg.kind, "item");
        assert_eq!(wg.icon, crate::icons::commands("shield-check"));
        assert_eq!(wg.label, "wg0");
        assert_eq!(wg.hint, "WireGuard · connected · connects by itself");
        assert_eq!(wg.tag, "toggle");
        assert!(wg.checked);
        let add_vpn = vpn.rows.iter().find(|row| row.id == "add-vpn").unwrap();
        assert_eq!(add_vpn.kind, "leftbutton");
        assert_eq!(add_vpn.action, "Add VPN");
        assert_eq!(add_vpn.icon, crate::icons::commands("plus"));

        let advanced = block(&page, "Advanced network settings");
        assert_eq!(advanced.rows.len(), 1);
        assert_eq!(advanced.rows[0].kind, "disclosure");
        assert_eq!(
            advanced.rows[0].label,
            "DNS, Tailscale and connection checks"
        );
    }

    #[test]
    fn network_hero_composition_covers_wired_wifi_place_and_loading() {
        // Wired with Wi-Fi on: the shipping view never puts the place name
        // on the wired sublabel.
        let mut data = network_data();
        data.info = Info {
            radio: true,
            ethernet: Some("eno1: connected".into()),
            ssid: None,
        };
        data.current_place = Some("School".into());
        let page = network_page_from(data, network_view(Vec::new()));
        let hero_block = &page.blocks[0];
        assert_eq!(hero_block.icon, crate::icons::commands("cable"));
        assert_eq!(hero_block.title, "Wired connection");
        assert_eq!(hero_block.hint, "Connected by cable · Wi-Fi is on");

        // Wired with Wi-Fi off.
        let mut data = network_data();
        data.info = Info {
            radio: false,
            ethernet: Some("eno1: connected".into()),
            ssid: None,
        };
        data.current_place = Some("School".into());
        let page = network_page_from(
            data,
            NetworkView {
                scans: None,
                ..NetworkView::default()
            },
        );
        assert_eq!(page.blocks[0].title, "Wired connection");
        assert_eq!(page.blocks[0].hint, "Connected by cable");

        // Virtual or disconnected ethernet is not a wired connection.
        for ethernet in [
            "docker0: connected",
            "eno1: disconnected",
            "veth9: connected",
        ] {
            let mut data = network_data();
            data.info = Info {
                radio: false,
                ethernet: Some(ethernet.into()),
                ssid: None,
            };
            let page = network_page_from(
                data,
                NetworkView {
                    scans: None,
                    ..NetworkView::default()
                },
            );
            assert_eq!(page.blocks[0].title, "Not connected", "{ethernet}");
            assert_eq!(page.blocks[0].hint, "Wi-Fi is off.", "{ethernet}");
            assert_eq!(page.blocks[0].icon, crate::icons::commands("wifi-off"));
        }

        // Wi-Fi connected from the scan list when connectedSsid is absent.
        let mut data = network_data();
        data.info = Info {
            radio: true,
            ethernet: Some("eno1: connected".into()),
            ssid: None,
        };
        data.current_place = Some("School".into());
        let scans = vec![wifi("NCC", 80, true, true, true)];
        let page = network_page_from(data, network_view(scans));
        assert_eq!(page.blocks[0].icon, crate::icons::commands("wifi"));
        assert_eq!(page.blocks[0].title, "NCC");
        assert_eq!(
            page.blocks[0].hint,
            "Connected · strong signal · secured · School"
        );

        // Open network wording, no place suffix when none is current.
        let mut data = network_data();
        data.info.ssid = None;
        data.current_place = None;
        let page = network_page_from(
            data,
            network_view(vec![wifi("Cafe", 30, false, true, false)]),
        );
        assert_eq!(
            page.blocks[0].hint,
            "Connected · weak signal · open network"
        );

        // Initial wait before the first scan returns.
        let mut data = network_data();
        data.info = Info {
            radio: true,
            ethernet: None,
            ssid: None,
        };
        let page = network_page_from(
            data,
            NetworkView {
                scans: None,
                ..NetworkView::default()
            },
        );
        assert_eq!(page.blocks[0].icon, crate::icons::commands("wifi-off"));
        assert_eq!(page.blocks[0].title, "Checking…");
        assert_eq!(page.blocks[0].hint, "Looking at your connections.");
        let nearby = block(&page, "Nearby networks");
        assert_eq!(nearby.rows[0].kind, "hint");
        assert_eq!(nearby.rows[0].label, "Looking for networks…");

        // Radio enabled, scan returned no other networks.
        let mut data = network_data();
        data.info = Info {
            radio: true,
            ethernet: None,
            ssid: Some("NCC".into()),
        };
        let page = network_page_from(data, network_view(vec![wifi("NCC", 70, true, true, true)]));
        let nearby = block(&page, "Nearby networks");
        assert_eq!(nearby.rows[0].label, "No other networks found.");
    }

    #[test]
    fn nearby_rows_empty_states_and_password_prompt_match_svelte() {
        let mut data = network_data();
        data.info.ssid = None;
        data.current_place = None;
        data.places.clear();
        let page = network_page_from(
            data,
            network_view(vec![
                wifi("Bakery", 79, false, false, false),
                wifi("Cafe", 55, false, false, false),
                wifi("House", 24, true, false, true),
            ]),
        );
        let nearby = block(&page, "Nearby networks");
        let rows: Vec<_> = nearby
            .rows
            .iter()
            .filter(|row| row.id.starts_with("wifi:"))
            .collect();
        assert_eq!(rows[0].label, "Bakery");
        assert_eq!(rows[0].hint, "Open");
        assert_eq!(rows[2].label, "House");
        assert_eq!(rows[2].hint, "Saved · Secured");

        // Radio off replaces the list with the shipping empty line.
        let mut data = network_data();
        data.info.radio = false;
        data.info.ssid = None;
        data.current_place = None;
        data.places.clear();
        let page = network_page_from(
            data,
            NetworkView {
                scans: None,
                ..NetworkView::default()
            },
        );
        let nearby = block(&page, "Nearby networks");
        assert_eq!(nearby.rows[0].label, "Turn on Wi-Fi to see networks.");
        let scan = nearby.rows.iter().find(|row| row.id == "scan").unwrap();
        assert_eq!(scan.kind, "leftbutton");
        assert!(!scan.enabled);

        // Password prompt follows its network row.
        let mut data = network_data();
        data.info.ssid = None;
        data.current_place = None;
        data.places.clear();
        let page = network_page_from(
            data,
            NetworkView {
                scans: Some(vec![
                    wifi("Bakery", 79, false, false, false),
                    wifi("Cafe", 55, true, false, false),
                ]),
                pending: Some("Cafe".into()),
                ..NetworkView::default()
            },
        );
        let nearby = block(&page, "Nearby networks");
        let cafe = nearby
            .rows
            .iter()
            .position(|row| row.id == "wifi:Cafe")
            .unwrap();
        assert_eq!(nearby.rows[cafe + 1].kind, "input");
        assert_eq!(nearby.rows[cafe + 1].id, "password");
        assert_eq!(nearby.rows[cafe + 1].label, "Password for Cafe");
        assert_eq!(nearby.rows[cafe + 1].action, "Join");

        // Scanning state title and button copy from Network.svelte.
        let mut data = network_data();
        data.info.ssid = None;
        data.current_place = None;
        data.places.clear();
        let page = network_page_from(
            data,
            NetworkView {
                scans: Some(Vec::new()),
                scanning: true,
                ..NetworkView::default()
            },
        );
        let nearby = block(&page, "Nearby networks · scanning…");
        let scan = nearby.rows.iter().find(|row| row.id == "scan").unwrap();
        assert_eq!(scan.action, "Scanning…");
        assert!(!scan.enabled);
    }

    #[test]
    fn saved_networks_disclosure_search_and_rows_match_svelte() {
        let mut data = network_data();
        data.saved = (0..14)
            .map(|index| saved(&format!("Network {:02}", index), index == 3))
            .collect();
        let page = network_page_from(
            data.clone(),
            network_view(vec![wifi("NCC", 70, true, true, true)]),
        );
        let nearby = block(&page, "Nearby networks");
        let disclosure = nearby
            .rows
            .iter()
            .find(|row| row.id == "saved-networks")
            .unwrap();
        assert_eq!(disclosure.label, "Saved networks (14)");
        assert!(
            !nearby.rows.iter().any(|row| row.id.starts_with("saved:")),
            "saved rows stay closed until the disclosure opens"
        );

        let mut view = network_view(vec![wifi("NCC", 70, true, true, true)]);
        view.saved_open = true;
        let page = network_page_from(data.clone(), view);
        let nearby = block(&page, "Nearby networks");
        let search = nearby
            .rows
            .iter()
            .find(|row| row.id == "saved-query")
            .unwrap();
        assert_eq!(search.kind, "input");
        assert_eq!(search.label, "Search 14 saved networks");
        let network_rows: Vec<_> = nearby
            .rows
            .iter()
            .filter(|row| row.id.starts_with("saved:"))
            .collect();
        assert_eq!(network_rows.len(), 14);
        let hidden = network_rows
            .iter()
            .find(|row| row.id == "saved:Network 03")
            .unwrap();
        assert_eq!(hidden.hint, "Hidden network");
        assert_eq!(hidden.action, "Edit");
        assert_eq!(hidden.value, "Forget");
        let plain = network_rows
            .iter()
            .find(|row| row.id == "saved:Network 00")
            .unwrap();
        assert!(
            plain.hint.is_empty(),
            "no Saved/password suffix on plain rows"
        );
        let add = nearby
            .rows
            .iter()
            .find(|row| row.id == "add-network")
            .unwrap();
        assert_eq!(add.kind, "leftbutton");
        assert_eq!(add.action, "Add a network");
        assert_eq!(add.icon, crate::icons::commands("plus"));

        let mut view = network_view(vec![wifi("NCC", 70, true, true, true)]);
        view.saved_open = true;
        view.saved_query = "03".into();
        let page = network_page_from(data.clone(), view);
        let nearby = block(&page, "Nearby networks");
        let filtered: Vec<_> = nearby
            .rows
            .iter()
            .filter(|row| row.id.starts_with("saved:"))
            .map(|row| row.label.as_str())
            .collect();
        assert_eq!(filtered, vec!["Network 03"]);

        // Short lists hide the search box and keep all rows.
        data.saved = vec![saved("Home", false), saved("Cafe", true)];
        let mut view = network_view(vec![wifi("NCC", 70, true, true, true)]);
        view.saved_open = true;
        let page = network_page_from(data, view);
        let nearby = block(&page, "Nearby networks");
        assert!(!nearby.rows.iter().any(|row| row.id == "saved-query"));
        assert_eq!(
            nearby
                .rows
                .iter()
                .filter(|row| row.id.starts_with("saved:"))
                .count(),
            2
        );
    }

    #[test]
    fn nearby_rows_from_a_parsed_scan_fixture_sort_and_wording_match_svelte() {
        let known: std::collections::HashSet<String> = ["Cafe".to_string()].into_iter().collect();
        let scans = crate::network::parse_wifi(
            "*:44:WPA2:TCA\n :55::OpenNet\n :54:WPA2:Cafe\n :79:WPA2:Strong\n",
            &known,
        );
        let mut data = network_data();
        data.info.ssid = None;
        data.current_place = None;
        data.places.clear();
        let page = network_page_from(data, network_view(scans));
        // NetworkManager's active SSID becomes the hero, and stays out of Nearby.
        assert_eq!(page.blocks[0].title, "TCA");
        let nearby = block(&page, "Nearby networks");
        let rows: Vec<&Row> = nearby
            .rows
            .iter()
            .filter(|row| row.id.starts_with("wifi:"))
            .collect();
        assert_eq!(
            rows.iter()
                .map(|row| row.label.as_str())
                .collect::<Vec<_>>(),
            vec!["Strong", "OpenNet", "Cafe"]
        );
        assert_eq!(rows[0].hint, "Secured");
        assert_eq!(rows[1].hint, "Open");
        assert_eq!(rows[2].hint, "Saved · Secured");
        // Signal thresholds still drive the bar amount and hero wording.
        assert_eq!(rows[0].amount, 79.0);
        assert_eq!(rows[1].amount, 55.0);
        assert_eq!(rows[2].amount, 54.0);
        assert_eq!(rows[1].icon, "", "open networks do not draw the lock glyph");
        assert_eq!(rows[0].icon, crate::icons::commands("lock"));
    }

    #[test]
    fn vpn_error_empty_and_advanced_inventory_match_svelte() {
        let mut data = network_data();
        data.vpns = Err("Could not create NMClient object".into());
        let page = network_page_from(
            data.clone(),
            network_view(vec![wifi("NCC", 70, true, true, true)]),
        );
        let vpn = block(&page, "VPN");
        assert_eq!(vpn.rows[0].kind, "hint");
        assert_eq!(
            vpn.rows[0].label,
            "Couldn't list VPN connections: Could not create NMClient object"
        );

        data.vpns = Ok(Vec::new());
        let page = network_page_from(
            data.clone(),
            network_view(vec![wifi("NCC", 70, true, true, true)]),
        );
        let vpn = block(&page, "VPN");
        assert_eq!(
            vpn.rows[0].label,
            "No VPN yet. Add a WireGuard (.conf) or OpenVPN (.ovpn) file from your provider. Tailscale is set per place, above."
        );

        let mut view = network_view(vec![wifi("NCC", 70, true, true, true)]);
        view.advanced_open = true;
        data.advanced = Advanced {
            default_profile: "Home".into(),
            dns: "1.0.0.1".into(),
            exit_node: "Office".into(),
            connectivity_url: "http://check.test".into(),
            ping_host: "9.9.9.9".into(),
            connect_wait: 12,
            watch_interval: 60,
        };
        let page = network_page_from(data, view);
        let advanced = block(&page, "Advanced network settings");
        let ids: Vec<&str> = advanced.rows.iter().map(|row| row.id.as_str()).collect();
        assert_eq!(
            ids,
            vec![
                "network-advanced",
                "dns-preset",
                "adv-dns",
                "adv-exit-node",
                "adv-connectivity",
                "adv-ping",
                "wait-preset",
                "watch-preset",
                "svc-toggle",
                "svc-restart",
                "advanced-editor",
            ]
        );
        let dns = &advanced.rows[1];
        assert_eq!(dns.kind, "seg");
        assert_eq!(dns.label, "DNS");
        assert_eq!(
            dns.hint,
            "Which servers look up website names on every network."
        );
        assert_eq!(
            dns.options,
            vec!["Automatic", "Cloudflare", "Quad9", "Google", "Custom"]
        );
        assert_eq!(dns.selected, 4);
        assert_eq!(advanced.rows[2].label, "DNS servers");
        assert_eq!(
            advanced.rows[3].hint,
            "Used by places that send traffic through Tailscale, unless the place names its own."
        );
        assert_eq!(
            advanced.rows[4].hint,
            "An address that answers when the internet works, used to spot hotel and school sign-in pages."
        );
        let wait = &advanced.rows[6];
        assert_eq!(wait.label, "Give up joining a network after");
        assert!(wait.options.contains(&"12 seconds".to_string()));
        assert_eq!(wait.options[wait.selected as usize], "12 seconds");
        let watch = &advanced.rows[7];
        assert_eq!(watch.label, "Check the connection every");
        assert_eq!(watch.options[watch.selected as usize], "1 minute");
        let service = &advanced.rows[8];
        assert_eq!(service.label, "Automatic network switching");
        assert_eq!(service.hint, "Running · starts at login · breadcrumbs");
        assert_eq!(service.action, "Stop");
        assert_eq!(service.value, "Logs");
        assert_eq!(advanced.rows[9].action, "Restart");
        assert_eq!(advanced.rows[10].label, "More connection settings");
        assert_eq!(
            advanced.rows[10].hint,
            "IP addresses, proxies, wired and mobile connections."
        );
    }

    fn bt_device(
        address: &str,
        name: &str,
        connected: bool,
        battery: Option<u32>,
        icon: &str,
    ) -> BtDevice {
        BtDevice {
            address: address.to_string(),
            name: name.to_string(),
            connected,
            battery,
            paired: true,
            icon: icon.to_string(),
            named: true,
        }
    }

    fn bt_list() -> Vec<BtDevice> {
        vec![
            bt_device(
                "AC:80:0A:C9:E6:01",
                "WH-1000XM4",
                true,
                Some(80),
                "audio-headset",
            ),
            bt_device(
                "AA:BB:CC:DD:EE:FF",
                "DualSense",
                false,
                None,
                "input-gaming",
            ),
            bt_device("11:22:33:44:55:66", "DualSense", true, None, "input-gaming"),
            bt_device(
                "22:33:44:55:66:77",
                "Old Speaker",
                false,
                Some(35),
                "audio-card",
            ),
        ]
    }

    #[test]
    fn bluetooth_header_and_state_copy_match_svelte() {
        let devices = bt_list();
        let page = bluetooth_page_from(
            &BtState::Ready { powered: true },
            &devices,
            &BluetoothView::default(),
        );
        assert_eq!(page.id, "bluetooth");
        assert_eq!(page.crumb, "Connect");
        assert_eq!(page.title, "Bluetooth");
        assert_eq!(
            page.lede,
            "Your devices, with battery where they report it."
        );
        let hero_block = &page.blocks[0];
        assert_eq!(hero_block.kind, "hero");
        assert_eq!(hero_block.icon, crate::icons::commands("bluetooth"));
        assert_eq!(hero_block.title, "Bluetooth is on");
        assert_eq!(hero_block.hint, "2 connected · 4 paired");
        assert_eq!(hero_block.action, "Add device");
        assert_eq!(hero_block.action_icon, crate::icons::commands("plus"));
        assert!(hero_block.primary);
        assert_eq!(hero_block.tag, "toggle");
        assert!(hero_block.on);
        assert!(page.blocks.iter().any(|block| block.kind == "devgrid"));

        let off = bluetooth_page_from(
            &BtState::Ready { powered: false },
            &devices,
            &BluetoothView::default(),
        );
        assert_eq!(off.blocks.len(), 1);
        assert_eq!(off.blocks[0].icon, crate::icons::commands("bt-off"));
        assert_eq!(off.blocks[0].title, "Bluetooth is off");
        assert_eq!(
            off.blocks[0].hint,
            "Turn it on to use your headphones, controllers and other devices."
        );
        assert!(off.blocks[0].action.is_empty());
        assert_eq!(off.blocks[0].tag, "toggle");
        assert!(!off.blocks[0].on);

        let service_off = bluetooth_page_from(&BtState::ServiceOff, &[], &BluetoothView::default());
        assert_eq!(service_off.blocks.len(), 1);
        let empty = &service_off.blocks[0];
        assert_eq!(empty.kind, "empty");
        assert_eq!(empty.icon, crate::icons::commands("bt-off"));
        assert_eq!(empty.title, "The Bluetooth service is off");
        assert_eq!(
            empty.hint,
            "This computer has Bluetooth, but the service that runs it isn't started. Starting it asks for your password."
        );
        assert_eq!(empty.action, "Start Bluetooth");
        assert_eq!(empty.value, "Check again");
        assert!(empty.primary);
        assert!(
            !service_off
                .blocks
                .iter()
                .any(|block| block.title == "Bluetooth service"),
            "the centred EmptyState replaces the old service group"
        );

        let none = bluetooth_page_from(&BtState::NoAdapter, &[], &BluetoothView::default());
        assert_eq!(none.blocks[0].icon, crate::icons::commands("bt-off"));
        assert_eq!(none.blocks[0].title, "No Bluetooth adapter found");
        assert_eq!(
            none.blocks[0].hint,
            "This computer doesn't have Bluetooth, or it is switched off in the firmware settings."
        );
        assert!(none.blocks[0].action.is_empty());

        let empty_ready = bluetooth_page_from(
            &BtState::Ready { powered: true },
            &[],
            &BluetoothView::default(),
        );
        let empty_block = empty_ready
            .blocks
            .iter()
            .find(|block| block.kind == "empty")
            .unwrap();
        assert_eq!(empty_block.icon, crate::icons::commands("bluetooth"));
        assert_eq!(empty_block.title, "No devices yet");
        assert_eq!(
            empty_block.hint,
            "Press Add device and put your device in pairing mode."
        );
    }

    #[test]
    fn bluetooth_device_cards_icons_battery_and_duplicate_names_match_svelte() {
        let devices = bt_list();
        let page = bluetooth_page_from(
            &BtState::Ready { powered: true },
            &devices,
            &BluetoothView::default(),
        );
        let grid = block(&page, "devgrid");
        assert_eq!(grid.rows.len(), 4);
        let rows: HashMap<&str, &Row> =
            grid.rows.iter().map(|row| (row.id.as_str(), row)).collect();
        let audio = rows["bt:AC:80:0A:C9:E6:01"];
        assert_eq!(audio.kind, "dev");
        assert_eq!(audio.label, "WH-1000XM4");
        assert_eq!(audio.hint, "Connected · 80% battery");
        assert_eq!(audio.icon, crate::icons::commands("headphones"));
        assert_eq!(audio.action, "Disconnect");
        assert!(!audio.primary);
        assert_eq!(audio.value, "Forget");
        assert!(audio.checked);

        let controller = rows["bt:AA:BB:CC:DD:EE:FF"];
        assert_eq!(controller.label, "DualSense");
        assert_eq!(controller.hint, "Not connected · …EE:FF");
        assert_eq!(controller.icon, crate::icons::commands("gamepad"));
        assert_eq!(controller.action, "Connect");
        assert!(controller.primary);
        assert!(!controller.checked);
        let connected_controller = rows["bt:11:22:33:44:55:66"];
        assert_eq!(
            connected_controller.hint, "Connected · …55:66",
            "both duplicate names carry the short address"
        );
        assert_eq!(connected_controller.icon, crate::icons::commands("gamepad"));

        let speaker = rows["bt:22:33:44:55:66:77"];
        assert_eq!(speaker.hint, "Not connected · 35% battery");
        assert_eq!(speaker.icon, crate::icons::commands("speaker"));

        let mapping: [(&str, &str); 9] = [
            ("audio-headset", "headphones"),
            ("input-gaming", "gamepad"),
            ("input-mouse", "mouse"),
            ("input-tablet", "mouse"),
            ("input-keyboard", "keyboard"),
            ("phone", "phone"),
            ("audio-card", "speaker"),
            ("computer", "laptop"),
            ("watch", "watch"),
        ];
        for (bluez_icon, command) in mapping {
            let kind: Kind = crate::bluetooth::kind(bluez_icon);
            assert_eq!(kind.icon, command, "{bluez_icon}");
            let device = bt_device("00:11:22:33:44:55", "Thing", false, None, bluez_icon);
            let page = bluetooth_page_from(
                &BtState::Ready { powered: true },
                &[device],
                &BluetoothView::default(),
            );
            let row = &block(&page, "devgrid").rows[0];
            assert_eq!(row.icon, crate::icons::commands(command), "{bluez_icon}");
        }
        let generic = bt_device("00:11:22:33:44:55", "Thing", false, None, "");
        let page = bluetooth_page_from(
            &BtState::Ready { powered: true },
            &[generic],
            &BluetoothView::default(),
        );
        assert_eq!(
            block(&page, "devgrid").rows[0].icon,
            crate::icons::commands("bluetooth")
        );
    }

    #[test]
    fn bluetooth_add_device_sheet_structure_matches_svelte() {
        let mut view = BluetoothView {
            adding: true,
            found: Some(vec![
                bt_device(
                    "AC:80:0A:C9:E6:01",
                    "WH-1000XM4",
                    false,
                    None,
                    "audio-headset",
                ),
                BtDevice {
                    address: "7D:70:3F:22:2D:62".into(),
                    name: "7D-70-3F-22-2D-62".into(),
                    connected: false,
                    battery: None,
                    paired: false,
                    icon: String::new(),
                    named: false,
                },
            ]),
            ..BluetoothView::default()
        };
        let devices = vec![bt_device(
            "11:22:33:44:55:66",
            "DualSense",
            false,
            None,
            "input-gaming",
        )];
        let page = bluetooth_page_from(&BtState::Ready { powered: true }, &devices, &view);
        let add = block(&page, "Add a device");
        assert_eq!(
            add.hint,
            "Put your device in pairing mode. It shows up here."
        );
        let named = add
            .rows
            .iter()
            .find(|row| row.id == "pair:AC:80:0A:C9:E6:01")
            .unwrap();
        assert_eq!(named.kind, "item");
        assert_eq!(named.label, "WH-1000XM4");
        assert_eq!(named.hint, "Headphones");
        assert_eq!(named.icon, crate::icons::commands("headphones"));
        assert_eq!(named.action, "Pair");
        assert!(named.primary);
        let disclosure = add.rows.iter().find(|row| row.id == "bt-unnamed").unwrap();
        assert_eq!(disclosure.kind, "disclosure");
        assert_eq!(disclosure.label, "1 nearby device doesn't share a name");
        assert!(
            !add.rows.iter().any(|row| row.id.starts_with("pair:7D:70")),
            "unnamed devices stay folded"
        );
        let scan = add.rows.iter().find(|row| row.id == "bt-scan").unwrap();
        assert_eq!(scan.kind, "leftbutton");
        assert_eq!(scan.action, "Scan again");
        let done = add.rows.iter().find(|row| row.id == "bt-done").unwrap();
        assert_eq!(done.action, "Done");
        assert!(done.primary);

        disclosure_state()
            .lock()
            .unwrap()
            .insert("bt-unnamed".into(), true);
        let page = bluetooth_page_from(&BtState::Ready { powered: true }, &devices, &view);
        let add = block(&page, "Add a device");
        let hint_index = add
            .rows
            .iter()
            .position(|row| row.id == "bt-unnamed")
            .unwrap()
            + 1;
        assert_eq!(add.rows[hint_index].kind, "hint");
        assert_eq!(
            add.rows[hint_index].label,
            "Usually phones, trackers and beacons. Pair one only if you know which it is."
        );
        let unnamed = add
            .rows
            .iter()
            .find(|row| row.id == "pair:7D:70:3F:22:2D:62")
            .unwrap();
        assert_eq!(unnamed.label, "Unnamed device");
        assert_eq!(unnamed.hint, "7D:70:3F:22:2D:62");
        assert!(unnamed.icon.is_empty());
        assert_eq!(unnamed.action, "Pair");
        assert!(!unnamed.primary, "unnamed Pair is a plain small button");
        disclosure_state()
            .lock()
            .unwrap()
            .insert("bt-unnamed".into(), false);

        view.found = None;
        let page = bluetooth_page_from(&BtState::Ready { powered: true }, &devices, &view);
        assert_eq!(
            block(&page, "Add a device").rows[0].label,
            "Looking for devices…"
        );

        view.found = Some(Vec::new());
        let page = bluetooth_page_from(&BtState::Ready { powered: true }, &devices, &view);
        assert_eq!(
            block(&page, "Add a device").rows[0].label,
            "Nothing found yet. Check the device is in pairing mode, then scan again."
        );

        view.scanning = true;
        view.busy = Some("AC:80:0A:C9:E6:01".into());
        view.found = Some(vec![bt_device(
            "AC:80:0A:C9:E6:01",
            "WH-1000XM4",
            false,
            None,
            "audio-headset",
        )]);
        view.pair_error = "Couldn't pair WH-1000XM4.".into();
        let page = bluetooth_page_from(&BtState::Ready { powered: true }, &devices, &view);
        let add = block(&page, "Add a device");
        let pair = add
            .rows
            .iter()
            .find(|row| row.id == "pair:AC:80:0A:C9:E6:01")
            .unwrap();
        assert_eq!(pair.action, "Pairing…");
        assert!(!pair.enabled);
        let error = add
            .rows
            .iter()
            .find(|row| row.id == "bt-pair-error")
            .unwrap();
        assert_eq!(error.kind, "error");
        assert_eq!(error.label, "Couldn't pair WH-1000XM4.");
        let scan = add.rows.iter().find(|row| row.id == "bt-scan").unwrap();
        assert_eq!(scan.action, "Scanning…");
        assert!(!scan.enabled);
    }

    fn temp_config_dir(name: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "bos-settings-connect-fixture-{}-{name}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn bluetooth_forget_requires_confirmation_before_removal() {
        let page = bluetooth_page_from(
            &BtState::Ready { powered: true },
            &bt_list(),
            &BluetoothView::default(),
        );
        let grid = block(&page, "devgrid");
        let audio = grid
            .rows
            .iter()
            .find(|row| row.id == "bt:AC:80:0A:C9:E6:01")
            .unwrap();
        assert_eq!(audio.value, "Forget");
        assert_eq!(audio.tag, "confirm-explicit");
        assert_eq!(audio.detail, "You'll need to pair it again to use it.");
        assert_eq!(audio.label, "WH-1000XM4");

        // The shipping confirmAction title/message and the Slint confirm
        // pattern are wired in spec.slint: the card's Forget toggles local
        // confirmation, Cancel clears it, and only confirmed emits removal.
        let spec = include_str!("../ui/spec.slint");
        assert!(spec.contains("\"Forget \" + data.label + \"?\""));
        assert!(spec.contains("text: data.detail"));
        assert!(spec.contains("text: \"Cancel\""));
        assert!(spec.contains("root.row-action(\"confirmed\")"));
        assert!(spec.contains("data.tag == \"confirm-explicit\""));

        // action2 must not remove; only confirmed maps to bluetoothctl remove.
        assert!(super::bluetooth_action("bt:AC:80:0A:C9:E6:01", "action2", true).is_ok());
        assert_eq!(
            planned_row("bluetooth", "bt:AC:80:0A:C9:E6:01", true, "action2"),
            None
        );
        assert_eq!(
            planned_row("bluetooth", "bt:AC:80:0A:C9:E6:01", true, "confirmed"),
            Some(Planned {
                program: "bluetoothctl",
                args: vec!["remove".into(), "AC:80:0A:C9:E6:01".into()],
            })
        );
    }

    #[test]
    fn place_editor_done_commits_name_and_validation_keeps_editor_open() {
        let dir = temp_config_dir("place-done");
        let path = dir.join("breadcrumbs.toml");
        std::fs::write(
            &path,
            "[settings]\ndefault_profile = \"Old\"\n[profiles.Old]\nnetworks = []\ndetect_ssids = []\nbootstrap = \"\"\nexit_node = \"\"\ntailscale = false\ninclude_all_known = false\n[profiles.Other]\nnetworks = []\ndetect_ssids = []\nbootstrap = \"\"\nexit_node = \"\"\ntailscale = false\ninclude_all_known = false\n",
        )
        .unwrap();

        // Done commits the typed name and closes the editor.
        let mut editing = Some("Old".to_string());
        commit_place_edit_at(&path, &mut editing, Some("Renamed"), true).unwrap();
        assert_eq!(editing, None);
        let renamed = crate::network::parse_places(&std::fs::read_to_string(&path).unwrap());
        assert!(renamed.iter().any(|place| place.name == "Renamed"));
        assert!(!renamed.iter().any(|place| place.name == "Old"));
        assert!(std::fs::read_to_string(&path)
            .unwrap()
            .contains("default_profile = \"Renamed\""));

        // Blank rename is rejected, leaves the editor open and file intact.
        let before = std::fs::read_to_string(&path).unwrap();
        let mut editing = Some("Renamed".to_string());
        let error = commit_place_edit_at(&path, &mut editing, Some("   "), true).unwrap_err();
        assert_eq!(error, "Every place needs a name.");
        assert_eq!(editing.as_deref(), Some("Renamed"));
        assert_eq!(std::fs::read_to_string(&path).unwrap(), before);

        // Duplicate rename is rejected, keeps editor open and file intact.
        let error = commit_place_edit_at(&path, &mut editing, Some("Other"), true).unwrap_err();
        assert_eq!(error, "There is already a place called Other.");
        assert_eq!(editing.as_deref(), Some("Renamed"));
        assert_eq!(std::fs::read_to_string(&path).unwrap(), before);

        // Enter/blur commit (close = false) updates the name and keeps editor open.
        let mut editing = Some("Renamed".to_string());
        commit_place_edit_at(&path, &mut editing, Some("FocusNew"), false).unwrap();
        assert_eq!(editing.as_deref(), Some("FocusNew"));
        assert!(
            crate::network::parse_places(&std::fs::read_to_string(&path).unwrap())
                .iter()
                .any(|place| place.name == "FocusNew")
        );

        // Plain Done with no edited draft closes without touching names.
        let before = std::fs::read_to_string(&path).unwrap();
        commit_place_edit_at(&path, &mut editing, None, true).unwrap();
        assert_eq!(editing, None);
        assert_eq!(std::fs::read_to_string(&path).unwrap(), before);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn saved_password_done_commits_and_cancel_discards() {
        let dir = temp_config_dir("password-done");
        let path = dir.join("networks.toml");
        std::fs::write(
            &path,
            "[[networks]]\nssid = \"Home\"\nhidden = false\npassword = \"old\"\n",
        )
        .unwrap();

        // Done commits the typed password and closes the editor.
        let mut editing = Some("Home".to_string());
        commit_saved_password_at(&path, &mut editing, Some("secret"), true).unwrap();
        assert_eq!(editing, None);
        let networks = crate::network::parse_networks(&std::fs::read_to_string(&path).unwrap());
        assert_eq!(networks[0].ssid, "Home");
        assert!(networks[0].has_password);
        assert!(std::fs::read_to_string(&path)
            .unwrap()
            .contains("password = \"secret\""));

        // Enter/Save or blur commit (close = false) saves and keeps editor open.
        let mut editing = Some("Home".to_string());
        commit_saved_password_at(&path, &mut editing, Some("second"), false).unwrap();
        assert_eq!(editing.as_deref(), Some("Home"));
        assert!(std::fs::read_to_string(&path)
            .unwrap()
            .contains("password = \"second\""));

        // Empty Done closes and keeps the stored password.
        let mut editing = Some("Home".to_string());
        commit_saved_password_at(&path, &mut editing, Some(""), true).unwrap();
        assert_eq!(editing, None);
        assert!(std::fs::read_to_string(&path)
            .unwrap()
            .contains("password = \"second\""));

        // Add-network Cancel clears the editor and discards without writing.
        let before = std::fs::read_to_string(&path).unwrap();
        *super::network_saved_edit_cell()
            .lock()
            .unwrap_or_else(|e| e.into_inner()) = Some(String::new());
        super::network_action("sn-add", "cancel", false).unwrap();
        assert_eq!(super::network_saved_edit(), None);
        assert_eq!(std::fs::read_to_string(&path).unwrap(), before);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn bluetooth_empty_state_hint_centers_at_40ch_and_actions_follow() {
        let spec = include_str!("../ui/spec.slint");
        assert!(
            spec.contains("width: min(parent.width, 301px)"),
            "empty-state hint has a ~40ch max width"
        );
        assert!(
            spec.contains("height: 18px;") && spec.contains("padding-bottom: 8px;"),
            "service actions sit after the EmptyState 14px gap + 4px margin"
        );
        // Computer/Tablet words reach named Pair rows as Bluetooth.svelte:32-44.
        let view = BluetoothView {
            adding: true,
            found: Some(vec![
                bt_device("00:00:00:00:00:01", "Desk", false, None, "computer"),
                bt_device("00:00:00:00:00:02", "Pad", false, None, "input-tablet"),
            ]),
            ..BluetoothView::default()
        };
        let page = bluetooth_page_from(&BtState::Ready { powered: true }, &[], &view);
        let add = block(&page, "Add a device");
        let desk = add
            .rows
            .iter()
            .find(|row| row.id == "pair:00:00:00:00:00:01")
            .unwrap();
        assert_eq!(desk.hint, "Computer");
        assert_eq!(desk.icon, crate::icons::commands("laptop"));
        assert!(desk.primary);
        let pad = add
            .rows
            .iter()
            .find(|row| row.id == "pair:00:00:00:00:00:02")
            .unwrap();
        assert_eq!(pad.hint, "Tablet");
        assert_eq!(pad.icon, crate::icons::commands("mouse"));
        assert!(pad.primary);
    }

    #[test]
    fn input_box_blur_mechanisms_are_disjoint_and_dirty_guarded() {
        let spec = include_str!("../ui/spec.slint");
        // Backup commit-on-blur mechanism.
        assert!(spec.contains("in property <bool> commit-on-blur: false;"));
        assert!(spec.contains("out property <bool> has-focus: text-input.has-focus;"));
        assert!(spec.contains("private property <bool> dirty: false;"));
        assert!(spec.contains("if !self.has-focus && root.commit-on-blur && root.dirty"));
        assert!(spec.contains("root.dirty = false;\n            root.accepted(root.text);"));
        assert!(spec.contains("root.dirty = true;\n            root.edited(root.text);"));
        // Connect focus-lost/EditorDraft mechanism is gated to place name and
        // saved password, with commit-on-blur forced off for those rows.
        assert!(spec.contains(
            "commit-on-blur: data.commit-on-blur\n                            && data.id != \"pe-name\"\n                            && data.id != \"sn-password\";"
        ));
        assert!(spec.contains(
            "if (data.id == \"pe-name\" || data.id == \"sn-password\")\n                                && !root.blur-sent"
        ));
        assert!(spec.contains("root.act(\"blur-place:\" + EditorDraft.text);"));
        assert!(spec.contains("root.act(\"blur-password:\" + EditorDraft.text);"));
        // Both SpecRowView local properties coexist.
        assert!(spec.contains("private property <bool> blur-sent: false;"));
        assert!(spec.contains("private property <bool> reveal: false;"));

        // Connect editor rows explicitly opt out of commit-on-blur.
        let mut data = network_data();
        data.info.ssid = None;
        data.current_place = None;
        data.saved = vec![saved("Home", false)];
        let mut view = network_view(vec![]);
        view.editing_place = Some("Away".into());
        view.saved_open = true;
        view.saved_edit = Some("Home".into());
        let page = network_page_from(data, view);
        let pe_name = page
            .blocks
            .iter()
            .flat_map(|block| &block.rows)
            .find(|row| row.id == "pe-name")
            .expect("place name row");
        assert!(!pe_name.commit_on_blur);
        let sn_password = page
            .blocks
            .iter()
            .flat_map(|block| &block.rows)
            .find(|row| row.id == "sn-password")
            .expect("saved password row");
        assert!(!sn_password.commit_on_blur);
        assert_eq!(pe_name.tag, "Away");
        assert_eq!(sn_password.tag, "Home");

        // Backup rows retain commit_on_blur true and their password/filefield
        // kinds still use the same InputBox component.
        let fixture = BackupFixture {
            restic_installed: true,
            cfg: crate::backup::Config::fixture("", None),
            home: Some("/home/breadway".into()),
            schedule: "off".into(),
            ssh: false,
            repo: "".into(),
            restore_open: false,
            snapshots: None,
            snapshot: None,
            target: None,
            message: String::new(),
            failed: false,
            output: String::new(),
            details_open: false,
        };
        let page = file_backup_page_with(&fixture);
        let blur_rows: Vec<&Row> = page
            .blocks
            .iter()
            .flat_map(|block| &block.rows)
            .filter(|row| row.commit_on_blur)
            .collect();
        assert!(
            !blur_rows.is_empty(),
            "Backup fields still carry commit_on_blur=true"
        );
        assert!(
            blur_rows
                .iter()
                .all(|row| row.id != "pe-name" && row.id != "sn-password"),
            "the two mechanisms address disjoint rows"
        );
    }

    #[test]
    fn buttons_in_hero_and_empty_blocks_keep_the_svelte_layout_contract() {
        // Hero action and toggle share one HorizontalLayout row in spec.slint
        // (bluetooth powered on), and empty service actions render as the
        // primary Start button plus Check again.
        let spec = include_str!("../ui/spec.slint");
        assert!(spec.contains("if root.action != \"\" && root.busy-mode != 2: PillButton"));
        assert!(spec.contains("if root.toggle-visible: VerticalLayout"));
        assert!(spec.contains("if block.action != \"\": PillButton"));
        assert!(spec.contains("if block.value != \"\": PillButton"));
        assert!(spec.contains("ghost: root.primary") || spec.contains("primary: block.primary"));
        let page = bluetooth_page_from(
            &BtState::Ready { powered: true },
            &bt_list(),
            &BluetoothView::default(),
        );
        let hero_block = &page.blocks[0];
        assert_eq!(hero_block.action, "Add device");
        assert_eq!(hero_block.tag, "toggle");
        assert!(hero_block.on);
    }
}

#[cfg(test)]
mod backup_views_tests {
    use super::*;
    use crate::backup::{Config, ResticSnapshot, Snapshot, SnapshotAvailability, SnapshotState};

    fn availability(state: SnapshotState, error: Option<&str>) -> SnapshotAvailability {
        SnapshotAvailability {
            state,
            error: error.map(String::from),
        }
    }

    fn snapshot(number: &str, date: &str, description: &str, kind: &str) -> Snapshot {
        Snapshot {
            number: number.into(),
            date: date.into(),
            description: description.into(),
            kind: kind.into(),
        }
    }

    fn snapshots_fixture() -> Vec<Snapshot> {
        vec![
            snapshot("182", "2026-12-10 09:05:00", "pre vanilla-BOS alignment", "single"),
            snapshot("183", "2026-12-11 10:00:00", "firefox", "post"),
            snapshot("184", "2026-12-12 11:00:00", "pacman -S --needed --noconfirm kitty", "pre"),
            snapshot("185", "2026-12-13 12:00:00", "pre vanilla-BOS alignment", "single"),
            snapshot(
                "186",
                "2026-12-14 13:00:00",
                "pacman -Rs --noconfirm bos-settings breadhelp calamares python-pywal",
                "pre",
            ),
            snapshot("187", "2026-10-07 16:32:00", "equibop-bin", "post"),
            snapshot("188", "2026-12-19 12:00:00", "pacman -Syu", "pre"),
            snapshot(
                "189",
                "2026-12-19 13:38:45",
                "/usr/bin/pacman -U --needed --noconfirm --config /etc/pacman.conf -- /home/breadway/.cache/codex-update-manager-484822-17910",
                "pre",
            ),
        ]
    }

    fn snapshot_fixture(
        avail: SnapshotAvailability,
        snapshots: Result<Vec<Snapshot>, String>,
    ) -> SnapshotFixture {
        SnapshotFixture {
            availability: avail,
            snapshots,
            today: "2026-12-19".into(),
            show_all: false,
            more_open: false,
            picked: None,
            sheet_error: String::new(),
            delete_confirm: None,
        }
    }

    fn row_view(row: &Row) -> Vec<String> {
        vec![
            row.kind.clone(),
            row.id.clone(),
            row.label.clone(),
            row.hint.clone(),
            row.action.clone(),
            row.value.clone(),
            row.options.join("|"),
            row.selected.to_string(),
            row.enabled.to_string(),
            row.secondary_enabled.to_string(),
            row.placeholder.clone(),
            row.tag.clone(),
        ]
    }

    // Svelte anchors: Snapshots.svelte lines 110-149 (group, timeline, older,
    // More), 75-82 (when), 128-136 (reverse and five-row slice),
    // snapshotLabel.ts and snapshotRestore.ts.
    #[test]
    fn snapshots_inventory_matches_svelte_source_table() {
        let fixture = snapshot_fixture(
            availability(SnapshotState::Available, None),
            Ok(snapshots_fixture()),
        );
        let page = snapshot_page_with(&fixture);
        assert_eq!(page.id, "snapshots");
        assert_eq!(page.title, "Snapshots");
        assert_eq!(page.lede, "");
        assert_eq!(page.blocks.len(), 1);
        let block = &page.blocks[0];
        assert_eq!(block.title, "System snapshots");
        assert_eq!(
            block.hint,
            "BOS saves the system before every update. If something breaks, go back to one of these."
        );
        let expected: Vec<Vec<String>> = vec![
            vec![
                "timeline".into(),
                "snap-now".into(),
                "Now".into(),
                "Current system".into(),
                "".into(),
                "".into(),
                "".into(),
                "-1".into(),
                "true".into(),
                "true".into(),
                "".into(),
                "current".into(),
            ],
            vec![
                "timeline".into(),
                "snap-pick:189".into(),
                "Before installing pacman.conf, codex-update-manager".into(),
                "Today, 01:38 PM · #189".into(),
                "Restore…".into(),
                "".into(),
                "".into(),
                "-1".into(),
                "true".into(),
                "true".into(),
                "".into(),
                "".into(),
            ],
            vec![
                "timeline".into(),
                "snap-pick:188".into(),
                "Before updating the system".into(),
                "Today, 12:00 PM · #188".into(),
                "Restore…".into(),
                "".into(),
                "".into(),
                "-1".into(),
                "true".into(),
                "true".into(),
                "".into(),
                "".into(),
            ],
            vec![
                "timeline".into(),
                "snap-pick:187".into(),
                "After changing equibop-bin".into(),
                "Oct 7, 04:32 PM · #187".into(),
                "Restore…".into(),
                "".into(),
                "".into(),
                "-1".into(),
                "true".into(),
                "true".into(),
                "".into(),
                "".into(),
            ],
            vec![
                "timeline".into(),
                "snap-pick:186".into(),
                "Before removing bos-settings, breadhelp, calamares and 1 more".into(),
                "Dec 14, 01:00 PM · #186".into(),
                "Restore…".into(),
                "".into(),
                "".into(),
                "-1".into(),
                "true".into(),
                "true".into(),
                "".into(),
                "".into(),
            ],
            vec![
                "timeline".into(),
                "snap-pick:185".into(),
                "pre vanilla-BOS alignment".into(),
                "Dec 13, 12:00 PM · #185".into(),
                "Restore…".into(),
                "".into(),
                "".into(),
                "-1".into(),
                "true".into(),
                "true".into(),
                "".into(),
                "".into(),
            ],
            vec![
                "older".into(),
                "snap-older".into(),
                "".into(),
                "".into(),
                "Show 3 older".into(),
                "".into(),
                "".into(),
                "-1".into(),
                "true".into(),
                "true".into(),
                "".into(),
                "".into(),
            ],
            vec![
                "disclosure".into(),
                "snap-more".into(),
                "More".into(),
                "".into(),
                "action".into(),
                "".into(),
                "".into(),
                "-1".into(),
                "true".into(),
                "true".into(),
                "".into(),
                "".into(),
            ],
        ];
        let actual: Vec<Vec<String>> = block.rows.iter().map(row_view).collect();
        assert_eq!(actual, expected);

        let mut expanded = snapshot_fixture(
            availability(SnapshotState::Available, None),
            Ok(snapshots_fixture()),
        );
        expanded.show_all = true;
        expanded.more_open = true;
        let page = snapshot_page_with(&expanded);
        let rows = &page.blocks[0].rows;
        assert!(
            rows.iter().all(|row| row.kind != "older"),
            "Show older disappears once expanded"
        );
        assert_eq!(rows.iter().filter(|row| row.kind == "timeline").count(), 9);
        let more: Vec<_> = rows.iter().filter(|row| row.kind == "uiitem").collect();
        assert_eq!(more.len(), 2);
        assert_eq!(more[0].label, "Take a snapshot now");
        assert_eq!(more[0].hint, "Handy before you change something by hand.");
        assert_eq!(more[0].action, "Take snapshot");
        assert_eq!(more[1].label, "How many are kept");
        assert_eq!(
            more[1].hint,
            "Up to 20 automatic snapshots and 10 important ones, fewer when the disk is getting full."
        );
        assert_eq!(more[1].action, "");
    }

    // Live-test polish anchors: Snapshots.svelte .event is padding:10px 0
    // with .lbl flex:1 (Restore hugs the card's 16px right padding), and
    // .older is margin:0 0 8px 22px on a stretched flex item (full row
    // width from the label inset). alignment:start on the Slint rows packed
    // them at preferred widths, stranding Restore by the label text and
    // leaving Show older a content-width pill; the sheet action rows share
    // the spacer-pushes-right pattern and must not reintroduce it.
    #[test]
    fn backup_timeline_older_and_placeholder_geometry_tokens() {
        let spec = include_str!("../ui/spec.slint");
        let timeline = spec
            .split("if data.kind == \"timeline\": Rectangle {")
            .nth(1)
            .expect("timeline branch")
            .split("if data.kind == \"older\"")
            .next()
            .unwrap();
        for token in [
            "x: 5px;",
            "padding-left: 0px;",
            "padding-right: 0px;",
            "horizontal-stretch: 0;",
        ] {
            assert!(
                timeline.contains(token),
                "timeline branch missing {token}: {timeline}"
            );
        }
        assert!(
            !timeline.contains("alignment: start;"),
            "timeline row must flex its label so Restore reaches the right edge"
        );
        let older = spec
            .split("if data.kind == \"older\": HorizontalLayout {")
            .nth(1)
            .expect("older branch")
            .split("if data.kind == \"errorline\"")
            .next()
            .unwrap();
        for token in [
            "padding-left: 22px;",
            "padding-bottom: 8px;",
            "horizontal-stretch: 1;",
        ] {
            assert!(
                older.contains(token),
                "older branch missing {token}: {older}"
            );
        }
        assert!(
            !older.contains("alignment: start;"),
            "Show older must stretch to the row width like the Svelte flex item"
        );
        for branch in ["snapshot-actions", "sheet-actions"] {
            let slice = spec
                .split(&format!(
                    "if data.kind == \"{branch}\": HorizontalLayout {{"
                ))
                .nth(1)
                .unwrap_or_else(|| panic!("{branch} branch"));
            let slice = slice.split("\n    }\n").next().unwrap();
            assert!(
                !slice.contains("alignment: start;"),
                "{branch} spacer must distribute the row width to push actions right"
            );
        }
        let input_box = spec
            .split("component InputBox inherits Rectangle {")
            .nth(1)
            .expect("InputBox component")
            .split("\n}\n")
            .next()
            .unwrap();
        assert!(
            input_box.contains("clip: true;"),
            "InputBox must clip placeholder text inside the box: {input_box}"
        );
        // Folder placeholder is the shortened user-preference copy; the SSH
        // format-example placeholder keeps the Svelte string and relies on
        // the same clipping (asserted in the inventory tests above).
        let fixture = backup_fixture(true, "", false, false, "off");
        let page = file_backup_page_with(&fixture);
        let folder = page.blocks[0]
            .rows
            .iter()
            .find(|row| row.id == "backup-repo")
            .unwrap();
        assert_eq!(folder.placeholder, "Pick a folder…");
    }

    #[test]
    fn snapshot_sheet_rows_match_svelte_pick_delete_and_confirm_copy() {
        let mut fixture = snapshot_fixture(
            availability(SnapshotState::Available, None),
            Ok(snapshots_fixture()),
        );
        fixture.picked = Some("189".into());
        let page = snapshot_page_with(&fixture);
        let rows = &page.blocks[0].rows;
        let title = rows
            .iter()
            .find(|row| row.kind == "sheet-title")
            .expect("sheet title");
        assert_eq!(title.label, "Restore snapshot #189?");
        let lede = rows.iter().find(|row| row.id == "snap-sheet-lede").unwrap();
        assert_eq!(
            lede.label,
            "Your computer restarts into the system as it was at snapshot #189. The current system is kept as a backup, so this can be undone. Your files in Home are not changed."
        );
        let desc = rows.iter().find(|row| row.id == "snap-sheet-desc").unwrap();
        assert_eq!(
            desc.label,
            "Before installing pacman.conf, codex-update-manager · Today, 01:38 PM"
        );
        let actions = rows
            .iter()
            .find(|row| row.kind == "snapshot-actions")
            .unwrap();
        assert_eq!(actions.label, "Delete snapshot");
        assert_eq!(actions.value, "Cancel");
        assert_eq!(actions.action, "Restore and restart");

        fixture.sheet_error = "Couldn't restore: permission denied".into();
        fixture.delete_confirm = Some("189".into());
        let page = snapshot_page_with(&fixture);
        let rows = &page.blocks[0].rows;
        assert!(rows.iter().any(
            |row| row.kind == "errorline" && row.label == "Couldn't restore: permission denied"
        ));
        let confirm = rows
            .iter()
            .find(|row| row.kind == "delete-confirm")
            .unwrap();
        assert_eq!(confirm.id, "snap-delete:189");
        assert_eq!(confirm.label, "Delete snapshot #189?");
        assert_eq!(confirm.hint, "This can't be undone.");
        assert_eq!(confirm.action, "Delete");
    }

    #[test]
    fn snapshot_availability_states_match_svelte_copy() {
        let no_config =
            snapshot_fixture(availability(SnapshotState::NoConfig, None), Ok(Vec::new()));
        let page = snapshot_page_with(&no_config);
        assert_eq!(
            page.blocks[0].hint,
            "Snapshots aren't set up on this system yet."
        );
        assert_eq!(page.blocks[0].rows.len(), 1);
        assert_eq!(
            page.blocks[0].rows[0].label,
            "Snapshots aren't set up on this system yet. They start after you install BOS."
        );

        let live = snapshot_fixture(
            availability(SnapshotState::LiveSession, None),
            Ok(Vec::new()),
        );
        let page = snapshot_page_with(&live);
        assert_eq!(
            page.blocks[0].hint,
            "Snapshots aren't available in a live session. They start after you install BOS."
        );
        assert_eq!(
            page.blocks[0].rows[0].label,
            "Snapshots are not available in a live session. They start after you install BOS."
        );

        let error = snapshot_fixture(
            availability(
                SnapshotState::Error,
                Some("snapper list failed with status 1"),
            ),
            Ok(Vec::new()),
        );
        let page = snapshot_page_with(&error);
        assert_eq!(
            page.blocks[0].hint,
            "BOS saves the system before every update. If something breaks, go back to one of these."
        );
        assert_eq!(page.blocks[0].rows[0].kind, "errorline");
        assert_eq!(
            page.blocks[0].rows[0].label,
            "Couldn't read snapshots. snapper list failed with status 1"
        );
        assert!(page.blocks[0].rows.iter().all(|row| row.id != "snap-more"));

        let no_permission = snapshot_fixture(
            availability(SnapshotState::Available, None),
            Err("no permission for this user".into()),
        );
        let page = snapshot_page_with(&no_permission);
        assert_eq!(page.blocks[0].rows[0].kind, "errorline");
        assert_eq!(
            page.blocks[0].rows[0].label,
            "Couldn't read snapshots. This user is not in ALLOW_USERS for snapper."
        );
        assert!(page.blocks[0].rows.iter().any(|row| row.id == "snap-more"));

        let empty = snapshot_fixture(availability(SnapshotState::Available, None), Ok(Vec::new()));
        let page = snapshot_page_with(&empty);
        assert_eq!(page.blocks[0].rows[0].kind, "muted");
        assert_eq!(
            page.blocks[0].rows[0].label,
            "No snapshots yet. One is taken before every update."
        );
    }

    fn backup_fixture(
        restic_installed: bool,
        repo: &str,
        has_password: bool,
        ssh: bool,
        schedule: &str,
    ) -> BackupFixture {
        BackupFixture {
            restic_installed,
            cfg: Config::fixture(repo, has_password.then_some("secret")),
            home: Some("/home/breadway".into()),
            schedule: schedule.into(),
            ssh,
            repo: repo.into(),
            restore_open: false,
            snapshots: None,
            snapshot: None,
            target: None,
            message: String::new(),
            failed: false,
            output: String::new(),
            details_open: false,
        }
    }

    // Svelte anchors: Backup.svelte lines 154-191: warnbox 155, restic setup
    // 158-162, Back up to 164-169, SSH 170-173, FileField 174-176,
    // PasswordField 177, password hint 178, How often 179-183, foot 184-187,
    // status message 188, Details 190.
    #[test]
    fn backup_inventory_matches_svelte_source_table() {
        let page = file_backup_page_with(&backup_fixture(false, "", false, false, "off"));
        let rows = &page.blocks[0].rows;
        assert_eq!(page.lede, "");
        assert_eq!(page.blocks[0].title, "Back up your files");
        assert_eq!(
            row_view(&rows[0]),
            vec!["warnbox", "backup-warning", "Snapshots protect the system, not your home folder. Backups keep copies of your files somewhere else.", "", "", "", "", "-1", "true", "true", "", ""]
        );
        assert_eq!(
            row_view(&rows[1]),
            vec![
                "uiitem",
                "backup-install",
                "Set up file backups",
                "Installs the backup tool (restic). Needs your password.",
                "Set up",
                "",
                "",
                "-1",
                "true",
                "true",
                "",
                ""
            ]
        );
        assert!(rows[1].primary);
        assert_eq!(rows.len(), 2);

        let page = file_backup_page_with(&backup_fixture(true, "", false, false, "off"));
        let rows = &page.blocks[0].rows;
        let expected: Vec<Vec<String>> = vec![
            vec!["warnbox".into(), "backup-warning".into(), "Snapshots protect the system, not your home folder. Backups keep copies of your files somewhere else.".into(), "".into(), "".into(), "".into(), "".into(), "-1".into(), "true".into(), "true".into(), "".into(), "".into()],
            vec!["seg".into(), "backup-kind".into(), "Back up to".into(), "".into(), "".into(), "".into(), "A folder or drive|Another computer".into(), "0".into(), "true".into(), "true".into(), "".into(), "".into()],
            vec!["filefield".into(), "backup-repo".into(), "Folder".into(), "".into(), "".into(), "".into(), "".into(), "-1".into(), "true".into(), "true".into(), "Pick a folder…".into(), "".into()],
            vec!["password".into(), "backup-password".into(), "Backup password".into(), "".into(), "".into(), "".into(), "".into(), "-1".into(), "true".into(), "true".into(), "".into(), "".into()],
            vec!["muted".into(), "backup-password-hint".into(), "Backups are encrypted with this password. Keep it somewhere safe: without it they can't be read.".into(), "".into(), "".into(), "".into(), "".into(), "-1".into(), "true".into(), "true".into(), "".into(), "".into()],
            vec!["seg".into(), "backup-schedule".into(), "How often".into(), "Missed backups run when you next log in.".into(), "".into(), "".into(), "Only when I ask|Every day|Every week".into(), "0".into(), "true".into(), "true".into(), "".into(), "".into()],
            vec!["backup-foot".into(), "backup-now".into(), "".into(), "".into(), "Back up now".into(), "Restore files…".into(), "".into(), "-1".into(), "false".into(), "false".into(), "".into(), "".into()],
        ];
        let actual: Vec<Vec<String>> = rows.iter().map(row_view).collect();
        assert_eq!(actual, expected);
        assert!(rows
            .iter()
            .all(|row| row.id != "backup-browse" && row.id != "restic-list"));
        assert!(rows.iter().all(|row| row.action != "Save"));

        let page =
            file_backup_page_with(&backup_fixture(true, "/mnt/backup", true, false, "daily"));
        let rows = &page.blocks[0].rows;
        assert_eq!(rows[2].value, "/mnt/backup");
        assert!(rows[2].commit_on_blur);
        assert_eq!(rows[3].label, "Backup password (saved)");
        assert!(rows[3].commit_on_blur);
        assert_eq!(rows[5].selected, 1);
        assert!(rows[6].enabled && rows[6].secondary_enabled);
        assert_eq!(rows[6].action, "Back up now");
        assert_eq!(rows[6].value, "Restore files…");

        let page = file_backup_page_with(&backup_fixture(
            true,
            "sftp:me@host:/backups",
            true,
            true,
            "weekly",
        ));
        let rows = &page.blocks[0].rows;
        assert_eq!(rows[1].selected, 1);
        assert_eq!(rows[2].kind, "input");
        assert_eq!(rows[2].label, "Computer and folder");
        assert_eq!(rows[2].hint, "Over SSH, like you@server:/backups/laptop");
        assert_eq!(rows[2].value, "me@host:/backups");
        assert_eq!(rows[2].placeholder, "you@server:/backups/laptop");
        assert_eq!(rows[2].action, "");
        assert!(rows[2].commit_on_blur);
        assert!(rows.iter().all(|row| row.kind != "filefield"));
        assert_eq!(rows[5].selected, 2);
        assert!(rows[6].enabled && rows[6].secondary_enabled);
    }

    #[test]
    fn restore_files_rows_match_svelte_sheet_and_confirm_copy() {
        let mut fixture = backup_fixture(true, "/mnt/backup", true, false, "off");
        fixture.restore_open = true;
        fixture.snapshots = Some(Ok(vec![
            ResticSnapshot {
                id: "aaaaaaaa".into(),
                time: "2026-12-19T13:38:45Z".into(),
                paths: vec!["/home/breadway".into()],
            },
            ResticSnapshot {
                id: "bbbbbbbb".into(),
                time: "2026-12-18T09:00:00Z".into(),
                paths: vec!["/home/breadway".into(), "/home/breadway/Docs".into()],
            },
        ]));
        fixture.snapshot = Some("bbbbbbbb".into());
        fixture.target = Some("/home/breadway/bos-restore-bbbbbbbb".into());
        let page = file_backup_page_with(&fixture);
        let restore = page
            .blocks
            .iter()
            .find(|block| block.title == "Restore files")
            .expect("restore sheet");
        assert_eq!(
            restore.hint,
            "Files are copied into a new folder, so nothing in your home folder is overwritten."
        );
        let picks: Vec<_> = restore
            .rows
            .iter()
            .filter(|row| row.kind == "pick")
            .collect();
        assert_eq!(picks.len(), 2);
        assert_eq!(picks[1].id, "restic-pick:bbbbbbbb");
        assert!(picks[1].checked);
        assert_eq!(picks[1].hint, "/home/breadway, /home/breadway/Docs");
        let target = restore
            .rows
            .iter()
            .find(|row| row.id == "restic-target")
            .unwrap();
        assert_eq!(target.kind, "filefield");
        assert_eq!(target.label, "Put them in");
        assert_eq!(target.value, "/home/breadway/bos-restore-bbbbbbbb");
        let actions = restore
            .rows
            .iter()
            .find(|row| row.id == "restic-actions")
            .unwrap();
        assert_eq!(actions.kind, "sheet-actions");
        assert_eq!(actions.label, "Cancel");
        assert_eq!(actions.action, "Preview");
        assert_eq!(actions.value, "Restore");
        assert_eq!(actions.confirm_label, "Restore");
        assert_eq!(actions.tag, "confirm-explicit");
        assert_eq!(
            actions.detail,
            "Copy the files from this backup into /home/breadway/bos-restore-bbbbbbbb?"
        );
        assert!(target.commit_on_blur);

        // Svelte checks the home-folder target before opening the confirm.
        fixture.target = Some("/home/breadway".into());
        let page = file_backup_page_with(&fixture);
        let blocked = page
            .blocks
            .iter()
            .find(|block| block.title == "Restore files")
            .unwrap()
            .rows
            .iter()
            .find(|row| row.id == "restic-actions")
            .unwrap();
        assert_eq!(blocked.tag, "home-blocked");
        assert_eq!(blocked.detail, "");

        // Default restore target uses the short restic id.
        fixture.target = None;
        fixture.snapshot = Some("12345678".into());
        fixture.snapshots = Some(Ok(vec![ResticSnapshot {
            id: "12345678".into(),
            time: "2026-12-19T13:38:45Z".into(),
            paths: vec!["/home/breadway".into()],
        }]));
        let default_target = "/home/breadway/bos-restore-12345678".to_string();
        let page = file_backup_page_with(&fixture);
        let restore = page
            .blocks
            .iter()
            .find(|block| block.title == "Restore files")
            .unwrap();
        assert_eq!(
            restore
                .rows
                .iter()
                .find(|row| row.id == "restic-target")
                .unwrap()
                .value,
            default_target
        );
        assert_eq!(
            restore
                .rows
                .iter()
                .find(|row| row.id == "restic-actions")
                .unwrap()
                .detail,
            format!("Copy the files from this backup into {default_target}?")
        );
        fixture.target = Some("/home/breadway/bos-restore-bbbbbbbb".into());

        fixture.snapshots = Some(Ok(Vec::new()));
        fixture.message = "No snapshots in this repo yet.".into();
        let page = file_backup_page_with(&fixture);
        let restore = page
            .blocks
            .iter()
            .find(|block| block.title == "Restore files")
            .unwrap();
        assert_eq!(restore.rows[0].label, "No snapshots in this repo yet.");

        fixture.snapshots = None;
        fixture.message.clear();
        let page = file_backup_page_with(&fixture);
        let restore = page
            .blocks
            .iter()
            .find(|block| block.title == "Restore files")
            .unwrap();
        assert_eq!(restore.rows[0].label, "Looking for backups…");
    }

    #[test]
    fn restore_files_cancel_and_home_block_clear_transient_state() {
        {
            let mut state = super::BACKUP_PANEL.lock().unwrap();
            *state = super::BackupPanel {
                restore_open: true,
                snapshots: Some(Ok(vec![ResticSnapshot {
                    id: "aaaaaaaa".into(),
                    time: "2026-12-19T13:38:45Z".into(),
                    paths: vec!["/home/breadway".into()],
                }])),
                snapshot: Some("aaaaaaaa".into()),
                target: Some("/home/breadway/bos-restore-aaaaaaaa".into()),
                last_auto_target: "/home/breadway/bos-restore-aaaaaaaa".into(),
                message: String::new(),
                ..super::BackupPanel::default()
            };
        }
        super::backup_panel_action("restic-actions", "home-blocked").unwrap();
        assert_eq!(
            super::BACKUP_PANEL.lock().unwrap().message,
            "Pick a new folder, not your home folder itself, so nothing gets overwritten."
        );
        super::backup_panel_action("restic-actions", "cancel").unwrap();
        let state = super::BACKUP_PANEL.lock().unwrap().clone();
        assert!(!state.restore_open);
        assert!(state.snapshots.is_none());
        assert!(state.snapshot.is_none());
        assert!(state.target.is_none());
        assert!(state.last_auto_target.is_empty());
        *super::BACKUP_PANEL.lock().unwrap() = super::BackupPanel::default();
    }

    #[test]
    fn backup_message_and_details_rows_match_svelte_output_area() {
        let mut fixture = backup_fixture(true, "/mnt/backup", true, false, "off");
        fixture.message = "The backup didn't finish. Open Details to see why.".into();
        fixture.failed = true;
        fixture.output = "restic backup failed".into();
        fixture.details_open = true;
        let page = file_backup_page_with(&fixture);
        let rows = &page.blocks[0].rows;
        let message = rows.iter().find(|row| row.id == "backup-message").unwrap();
        assert_eq!(message.kind, "muted");
        assert_eq!(message.tag, "bad");
        assert_eq!(message.label, fixture.message);
        let details = rows.iter().find(|row| row.id == "backup-details").unwrap();
        assert_eq!(details.kind, "disclosure");
        assert_eq!(details.label, "Details");
        let log = rows.iter().find(|row| row.kind == "log").unwrap();
        assert_eq!(log.label, "restic backup failed");
    }
}

#[cfg(test)]
mod secure_boot_page_tests {
    use super::*;
    use crate::secureboot::SecureBootStatus;

    fn status(state: &str) -> SecureBootStatus {
        SecureBootStatus {
            state: state.into(),
            setup_mode: "false".into(),
            secure_boot: "false".into(),
            keys_present: "false".into(),
            signed: "unknown".into(),
            source: "live".into(),
            hint_message: String::new(),
            hint_command: String::new(),
            offered_at: String::new(),
            error: String::new(),
            can_enable: matches!(state, "setup-mode" | "signing-failed"),
        }
    }

    fn card(status: &SecureBootStatus) -> Block {
        let page = firmware_page(&[], status);
        assert_eq!(page.id, "firmware");
        assert_eq!(
            page.blocks.first().map(|block| block.title.as_str()),
            Some("Device firmware")
        );
        page.blocks
            .into_iter()
            .find(|block| block.title == "Secure Boot")
            .expect("Secure Boot card")
    }

    #[test]
    fn firmware_page_has_secure_boot_card_and_state_text() {
        for (state, needle) in [
            ("enrolled", "signed and protected"),
            ("off", "Secure Boot is off"),
            ("setup-mode", "can be enrolled now"),
            ("bios", "does not apply"),
            ("signing-failed", "did not finish"),
            ("unknown", "unknown"),
        ] {
            let block = card(&status(state));
            let state_row = block
                .rows
                .iter()
                .find(|row| row.id == "secureboot-state")
                .expect("state row");
            assert!(
                state_row.label.contains(needle),
                "{state}: {}",
                state_row.label
            );
        }
    }

    #[test]
    fn enable_button_is_disabled_per_state() {
        for (state, enabled) in [
            ("enrolled", false),
            ("off", false),
            ("setup-mode", true),
            ("bios", false),
            ("signing-failed", true),
            ("unknown", false),
        ] {
            let block = card(&status(state));
            let button = block
                .rows
                .iter()
                .find(|row| row.id == "secureboot-enable")
                .expect("enable button");
            assert_eq!(button.action, "Enable Secure Boot");
            assert_eq!(button.enabled, enabled, "{state} enablement");
            // Firmware.svelte:133-135: a bare foot button, no label/hint row.
            assert_eq!(button.kind, "leftbutton", "{state} foot button");
            assert!(button.hint.is_empty(), "{state} has no hint row");
        }
    }

    #[test]
    fn off_state_surfaces_helper_guidance_steps() {
        let block = card(&status("off"));
        let steps: Vec<&str> = block
            .rows
            .iter()
            .filter(|row| row.id.starts_with("secureboot-step-"))
            .map(|row| row.label.as_str())
            .collect();
        assert_eq!(steps.len(), crate::secureboot::OFF_GUIDANCE_STEPS.len());
        assert!(steps
            .iter()
            .any(|step| step.contains("clear/erase the Secure Boot keys")));
        assert!(steps
            .iter()
            .any(|step| step.contains("bos-secureboot-enable")));
        assert!(steps.iter().any(|step| step.contains("Enabled")));
    }

    #[test]
    fn hint_off_from_skipped_install_shows_off_message_and_disabled_button() {
        let mut hint = status("off");
        hint.source = "hint".into();
        hint.hint_message =
            "BOS installed with Secure Boot off because the firmware still has factory keys."
                .into();
        let block = card(&hint);
        let state_row = block
            .rows
            .iter()
            .find(|row| row.id == "secureboot-state")
            .expect("state row");
        assert!(state_row.label.contains("Secure Boot is off"));
        assert!(state_row.label.contains("Setup Mode"));
        let note = block
            .rows
            .iter()
            .find(|row| row.id == "secureboot-hint")
            .expect("hint note");
        assert!(note.label.contains("factory keys"));
        let button = block
            .rows
            .iter()
            .find(|row| row.id == "secureboot-enable")
            .expect("enable button");
        assert!(!button.enabled);
        assert!(block
            .rows
            .iter()
            .any(|row| row.id.starts_with("secureboot-step-")));
    }

    #[test]
    fn unknown_state_shows_probe_error_for_troubleshooting() {
        let mut unknown = status("unknown");
        unknown.error = "pkexec: No such file or directory".into();
        let block = card(&unknown);
        let detail = block
            .rows
            .iter()
            .find(|row| row.id == "secureboot-error")
            .expect("probe error row");
        assert!(detail.label.contains("No such file or directory"));
    }
}

#[cfg(test)]
mod sharing_tests {
    use super::{
        sharing_ssh_step, sharing_with, ssh_plan, Page, Planned, Row, SharingState, SshStep,
    };

    fn state(
        localsend_installed: bool,
        phone_link_installed: bool,
        ssh_installed: bool,
        ssh_running: bool,
    ) -> SharingState {
        SharingState {
            hostname: "hermes".into(),
            ssh_installed,
            ssh_running,
            localsend_installed,
            phone_link_installed,
        }
    }

    fn row<'a>(page: &'a Page, block: &str, id: &str) -> &'a Row {
        page.blocks
            .iter()
            .find(|entry| entry.title == block)
            .and_then(|entry| entry.rows.iter().find(|row| row.id == id))
            .unwrap_or_else(|| panic!("missing row {id} in {block}"))
    }

    #[test]
    fn sharing_fixture_states_cover_row_inventory_tiles_and_controls() {
        for localsend in [false, true] {
            for phone in [false, true] {
                for (ssh_installed, ssh_running) in [(true, true), (true, false), (false, false)] {
                    let page =
                        sharing_with(&state(localsend, phone, ssh_installed, ssh_running), false);
                    assert_eq!(page.id, "sharing");
                    assert_eq!(page.crumb, "Connect");
                    assert_eq!(page.title, "Sharing");
                    assert_eq!(
                        page.blocks
                            .iter()
                            .map(|block| block.title.as_str())
                            .collect::<Vec<_>>(),
                        ["Nearby devices", "Remote login", "This computer"]
                    );

                    let nearby = &page.blocks[0];
                    assert_eq!(
                        nearby
                            .rows
                            .iter()
                            .map(|row| row.id.as_str())
                            .collect::<Vec<_>>(),
                        ["receive-files", "phone-link"]
                    );
                    let receive = &nearby.rows[0];
                    assert_eq!(receive.kind, "item");
                    assert_eq!(receive.label, "Receive files");
                    assert_eq!(receive.icon, crate::icons::commands("share"));
                    assert!(!receive.icon.is_empty());
                    assert_eq!(
                        receive.hint,
                        if localsend {
                            "Phones and laptops on this network can send you files with LocalSend."
                        } else {
                            "LocalSend lets phones and laptops nearby send you files."
                        }
                    );
                    assert_eq!(
                        receive.action,
                        if localsend { "Open" } else { "Get LocalSend" }
                    );
                    assert_eq!(receive.tag, if localsend { "" } else { "open:getapps" });

                    let phone_row = &nearby.rows[1];
                    assert_eq!(phone_row.kind, "item");
                    assert_eq!(phone_row.label, "Phone link");
                    assert_eq!(
                        phone_row.hint,
                        "Notifications, clipboard and files with your phone, through KDE Connect."
                    );
                    assert_eq!(phone_row.icon, crate::icons::commands("phone"));
                    assert!(!phone_row.icon.is_empty());
                    assert_eq!(phone_row.action, if phone { "Open" } else { "Install" });
                    assert_eq!(phone_row.tag, "");

                    let remote = &page.blocks[1];
                    let remote_ids: Vec<&str> =
                        remote.rows.iter().map(|row| row.id.as_str()).collect();
                    assert_eq!(
                        remote_ids,
                        if ssh_installed {
                            vec!["ssh", "firewall"]
                        } else {
                            vec!["ssh-missing", "firewall"]
                        }
                    );
                    if ssh_installed {
                        let ssh = &remote.rows[0];
                        assert_eq!(ssh.kind, "toggle");
                        assert_eq!(ssh.label, "Remote login (SSH)");
                        assert_eq!(
                            ssh.hint,
                            "Lets you open a terminal on this computer from another one. Asks for your password."
                        );
                        assert_eq!(ssh.checked, ssh_running);
                        assert_eq!(ssh.icon, "");
                        assert_eq!(ssh.action, "");
                    } else {
                        let missing = &remote.rows[0];
                        assert_eq!(missing.kind, "hint");
                        assert_eq!(
                            missing.label,
                            "The SSH server isn't installed, so this computer can't be reached remotely."
                        );
                        assert_eq!(missing.icon, "");
                    }

                    let firewall = row(&page, "Remote login", "firewall");
                    assert_eq!(firewall.kind, "item");
                    assert_eq!(firewall.label, "Firewall");
                    assert_eq!(firewall.hint, "Choose what can connect in.");
                    assert_eq!(firewall.icon, crate::icons::commands("shield"));
                    assert!(!firewall.icon.is_empty());
                    assert_eq!(firewall.action, "open:privacy");
                    assert_eq!(firewall.tag, "open:privacy");

                    let this = &page.blocks[2];
                    assert_eq!(this.rows.len(), 1);
                    let host = &this.rows[0];
                    assert_eq!(host.kind, "input");
                    assert_eq!(host.id, "hostname");
                    assert_eq!(host.label, "Name on the network");
                    assert_eq!(
                        host.hint,
                        "Others see it as hermes.local. Needs your password."
                    );
                    assert_eq!(host.value, "hermes");
                    assert_eq!(host.action, "Rename");
                    assert_eq!(host.amount, 150.0);
                }
            }
        }
    }

    #[test]
    fn sharing_tiles_use_three_distinct_real_glyphs_and_ssh_stays_tileless() {
        let page = sharing_with(&state(true, true, true, true), false);
        let receive = row(&page, "Nearby devices", "receive-files");
        let phone = row(&page, "Nearby devices", "phone-link");
        let firewall = row(&page, "Remote login", "firewall");
        let ssh = row(&page, "Remote login", "ssh");
        assert_eq!(receive.icon, crate::icons::SHARE);
        assert_eq!(phone.icon, crate::extra_icons::PHONE);
        assert_eq!(firewall.icon, crate::icons::SHIELD);
        assert_ne!(receive.icon, phone.icon);
        assert_ne!(phone.icon, firewall.icon);
        assert_eq!(ssh.kind, "toggle");
        assert_eq!(ssh.icon, "");
    }

    #[test]
    fn ssh_state_machine_matches_svelte_confirmation_and_tauri_plans() {
        // Sharing.svelte lines 30-35: enabling asks ConfirmHost first,
        // disabling runs immediately; set_remote_login runs pkexec systemctl
        // <enable|disable> --now sshd.service.
        assert_eq!(sharing_ssh_step("ssh", "toggle", false), SshStep::Prompt);
        assert_eq!(
            sharing_ssh_step("ssh", "toggle", true),
            SshStep::Run(Planned {
                program: "pkexec",
                args: vec![
                    "systemctl".into(),
                    "disable".into(),
                    "--now".into(),
                    "sshd.service".into(),
                ],
            })
        );
        assert_eq!(
            sharing_ssh_step("ssh-confirm", "action", false),
            SshStep::Run(Planned {
                program: "pkexec",
                args: vec![
                    "systemctl".into(),
                    "enable".into(),
                    "--now".into(),
                    "sshd.service".into(),
                ],
            })
        );
        assert_eq!(
            sharing_ssh_step("ssh-confirm", "action2", false),
            SshStep::CancelPrompt
        );
        assert_eq!(
            sharing_ssh_step("firewall", "action", false),
            SshStep::Ignore
        );
        assert_eq!(
            ssh_plan(true),
            Planned {
                program: "pkexec",
                args: vec![
                    "systemctl".into(),
                    "enable".into(),
                    "--now".into(),
                    "sshd.service".into(),
                ],
            }
        );
    }

    #[test]
    fn ssh_unknown_probe_is_off_and_missing_sshd_has_no_control() {
        // get_sharing_status maps a failed is-active probe to false, so an
        // unknown query renders the same unchecked toggle as stopped.
        let off = sharing_with(&state(true, true, true, false), false);
        let unknown = sharing_with(&state(true, true, true, false), false);
        assert!(!row(&off, "Remote login", "ssh").checked);
        assert!(!row(&unknown, "Remote login", "ssh").checked);
        assert_eq!(row(&off, "Remote login", "ssh").kind, "toggle");
        assert_eq!(row(&unknown, "Remote login", "ssh").kind, "toggle");
        // sshd not found: hint row, no toggle at all.
        let missing = sharing_with(&state(true, true, false, false), false);
        assert_eq!(missing.blocks[1].rows[0].id, "ssh-missing");
        assert_eq!(missing.blocks[1].rows[0].kind, "hint");
    }

    #[test]
    fn ssh_confirmation_prompt_matches_confirm_action() {
        let page = sharing_with(&state(false, false, true, false), true);
        assert_eq!(
            page.blocks
                .iter()
                .map(|block| block.title.as_str())
                .collect::<Vec<_>>(),
            [
                "Nearby devices",
                "Remote login",
                "Enable remote login?",
                "This computer"
            ]
        );
        let prompt = &page.blocks[2].rows[0];
        assert_eq!(prompt.kind, "line");
        assert_eq!(prompt.id, "ssh-confirm");
        assert_eq!(
            prompt.label,
            "Other computers can try to log in to this computer using SSH. Firewall rules still apply."
        );
        assert_eq!(prompt.action, "Enable");
        assert_eq!(prompt.value, "Cancel");
        // No prompt when SSH is already running.
        let running = sharing_with(&state(false, false, true, true), true);
        assert_eq!(running.blocks.len(), 3);
    }

    #[test]
    fn copy_matches_svelte_sharing_source_with_anchors() {
        let svelte = include_str!("../../frontend/src/lib/views/Sharing.svelte");
        let confirm_host = include_str!("../../frontend/src/lib/components/ConfirmHost.svelte");
        let page = sharing_with(&state(false, false, true, true), false);
        let receive = row(&page, "Nearby devices", "receive-files");
        let phone = row(&page, "Nearby devices", "phone-link");
        let ssh = row(&page, "Remote login", "ssh");
        let firewall = row(&page, "Remote login", "firewall");
        let host = row(&page, "This computer", "hostname");

        // (anchor, expected copy, actual Slint value)
        let table: Vec<(&str, &str, String)> = vec![
            (
                "Sharing.svelte:38 ViewScaffold title",
                "Sharing",
                page.title.clone(),
            ),
            (
                "Sharing.svelte:38 ViewScaffold lede",
                "Let nearby devices send you things, or reach this computer.",
                page.lede.clone(),
            ),
            (
                "Sharing.svelte:40 Group title",
                "Nearby devices",
                page.blocks[0].title.clone(),
            ),
            (
                "Sharing.svelte:41 Row label",
                "Receive files",
                receive.label.clone(),
            ),
            (
                "Sharing.svelte:41 hint (not installed)",
                "LocalSend lets phones and laptops nearby send you files.",
                receive.hint.clone(),
            ),
            (
                "Sharing.svelte:42 button (not installed)",
                "Get LocalSend",
                receive.action.clone(),
            ),
            (
                "Sharing.svelte:44 Row label",
                "Phone link",
                phone.label.clone(),
            ),
            (
                "Sharing.svelte:44 Row hint",
                "Notifications, clipboard and files with your phone, through KDE Connect.",
                phone.hint.clone(),
            ),
            (
                "Sharing.svelte:46 button (not installed)",
                "Install",
                phone.action.clone(),
            ),
            (
                "Sharing.svelte:49 Group title",
                "Remote login",
                page.blocks[1].title.clone(),
            ),
            (
                "Sharing.svelte:50 SwitchField label",
                "Remote login (SSH)",
                ssh.label.clone(),
            ),
            (
                "Sharing.svelte:50 SwitchField hint",
                "Lets you open a terminal on this computer from another one. Asks for your password.",
                ssh.hint.clone(),
            ),
            (
                "Sharing.svelte:50 missing SSH server text",
                "The SSH server isn't installed, so this computer can't be reached remotely.",
                "The SSH server isn't installed, so this computer can't be reached remotely."
                    .to_string(),
            ),
            (
                "Sharing.svelte:51 Row label",
                "Firewall",
                firewall.label.clone(),
            ),
            (
                "Sharing.svelte:51 Row hint",
                "Choose what can connect in.",
                firewall.hint.clone(),
            ),
            (
                "Sharing.svelte:51 button",
                "Open",
                "Open".to_string(),
            ),
            (
                "Sharing.svelte:53 Group title",
                "This computer",
                page.blocks[2].title.clone(),
            ),
            (
                "Sharing.svelte:54 Row label",
                "Name on the network",
                host.label.clone(),
            ),
            (
                "Sharing.svelte:56 button",
                "Rename",
                host.action.clone(),
            ),
            (
                "Sharing.svelte:32 confirm title",
                "Enable remote login?",
                "Enable remote login?".to_string(),
            ),
            (
                "Sharing.svelte:32 confirm message",
                "Other computers can try to log in to this computer using SSH. Firewall rules still apply.",
                row(&sharing_with(&state(false, false, true, false), true), "Enable remote login?", "ssh-confirm")
                    .label
                    .clone(),
            ),
            (
                "Sharing.svelte:32 confirm label",
                "Enable",
                row(&sharing_with(&state(false, false, true, false), true), "Enable remote login?", "ssh-confirm")
                    .action
                    .clone(),
            ),
        ];
        for (anchor, expected, actual) in &table {
            assert_eq!(actual, expected, "{anchor}");
            assert!(
                svelte.contains(expected) || confirm_host.contains(expected),
                "{anchor}: expected copy is not present in Svelte source"
            );
        }

        // Installed LocalSend branch copy.
        let installed = sharing_with(&state(true, true, true, true), false);
        let receive = row(&installed, "Nearby devices", "receive-files");
        assert_eq!(
            receive.hint,
            "Phones and laptops on this network can send you files with LocalSend."
        );
        assert!(svelte
            .contains("Phones and laptops on this network can send you files with LocalSend."));
        assert_eq!(receive.action, "Open");
        assert_eq!(
            row(&installed, "Nearby devices", "phone-link").action,
            "Open"
        );

        // Dynamic hostname hint template (`status.hostname` -> hermes).
        assert!(svelte.contains("Others see it as ${status.hostname}.local. Needs your password."));
        assert_eq!(
            host.hint,
            "Others see it as hermes.local. Needs your password."
        );

        // ConfirmHost default cancel label.
        assert!(confirm_host.contains("Cancel"));

        // Group titles render uppercase via spec_blocks, like Group.svelte CSS.
        let rendered = super::spec_blocks(page.blocks.clone());
        assert_eq!(rendered[0].title.as_str(), "Nearby devices");
        assert_eq!(rendered[1].title.as_str(), "Remote login");
        assert_eq!(rendered[2].title.as_str(), "This computer");
    }

    #[test]
    fn hostname_validation_matches_tauri_set_hostname() {
        // Mirrors src/src/commands/about.rs tests.
        assert!(crate::data::valid_hostname("bos"));
        assert!(crate::data::valid_hostname("bos.local"));
        assert!(crate::data::valid_hostname("a1-b"));
        assert!(crate::data::valid_hostname("1host"));
        assert!(!crate::data::valid_hostname(""));
        assert!(!crate::data::valid_hostname("-bos"));
        assert!(!crate::data::valid_hostname("bos-"));
        assert!(!crate::data::valid_hostname("-foo.bar"));
        assert!(!crate::data::valid_hostname("foo_bar"));
        assert!(!crate::data::valid_hostname("bos\n-set-hostname evil"));
        assert!(!crate::data::valid_hostname("--help"));
        assert!(!crate::data::valid_hostname(&"a".repeat(65)));
    }
}

#[cfg(test)]
mod updates_storage_tests {
    use super::*;

    fn fw(name: &str, version: &str, security_database: bool) -> crate::updates::Firmware {
        crate::updates::Firmware {
            name: name.into(),
            version: version.into(),
            security_database,
        }
    }

    #[test]
    fn disk_hero_bar_and_warning_follow_the_svelte_threshold() {
        const GIB: u64 = 1024 * 1024 * 1024;
        // Storage.svelte:40-43: title, sub, bar fraction, and the warning
        // inside the card only when used/total is strictly over 0.85.
        let full = disk_hero("This computer", 100 * GIB, 90 * GIB, 10 * GIB);
        assert_eq!(full.kind, "hero");
        assert_eq!(full.tag, "disk");
        assert_eq!(full.title, "10.0 GiB free");
        assert_eq!(full.hint, "This computer · 90.0 GiB of 100.0 GiB used");
        assert_eq!(full.amount, 90.0);
        assert_eq!(
            full.value,
            "Getting full. Clearing the items below can help."
        );
        assert_eq!(full.arc, "", "no ring gauge on the disk card");

        let edge = disk_hero("This computer", 100 * GIB, 85 * GIB, 15 * GIB);
        assert_eq!(edge.amount, 85.0);
        assert_eq!(edge.value, "", "exactly 85% is not over the threshold");

        let roomy = disk_hero("/home/breadway", 100 * GIB, 50 * GIB, 50 * GIB);
        assert_eq!(roomy.hint, "/home/breadway · 50.0 GiB of 100.0 GiB used");
        assert_eq!(roomy.value, "");

        let zero = disk_hero("This computer", 0, 0, 0);
        assert_eq!(zero.amount, 0.0);
        assert_eq!(zero.value, "");
    }

    #[test]
    fn storage_size_formatting_matches_storage_svelte() {
        assert_eq!(size(None), "Unavailable");
        assert_eq!(
            size(Some(1536 * 1024)),
            "2 MiB",
            "MiB rounds like toFixed(0)"
        );
        assert_eq!(size(Some(1024 * 1024)), "1 MiB");
        assert_eq!(size(Some(1024 * 1024 * 1024)), "1.0 GiB");
    }

    #[test]
    fn free_up_rows_match_the_svelte_hints_and_sub_lists() {
        const GIB: u64 = 1024 * 1024 * 1024;
        let rows = free_up_rows(
            [Some(3 * GIB), Some(GIB + GIB / 2), Some(0)],
            &Some(vec![("mozilla".into(), 2 * 1024 * 1024)]),
            &Some(vec!["a".into(), "b".into()]),
            &["b".into()],
            7,
        );
        let by_id = |id: &str| rows.iter().find(|row| row.id == id).expect(id);
        assert_eq!(
            by_id("package-cache").hint,
            "3.0 GiB · BOS keeps the last 3 versions of each package."
        );
        assert_eq!(by_id("package-cache").action, "Clean");
        assert_eq!(
            by_id("app-cache").hint,
            "1.5 GiB · apps rebuild these when needed."
        );
        assert_eq!(by_id("app-cache").action, "Review");

        let cache = by_id("cache:mozilla");
        assert_eq!(cache.label, "mozilla");
        assert_eq!(cache.hint, "2 MiB");
        assert_eq!(cache.action, "Clean");
        assert!(cache
            .detail
            .contains("Close the app first. It will rebuild its cache when needed."));
        assert!(
            rows.iter()
                .any(|row| row.label == "Close an app before cleaning its cache."),
            "the cache sub-list paragraph from Storage.svelte:53"
        );
        assert!(
            rows.iter()
                .all(|row| row.id != "cache-open" && row.label != "App cache folder"),
            "Svelte has no App cache folder button"
        );

        let trash = by_id("trash");
        assert_eq!(trash.hint, "0 MiB", "Trash is value-only, no suffix text");
        assert!(!trash.enabled, "Empty is disabled when Trash is 0");
        assert_eq!(trash.action, "Empty");

        assert_eq!(
            by_id("unused").hint,
            "Installed to support apps that are gone now."
        );
        assert_eq!(by_id("unused").action, "Review");
        assert!(!by_id("unused:a").checked);
        assert!(by_id("unused:b").checked);
        let remove = by_id("unused-remove:7");
        assert!(remove.enabled);
        assert_eq!(remove.action, "Remove 1 selected");
        assert_eq!(
            remove.detail,
            "Remove these unused dependencies? b. Only the selected packages will be removed."
        );

        // Unmeasured state: no cache rows, no unused sub-list, Trash
        // unknown (None) stays enabled as in Svelte (trash !== 0).
        let bare = free_up_rows([None, None, None], &None, &None, &[], 0);
        assert_eq!(bare.len(), 4, "the four Free up space rows only");
        assert!(bare.iter().find(|row| row.id == "trash").unwrap().enabled);
        assert_eq!(
            bare[0].hint,
            "Unavailable · BOS keeps the last 3 versions of each package."
        );
    }

    #[test]
    fn breakdown_rows_measure_only_until_measured() {
        let unmeasured = breakdown_rows(None, Some(100));
        assert_eq!(unmeasured.len(), 1);
        assert_eq!(unmeasured[0].id, "breakdown");
        assert_eq!(unmeasured[0].label, "Measure folders");
        assert_eq!(unmeasured[0].hint, "Takes a moment on a full disk.");
        assert_eq!(unmeasured[0].action, "Measure");

        let measured = breakdown_rows(
            Some([
                ("System directories", Some(20 * 1024 * 1024)),
                ("Your files", None),
                ("System snapshots", Some(999)),
            ]),
            Some(100),
        );
        assert!(
            measured.iter().all(|row| row.id != "breakdown"),
            "no Measure row alongside measured entries"
        );
        assert_eq!(measured.len(), 4);
        assert_eq!(measured[0].label, "System directories");
        assert_eq!(measured[0].value, "20 MiB");
        assert_eq!(measured[1].value, "Unavailable");
        assert_eq!(
            measured[2].value, "Shared with the system",
            "snapshots over the disk used total show the shared note"
        );
        assert_eq!(
            measured[3].label,
            "Snapshots share space with the system, so these numbers overlap. Folders only the system can read aren't counted."
        );
    }

    #[test]
    fn storage_actions_are_bare_ghost_buttons_below_the_cards() {
        let block = storage_actions_block();
        assert_eq!(block.kind, "bare");
        assert_eq!(block.rows.len(), 1);
        let row = &block.rows[0];
        assert_eq!(row.kind, "foot");
        assert_eq!(row.id, "storage-actions");
        assert_eq!(row.label, "Refresh");
        assert_eq!(row.value, "Open your files");
        assert_eq!(row.tag, "ghost");
    }

    #[test]
    fn channel_block_selects_each_track_with_its_svelte_blurb() {
        for (current, selected, blurb) in [
            ("stable", 0, "Finished releases. The safest choice."),
            (
                "beta",
                1,
                "Releases being tested before they become stable.",
            ),
            (
                "dev",
                2,
                "Every change as soon as it is made. Newest, and sometimes broken.",
            ),
        ] {
            let block = channel_block("channel", "channel-update", Ok(current.into()));
            assert_eq!(block.title, "Bread apps channel");
            assert_eq!(
                block.hint,
                "How new the bread apps you get are. Nothing changes until you update."
            );
            let seg = &block.rows[0];
            assert_eq!(seg.kind, "segrow", "{current}: segmented on its own row");
            assert_eq!(seg.id, "channel");
            assert_eq!(seg.options, ["Stable", "Beta", "Development"]);
            assert_eq!(seg.selected, selected, "{current} selected");
            assert_eq!(seg.label, "", "no Channel label beside the segments");
            assert_eq!(block.rows[1].kind, "hint");
            assert_eq!(block.rows[1].label, blurb, "{current} blurb");
            let update = &block.rows[2];
            assert_eq!(update.kind, "leftbutton");
            assert_eq!(update.action, "Update bread apps now");
            assert_eq!(update.tag, "solid", ".btn.small, not ghost");
        }

        // Unknown track strings (the Tauri parser returns the raw lowered
        // value for an unrecognized "current track:" line): nothing
        // selected, no blurb, matching BLURBS[current] ?? "".
        let unknown = channel_block("channel", "channel-update", Ok("nightly".into()));
        assert_eq!(unknown.rows[0].selected, -1);
        assert_eq!(unknown.rows.len(), 2, "segrow plus the update button only");

        let failed = channel_block(
            "channel",
            "channel-update",
            Err("Couldn't read the update channel: boom".into()),
        );
        assert_eq!(failed.rows[0].kind, "hint");
        assert_eq!(
            failed.rows[0].label,
            "Couldn't read the update channel: boom"
        );
    }

    #[test]
    fn device_firmware_block_groups_certificates_and_foot_buttons() {
        let devices = vec![
            fw("Hub", "88.16", false),
            fw("KEK CA", "2023", true),
            fw("Integrated Camera", "10.7", false),
            fw("Option ROM UEFI CA", "2023", true),
            fw("System Firmware", "1662189609", false),
            fw("UEFI dbx", "0", true),
            fw("Windows UEFI CA", "2023", true),
        ];
        let block =
            device_firmware_block(&devices, "firmware", "firmware-databases", "firmware-foot");
        let labels: Vec<&str> = block.rows.iter().map(|row| row.label.as_str()).collect();
        assert_eq!(
            labels,
            [
                "Hub",
                "Integrated Camera",
                "System Firmware",
                "Secure Boot certificate lists (4)",
                "Check for firmware updates",
            ],
            "certificates are not main-list rows; count is the grouped entries"
        );
        assert_eq!(block.rows[0].hint, "Version 88.16");
        assert_eq!(block.rows[2].hint, "Version 1662189609");
        let disclosure = &block.rows[3];
        assert_eq!(disclosure.kind, "disclosure");
        assert_eq!(
            disclosure.action, "Show",
            "closed by default, as in Firmware.svelte"
        );

        let foot = block.rows.last().unwrap();
        assert_eq!(foot.kind, "firmware-foot");
        assert_eq!(foot.label, "Check for firmware updates");
        assert_eq!(foot.value, "Install firmware updates");
        assert!(foot.enabled && foot.secondary_enabled);

        // Open disclosure: muted paragraph then certificate rows, each
        // with the full Version text from Firmware.svelte.
        disclosure_state()
            .lock()
            .unwrap()
            .insert("test-fwdb".into(), true);
        let open = device_firmware_block(&devices, "test", "test-fwdb", "test-foot");
        disclosure_state().lock().unwrap().remove("test-fwdb");
        let labels: Vec<&str> = open.rows.iter().map(|row| row.label.as_str()).collect();
        assert_eq!(
            labels[4],
            "Lists of trusted and revoked boot software. They update together with the firmware."
        );
        assert_eq!(
            &labels[5..9],
            [
                "KEK CA",
                "Option ROM UEFI CA",
                "UEFI dbx",
                "Windows UEFI CA"
            ]
        );
        assert_eq!(open.rows[5].hint, "Version 2023");

        // No devices at all: Install is absent (Firmware.svelte renders it
        // only when devices?.length), Check always present.
        let empty = device_firmware_block(&[], "firmware", "firmware-databases", "firmware-foot");
        assert_eq!(
            empty.rows[0].label,
            "No parts of this computer can update their firmware from here."
        );
        let foot = empty.rows.last().unwrap();
        assert_eq!(foot.label, "Check for firmware updates");
        assert_eq!(foot.value, "", "no Install button without devices");

        // Certificates only: main list reads empty, but Install stays
        // because devices?.length counts every listed device.
        let certs_only = device_firmware_block(
            &[fw("KEK CA", "2023", true)],
            "firmware",
            "firmware-databases",
            "firmware-foot",
        );
        assert_eq!(
            certs_only.rows[0].label,
            "No parts of this computer can update their firmware from here."
        );
        assert_eq!(
            certs_only.rows[1].label,
            "Secure Boot certificate lists (1)"
        );
        assert_eq!(
            certs_only.rows.last().unwrap().value,
            "Install firmware updates"
        );
    }

    #[test]
    fn updates_hero_block_matches_svelte_hero_states() {
        // Ready: counts, snapshot note, kernel and firmware sentence in
        // Updates.svelte's summary order, download tile, both actions.
        let ready = updates_hero_block(
            3,
            3,
            14,
            false,
            false,
            true,
            " · a safety snapshot is taken first",
        );
        assert_eq!(ready.title, "6 updates ready");
        assert_eq!(
            ready.hint,
            "3 system packages and 3 bread apps · a safety snapshot is taken first · includes a new kernel, restart after. 14 firmware devices can be checked on the Firmware page."
        );
        assert_eq!(ready.icon, crate::icons::commands("download"));
        assert_eq!(ready.action, "Update everything");
        assert!(ready.primary);
        assert_eq!(ready.value, "Check again");
        assert_eq!(ready.tag, "update-hero");

        // A failed check with nothing pending is never "up to date" and
        // takes the alert tile (heroState in updateHero.ts).
        let failed = updates_hero_block(0, 0, 0, true, true, false, "");
        assert_eq!(failed.title, "Couldn't check for updates");
        assert_eq!(
            failed.hint,
            "BOS couldn't check system packages and bread apps. Check your connection and try again. Details are below."
        );
        assert_eq!(failed.icon, crate::icons::commands("alert"));
        assert_eq!(failed.action, "");

        // Firmware-only keeps the download tile and the primary action.
        let firmware_only = updates_hero_block(0, 0, 14, false, false, false, "");
        assert_eq!(firmware_only.title, "No package updates");
        assert_eq!(
            firmware_only.hint,
            "14 firmware devices can be checked on the Firmware page."
        );
        assert_eq!(firmware_only.icon, crate::icons::commands("download"));
        assert_eq!(firmware_only.action, "Update everything");

        // Current is the only check-tile headline, with no primary action.
        let current = updates_hero_block(0, 0, 0, false, false, false, "");
        assert_eq!(current.title, "You're up to date");
        assert_eq!(current.icon, crate::icons::commands("check"));
        assert_eq!(current.action, "");

        // A package total reads ready even when the other check failed.
        let ready_despite_error = updates_hero_block(1, 0, 0, false, true, false, "");
        assert_eq!(ready_despite_error.title, "1 update ready");
        assert_eq!(ready_despite_error.icon, crate::icons::commands("download"));
    }

    #[test]
    fn bakery_update_rows_use_the_svelte_short_version() {
        let row = bakery_update_row(&crate::updates::Pending {
            name: "bos-settings".into(),
            current: "0.9.0".into(),
            latest: "0.9.1-dev.20261002094801+63126c4".into(),
        });
        assert_eq!(row.id, "upd:bakery:bos-settings");
        assert_eq!(row.label, "bos-settings");
        assert_eq!(row.hint, "Version 0.9.1 (dev build)");
        assert_eq!(row.action, "Update");
    }

    #[test]
    fn disclosure_defaults_are_memoized_so_first_toggle_opens() {
        let id = "test-disclosure-default";
        disclosure_state().lock().unwrap().remove(id);
        assert!(!disclosure_open(id, false));
        // A later read with a different default keeps the rendered state,
        // so the toggle handler flips it on the first click.
        assert!(!disclosure_open(id, true));
        disclosure_state().lock().unwrap().remove(id);
        assert!(disclosure_open(id, true));
        disclosure_state().lock().unwrap().remove(id);
    }

    #[test]
    fn short_version_matches_firmware_device_list() {
        assert_eq!(
            short_version("0.9.1-dev.20261002094801+63126c4"),
            "Version 0.9.1 (dev build)"
        );
        assert_eq!(short_version("1.2.3-beta.4"), "Version 1.2.3 (beta build)");
        assert_eq!(short_version("2023"), "Version 2023");
        assert_eq!(short_version("5L1QKXF7"), "Version 5");
        assert_eq!(short_version("unknown"), "unknown");
        assert_eq!(short_version(""), "");
    }
}
#[cfg(test)]
mod shell_tests {
    use super::*;

    #[test]
    fn knead_only_shows_what_it_has() {
        let block = |title: &str, ids: &[&str]| Block {
            title: title.into(),
            rows: ids.iter().map(|id| toggle(id, id, "", false)).collect(),
            ..Block::default()
        };
        let mut page = Page::default();
        page.blocks = vec![
            block("screen", &["scale:eDP-1", "turn:eDP-1", "vrr:eDP-1"]),
            block("night", &["night-light"]),
            block("empty", &[]),
        ];
        leave_out_for_knead(&mut page);
        let left: Vec<_> = page
            .blocks
            .iter()
            .map(|b| (b.title.as_str(), b.rows.len()))
            .collect();
        assert_eq!(left, [("screen", 1), ("empty", 0)]);
    }

    #[test]
    fn network_shell_is_the_svelte_scanning_state() {
        let page = shell("network");
        assert_eq!(page.crumb, "Connect");
        assert_eq!(page.title, "Wi-Fi & network");
        assert_eq!(page.blocks.len(), 2);
        assert_eq!(page.blocks[0].kind, "hero");
        assert_eq!(page.blocks[0].title, "Checking…");
        assert_eq!(page.blocks[0].hint, "Looking at your connections.");
        assert_eq!(page.blocks[1].kind, "group");
        assert_eq!(page.blocks[1].title, "Nearby networks · scanning…");
        assert_eq!(page.blocks[1].rows.len(), 1);
        assert_eq!(page.blocks[1].rows[0].kind, "hint");
        assert_eq!(page.blocks[1].rows[0].label, "Looking for networks…");
    }

    #[test]
    fn slow_pages_have_their_svelte_loading_states() {
        let updates = shell("updates");
        assert_eq!(updates.title, "Updates");
        assert_eq!(updates.blocks[0].kind, "hero");
        assert_eq!(updates.blocks[0].title, "Checking for updates…");
        assert_eq!(updates.blocks[0].hint, "This takes a few seconds.");

        let storage = shell("storage");
        assert_eq!(storage.title, "Storage");
        assert_eq!(storage.blocks[0].kind, "note");
        assert_eq!(storage.blocks[0].value, "Measuring storage…");

        for id in ["bluetooth", "firmware", "channel"] {
            let page = shell(id);
            assert_eq!(page.blocks[0].kind, "note", "{id}");
            assert_eq!(page.blocks[0].value, "Loading…", "{id}");
        }
        assert_eq!(shell("bluetooth").title, "Bluetooth");
        assert_eq!(
            shell("bluetooth").lede,
            "Your devices, with battery where they report it."
        );
    }

    #[test]
    fn every_sidebar_spec_page_has_a_shell_header() {
        for id in [
            "network",
            "bluetooth",
            "sharing",
            "displays",
            "sound",
            "power",
            "mouse",
            "keyboard",
            "printers",
            "desktop",
            "lock",
            "notifications",
            "defaults",
            "getapps",
            "startup",
            "updates",
            "restore",
            "storage",
            "memory",
            "privacy",
            "users",
            "datetime",
            "a11y",
        ] {
            let page = shell(id);
            assert!(!page.title.is_empty(), "{id} shell has no title");
            assert!(!page.blocks.is_empty(), "{id} shell has no blocks");
        }
        // Unknown ids keep load's fallback shape instead of panicking.
        let fallback = shell("nope");
        assert_eq!(fallback.title, "nope");
        assert_eq!(fallback.blocks[0].value, "Loading…");
    }

    #[test]
    fn shell_meta_matches_builder_meta_for_cheap_pages() {
        // users() only reads local files, so its real header is cheap to
        // compare against the shell's copy.
        let real = users();
        let shown = shell("users");
        assert_eq!(shown.crumb, real.crumb);
        assert_eq!(shown.title, real.title);
        assert_eq!(shown.lede, real.lede);
    }
}
