//! Settings search for the Slint prototype, ported from the shipping
//! Svelte palette (`frontend/src/lib/search.ts` and
//! `SearchPalette.svelte`, BSET-137).
//!
//! The index is the Svelte search index with each destination resolved to
//! a Slint page id, plus a page entry per sidebar item. Scoring mirrors
//! `searchSettings` exactly: exact label, label prefix, whole token,
//! token prefix, then a small edit distance for longer words. A hit
//! carries the setting label to focus; `focus_in_page` resolves that
//! label to the block that holds it on the loaded Slint page, so hub
//! aliases land on their section instead of the parent page top.

use crate::pagedata::Page;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct SearchHit {
    pub label: String,
    pub context: String,
    /// Slint page id to open.
    pub page: String,
    /// Setting label to focus on that page, empty for page-level hits.
    pub target: String,
}

#[derive(Debug)]
struct Curated {
    page: &'static str,
    tab: &'static str,
    label: &'static str,
    keywords: &'static str,
    target: &'static str,
}

/// The Svelte SEARCH_INDEX table, in source order.
const CURATED: &[Curated] = &[
    // The same settings in the words people use for them.
    Curated { page: "appearance", tab: "text", label: "Make text bigger or smaller", keywords: "bigger smaller larger font letters size zoom read", target: "" },
    Curated { page: "mouse", tab: "", label: "Touchpad", keywords: "trackpad touchpad two finger scrolling gestures tap", target: "Touchpad" },
    Curated { page: "keyboard", tab: "", label: "Keyboard shortcuts", keywords: "shortcuts shortcut hotkeys hotkey keybinds keybindings key combination super", target: "" },
    Curated { page: "power", tab: "", label: "Turn off the screen after", keywords: "screen timeout time out sleep blank idle stays on display", target: "Turn off the screen after" },
    Curated { page: "power", tab: "", label: "Sleep after", keywords: "suspend standby timeout hibernate", target: "Sleep after" },
    Curated { page: "network", tab: "", label: "Turn Wi-Fi off", keywords: "airplane flight mode offline wireless disable internet", target: "" },
    Curated { page: "storage", tab: "", label: "Free up space", keywords: "delete files remove clear disk full junk trash bin cleanup", target: "" },
    Curated { page: "sharing", tab: "", label: "Remote login (SSH)", keywords: "ssh sshd remote terminal server access", target: "Remote login (SSH)" },
    Curated { page: "about", tab: "", label: "System information", keywords: "kernel linux version specs hardware ram processor graphics hostname", target: "" },
    Curated { page: "getapps", tab: "", label: "Remove an app", keywords: "uninstall delete remove programs software", target: "" },
    Curated { page: "getapps", tab: "", label: "Install an app", keywords: "download programs software store flatpak flathub aur pacman", target: "" },
    Curated { page: "sound", tab: "", label: "Volume", keywords: "louder quieter speakers headphones audio microphone mic", target: "" },
    Curated { page: "displays", tab: "", label: "Second screen", keywords: "external monitor projector tv hdmi mirror extend dual", target: "" },
    Curated { page: "users", tab: "", label: "Change your password", keywords: "password login account passcode", target: "" },
    Curated { page: "restore", tab: "", label: "Undo an update", keywords: "go back rollback roll revert broken restore earlier", target: "" },
    Curated { page: "datetime", tab: "", label: "Language and region", keywords: "language region locale time zone clock 24 hour", target: "" },
    Curated { page: "defaults", tab: "", label: "Default browser", keywords: "open links web browser email default", target: "" },
    Curated { page: "storage", tab: "", label: "Storage", keywords: "disk space cache clean trash downloads", target: "App caches" },
    Curated { page: "sharing", tab: "", label: "Sharing", keywords: "localsend kde connect phone ssh remote login", target: "" },
    Curated { page: "notifications", tab: "", label: "Notifications", keywords: "history alerts banners notification do not disturb dnd quiet hours lock screen app apps per-app", target: "" },
    Curated { page: "mouse", tab: "", label: "Mouse & touchpad", keywords: "focus natural scrolling pointer tap to click tap clicking scroll speed buttons", target: "" },
    Curated { page: "keyboard", tab: "layout", label: "Keyboard layout", keywords: "language xkb qwerty azerty dvorak", target: "Keyboard layout" },
    Curated { page: "appearance", tab: "appearance", label: "Gaps between windows", keywords: "gaps between windows", target: "Gaps between windows" },
    Curated { page: "appearance", tab: "appearance", label: "Gaps around the edge", keywords: "gaps around the edge", target: "Gaps around the edge" },
    Curated { page: "appearance", tab: "appearance", label: "Border width", keywords: "border width", target: "Border width" },
    Curated { page: "appearance", tab: "appearance", label: "Active border", keywords: "active border", target: "Active border" },
    Curated { page: "appearance", tab: "appearance", label: "Inactive border", keywords: "inactive border", target: "Inactive border" },
    Curated { page: "appearance", tab: "appearance", label: "Layout", keywords: "layout", target: "Layout" },
    Curated { page: "appearance", tab: "appearance", label: "Resize by dragging the border", keywords: "resize by dragging the border", target: "Resize by dragging the border" },
    Curated { page: "appearance", tab: "appearance", label: "Corner rounding", keywords: "corner rounding", target: "Corner rounding" },
    Curated { page: "appearance", tab: "appearance", label: "Blur", keywords: "blur", target: "Blur" },
    Curated { page: "appearance", tab: "appearance", label: "Blur size", keywords: "blur size", target: "Blur size" },
    Curated { page: "appearance", tab: "appearance", label: "Blur quality", keywords: "blur quality", target: "Blur quality" },
    Curated { page: "appearance", tab: "appearance", label: "Shadows", keywords: "shadows", target: "Shadows" },
    Curated { page: "appearance", tab: "appearance", label: "Shadow size", keywords: "shadow size", target: "Shadow size" },
    Curated { page: "keyboard", tab: "layout", label: "Keyboard layout", keywords: "keyboard layout", target: "Keyboard layout" },
    Curated { page: "mouse", tab: "", label: "Focus", keywords: "focus", target: "Focus" },
    Curated { page: "mouse", tab: "", label: "Natural scrolling", keywords: "natural scrolling", target: "Natural scrolling" },
    Curated { page: "keyboard", tab: "keybinds", label: "Main modifier key", keywords: "main modifier key default mods default mods", target: "Main modifier key" },
    Curated { page: "keyboard", tab: "keybinds", label: "Active layout", keywords: "active layout", target: "Active layout" },
    Curated { page: "displays", tab: "nightlight", label: "Night light", keywords: "night light", target: "Night light" },
    Curated { page: "displays", tab: "nightlight", label: "When", keywords: "when", target: "When" },
    Curated { page: "displays", tab: "nightlight", label: "From", keywords: "from", target: "From" },
    Curated { page: "displays", tab: "nightlight", label: "To", keywords: "to", target: "To" },
    Curated { page: "displays", tab: "nightlight", label: "Warmth", keywords: "warmth", target: "Warmth" },
    Curated { page: "displays", tab: "hyprland", label: "Resolution", keywords: "resolution", target: "Resolution" },
    Curated { page: "displays", tab: "hyprland", label: "Scale", keywords: "scale", target: "Scale" },
    Curated { page: "displays", tab: "hyprland", label: "Rotation", keywords: "rotation", target: "Rotation" },
    Curated { page: "displays", tab: "hyprland", label: "Adaptive sync", keywords: "adaptive sync", target: "Adaptive sync" },
    Curated { page: "power", tab: "", label: "Brightness", keywords: "brightness screen brightness screen brightness", target: "Brightness" },
    Curated { page: "power", tab: "", label: "Protect battery", keywords: "protect battery", target: "Protect battery" },
    Curated { page: "power", tab: "", label: "Start charging below", keywords: "start charging below", target: "Start charging below" },
    Curated { page: "power", tab: "", label: "Stop charging at", keywords: "stop charging at", target: "Stop charging at" },
    Curated { page: "sound", tab: "", label: "Mute", keywords: "mute", target: "Mute" },
    Curated { page: "desktop", tab: "breadbar", label: "Font", keywords: "font", target: "Font" },
    Curated { page: "desktop", tab: "breadbar", label: "Text size", keywords: "text size font size font size", target: "Text size" },
    Curated { page: "desktop", tab: "breadbar", label: "Corner rounding", keywords: "corner rounding", target: "Corner rounding" },
    Curated { page: "desktop", tab: "breadbar", label: "Inner padding", keywords: "inner padding", target: "Inner padding" },
    Curated { page: "desktop", tab: "breadbar", label: "Workspace number size", keywords: "workspace number size number size number size", target: "Workspace number size" },
    Curated { page: "desktop", tab: "breadbar", label: "Inactive workspaces", keywords: "inactive workspaces inactive dimness inactive dimness", target: "Inactive workspaces" },
    Curated { page: "desktop", tab: "breadbar", label: "Gap between status items", keywords: "gap between status items gap between stats gap between stats", target: "Gap between status items" },
    Curated { page: "desktop", tab: "breadbar", label: "Tray icon size", keywords: "tray icon size", target: "Tray icon size" },
    Curated { page: "desktop", tab: "breadbar", label: "Notification corner rounding", keywords: "notification corner rounding notification rounding notification rounding", target: "Notification corner rounding" },
    Curated { page: "lock", tab: "", label: "Background", keywords: "background", target: "Background" },
    Curated { page: "lock", tab: "", label: "Picture", keywords: "picture image image", target: "Picture" },
    Curated { page: "lock", tab: "", label: "Clock format", keywords: "clock format", target: "Clock format" },
    Curated { page: "lock", tab: "", label: "Font", keywords: "font", target: "Font" },
    Curated { page: "lock", tab: "", label: "After a wrong password, wait", keywords: "after a wrong password, wait wrong-password timeout (ms) wrong-password timeout (ms)", target: "After a wrong password, wait" },
    Curated { page: "desktop", tab: "breadshot", label: "Save to", keywords: "save to save directory save directory", target: "Save to" },
    Curated { page: "desktop", tab: "breadshot", label: "Show a notification", keywords: "show a notification silent (no notifications) silent (no notifications)", target: "Show a notification" },
    Curated { page: "desktop", tab: "breadshot", label: "Freeze the screen while selecting", keywords: "freeze the screen while selecting freeze screen during select freeze screen during select", target: "Freeze the screen while selecting" },
    Curated { page: "desktop", tab: "breadshot", label: "Notification stays for", keywords: "notification stays for notification timeout (ms) notification timeout (ms)", target: "Notification stays for" },
    Curated { page: "desktop", tab: "breadshot", label: "File name", keywords: "file name filename date format filename date format", target: "File name" },
    Curated { page: "desktop", tab: "breadpad", label: "New notes start as", keywords: "new notes start as default note type default note type", target: "New notes start as" },
    Curated { page: "desktop", tab: "breadpad", label: "Remember the workspace", keywords: "remember the workspace tag with active workspace tag with active workspace", target: "Remember the workspace" },
    Curated { page: "desktop", tab: "breadpad", label: "Snooze choices", keywords: "snooze choices snooze options snooze options", target: "Snooze choices" },
    Curated { page: "desktop", tab: "breadpad", label: "Archive finished notes after", keywords: "archive finished notes after archive after (days) archive after (days)", target: "Archive finished notes after" },
    Curated { page: "desktop", tab: "breadpad", label: "Sorting model", keywords: "sorting model onnx model onnx model", target: "Sorting model" },
    Curated { page: "desktop", tab: "breadpad", label: "Model tokenizer", keywords: "model tokenizer tokenizer tokenizer", target: "Model tokenizer" },
    Curated { page: "desktop", tab: "breadpad", label: "Ask a local AI model (Ollama)", keywords: "ask a local ai model (ollama) use ollama use ollama", target: "Ask a local AI model (Ollama)" },
    Curated { page: "desktop", tab: "breadpad", label: "Ollama address", keywords: "ollama address endpoint endpoint", target: "Ollama address" },
    Curated { page: "desktop", tab: "breadpad", label: "Ollama model", keywords: "ollama model model model", target: "Ollama model" },
    Curated { page: "desktop", tab: "breadpad", label: "Only trust it above", keywords: "only trust it above confidence threshold confidence threshold", target: "Only trust it above" },
    Curated { page: "desktop", tab: "breadpad", label: "Morning reminders at", keywords: "morning reminders at default morning time default morning time", target: "Morning reminders at" },
    Curated { page: "desktop", tab: "breadpad", label: "Still show a missed reminder for (minutes)", keywords: "still show a missed reminder for (minutes) missed grace (minutes) missed grace (minutes)", target: "Still show a missed reminder for (minutes)" },
    Curated { page: "desktop", tab: "breadpad", label: "Add reminders to my calendar", keywords: "add reminders to my calendar sync to calendar sync to calendar", target: "Add reminders to my calendar" },
    Curated { page: "desktop", tab: "breadpad", label: "Calendar address", keywords: "calendar address caldav url caldav url", target: "Calendar address" },
    Curated { page: "desktop", tab: "breadpad", label: "Username", keywords: "username", target: "Username" },
    Curated { page: "desktop", tab: "breadpad", label: "Password", keywords: "password", target: "Password" },
    Curated { page: "desktop", tab: "breadsearch", label: "Add new and changed files", keywords: "add new and changed files enabled enabled", target: "Add new and changed files" },
    Curated { page: "desktop", tab: "breadsearch", label: "Keep going on battery", keywords: "keep going on battery index while on battery index while on battery", target: "Keep going on battery" },
    Curated { page: "desktop", tab: "breadsearch", label: "Speed up with", keywords: "speed up with search acceleration search acceleration", target: "Speed up with" },
    Curated { page: "desktop", tab: "breadsearch", label: "Skip files bigger than (MB)", keywords: "skip files bigger than (mb) max file size (mb) max file size (mb)", target: "Skip files bigger than (MB)" },
    Curated { page: "desktop", tab: "breadsearch", label: "Results to show", keywords: "results to show result limit result limit", target: "Results to show" },
    Curated { page: "desktop", tab: "breadsearch", label: "Preview length (characters)", keywords: "preview length (characters) snippet length snippet length", target: "Preview length (characters)" },
    Curated { page: "desktop", tab: "breadsearch", label: "Folders to search", keywords: "folders to search folders to index folders to index", target: "Folders to search" },
    Curated { page: "desktop", tab: "breadsearch", label: "Skip these folders", keywords: "skip these folders excluded folders excluded folders", target: "Skip these folders" },
    Curated { page: "desktop", tab: "breadsearch", label: "File types", keywords: "file types file extensions file extensions", target: "File types" },
    Curated { page: "memory", tab: "", label: "Mode", keywords: "mode monitor automatic management mode", target: "Mode" },
    Curated { page: "memory", tab: "", label: "Starting point", keywords: "profile monitor desktop headless server starting point", target: "Starting point" },
    Curated { page: "memory", tab: "", label: "Never touch", keywords: "never touch protected workloads protection", target: "Never touch" },
    Curated { page: "memory", tab: "", label: "Let the daemon run queued jobs", keywords: "background jobs queued jobs admission", target: "Let the daemon run queued jobs" },
    Curated { page: "desktop", tab: "bread", label: "Log level", keywords: "log level", target: "Log level" },
    Curated { page: "desktop", tab: "bread", label: "Socket path", keywords: "socket path", target: "Socket path" },
    Curated { page: "desktop", tab: "bread", label: "Entry point", keywords: "entry point", target: "Entry point" },
    Curated { page: "desktop", tab: "bread", label: "Module path", keywords: "module path", target: "Module path" },
    Curated { page: "desktop", tab: "bread", label: "Load built-in modules", keywords: "load built-in modules", target: "Load built-in modules" },
    Curated { page: "desktop", tab: "bread", label: "Disabled modules", keywords: "disabled modules", target: "Disabled modules" },
    Curated { page: "desktop", tab: "bread", label: "Hyprland", keywords: "hyprland", target: "Hyprland" },
    Curated { page: "desktop", tab: "bread", label: "udev (devices)", keywords: "udev (devices)", target: "udev (devices)" },
    Curated { page: "desktop", tab: "bread", label: "udev subsystems", keywords: "udev subsystems", target: "udev subsystems" },
    Curated { page: "desktop", tab: "bread", label: "Power", keywords: "power", target: "Power" },
    Curated { page: "desktop", tab: "bread", label: "Power poll interval (s)", keywords: "power poll interval (s)", target: "Power poll interval (s)" },
    Curated { page: "desktop", tab: "bread", label: "Network", keywords: "network", target: "Network" },
    Curated { page: "desktop", tab: "bread", label: "Bluetooth", keywords: "bluetooth", target: "Bluetooth" },
    Curated { page: "desktop", tab: "bread", label: "Dedup window (ms)", keywords: "dedup window (ms)", target: "Dedup window (ms)" },
    Curated { page: "desktop", tab: "bread", label: "Default timeout (ms)", keywords: "default timeout (ms)", target: "Default timeout (ms)" },
    Curated { page: "desktop", tab: "bread", label: "Default urgency", keywords: "default urgency", target: "Default urgency" },
    Curated { page: "desktop", tab: "bread", label: "notify-send path", keywords: "notify-send path", target: "notify-send path" },
    Curated { page: "restore", tab: "backup", label: "Folder", keywords: "backup folder drive usb local path", target: "Folder" },
    Curated { page: "restore", tab: "backup", label: "Back up to", keywords: "backup destination another computer ssh sftp server", target: "Back up to" },
    Curated { page: "restore", tab: "backup", label: "How often", keywords: "backup schedule daily weekly automatic", target: "How often" },
    Curated { page: "network", tab: "breadcrumbs", label: "Places", keywords: "places profiles location home school work breadcrumbs switch automatically", target: "Places" },
    Curated { page: "network", tab: "advanced", label: "DNS", keywords: "dns cloudflare quad9 google servers", target: "DNS" },
    Curated { page: "network", tab: "advanced", label: "Tailscale exit node", keywords: "exit node tailscale", target: "Tailscale exit node" },
    Curated { page: "network", tab: "advanced", label: "Sign-in page check", keywords: "captive portal connectivity check url", target: "Sign-in page check" },
    Curated { page: "network", tab: "advanced", label: "Reachability check", keywords: "ping host", target: "Reachability check" },
    Curated { page: "network", tab: "advanced", label: "Give up joining a network after", keywords: "connection timeout wait", target: "Give up joining a network after" },
    Curated { page: "network", tab: "advanced", label: "Check the connection every", keywords: "connectivity interval watch", target: "Check the connection every" },
    Curated { page: "network", tab: "advanced", label: "More connection settings", keywords: "connection editor ip proxy static ethernet", target: "More connection settings" },
    Curated { page: "a11y", tab: "", label: "Zoom", keywords: "zoom magnifier magnify enlarge", target: "Zoom" },
    Curated { page: "home", tab: "", label: "Home", keywords: "search overview status", target: "" },
    Curated { page: "network", tab: "", label: "Wi-Fi", keywords: "wifi ssid password scan radio ethernet hotspot dns", target: "" },
    Curated { page: "network", tab: "vpn", label: "VPN", keywords: "vpn wireguard openvpn tunnel import conf ovpn other connections", target: "" },
    Curated { page: "network", tab: "", label: "Saved networks", keywords: "wifi known ssid forget password hidden network", target: "" },
    Curated { page: "bluetooth", tab: "", label: "Bluetooth", keywords: "bluetooth headphones pair scan mouse keyboard", target: "" },
    Curated { page: "displays", tab: "", label: "Displays", keywords: "monitor scale resolution arrange rotate vrr hyprland breadmon", target: "" },
    Curated { page: "displays", tab: "nightlight", label: "Night light", keywords: "night light hyprsunset temperature warmth sunset", target: "" },
    Curated { page: "appearance", tab: "", label: "Wallpaper", keywords: "wallpaper theme palette colours breadpaper accent per monitor multi monitor background", target: "" },
    Curated { page: "appearance", tab: "shelltheme", label: "Shell theme", keywords: "shell theme breadbar breadbox bar launcher style liquid motion glass workbench spotlight layout animation", target: "" },
    Curated { page: "appearance", tab: "shelltheme", label: "Theme", keywords: "theme dark mode light mode dark theme light theme night mode daylight night color colour scheme colours appearance look and feel style", target: "" },
    Curated { page: "appearance", tab: "text", label: "Text size", keywords: "text size font size larger smaller", target: "" },
    Curated { page: "appearance", tab: "text", label: "Font", keywords: "font family typeface", target: "" },
    Curated { page: "appearance", tab: "appearance", label: "Windows", keywords: "gaps blur rounding border shadow tiling dwindle", target: "" },
    Curated { page: "sound", tab: "", label: "Sound", keywords: "volume mute microphone output input speaker pavucontrol", target: "" },
    Curated { page: "power", tab: "", label: "Battery & power", keywords: "battery brightness charge tlp suspend idle lid", target: "" },
    Curated { page: "input", tab: "", label: "Keyboard", keywords: "keybind shortcut layout shortcut keys", target: "" },
    Curated { page: "input", tab: "ime", label: "Input method", keywords: "fcitx5 ime cjk chinese japanese korean", target: "" },
    Curated { page: "input", tab: "accessibility", label: "Accessibility", keywords: "orca screen reader zoom magnifier orca", target: "" },
    Curated { page: "desktop", tab: "", label: "Bar", keywords: "breadbar modules clock tray workspaces", target: "" },
    Curated { page: "desktop", tab: "breadbox", label: "Launcher", keywords: "breadbox launcher apps", target: "" },
    Curated { page: "desktop", tab: "breadlock", label: "Lock screen", keywords: "lock greet breadlock idle", target: "" },
    Curated { page: "desktop", tab: "breadshot", label: "Screenshots", keywords: "screenshot grim slurp breadshot", target: "" },
    Curated { page: "desktop", tab: "autostart", label: "Startup apps", keywords: "autostart login startup", target: "" },
    Curated { page: "desktop", tab: "breadclip", label: "Clipboard", keywords: "clipboard history breadclip", target: "" },
    Curated { page: "desktop", tab: "breadpad", label: "Notes", keywords: "breadpad notes calendar caldav", target: "" },
    Curated { page: "desktop", tab: "breadsearch", label: "File search", keywords: "breadsearch breadmill index", target: "" },
    Curated { page: "desktop", tab: "bread", label: "Daemon", keywords: "breadd daemon adapters lua", target: "" },
    Curated { page: "apps", tab: "", label: "Default apps", keywords: "browser terminal pdf mime default", target: "" },
    Curated { page: "apps", tab: "optional", label: "Optional software", keywords: "steam flatpak libreoffice", target: "" },
    Curated { page: "apps", tab: "printing", label: "Printing", keywords: "cups printer", target: "" },
    Curated { page: "privacy", tab: "", label: "Firewall", keywords: "firewall ufw port allow", target: "" },
    Curated { page: "privacy", tab: "bugs", label: "Bug reports", keywords: "bug report crash freeze breadbug send privacy telemetry diagnostics problem", target: "" },
    Curated { page: "privacy", tab: "users", label: "Users", keywords: "users password account", target: "" },
    Curated { page: "system", tab: "", label: "Updates", keywords: "update bakery pacman firmware nvidia", target: "" },
    Curated { page: "system", tab: "packages", label: "Packages", keywords: "packages bakery install", target: "" },
    Curated { page: "system", tab: "aur", label: "AUR", keywords: "aur yay", target: "" },
    Curated { page: "system", tab: "snapshots", label: "Snapshots", keywords: "snapper snapshot rollback grub", target: "" },
    Curated { page: "system", tab: "backup", label: "Backup", keywords: "restic backup restore", target: "" },
    Curated { page: "system", tab: "channel", label: "Bakery channel", keywords: "track stable beta dev bakery", target: "" },
    Curated { page: "about", tab: "", label: "About", keywords: "hostname kernel cpu gpu about machine", target: "" },
    Curated { page: "about", tab: "datetime", label: "Date & time", keywords: "timezone ntp clock date time", target: "" },
    Curated { page: "desktop", tab: "breadhelp", label: "Help", keywords: "help breadhelp onboarding", target: "" },
];

/// Sidebar pages in the same order and with the same labels as
/// `nav_items` in main.rs.
const NAV: &[(&str, &str)] = &[
    ("home", "Home"),
    ("network", "Wi-Fi & network"),
    ("bluetooth", "Bluetooth"),
    ("sharing", "Sharing"),
    ("displays", "Displays"),
    ("sound", "Sound"),
    ("power", "Battery & power"),
    ("mouse", "Mouse & touchpad"),
    ("keyboard", "Keyboard"),
    ("printers", "Printers"),
    ("appearance", "Wallpaper & theme"),
    ("desktop", "Desktop & bar"),
    ("lock", "Lock screen"),
    ("notifications", "Notifications"),
    ("defaults", "Default apps"),
    ("getapps", "Get apps"),
    ("startup", "Open at login"),
    ("updates", "Updates"),
    ("restore", "Backup & restore"),
    ("storage", "Storage"),
    ("memory", "Memory"),
    ("privacy", "Privacy & security"),
    ("users", "Users"),
    ("datetime", "Date & language"),
    ("a11y", "Accessibility"),
    ("about", "About"),
];

/// Titles for Slint pages that are not sidebar entries (they are reached
/// from hub pages, exactly where Svelte tabs used to land).
fn page_title(page: &str) -> String {
    if let Some((_, label)) = NAV.iter().find(|(id, _)| *id == page) {
        return (*label).to_string();
    }
    match page {
        "nightlight" => "Night light".into(),
        "ime" => "Input method".into(),
        "packages" => "Packages".into(),
        "aur" => "AUR".into(),
        "firmware" => "Firmware".into(),
        "channel" => "Update channel".into(),
        "snapshots" => "Snapshots".into(),
        "backup" => "Backup".into(),
        "bread" => "Bread daemon".into(),
        other => {
            let mut title = other.to_string();
            if let Some(first) = title.get_mut(0..1) {
                first.make_ascii_uppercase();
            }
            title
        }
    }
}

/// Resolve a Svelte (page, tab) destination to the Slint page that shows
/// it. Mirrors the Svelte `resolveDestination` split-tab rules, then the
/// Slint page_destination aliases, with tabs that are their own Slint
/// pages kept distinct instead of collapsing to the parent page.
pub fn slint_destination(page: &str, tab: &str) -> String {
    let own_page_tabs = [
        "packages",
        "aur",
        "firmware",
        "snapshots",
        "backup",
        "channel",
    ];
    if own_page_tabs.contains(&tab) && matches!(page, "system" | "restore") {
        return tab.to_string();
    }
    match (page, tab) {
        ("displays", "nightlight") => return "nightlight".into(),
        ("keyboard" | "input", "ime") => return "ime".into(),
        // Svelte splitTabs sends input/accessibility to the standalone
        // accessibility page; without this arm it fell through to the
        // keyboard page (BSET-137 rework).
        ("input", "accessibility") => return "a11y".into(),
        // The daemon settings live on their own Slint page, not in the
        // desktop page Automations section.
        ("desktop", "bread") => return "bread".into(),
        ("about", "datetime") => return "datetime".into(),
        ("apps", "printing") => return "printers".into(),
        ("apps", "optional") => return "getapps".into(),
        ("privacy", "users") => return "users".into(),
        ("desktop", "breadlock") => return "lock".into(),
        ("desktop", "autostart") => return "startup".into(),
        _ => {}
    }
    match page {
        "vpn" | "breadcrumbs" => "network".into(),
        "hyprland" | "breadmon" => "displays".into(),
        "nightlight" => "nightlight".into(),
        "breadpaper" => "appearance".into(),
        "breadbar" | "breadbox" | "breadshot" | "breadclip" | "breadpad" | "breadsearch"
        | "breadhelp" | "more" => "desktop".into(),
        "input" | "keybinds" => "keyboard".into(),
        "ime" => "ime".into(),
        "breadlock" => "lock".into(),
        "accessibility" => "a11y".into(),
        "printing" => "printers".into(),
        "apps" => "defaults".into(),
        "optional" => "getapps".into(),
        "breadbug" | "bugreports" | "firewall" => "privacy".into(),
        "autostart" => "startup".into(),
        "system" => "updates".into(),
        other => other.to_string(),
    }
}

fn edit_distance(a: &str, b: &str) -> usize {
    let a: Vec<char> = a.chars().collect();
    let b: Vec<char> = b.chars().collect();
    let mut row: Vec<usize> = (0..=b.len()).collect();
    for (i, ca) in a.iter().enumerate() {
        let mut next = vec![i + 1];
        for (j, cb) in b.iter().enumerate() {
            let cost = if ca == cb { 0 } else { 1 };
            next.push((next[j] + 1).min(row[j + 1] + 1).min(row[j] + cost));
        }
        row = next;
    }
    row[b.len()]
}

/// Words that say nothing about which setting is meant.
const FILLER: &[&str] = &[
    "a", "an", "and", "change", "do", "for", "how", "i", "in", "is", "it", "make", "my", "of",
    "off", "on", "set", "setting", "settings", "the", "to", "turn", "up", "with",
];

/// Search the index with the same scoring as the Svelte palette.
/// Results are deduplicated by resolved page, label, and target.
pub fn search(query: &str, limit: usize) -> Vec<SearchHit> {
    let words: Vec<String> = query
        .to_lowercase()
        .split_whitespace()
        .map(str::to_string)
        .collect();
    let telling: Vec<String> = words
        .iter()
        .filter(|word| !FILLER.contains(&word.as_str()))
        .cloned()
        .collect();
    let words = if telling.is_empty() { words } else { telling };
    let mut hits: Vec<SearchHit> = Vec::new();
    for (id, label) in NAV {
        hits.push(SearchHit {
            label: (*label).to_string(),
            context: (*label).to_string(),
            page: (*id).to_string(),
            target: String::new(),
        });
    }
    for entry in CURATED {
        let page = slint_destination(entry.page, entry.tab);
        let whereabouts = page_title(&page);
        let context = if entry.target.is_empty() {
            whereabouts
        } else {
            format!("{whereabouts} \u{203a} {}", entry.target)
        };
        hits.push(SearchHit {
            label: entry.label.to_string(),
            context,
            page,
            target: entry.target.to_string(),
        });
    }
    // Keywords ride along for scoring only; they are not part of a hit.
    let keywords: Vec<String> = NAV
        .iter()
        .map(|(_, label)| label.to_lowercase())
        .chain(CURATED.iter().map(|entry| entry.keywords.to_string()))
        .collect();
    let unique: Vec<(SearchHit, String)> = {
        let mut seen: Vec<(String, String, String)> = Vec::new();
        hits.into_iter()
            .zip(keywords)
            .filter(|(hit, _)| {
                let key = (hit.page.clone(), hit.label.clone(), hit.target.clone());
                if seen.contains(&key) {
                    false
                } else {
                    seen.push(key);
                    true
                }
            })
            .collect()
    };
    let mut scored: Vec<(i32, SearchHit)> = unique
        .into_iter()
        .map(|(hit, keyword_text)| {
            let label = hit.label.to_lowercase();
            let tokens: Vec<String> = format!("{label} {keyword_text}")
                .to_lowercase()
                .split(|ch: char| !ch.is_alphanumeric())
                .filter(|token| !token.is_empty())
                .map(str::to_string)
                .collect();
            let mut total = 0;
            let mut all_hit = true;
            for word in &words {
                let score = if &label == word {
                    20
                } else if label.starts_with(word.as_str()) {
                    12
                } else if tokens.iter().any(|token| token == word) {
                    10
                } else if tokens.iter().any(|token| token.starts_with(word.as_str())) {
                    6
                } else if word.chars().count() >= 4
                    && tokens.iter().any(|token| {
                        edit_distance(token, word) <= if word.chars().count() > 7 { 2 } else { 1 }
                    })
                {
                    3
                } else {
                    0
                };
                if score == 0 {
                    all_hit = false;
                }
                total += score;
            }
            (
                if words.is_empty() || all_hit {
                    total.max(1)
                } else {
                    0
                },
                hit,
            )
        })
        .filter(|(score, _)| *score > 0)
        .collect();
    scored.sort_by(|a, b| b.0.cmp(&a.0));
    scored.truncate(limit);
    scored.into_iter().map(|(_, hit)| hit).collect()
}

/// Resolve a target label to (block index, label to highlight) on a
/// loaded page. Exact matches win over substring matches, and a block
/// title match highlights the whole section.
pub fn focus_in_page(page: &Page, target: &str) -> Option<(usize, String)> {
    let needle = target.trim().to_lowercase();
    if needle.is_empty() {
        return None;
    }
    for pass in 0..2 {
        for (index, block) in page.blocks.iter().enumerate() {
            if let Some(row) = block
                .rows
                .iter()
                .find(|row| matches_pass(&row.label, &needle, pass))
            {
                return Some((index, row.label.clone()));
            }
            if matches_pass(&block.title, &needle, pass) {
                return Some((index, block.title.clone()));
            }
        }
    }
    None
}

fn matches_pass(text: &str, needle: &str, pass: i32) -> bool {
    let lowered = text.trim().to_lowercase();
    if lowered.is_empty() {
        return false;
    }
    if pass == 0 {
        lowered == needle
    } else {
        lowered.contains(needle) || needle.contains(&lowered)
    }
}

fn row_height(kind: &str) -> f32 {
    match kind {
        "multiline" => 150.0,
        "slider" => 74.0,
        "input" | "shortcut-key" => 66.0,
        "choice" => 64.0,
        "toggle" | "check" | "item" => 58.0,
        "line" | "button" => 48.0,
        _ => 56.0,
    }
}

/// Estimated pixel offset of a block on the rendered page. The focused
/// block and row are also marked visually, so the destination section
/// reads correctly even where the estimate lands a little off.
pub fn estimate_scroll(page: &Page, block_index: usize) -> f32 {
    // Top padding plus crumb, title, and lede.
    let mut offset = 170.0f32;
    for (index, block) in page.blocks.iter().enumerate() {
        if index >= block_index {
            break;
        }
        let height = match block.kind.as_str() {
            "hero" => 175.0,
            "chips" => 38.0,
            "note" => 40.0,
            "empty" => 175.0,
            "devgrid" => {
                let rows = block.rows.len().max(1) as f32;
                ((rows / 3.0).ceil()) * 125.0 + 20.0
            }
            _ => {
                let rows: f32 = block.rows.iter().map(|row| row_height(&row.kind)).sum();
                52.0 + rows
            }
        };
        offset += height + 14.0;
    }
    offset
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pagedata::{Block, Row};

    fn hit<'a>(hits: &'a [SearchHit], label: &str) -> &'a SearchHit {
        hits.iter()
            .find(|hit| hit.label == label)
            .unwrap_or_else(|| panic!("no hit labelled {label} in {hits:?}"))
    }

    #[test]
    fn fuzzy_search_matches_the_svelte_scoring() {
        // Typo within edit distance 1 for a four-plus-letter word.
        let hits = search("blutooth", 8);
        assert_eq!(hit(&hits, "Bluetooth").page, "bluetooth");
        // Multi-word queries need every word to hit the same entry, the
        // same all-words rule as the Svelte scoring.
        let hits = search("night light hyprsunset", 8);
        let night = hit(&hits, "Night light");
        assert_eq!(night.page, "nightlight");
        let hits = search("warmth", 8);
        let warmth = hit(&hits, "Warmth");
        assert_eq!(warmth.page, "nightlight");
        assert_eq!(warmth.target, "Warmth");
        // Empty query lists pages first without filtering.
        let hits = search("", 4);
        assert_eq!(hits.len(), 4);
        assert_eq!(hits[0].label, "Home");
        // Nonsense finds nothing instead of a near miss.
        assert!(search("zxqvbn", 8).is_empty());
    }

    #[test]
    fn destinations_resolve_hub_aliases_to_their_own_pages() {
        assert_eq!(slint_destination("input", "keybinds"), "keyboard");
        assert_eq!(slint_destination("input", "ime"), "ime");
        // Regression (BSET-137 rework): the Svelte splitTabs entry for
        // input/accessibility resolves to the a11y page, not keyboard.
        assert_eq!(slint_destination("input", "accessibility"), "a11y");
        assert_eq!(slint_destination("accessibility", ""), "a11y");
        // Daemon settings have their own Slint page.
        assert_eq!(slint_destination("desktop", "bread"), "bread");
        assert_eq!(slint_destination("bread", ""), "bread");
        assert_eq!(slint_destination("keyboard", "layout"), "keyboard");
        assert_eq!(slint_destination("displays", "nightlight"), "nightlight");
        assert_eq!(slint_destination("displays", "hyprland"), "displays");
        assert_eq!(slint_destination("about", "datetime"), "datetime");
        assert_eq!(slint_destination("system", "aur"), "aur");
        assert_eq!(slint_destination("system", "backup"), "backup");
        assert_eq!(slint_destination("system", "channel"), "channel");
        assert_eq!(slint_destination("apps", "printing"), "printers");
        assert_eq!(slint_destination("apps", "optional"), "getapps");
        assert_eq!(slint_destination("privacy", "users"), "users");
        assert_eq!(slint_destination("privacy", "bugs"), "privacy");
        assert_eq!(slint_destination("desktop", "breadlock"), "lock");
        assert_eq!(slint_destination("desktop", "autostart"), "startup");
        assert_eq!(slint_destination("desktop", "breadshot"), "desktop");
        assert_eq!(slint_destination("network", "vpn"), "network");
        assert_eq!(slint_destination("restore", "backup"), "backup");
        assert_eq!(slint_destination("vpn", ""), "network");
        assert_eq!(slint_destination("nightlight", ""), "nightlight");
    }

    #[test]
    fn setting_hits_carry_exact_targets_and_context() {
        let hits = search("storage cache", 12);
        let storage = hit(&hits, "Storage");
        assert_eq!(storage.page, "storage");
        assert_eq!(storage.target, "App caches");
        assert!(storage.context.contains("Storage"), "{storage:?}");

        let hits = search("keyboard layout azerty", 12);
        let layout = hits
            .iter()
            .find(|hit| hit.target == "Keyboard layout")
            .expect("keyboard layout hit");
        assert_eq!(layout.page, "keyboard");

        let hits = search("bug reports crash", 12);
        let bugs = hit(&hits, "Bug reports");
        assert_eq!(bugs.page, "privacy");

        // The (input, accessibility) index entry must land on a11y. Its
        // page-level twin is the dedup survivor, as in Svelte.
        let hits = search("accessibility", 12);
        let accessibility = hit(&hits, "Accessibility");
        assert_eq!(accessibility.page, "a11y");

        // Daemon settings entries land on the bread page.
        let hits = search("socket path", 12);
        let socket = hit(&hits, "Socket path");
        assert_eq!(socket.page, "bread");
    }

    #[test]
    fn focus_resolves_to_the_block_holding_the_setting() {
        let mut page = Page {
            id: "privacy".into(),
            ..Default::default()
        };
        let mut firewall = Block {
            kind: "group".into(),
            title: "Firewall".into(),
            ..Default::default()
        };
        firewall.rows.push(Row {
            kind: "toggle".into(),
            label: "Firewall".into(),
            ..Default::default()
        });
        let mut bugs = Block {
            kind: "group".into(),
            title: "Bug reports".into(),
            ..Default::default()
        };
        bugs.rows.push(Row {
            kind: "input".into(),
            label: "Storage cap (MiB)".into(),
            ..Default::default()
        });
        page.blocks = vec![firewall, bugs];
        assert_eq!(
            focus_in_page(&page, "Storage cap (MiB)"),
            Some((1, "Storage cap (MiB)".into()))
        );
        assert_eq!(
            focus_in_page(&page, "Bug reports"),
            Some((1, "Bug reports".into()))
        );
        assert!(focus_in_page(&page, "No such setting").is_none());
        assert!(focus_in_page(&page, "").is_none());
        // Later blocks scroll further than earlier ones.
        assert!(estimate_scroll(&page, 1) > estimate_scroll(&page, 0));
    }

    #[test]
    fn everyday_words_find_their_page() {
        for (query, page) in [
            ("make text bigger", "appearance"),
            ("dark mode", "appearance"),
            ("trackpad", "mouse"),
            ("uninstall", "getapps"),
            ("screen timeout", "power"),
            ("ssh", "sharing"),
            ("wifi password", "network"),
            ("kernel", "about"),
            ("shortcuts", "keyboard"),
            ("delete files", "storage"),
            ("printer", "printers"),
            ("airplane", "network"),
            ("turn off wifi", "network"),
            ("undo update", "restore"),
        ] {
            let hits = search(query, 8);
            let first = hits.first().map(|hit| hit.page.as_str());
            assert_eq!(first, Some(page), "{query}: {hits:?}");
        }
    }

    #[test]
    fn index_covers_the_svelte_table() {
        // The ported table tracks the 156-entry Svelte SEARCH_INDEX.
        assert!(CURATED.len() >= 150, "only {} entries", CURATED.len());
        for entry in CURATED {
            assert!(!entry.label.is_empty());
            let page = slint_destination(entry.page, entry.tab);
            assert!(!page.is_empty(), "{entry:?}");
        }
    }
}
