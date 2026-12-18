//! Local bug report settings and history. Reports are read from the files
//! breadbug writes; nothing here sends anything.

use std::path::PathBuf;
use std::process::Command;

fn config_dir() -> PathBuf {
    std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".config")))
        .unwrap_or_else(|| PathBuf::from(".config"))
}

pub fn config_path() -> PathBuf {
    config_dir().join("bread").join("breadbug.toml")
}

fn state_base() -> PathBuf {
    std::env::var_os("XDG_STATE_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".local/state")))
        .unwrap_or_else(|| PathBuf::from(".local/state"))
}

pub fn state_dir() -> PathBuf {
    state_base().join("bread").join("breadbug")
}

/// The on-disk bugstore root, mirroring bread-bug's `config::store_root`:
/// the store is a sibling of the breadbug state dir under `bread/`, at
/// `<state>/bread/bugstore`, not nested inside the state dir itself.
pub fn store_root() -> PathBuf {
    state_base().join("bread").join("bugstore")
}

pub struct Settings {
    pub installed: bool,
    pub upload: bool,
    pub notify: bool,
    pub excluded: Vec<String>,
    pub store_cap_bytes: u64,
}

pub const PRIVACY_URL: &str = "https://bos.breadway.dev/#reports";
pub const DEFAULT_STORE_CAP: u64 = 32 << 20;

/// The consent notice, mirrored from bread-bug's consent.rs (the shipping
/// settings page renders the same text from there). Keep the two in step:
/// the notice states the same three promises in both places.
pub const CONSENT_TEXT: &str = "\
Reporting a problem

A report contains your app's recent log lines, crash frames, event names and
basic system facts such as OS, kernel, GPU driver and bread versions. Personal
values such as your name, home folder, hostname, IP addresses, emails and
tokens are replaced before anything is stored or shown. You can read the whole
report before deciding.

Nothing is sent unless you choose Send, and sending is off by default. You can
save the report to a file instead.";

/// Prompt text for the transition-only discard-or-keep question, mirroring
/// frontend/src/lib/bugReports.ts (BSET-133/BSET-136).
pub fn discard_queue_message(queued: usize) -> String {
    format!("{queued} report(s) are waiting to be sent. Sending is now off. Discarding deletes them; keeping them holds them until you turn sending back on.")
}

/// Whether turning sending off must ask about the waiting queue: only on
/// the on-to-off transition, never on later saves while already off.
pub fn discard_prompt_needed(
    previous_upload_enabled: bool,
    upload_enabled: bool,
    queued: usize,
) -> bool {
    previous_upload_enabled && !upload_enabled && queued > 0
}

/// Local wipe confirmation, mirroring WIPE_CONFIRM_MESSAGE in
/// frontend/src/lib/bugReports.ts: deleted local data cannot be recovered.
pub const WIPE_CONFIRM_MESSAGE: &str =
    "Delete all the logs and crash information breadbug has stored on this computer? This cannot be undone.";

/// Registered sibling app ids, mirrored from bread-shared's KNOWN_APPS
/// (the list bread-bug's installed-app mapping checks against).
const KNOWN_APPS: &[&str] = &[
    "clip", "pad", "bar", "box", "lock", "mon", "paper", "search", "shot", "arr", "crumbs", "help",
    "bakery", "cast", "cloud", "ram",
];

const DAEMON_APP: &str = "breadd";

/// The app id a bakery package provides, mirroring bread-bug's
/// app_for_package: `bread` provides the breadd daemon, `breadbar` is app
/// `bar`, and anything not a known app does not report through breadd.
fn app_for_package(pkg: &str) -> Option<String> {
    if pkg == "bread" {
        return Some(DAEMON_APP.to_string());
    }
    let id = pkg.strip_prefix("bread").unwrap_or(pkg);
    KNOWN_APPS.contains(&id).then(|| id.to_string())
}

/// Parse bakery's installed.json package names into app ids.
fn parse_installed_apps(text: &str) -> Vec<String> {
    let Ok(value) = serde_json::from_str::<serde_json::Value>(text) else {
        return Vec::new();
    };
    let Some(packages) = value.get("packages").and_then(|v| v.as_object()) else {
        return Vec::new();
    };
    let mut apps: Vec<String> = packages
        .keys()
        .filter_map(|name| app_for_package(name))
        .collect();
    apps.sort();
    apps.dedup();
    apps
}

fn stored_app_ids() -> Vec<String> {
    stored_app_ids_at(&store_root())
}

fn stored_app_ids_at(root: &std::path::Path) -> Vec<String> {
    let mut apps: Vec<String> = std::fs::read_dir(root.join("apps"))
        .map(|entries| {
            entries
                .flatten()
                .filter(|entry| entry.path().is_dir())
                .map(|entry| entry.file_name().to_string_lossy().into_owned())
                .filter(|id| valid_app_id(id))
                .collect()
        })
        .unwrap_or_default();
    apps.sort();
    apps
}

pub struct AppChoice {
    pub id: String,
    pub installed: bool,
    pub excluded: bool,
}

/// Apps that can be excluded: everything installed plus anything already
/// excluded or holding stored data, so an exclusion can always be undone.
/// Pure merge over the three sources, mirroring the shipping app_choices.
fn choices_from(installed: &[String], stored: &[String], excluded: &[String]) -> Vec<AppChoice> {
    let mut ids: Vec<String> = installed
        .iter()
        .chain(stored.iter())
        .chain(excluded.iter())
        .filter(|id| valid_app_id(id))
        .cloned()
        .collect();
    ids.sort();
    ids.dedup();
    ids.into_iter()
        .map(|id| AppChoice {
            installed: installed.contains(&id),
            excluded: excluded.contains(&id),
            id,
        })
        .collect()
}

pub fn app_choices(excluded: &[String]) -> Vec<AppChoice> {
    let state_text = std::fs::read_to_string(state_base().join("bakery").join("installed.json"))
        .unwrap_or_default();
    let installed = parse_installed_apps(&state_text);
    choices_from(&installed, &stored_app_ids(), excluded)
}

pub fn clean_store_cap(bytes: u64) -> Result<u64, String> {
    if (1 << 20..=1 << 30).contains(&bytes) {
        Ok(bytes)
    } else {
        Err("The storage cap must be between 1 and 1024 MiB.".into())
    }
}

pub fn load() -> Settings {
    let text = std::fs::read_to_string(config_path()).unwrap_or_default();
    let value = text.parse::<toml_edit::DocumentMut>().ok();
    let flag = |key: &str| {
        value
            .as_ref()
            .and_then(|doc| doc.get(key))
            .and_then(|item| item.as_bool())
            .unwrap_or(false)
    };
    let excluded = value
        .as_ref()
        .and_then(|doc| doc.get("excluded_apps"))
        .and_then(|item| item.as_array())
        .map(|array| {
            array
                .iter()
                .filter_map(|item| item.as_str().map(str::to_string))
                .collect()
        })
        .unwrap_or_default();
    Settings {
        installed: which("breadbug"),
        upload: flag("upload_enabled"),
        notify: flag("notify_fixed"),
        excluded,
        store_cap_bytes: value
            .as_ref()
            .and_then(|doc| crate::config::get_i64(doc, &["store", "max_total_bytes"]))
            .and_then(|value| u64::try_from(value).ok())
            .filter(|value| *value > 0)
            .unwrap_or(DEFAULT_STORE_CAP),
    }
}

pub fn save_store_cap(bytes: u64) -> Result<(), String> {
    let cap = clean_store_cap(bytes)?;
    edit_settings(|doc| crate::config::set_i64(doc, &["store", "max_total_bytes"], cap as i64))
}

fn edit_settings(change: impl FnOnce(&mut toml_edit::DocumentMut)) -> Result<(), String> {
    edit_settings_at(&config_path(), change)?;
    let _ = reload_daemon();
    Ok(())
}

fn edit_settings_at(
    path: &std::path::Path,
    change: impl FnOnce(&mut toml_edit::DocumentMut),
) -> Result<(), String> {
    let text = match std::fs::read_to_string(path) {
        Ok(text) => text,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => String::new(),
        Err(error) => return Err(error.to_string()),
    };
    let mut doc = text
        .parse::<toml_edit::DocumentMut>()
        .map_err(|error| error.to_string())?;
    change(&mut doc);
    crate::config::save_doc(path, &doc)
}

fn reload_daemon() -> std::io::Result<()> {
    use std::io::{BufRead, BufReader, Write};
    use std::os::unix::net::UnixStream;
    use std::time::Duration;

    let runtime = std::env::var_os("XDG_RUNTIME_DIR").unwrap_or_else(|| "/tmp".into());
    let mut stream = UnixStream::connect(PathBuf::from(runtime).join("bread/breadd.sock"))?;
    stream.set_write_timeout(Some(Duration::from_secs(2)))?;
    stream.set_read_timeout(Some(Duration::from_secs(2)))?;
    stream.write_all(b"{\"id\":\"breadbug\",\"method\":\"bug.reload\",\"params\":{}}\n")?;
    BufReader::new(stream).read_line(&mut String::new())?;
    Ok(())
}

pub fn open_breadbug_privacy() -> Result<(), String> {
    std::process::Command::new("xdg-open")
        .arg(PRIVACY_URL)
        .spawn()
        .map(|_| ())
        .map_err(|error| error.to_string())
}

/// Writes only the keys this page owns and leaves comments and unknown
/// keys untouched.
pub fn save(upload: bool, notify: bool) -> Result<(), String> {
    edit_settings(|doc| {
        doc["upload_enabled"] = toml_edit::value(upload);
        doc["notify_fixed"] = toml_edit::value(notify);
    })
}

fn valid_app_id(id: &str) -> bool {
    let bytes = id.as_bytes();
    !bytes.is_empty()
        && bytes.len() <= 64
        && bytes[0].is_ascii_lowercase()
        && bytes.iter().all(|byte| {
            byte.is_ascii_lowercase()
                || byte.is_ascii_digit()
                || matches!(*byte, b'.' | b'_' | b'-')
        })
}

/// Validate and normalise an exclusion list: valid app ids only, sorted,
/// without duplicates.
pub fn clean_exclusions(apps: &[String]) -> Result<Vec<String>, String> {
    let mut out: Vec<String> = Vec::new();
    for app in apps {
        if !valid_app_id(app) {
            return Err(format!("'{app}' is not a valid app id"));
        }
        out.push(app.clone());
    }
    out.sort();
    out.dedup();
    Ok(out)
}

pub fn save_exclusions(apps: &[String]) -> Result<(), String> {
    let clean = clean_exclusions(apps)?;
    edit_settings(|doc| crate::config::set_str_list(doc, &["excluded_apps"], &clean))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn changing_the_store_cap_preserves_unrelated_keys() {
        let dir =
            std::env::temp_dir().join(format!("bos-settings-slint-bug-{}", std::process::id()));
        std::fs::create_dir(&dir).unwrap();
        let path = dir.join("breadbug.toml");
        std::fs::write(&path, "# keep\nnotify_fixed = true\n[store]\nother = 3\n").unwrap();
        let cap = clean_store_cap(8 << 20).unwrap();
        edit_settings_at(&path, |doc| {
            crate::config::set_i64(doc, &["store", "max_total_bytes"], cap as i64)
        })
        .unwrap();
        let text = std::fs::read_to_string(&path).unwrap();
        std::fs::remove_dir_all(dir).unwrap();
        assert!(text.contains("# keep"));
        assert!(text.contains("notify_fixed = true"));
        assert!(text.contains("other = 3"));
        assert!(text.contains("max_total_bytes = 8388608"));
        assert!(clean_store_cap(0).is_err());
        assert!(clean_store_cap((1 << 30) + 1).is_err());
    }

    #[test]
    fn discard_prompt_fires_only_on_the_on_to_off_transition() {
        assert!(super::discard_prompt_needed(true, false, 2));
        assert!(!super::discard_prompt_needed(false, false, 2));
        assert!(!super::discard_prompt_needed(true, false, 0));
        assert!(!super::discard_prompt_needed(true, true, 2));
        assert!(!super::discard_prompt_needed(false, true, 2));
        assert_eq!(
            super::discard_queue_message(2),
            "2 report(s) are waiting to be sent. Sending is now off. Discarding deletes them; keeping them holds them until you turn sending back on."
        );
        assert!(super::WIPE_CONFIRM_MESSAGE.contains("cannot be undone"));
        for needle in [
            "Nothing is sent unless you choose Send",
            "off by default",
            "read the whole",
        ] {
            assert!(super::CONSENT_TEXT.contains(needle), "{needle}");
        }
    }

    #[test]
    fn installed_apps_map_packages_to_app_ids() {
        let text = r#"{"track":"dev","packages":{
            "breadbar":{"version":"1"},
            "bread":{"version":"1"},
            "bakery":{"version":"1"},
            "bread-theme":{"version":"1"},
            "unrelated":{"version":"1"}
        }}"#;
        assert_eq!(
            super::parse_installed_apps(text),
            ["bakery", "bar", "breadd"]
        );
        assert!(super::parse_installed_apps("not json").is_empty());
        assert!(super::parse_installed_apps("{}").is_empty());
    }

    #[test]
    fn choices_merge_installed_stored_and_excluded() {
        let choices = super::choices_from(
            &["bar".into()],
            &["clip".into(), "bar".into()],
            &["search".into(), "Bad Id".into()],
        );
        let ids: Vec<&str> = choices.iter().map(|c| c.id.as_str()).collect();
        assert_eq!(ids, ["bar", "clip", "search"]);
        assert!(choices[0].installed && !choices[0].excluded);
        assert!(!choices[1].installed && !choices[1].excluded);
        assert!(!choices[2].installed && choices[2].excluded);
    }

    #[test]
    fn shipping_store_layout_is_the_one_read_counted_and_wiped() {
        // The store root is a sibling of the breadbug state dir under
        // bread/, matching bread-bug's config::store_root (BSET-136).
        assert_eq!(store_root().parent(), state_dir().parent());
        assert_eq!(
            store_root().file_name().unwrap().to_str().unwrap(),
            "bugstore"
        );

        let base = std::env::temp_dir().join(format!(
            "bos-settings-slint-bugstore-{}-ship",
            std::process::id()
        ));
        let shipping = base.join("bread").join("bugstore");
        let wrong = base.join("bread").join("breadbug").join("bugstore");
        std::fs::create_dir_all(shipping.join("apps").join("clip")).unwrap();
        std::fs::write(shipping.join("apps").join("clip").join("log"), "12345").unwrap();
        std::fs::create_dir_all(wrong.join("apps").join("wrongapp")).unwrap();
        std::fs::write(
            wrong.join("apps").join("wrongapp").join("log"),
            "x".repeat(100),
        )
        .unwrap();

        // Only the shipping-layout app is listed and counted; the old
        // nested location is not treated as stored apps.
        assert_eq!(stored_app_ids_at(&shipping), ["clip"]);
        assert_eq!(store_bytes_at(&shipping), 5);

        // Wipe operates on the shipping root and removes its apps dir.
        wipe_local_at(&shipping).unwrap();
        assert!(!shipping.join("apps").exists());
        assert!(wrong.join("apps").join("wrongapp").exists());
        std::fs::remove_dir_all(&base).unwrap();
    }

    #[test]
    fn exclusions_are_valid_sorted_and_deduplicated() {
        let list = clean_exclusions(&["search".into(), "clip".into(), "clip".into()]).unwrap();
        assert_eq!(list, ["clip", "search"]);
        for bad in ["../x", "Clip", "a b", "", "x;rm"] {
            assert!(
                clean_exclusions(&[bad.to_string()]).is_err(),
                "{bad:?} should be refused"
            );
        }
    }
}

pub struct Report {
    pub when: u64,
    pub kind: String,
    pub app: String,
    pub status: String,
    pub fixed_in: Option<String>,
    pub path: Option<String>,
    pub receipt: Option<String>,
}

pub fn history() -> Vec<Report> {
    let text = std::fs::read_to_string(state_dir().join("history.jsonl")).unwrap_or_default();
    let mut rows: Vec<Report> = text
        .lines()
        .filter_map(|line| serde_json::from_str::<serde_json::Value>(line).ok())
        .map(|value| Report {
            when: value.get("t").and_then(|v| v.as_u64()).unwrap_or(0),
            kind: value
                .get("kind")
                .and_then(|v| v.as_str())
                .unwrap_or("saved")
                .into(),
            app: value
                .get("app")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .into(),
            status: value
                .get("status")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .into(),
            fixed_in: value
                .get("fixed_in")
                .and_then(|value| value.as_str())
                .map(str::to_string),
            path: value
                .get("path")
                .and_then(|v| v.as_str())
                .map(str::to_string),
            receipt: value
                .get("receipt")
                .and_then(|v| v.as_str())
                .map(str::to_string),
        })
        .collect();
    rows.reverse();
    rows
}

fn endpoint() -> String {
    let text = std::fs::read_to_string(config_path()).unwrap_or_default();
    text.parse::<toml_edit::DocumentMut>()
        .ok()
        .and_then(|doc| {
            doc.get("endpoint")
                .and_then(|item| item.as_str())
                .map(str::to_string)
        })
        .filter(|value| value.starts_with("https://") || value.starts_with("http://"))
        .unwrap_or_else(|| "https://bugs.breadway.dev".into())
}

/// Deletes a sent report through the server, then drops it from history.
/// Needs sending enabled, like every network action in breadbug.
pub fn delete_report(receipt: &str) -> Result<String, String> {
    if !load().upload {
        return Err(
            "Sending is turned off, so breadbug will not contact the server. Turn it on first."
                .into(),
        );
    }
    if receipt.len() != 32 || !receipt.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return Err("That is not a report receipt.".into());
    }
    let path = state_dir().join("history.jsonl");
    let text = std::fs::read_to_string(&path).map_err(|error| error.to_string())?;
    let mut token = None;
    for line in text.lines() {
        let Ok(value) = serde_json::from_str::<serde_json::Value>(line) else {
            continue;
        };
        if value.get("receipt").and_then(|v| v.as_str()) == Some(receipt) {
            token = value
                .get("deletion_token")
                .and_then(|v| v.as_str())
                .map(str::to_string);
            break;
        }
    }
    let token = token.ok_or("This report has no deletion token on this computer.")?;
    let url = format!("{}/v1/reports/{receipt}", endpoint().trim_end_matches('/'));
    let output = Command::new("curl")
        .args([
            "-sS",
            "-o",
            "/dev/null",
            "-w",
            "%{http_code}",
            "-X",
            "DELETE",
            "-H",
            &format!("Authorization: Bearer {token}"),
            &url,
        ])
        .output()
        .map_err(|error| format!("could not reach the server: {error}"))?;
    let code: u16 = String::from_utf8_lossy(&output.stdout)
        .trim()
        .parse()
        .unwrap_or(0);
    let found = match code {
        200 | 204 => true,
        404 => false,
        _ => {
            return Err(format!(
                "The server refused the delete ({code}). {}",
                String::from_utf8_lossy(&output.stderr).trim()
            ))
        }
    };
    let kept: Vec<&str> = text
        .lines()
        .filter(|line| {
            serde_json::from_str::<serde_json::Value>(line)
                .ok()
                .and_then(|value| {
                    value
                        .get("receipt")
                        .and_then(|v| v.as_str())
                        .map(|value| value != receipt)
                })
                .unwrap_or(true)
        })
        .collect();
    let mut body = kept.join("\n");
    if !body.is_empty() {
        body.push('\n');
    }
    std::fs::write(&path, body).map_err(|error| error.to_string())?;
    Ok(if found {
        "Deleted from the server.".into()
    } else {
        "The server no longer had it. Removed from your history.".into()
    })
}

pub fn store_bytes() -> u64 {
    store_bytes_at(&store_root())
}

fn store_bytes_at(root: &std::path::Path) -> u64 {
    fn walk(dir: &std::path::Path) -> u64 {
        std::fs::read_dir(dir)
            .map(|entries| {
                entries
                    .flatten()
                    .map(|entry| {
                        let path = entry.path();
                        if path.is_dir() {
                            walk(&path)
                        } else {
                            entry.metadata().map(|meta| meta.len()).unwrap_or(0)
                        }
                    })
                    .sum()
            })
            .unwrap_or(0)
    }
    walk(root)
}

pub fn queued() -> usize {
    std::fs::read_dir(state_dir().join("queue"))
        .map(|entries| {
            entries
                .flatten()
                .filter(|entry| entry.path().extension().is_some_and(|ext| ext == "meta"))
                .count()
        })
        .unwrap_or(0)
}

pub fn clear_queue() -> usize {
    let dir = state_dir().join("queue");
    let mut removed = 0;
    if let Ok(entries) = std::fs::read_dir(&dir) {
        for entry in entries.flatten() {
            if std::fs::remove_file(entry.path()).is_ok() {
                removed += 1;
            }
        }
    }
    removed
}

pub fn wipe_local() -> Result<(), String> {
    wipe_local_at(&store_root())
}

fn wipe_local_at(root: &std::path::Path) -> Result<(), String> {
    let apps = root.join("apps");
    match std::fs::remove_dir_all(&apps) {
        Ok(()) => Ok(()),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(format!("could not delete {}: {error}", apps.display())),
    }
}

pub fn open_reporter() -> Result<(), String> {
    if !which("breadbug") {
        return Err("breadbug is not installed".into());
    }
    Command::new("kitty")
        .args([
            "--class",
            "breadbug",
            "--title",
            "Report a problem",
            "breadbug",
        ])
        .spawn()
        .map(|_| ())
        .map_err(|error| format!("could not open a terminal: {error}"))
}

fn which(name: &str) -> bool {
    std::env::var_os("PATH")
        .map(|paths| {
            std::env::split_paths(&paths).any(|dir| {
                let candidate = dir.join(name);
                candidate.is_file()
                    && std::os::unix::fs::PermissionsExt::mode(
                        &std::fs::metadata(&candidate).unwrap().permissions(),
                    ) & 0o111
                        != 0
            })
        })
        .unwrap_or(false)
}
