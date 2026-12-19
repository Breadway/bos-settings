//! Pending package, bakery and firmware updates.

use std::io::{BufReader, Read};
use std::process::{Command, Stdio};
use std::sync::{LazyLock, Mutex};

#[derive(Clone, Default)]
pub struct Progress {
    pub stage: String,
    pub log: std::collections::VecDeque<String>,
    /// Per-job steps for update-everything, mirroring the shipping app's
    /// updateRun.steps: ("label", "waiting" | "running" | "done" | "failed").
    pub steps: Vec<(String, String)>,
    pub revision: u64,
}

static PROGRESS: LazyLock<Mutex<Progress>> = LazyLock::new(|| Mutex::new(Progress::default()));

pub fn progress_since(revision: u64) -> Option<Progress> {
    let progress = PROGRESS.lock().unwrap();
    (progress.revision != revision).then(|| progress.clone())
}

pub fn clear_progress(stage: &str) {
    let mut progress = PROGRESS.lock().unwrap();
    progress.log.clear();
    progress.steps.clear();
    progress.stage = stage.into();
    progress.revision += 1;
}

/// Append one streamed output line to the shared progress log. Used by the
/// restic runner so restore operations stream like updates do (BSET-136).
pub(crate) fn log_line(line: String) {
    append(line);
}

pub(crate) fn set_steps(steps: Vec<(String, String)>) {
    let mut progress = PROGRESS.lock().unwrap();
    progress.steps = steps;
    progress.revision += 1;
}

pub(crate) fn mark_step(index: usize, state: &str) {
    let mut progress = PROGRESS.lock().unwrap();
    if let Some(step) = progress.steps.get_mut(index) {
        step.1 = state.to_string();
        progress.revision += 1;
    }
}

/// The snapshot step failed: the user cancelled the snapshot-less confirm,
/// matching the shipping app marking its first step failed (BSET-136).
pub(crate) fn fail_first_step() {
    mark_step(0, "failed");
}

pub fn stage(stage: &str) {
    let mut progress = PROGRESS.lock().unwrap();
    progress.stage = stage.into();
    progress.revision += 1;
}

fn append(line: String) {
    let mut progress = PROGRESS.lock().unwrap();
    if progress.log.len() >= 400 {
        progress.log.pop_front();
    }
    progress.log.push_back(line);
    progress.revision += 1;
}

#[derive(Clone, Debug)]
pub struct Pending {
    pub name: String,
    pub current: String,
    pub latest: String,
}

#[derive(Clone, Debug)]
pub struct Firmware {
    pub name: String,
    pub version: String,
    /// Secure Boot certificate lists update with the firmware but are noise
    /// on the main list.
    pub security_database: bool,
}

/// A spawn failure keeps the OS error, matching the shipping commands
/// ("couldn't run bakery: No such file or directory (os error 2)").
fn text_checked(program: &str, args: &[&str]) -> Result<(bool, String), String> {
    let out = Command::new(program)
        .args(args)
        .output()
        .map_err(|error| format!("couldn't run {program}: {error}"))?;
    Ok((
        out.status.success(),
        format!(
            "{}{}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        ),
    ))
}

pub fn pacman_updates() -> Result<Vec<Pending>, String> {
    let (ok, body) = text_checked("pacman", &["-Qu"])?;
    if !ok && !body.trim().is_empty() {
        return Err(body.trim().to_string());
    }
    Ok(parse_pacman_updates(&body))
}

/// Same line grammar as src/src/commands/updates.rs parse_pacman_qu:
/// "name current -> latest", ignoring malformed lines.
pub fn parse_pacman_updates(text: &str) -> Vec<Pending> {
    text.lines()
        .filter_map(|line| {
            let line = line.trim();
            if line.is_empty() {
                return None;
            }
            let mut parts = line.split_whitespace();
            let name = parts.next()?.to_string();
            let current = parts.next()?.to_string();
            if parts.next()? != "->" {
                return None;
            }
            let latest = parts.next()?.to_string();
            Some(Pending {
                name,
                current,
                latest,
            })
        })
        .collect()
}

pub fn bakery_updates() -> Result<Vec<Pending>, String> {
    let (ok, body) = text_checked("bakery", &["--dry-run", "update", "--all"])?;
    if !ok {
        return Err(body.trim().to_string());
    }
    Ok(parse_bakery_updates(&body))
}

fn parse_would_update(line: &str) -> Option<Pending> {
    // "dry-run: would update bakery to 0.7.3-dev.…"
    // "Would update  bakery  0.7.3-dev.…"
    let lower = line.to_ascii_lowercase();
    let index = lower.find("would update")?;
    let rest = line[index + "would update".len()..].trim();
    let rest = rest.strip_prefix(':').unwrap_or(rest).trim();
    let rest = rest.strip_prefix("to ").unwrap_or(rest);
    let mut parts = rest.split_whitespace();
    let name = parts.next()?.to_string();
    let mut latest = parts.next().unwrap_or("").to_string();
    if latest.eq_ignore_ascii_case("to") {
        latest = parts.next().unwrap_or("").to_string();
    }
    if name.is_empty() {
        return None;
    }
    Some(Pending {
        name,
        current: String::new(),
        latest,
    })
}

fn parse_updating_arrow(line: &str) -> Option<Pending> {
    // "updating bakery 0.7.2 → 0.7.3"
    let line = line.strip_prefix("updating ")?;
    let (name, rest) = line.split_once(' ')?;
    let (current, latest) = rest.split_once('→')?;
    Some(Pending {
        name: name.trim().to_string(),
        current: current.trim().to_string(),
        latest: latest.trim().to_string(),
    })
}

/// Same grammar and name deduplication as src/src/commands/updates.rs
/// parse_bakery_outdated. bakery has no `outdated` subcommand; its dry-run
/// preview is the source of both the Updates page rows and the Home count.
pub fn parse_bakery_updates(text: &str) -> Vec<Pending> {
    let text = strip_ansi(text);
    let mut out = Vec::new();
    for raw in text.lines() {
        let line = raw.trim();
        if let Some(pkg) = parse_would_update(line).or_else(|| parse_updating_arrow(line)) {
            if !out.iter().any(|p: &Pending| p.name == pkg.name) {
                out.push(pkg);
            }
        }
    }
    out
}

/// Package updates only: system packages plus bread apps. Firmware devices
/// are listed separately and never enter this count, matching
/// get_updates_status and frontend updateCounts.
pub fn package_total(pacman: &[Pending], bakery: &[Pending]) -> usize {
    pacman.len() + bakery.len()
}

// The escaping strip lives in util; a second copy here could drift from it.
use crate::util::strip_ansi;

/// Port of is_security_database in src/src/commands/firmware.rs: the
/// Secure Boot PK/KEK/db/dbx certificate lists, identified by device name
/// or by fwupd plugin. Live fwupdmgr reports plugin names with underscores
/// (uefi_kek, uefi_db, uefi_dbx) where the Tauri fixtures use hyphens, so
/// the plugin is normalized before comparing; the categories are the same.
fn is_security_database(name: &str, plugin: Option<&str>) -> bool {
    let lower = name.to_ascii_lowercase();
    lower.contains("uefi dbx")
        || lower.contains("uefi ca")
        || lower.contains("kek ca")
        || plugin.is_some_and(|plugin| {
            let normalized = plugin.to_ascii_lowercase().replace('_', "-");
            ["uefi-dbx", "uefi-kek", "uefi-db", "uefi-pk"].contains(&normalized.as_str())
        })
}

/// The updatable devices from a fwupdmgr get-devices JSON response, in
/// response order. Kept apart from running fwupdmgr so the grouping can be
/// fixture-tested.
fn parse_firmware_devices(root: &serde_json::Value) -> Vec<Firmware> {
    let Some(devices) = root.get("Devices").and_then(|value| value.as_array()) else {
        return Vec::new();
    };
    devices
        .iter()
        .filter(|device| {
            device
                .get("Flags")
                .and_then(|flags| flags.as_array())
                .map(|flags| flags.iter().any(|flag| flag.as_str() == Some("updatable")))
                .unwrap_or(false)
        })
        .filter_map(|device| {
            let name = device.get("Name")?.as_str()?;
            Some(Firmware {
                version: device
                    .get("Version")
                    .and_then(|value| value.as_str())
                    .unwrap_or("unknown")
                    .to_string(),
                security_database: is_security_database(
                    name,
                    device.get("Plugin").and_then(|value| value.as_str()),
                ),
                name: name.to_string(),
            })
        })
        .collect()
}

/// Split devices the way Firmware.svelte does: hardware rows on the main
/// list, Secure Boot certificate lists in their own disclosure under the
/// group. Order is preserved within each part (FirmwareDeviceList and the
/// Firmware view filter, never sort), and the disclosure count is the
/// number of grouped certificate entries.
pub fn split_firmware(devices: &[Firmware]) -> (Vec<&Firmware>, Vec<&Firmware>) {
    (
        devices
            .iter()
            .filter(|device| !device.security_database)
            .collect(),
        devices
            .iter()
            .filter(|device| device.security_database)
            .collect(),
    )
}

pub fn firmware() -> Result<Vec<Firmware>, String> {
    let output = Command::new("fwupdmgr")
        .args(["get-devices", "--json"])
        .output()
        .map_err(|error| format!("Could not start fwupdmgr: {error}"))?;
    if !output.status.success() {
        return Err(crate::util::fail_output(
            &output,
            "Checking firmware devices",
        ));
    }
    let root: serde_json::Value = serde_json::from_slice(&output.stdout)
        .map_err(|error| format!("Could not read the firmware device list: {error}"))?;
    if root
        .get("Devices")
        .and_then(|value| value.as_array())
        .is_none()
    {
        return Err("Firmware response contained no device list".into());
    }
    Ok(parse_firmware_devices(&root))
}

/// What an update runs, kept apart from running it so the arguments can be
/// checked without touching the system.
fn plan_update(kind: &str, name: &str) -> Result<(&'static str, Vec<String>), String> {
    Ok(match kind {
        // The shipping app's shape: pacman authenticates through polkit (a GUI
        // prompt) and never waits on a terminal. yay used to be started in a
        // terminal window, which made updating depend on kitty being
        // installed and left no result the app could read.
        "pacman" if name.is_empty() => (
            "pkexec",
            vec!["pacman".into(), "-Syu".into(), "--noconfirm".into()],
        ),
        "bakery" if name.is_empty() => ("bakery", vec!["update".into(), "--all".into()]),
        "bakery" if crate::util::valid_pkg_name(name) => {
            ("bakery", vec!["update".into(), name.into()])
        }
        "bakery" => return Err(format!("invalid bakery package name '{name}'")),
        "firmware" => ("fwupdmgr", vec!["update".into(), "-y".into()]),
        _ => return Err("Unknown update kind".into()),
    })
}

pub struct Outcome {
    pub ok: bool,
    pub output: String,
}

/// Drain both streams while the command runs so a busy pipe cannot stall it.
pub(crate) fn run_captured(program: &str, args: &[&str]) -> Result<Outcome, String> {
    let mut child = Command::new(program)
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|error| format!("{program}: {error}"))?;
    let stdout = child.stdout.take().unwrap();
    let stderr = child.stderr.take().unwrap();
    let (status, stdout, stderr) = std::thread::scope(|scope| {
        let stdout = scope.spawn(|| stream_output(stdout));
        let stderr = scope.spawn(|| stream_output(stderr));
        (child.wait(), stdout.join().unwrap(), stderr.join().unwrap())
    });
    Ok(Outcome {
        ok: status.map_err(|error| error.to_string())?.success(),
        output: format!("{stdout}\n{stderr}"),
    })
}

fn stream_output(reader: impl std::io::Read) -> String {
    let mut tail = std::collections::VecDeque::with_capacity(8);
    // Both normal lines and terminal-style carriage return progress records.
    let mut bytes = Vec::new();
    let mut record = |bytes: &mut Vec<u8>| {
        let line = strip_ansi(&String::from_utf8_lossy(bytes));
        if !line.trim().is_empty() {
            if tail.len() == 8 {
                tail.pop_front();
            }
            tail.push_back(line.clone());
            append(line);
        }
        bytes.clear();
    };
    for byte in BufReader::new(reader).bytes().map_while(Result::ok) {
        match byte {
            b'\r' | b'\n' => record(&mut bytes),
            byte if bytes.len() < 4096 => bytes.push(byte),
            _ => {}
        }
    }
    record(&mut bytes);
    tail.into_iter().collect::<Vec<_>>().join("\n")
}

/// The last few non-empty lines, for a one-line status under the page lede.
fn tail_lines(text: &str, count: usize) -> String {
    let lines: Vec<&str> = text
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .collect();
    lines[lines.len().saturating_sub(count)..].join(" · ")
}

fn finish(outcome: Outcome, what: &str) -> Result<(), String> {
    if outcome.ok {
        return Ok(());
    }
    let tail = tail_lines(&outcome.output, 6);
    Err(if tail.is_empty() {
        format!("{what} failed.")
    } else {
        format!("{what} failed: {tail}")
    })
}

pub fn update(kind: &str, name: &str) -> Result<(), String> {
    if kind == "pacman" {
        // The page promises a snapshot before every update. Snapper may not be
        // configured, which is not a reason to block the update.
        let _ = crate::backup::create_update_snapshot();
    }
    run_update(kind, name)
}

#[derive(PartialEq, Eq)]
pub enum UpdateAll {
    NeedsConfirmation,
    Complete,
}

/// The update-everything step list, mirroring Updates.svelte: the snapshot
/// step first (labelled by whether snapshots can be taken here), then one
/// step per job, all waiting.
pub(crate) fn update_all_steps() -> Vec<(String, String)> {
    let (configured, live) = crate::backup::snapshot_available();
    let snapshot_label = if live || !configured {
        "Checking for a safety snapshot"
    } else {
        "Taking a safety snapshot"
    };
    vec![
        (snapshot_label.to_string(), "running".to_string()),
        ("System packages".to_string(), "waiting".to_string()),
        ("Bread apps".to_string(), "waiting".to_string()),
        ("Firmware".to_string(), "waiting".to_string()),
    ]
}

pub fn update_all(allow_without_snapshot: bool) -> Result<UpdateAll, String> {
    set_steps(update_all_steps());
    stage("Checking for a safety snapshot…");
    let snapshot = if allow_without_snapshot {
        append("Continuing without a system snapshot".into());
        None
    } else {
        match crate::backup::create_update_snapshot() {
            Ok(snapshot) => snapshot,
            Err(error) => {
                mark_step(0, "failed");
                return Err(error);
            }
        }
    };
    if snapshot.is_some() {
        append(format!(
            "Created system snapshot {}",
            snapshot.as_deref().unwrap()
        ));
    }
    if !allow_without_snapshot && snapshot.is_none() {
        return Ok(UpdateAll::NeedsConfirmation);
    }
    mark_step(0, "done");
    for (offset, kind) in ["pacman", "bakery", "firmware"].iter().enumerate() {
        let index = offset + 1;
        mark_step(index, "running");
        if *kind == "firmware" && !crate::util::command_exists("fwupdmgr") {
            append("Firmware skipped: fwupdmgr is not installed.".into());
            mark_step(index, "done");
            continue;
        }
        if let Err(error) = run_update(kind, "") {
            mark_step(index, "failed");
            return Err(format!("{kind}: {error}"));
        }
        mark_step(index, "done");
    }
    Ok(UpdateAll::Complete)
}

fn run_update(kind: &str, name: &str) -> Result<(), String> {
    let (program, args) = plan_update(kind, name)?;
    stage(match kind {
        "pacman" => "Updating system packages…",
        "bakery" => "Updating bread apps…",
        _ => "Installing firmware updates…",
    });
    let refs: Vec<&str> = args.iter().map(String::as_str).collect();
    finish(run_captured(program, &refs)?, "The update")
}

pub fn pacman_install(packages: &[String]) -> Result<(), String> {
    let allowed = crate::util::allowed_pacman_packages(packages)?;
    let mut args: Vec<String> = vec![
        "pacman".into(),
        "-S".into(),
        "--noconfirm".into(),
        "--".into(),
    ];
    args.extend(allowed);
    let refs: Vec<&str> = args.iter().map(String::as_str).collect();
    finish(run_captured("pkexec", &refs)?, "The install")
}

pub fn bakery_install(name: &str) -> Result<(), String> {
    crate::util::allowed_bakery_install(name)?;
    finish(run_captured("bakery", &["install", name])?, "The install")
}

pub fn firmware_refresh() -> Result<(), String> {
    stage("Checking for firmware updates…");
    finish(
        run_captured("fwupdmgr", &["refresh"])?,
        "The firmware check",
    )
}

pub fn track() -> Result<String, String> {
    let (ok, body) = text_checked("bakery", &["track", "show"])?;
    if !ok {
        return Err(body.trim().to_string());
    }
    Ok(parse_track(&body))
}

/// Port of parse_track_show in src/src/commands/channel.rs. Live bakery
/// prints "Track  dev", which no exact-line check matches: the shipping
/// app reaches "dev" through the substring fallback below, while the old
/// Slint parser fell through to the "stable" default.
fn parse_track(text: &str) -> String {
    const TRACKS: [&str; 3] = ["stable", "beta", "dev"];
    let text = strip_ansi(text);
    for line in text.lines() {
        let line = line.trim();
        let lower = line.to_ascii_lowercase();
        if let Some(rest) = lower.strip_prefix("current track:") {
            return line[line.len() - rest.len()..].trim().to_ascii_lowercase();
        }
        if TRACKS.contains(&line) {
            return line.to_string();
        }
    }
    let lower = text.to_ascii_lowercase();
    for track in TRACKS {
        if lower.contains(track) {
            return track.to_string();
        }
    }
    "stable".into()
}

pub fn set_track(track: &str) -> Result<(), String> {
    if !["stable", "beta", "dev"].contains(&track) {
        return Err("unknown track".into());
    }
    let (ok, body) = text_checked("bakery", &["track", "set", track])?;
    if ok {
        Ok(())
    } else {
        Err(body.trim().to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn update_count_matches_svelte_semantics_on_fixture_lists() {
        let pacman = "\
linux 6.15.1-1 -> 6.15.2-1
bos-settings 0.8.0-1 -> 0.8.1-1 [ignored]
malformed line without arrow
vim 9.1-1 -> 9.1-2
";
        let bakery = "\
  · breadbar is already at 0.3.2
updating bakery 0.7.2-dev.1 → 0.7.3-dev.2
  dry-run: would update bakery to 0.7.3-dev.2
Would update  breadcast  1.2.3
Would update  breadcast  1.2.3
1 updated, 14 already up to date
";
        let system = parse_pacman_updates(pacman);
        let bread = parse_bakery_updates(bakery);
        assert_eq!(system.len(), 3, "malformed pacman lines are skipped");
        assert_eq!(system[0].name, "linux");
        assert_eq!(system[0].latest, "6.15.2-1");
        assert_eq!(system[1].name, "bos-settings");
        assert_eq!(system[2].name, "vim");
        assert_eq!(bread.len(), 2, "bakery names are deduplicated");
        assert_eq!(bread[0].name, "bakery");
        assert_eq!(bread[0].latest, "0.7.3-dev.2");
        assert_eq!(bread[1].name, "breadcast");
        assert_eq!(bread[1].latest, "1.2.3");
        // Home's count is pacman + bakery only; firmware is not a package update.
        assert_eq!(package_total(&system, &bread), 5);
        // A failed check contributes an empty list, as get_updates_status does.
        assert_eq!(package_total(&[], &bread), 2);
        assert_eq!(package_total(&system, &[]), 3);
    }

    #[test]
    fn single_arrow_bakery_output_still_counts() {
        let bakery = "  version      0.5.9 → 0.5.10\nWould update  egress  0.5.10\n";
        let bread = parse_bakery_updates(bakery);
        assert_eq!(bread.len(), 1);
        assert_eq!(bread[0].name, "egress");
        assert_eq!(bread[0].latest, "0.5.10");
    }

    #[test]
    fn track_line_wins() {
        assert_eq!(parse_track("current track: dev\n"), "dev");
        assert_eq!(parse_track("beta"), "beta");
    }

    #[test]
    fn track_parses_live_bakery_output() {
        // `bakery track show` on the dev track prints exactly this; the
        // shipping fallback finds "dev" as a substring (stable and beta do
        // not appear in the text).
        assert_eq!(parse_track("Track  dev\n"), "dev");
        assert_eq!(parse_track("Track  beta\n"), "beta");
        assert_eq!(parse_track("Track  stable\n"), "stable");
        assert_eq!(parse_track("Current track: beta\n"), "beta");
        // The substring fallback runs in stable, beta, dev order, matching
        // parse_track_show in channel.rs.
        assert_eq!(parse_track("was stable, now on dev\n"), "stable");
        assert_eq!(parse_track("no track here\n"), "stable");
    }

    #[test]
    fn security_database_classification_matches_the_tauri_command() {
        for (name, plugin) in [
            ("UEFI dbx", None),
            ("UEFI dbx", Some("uefi_capsule")),
            ("Microsoft UEFI CA", None),
            ("KEK CA", Some("uefi_kek")),
            ("Option ROM UEFI CA", Some("uefi_db")),
            ("Windows UEFI CA", Some("uefi_db")),
            ("Certificates", Some("uefi-kek")),
            ("Platform Key", Some("uefi-pk")),
            ("Secure Boot lists", Some("uefi-dbx")),
        ] {
            assert!(
                is_security_database(name, plugin),
                "{name} / {plugin:?} is a certificate database"
            );
        }
        for (name, plugin) in [
            ("System Firmware", Some("uefi_capsule")),
            ("UEFI Device Firmware", Some("uefi_capsule")),
            ("Hub", Some("genesys")),
            ("Integrated Camera", Some("dfu")),
            ("Secure Boot", Some("uefi_capsule")),
        ] {
            assert!(
                !is_security_database(name, plugin),
                "{name} / {plugin:?} is hardware, not a certificate list"
            );
        }
    }

    #[test]
    fn firmware_grouping_keeps_hardware_on_main_list_and_certificates_at_count_four() {
        // Live-shaped fwupdmgr output (names, plugins, versions trimmed to
        // the updatable subset): two identical Hubs stay separate rows and
        // order is response order within each group.
        let root: serde_json::Value = serde_json::from_str(
            r#"{"Devices":[
                {"Name":"Hub","Plugin":"genesys","Version":"88.16","Flags":["updatable"]},
                {"Name":"Hub","Plugin":"genesys","Version":"88.17","Flags":["updatable"]},
                {"Name":"Integrated Camera","Plugin":"dfu","Version":"10.7","Flags":["updatable"]},
                {"Name":"KEK CA","Plugin":"uefi_kek","Version":"2023","Flags":["updatable"]},
                {"Name":"MZAL81T0HFLB-00BL2","Plugin":"nvme","Version":"5L1QKXF7","Flags":["updatable"]},
                {"Name":"Option ROM UEFI CA","Plugin":"uefi_db","Version":"2023","Flags":["updatable"]},
                {"Name":"System Firmware","Plugin":"uefi_capsule","Version":"1662189609","Flags":["updatable"]},
                {"Name":"UEFI Device Firmware","Plugin":"uefi_capsule","Version":"16777219","Flags":["updatable"]},
                {"Name":"UEFI Device Firmware","Plugin":"uefi_capsule","Flags":["updatable"]},
                {"Name":"UEFI dbx","Plugin":"uefi_dbx","Version":"0","Flags":["updatable"]},
                {"Name":"Windows UEFI CA","Plugin":"uefi_db","Version":"2023","Flags":["updatable"]},
                {"Name":"Not updatable","Plugin":"uefi_dbx","Version":"1","Flags":[]}
            ]}"#,
        )
        .unwrap();
        let devices = parse_firmware_devices(&root);
        assert_eq!(devices.len(), 11, "non-updatable devices are excluded");
        let (regular, databases) = split_firmware(&devices);
        fn names<'a>(group: &[&'a Firmware]) -> Vec<&'a str> {
            group
                .iter()
                .map(|device| device.name.as_str())
                .collect::<Vec<_>>()
        }
        assert_eq!(
            names(&regular),
            [
                "Hub",
                "Hub",
                "Integrated Camera",
                "MZAL81T0HFLB-00BL2",
                "System Firmware",
                "UEFI Device Firmware",
                "UEFI Device Firmware",
            ]
        );
        assert_eq!(
            names(&databases),
            [
                "KEK CA",
                "Option ROM UEFI CA",
                "UEFI dbx",
                "Windows UEFI CA"
            ],
            "the disclosure count is the grouped certificate entries"
        );
        assert_eq!(databases.len(), 4);
        assert_eq!(regular[0].version, "88.16");
        assert_eq!(
            regular[6].version, "unknown",
            "a missing Version reads as unknown, as in the Tauri command"
        );
    }

    #[test]
    fn updates_go_through_polkit_not_a_terminal() {
        let (program, args) = plan_update("pacman", "").unwrap();
        assert_eq!(program, "pkexec");
        assert_eq!(args, ["pacman", "-Syu", "--noconfirm"]);
        let (program, args) = plan_update("bakery", "").unwrap();
        assert_eq!(program, "bakery");
        assert_eq!(args, ["update", "--all"]);
        let (program, args) = plan_update("firmware", "").unwrap();
        assert_eq!(program, "fwupdmgr");
        assert_eq!(args, ["update", "-y"]);
        assert!(plan_update("bakery", "--noconfirm").is_err());
        assert!(plan_update("nonsense", "").is_err());
    }

    #[test]
    fn update_all_steps_mirror_the_shipping_step_list() {
        let steps = update_all_steps();
        assert_eq!(steps.len(), 4);
        assert!(
            steps[0].0 == "Taking a safety snapshot"
                || steps[0].0 == "Checking for a safety snapshot",
            "{}",
            steps[0].0
        );
        assert_eq!(steps[0].1, "running");
        assert_eq!(steps[1].0, "System packages");
        assert_eq!(steps[2].0, "Bread apps");
        assert_eq!(steps[3].0, "Firmware");
        assert!(steps[1..].iter().all(|step| step.1 == "waiting"));
    }

    #[test]
    fn a_failure_shows_the_end_of_the_output() {
        let outcome = Outcome {
            ok: false,
            output: "resolving dependencies...\n\nerror: failed to commit transaction (conflicting files)\n".into(),
        };
        let error = finish(outcome, "The update").unwrap_err();
        assert!(error.starts_with("The update failed: "), "{error}");
        assert!(error.contains("conflicting files"), "{error}");
        assert!(matches!(tail_lines("a\nb\nc", 2).as_str(), "b · c"));
        assert_eq!(tail_lines("  \n\n", 3), "");
    }
}
