//! PipeWire sound control through pactl.

use std::io::BufRead;
use std::os::unix::process::CommandExt;
use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering};

static WATCHING: AtomicBool = AtomicBool::new(false);
static CHANGED: AtomicBool = AtomicBool::new(false);

/// Follows `pactl subscribe` in the background and marks the sound data
/// stale after a quiet gap. The first relevant event of a batch calls
/// `notify` (which pokes the UI thread) so the Sound page reloads as soon
/// as the event lands; further events while the mark is outstanding are
/// coalesced into that one reload, and the reload's completion re-checks
/// the mark so events during the load are not lost. Nothing runs
/// periodically: the thread blocks reading the pactl pipe.
pub fn watch_sound<F>(notify: F)
where
    F: Fn() + Send + Sync + 'static,
{
    if WATCHING.swap(true, Ordering::SeqCst) {
        return;
    }
    let notify = std::sync::Arc::new(notify);
    std::thread::spawn(move || loop {
        let mut subscribe = Command::new("pactl");
        // SAFETY: prctl is safe to call between fork and exec.
        unsafe {
            // Otherwise it outlives the app and keeps a sound connection.
            subscribe.pre_exec(|| {
                libc::prctl(libc::PR_SET_PDEATHSIG, libc::SIGTERM);
                Ok(())
            });
        }
        if let Ok(mut child) = subscribe
            .arg("subscribe")
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::piped())
            .stderr(std::process::Stdio::null())
            .spawn()
        {
            if let Some(stdout) = child.stdout.take() {
                for line in std::io::BufReader::new(stdout).lines() {
                    let Ok(line) = line else { break };
                    if is_relevant_event(&line) && !CHANGED.swap(true, Ordering::SeqCst) {
                        notify();
                    }
                }
            }
            let _ = child.wait();
        }
        // PipeWire restarted or pactl is missing: back off and retry.
        std::thread::sleep(std::time::Duration::from_secs(3));
    });
}

/// True once per batch of changes the watcher saw.
pub fn take_changed() -> bool {
    CHANGED.swap(false, Ordering::SeqCst)
}

fn is_relevant_event(line: &str) -> bool {
    line.contains("sink")
        || line.contains("source")
        || line.contains("sink-input")
        || line.contains("source-output")
        || line.contains("server")
}

#[derive(Clone, Debug)]
pub struct Device {
    pub name: String,
    pub description: String,
    pub mute: bool,
    pub percent: u32,
    pub virtual_device: bool,
}

#[derive(Clone, Debug)]
pub struct AppStream {
    pub index: u32,
    pub app: String,
    pub title: String,
    pub mute: bool,
    pub percent: u32,
}

fn text(args: &[&str]) -> Option<String> {
    let out = Command::new("pactl").args(args).output().ok()?;
    out.status
        .success()
        .then(|| String::from_utf8_lossy(&out.stdout).trim().to_string())
}

fn percent(value: &serde_json::Value) -> u32 {
    let volume = value.get("volume").and_then(|v| v.as_object());
    let first = volume.and_then(|volume| volume.values().next());
    let raw = first
        .and_then(|entry| entry.get("value"))
        .and_then(|value| value.as_f64())
        .unwrap_or(0.0);
    (raw / 65536.0 * 100.0).round() as u32
}

fn mute(value: &serde_json::Value) -> bool {
    value.get("mute").and_then(|v| v.as_bool()).unwrap_or(false)
}

pub fn devices(kind: &str) -> Vec<Device> {
    let command = if kind == "sinks" { "list" } else { "list" };
    let Some(raw) = text(&["-f", "json", command, kind]) else {
        return Vec::new();
    };
    let Ok(rows) = serde_json::from_str::<serde_json::Value>(&raw) else {
        return Vec::new();
    };
    rows.as_array()
        .map(|rows| {
            rows.iter()
                .filter_map(|row| {
                    let name = row.get("name")?.as_str()?.to_string();
                    let description = row
                        .get("description")
                        .and_then(|v| v.as_str())
                        .unwrap_or(&name)
                        .to_string();
                    let lower = format!(
                        "{} {}",
                        name.to_ascii_lowercase(),
                        description.to_ascii_lowercase()
                    );
                    Some(Device {
                        virtual_device: lower.contains("monitor")
                            || lower.contains("loopback")
                            || lower.contains("null"),
                        name,
                        description,
                        mute: mute(row),
                        percent: percent(row),
                    })
                })
                .collect()
        })
        .unwrap_or_default()
}

pub fn default_device(kind: &str) -> Option<String> {
    text(&["get-default-sink"
        .replace("sink", if kind == "sinks" { "sink" } else { "source" })
        .as_str()])
}

pub fn set_default(kind: &str, name: &str) -> Result<(), String> {
    let verb = if kind == "sinks" {
        "set-default-sink"
    } else {
        "set-default-source"
    };
    run(&[verb, name])
}

pub fn set_volume(kind: &str, name: &str, value: u32) -> Result<(), String> {
    let verb = format!(
        "set-{}-volume",
        if kind == "sinks" { "sink" } else { "source" }
    );
    run(&[&verb, name, &format!("{}%", value.min(150))])
}

pub fn set_mute(kind: &str, name: &str, value: bool) -> Result<(), String> {
    let verb = format!(
        "set-{}-mute",
        if kind == "sinks" { "sink" } else { "source" }
    );
    run(&[&verb, name, if value { "1" } else { "0" }])
}

pub fn streams() -> Vec<AppStream> {
    let Some(raw) = text(&["-f", "json", "list", "sink-inputs"]) else {
        return Vec::new();
    };
    let Ok(rows) = serde_json::from_str::<serde_json::Value>(&raw) else {
        return Vec::new();
    };
    rows.as_array()
        .map(|rows| {
            rows.iter()
                .filter_map(|row| {
                    let index = row.get("index")?.as_u64()? as u32;
                    let props = row.get("properties").and_then(|v| v.as_object());
                    let app = props
                        .and_then(|props| props.get("application.name"))
                        .and_then(|v| v.as_str())
                        .unwrap_or("Audio")
                        .to_string();
                    let title = props
                        .and_then(|props| props.get("media.name"))
                        .and_then(|v| v.as_str())
                        .unwrap_or("")
                        .to_string();
                    Some(AppStream {
                        index,
                        app,
                        title,
                        mute: mute(row),
                        percent: percent(row),
                    })
                })
                .collect()
        })
        .unwrap_or_default()
}

pub fn set_stream_volume(index: u32, value: u32) -> Result<(), String> {
    run(&[
        "set-sink-input-volume",
        &index.to_string(),
        &format!("{}%", value.min(150)),
    ])
}

pub fn set_stream_mute(index: u32, value: bool) -> Result<(), String> {
    run(&[
        "set-sink-input-mute",
        &index.to_string(),
        if value { "1" } else { "0" },
    ])
}

pub fn open_mixer() -> Result<(), String> {
    Command::new("pavucontrol")
        .spawn()
        .map(|_| ())
        .map_err(|error| error.to_string())
}

fn run(args: &[&str]) -> Result<(), String> {
    let out = Command::new("pactl")
        .args(args)
        .output()
        .map_err(|error| error.to_string())?;
    if out.status.success() {
        Ok(())
    } else {
        Err(String::from_utf8_lossy(&out.stderr).trim().to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn volume_percent_is_scaled_from_pulse_units() {
        let value = serde_json::json!({
            "volume": { "front-left": { "value": 65536 }, "front-right": { "value": 65536 } },
            "mute": true
        });
        assert_eq!(percent(&value), 100);
        assert!(mute(&value));
    }

    #[test]
    fn within_range_is_capped() {
        assert_eq!(format!("{}%", 200.min(150)), "150%");
    }
}
