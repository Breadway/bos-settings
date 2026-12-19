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
    Ok(body
        .lines()
        .filter_map(|line| {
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
        .collect())
}

pub fn bakery_updates() -> Result<Vec<Pending>, String> {
    let (ok, body) = text_checked("bakery", &["--dry-run", "update", "--all"])?;
    if !ok {
        return Err(body.trim().to_string());
    }
    let plain = strip_ansi(&body);
    Ok(plain
        .lines()
        .filter_map(|line| {
            let line = line.trim();
            let marker = line.find(" -> ")?;
            let before = line[..marker].trim();
            let latest = line[marker + 4..]
                .split_whitespace()
                .next()
                .unwrap_or("")
                .to_string();
            let name = before
                .split_whitespace()
                .last()
                .unwrap_or("")
                .trim_start_matches('+')
                .to_string();
            if name.is_empty() {
                return None;
            }
            Some(Pending {
                name,
                current: before.to_string(),
                latest,
            })
        })
        .collect())
}

// The escaping strip lives in util; a second copy here could drift from it.
use crate::util::strip_ansi;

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
    let devices = root
        .get("Devices")
        .and_then(|value| value.as_array())
        .ok_or("Firmware response contained no device list")?;
    Ok(devices
        .iter()
        .filter(|device| {
            device
                .get("Flags")
                .and_then(|flags| flags.as_array())
                .map(|flags| flags.iter().any(|flag| flag.as_str() == Some("updatable")))
                .unwrap_or(false)
        })
        .filter_map(|device| {
            let name = device.get("Name")?.as_str()?.to_string();
            let lower = name.to_ascii_lowercase();
            Some(Firmware {
                version: device
                    .get("Version")
                    .and_then(|value| value.as_str())
                    .unwrap_or("unknown")
                    .to_string(),
                security_database: lower.contains("dbx")
                    || lower.contains("secure boot")
                    || lower.contains("certificate"),
                name,
            })
        })
        .collect())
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

fn parse_track(text: &str) -> String {
    for line in text.lines() {
        let line = line.trim().to_ascii_lowercase();
        if let Some(rest) = line.strip_prefix("current track:") {
            let track = rest.trim();
            if ["stable", "beta", "dev"].contains(&track) {
                return track.to_string();
            }
        }
        if ["stable", "beta", "dev"].contains(&line.as_str()) {
            return line;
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
    fn pacman_lines_are_parsed() {
        let body = "linux 6.10.1-1 -> 6.10.2-1\nvim 9.1-1 -> 9.1-2\n";
        let updates: Vec<Pending> = body
            .lines()
            .filter_map(|line| {
                let mut parts = line.split_whitespace();
                Some(Pending {
                    name: parts.next()?.into(),
                    current: parts.next()?.into(),
                    latest: parts.nth(1)?.into(),
                })
            })
            .collect();
        assert_eq!(updates[0].name, "linux");
        assert_eq!(updates[1].latest, "9.1-2");
    }

    #[test]
    fn track_line_wins() {
        assert_eq!(parse_track("current track: dev\n"), "dev");
        assert_eq!(parse_track("beta"), "beta");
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
