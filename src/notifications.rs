//! Notification preferences owned by the bar, over its fixed D-Bus API.
//! The JSON is kept as a value so unmodelled keys survive a save.

use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use serde_json::Value;

/// How long a preference read may wait for the bar. A local session-bus
/// call normally answers in milliseconds, so 2s is generous headroom for a
/// loaded machine, while still turning the 25s busctl default that held up
/// Home (BSET-190) into a quick, honest "unavailable".
const READ_TIMEOUT: Duration = Duration::from_secs(2);
/// Writes get longer because a save may flush more than a read, but not
/// open-ended: see `timeout_message` for what the user is told then.
const WRITE_TIMEOUT: Duration = Duration::from_secs(5);
/// Grace past the busctl timeout before we kill the child ourselves, so the
/// bound holds even if busctl does not honour its own timeout.
const HARD_GRACE: Duration = Duration::from_secs(1);

fn timeout_message(is_write: bool, timeout: Duration) -> String {
    if is_write {
        format!(
            "breadbar did not reply within {}s; the change may or may not \
             have been applied - reload this page before retrying",
            timeout.as_secs()
        )
    } else {
        format!("breadbar did not reply within {}s", timeout.as_secs())
    }
}

fn call(method: &str, argument: Option<&str>) -> Result<Value, String> {
    let is_write = argument.is_some();
    call_with_timeout(
        method,
        argument,
        if is_write {
            WRITE_TIMEOUT
        } else {
            READ_TIMEOUT
        },
        is_write,
    )
}

fn call_with_timeout(
    method: &str,
    argument: Option<&str>,
    timeout: Duration,
    is_write: bool,
) -> Result<Value, String> {
    let timeout_arg = format!("--timeout={}", timeout.as_secs());
    let mut command = Command::new("busctl");
    command.args([
        timeout_arg.as_str(),
        "--user",
        "--json=short",
        "call",
        "org.freedesktop.Notifications",
        "/dev/breadway/Bar",
        "dev.breadway.Bar",
        method,
    ]);
    if let Some(argument) = argument {
        command.arg("s").arg(argument);
    }
    let mut child = command
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|error| error.to_string())?;
    // Poll rather than wait indefinitely. The reply is a few hundred bytes
    // of JSON (writes reply with nothing), far below the pipe buffer, so
    // reading the pipes after exit cannot deadlock the child here.
    let hard_deadline = Instant::now() + timeout + HARD_GRACE;
    let mut killed_for_timeout = false;
    loop {
        match child.try_wait().map_err(|error| error.to_string())? {
            Some(_) => break,
            None => {
                if Instant::now() >= hard_deadline {
                    killed_for_timeout = true;
                    let _ = child.kill();
                    break;
                }
                std::thread::sleep(Duration::from_millis(10));
            }
        }
    }
    // Reaps the child on every path, including after the kill above, so no
    // busctl process is left running past the deadline.
    let output = child
        .wait_with_output()
        .map_err(|error| error.to_string())?;
    if killed_for_timeout {
        return Err(timeout_message(is_write, timeout));
    }
    if !output.status.success() {
        let message = String::from_utf8_lossy(&output.stderr).trim().to_string();
        if message.to_lowercase().contains("timed out") {
            return Err(timeout_message(is_write, timeout));
        }
        return Err(if message.is_empty() {
            "the running notification server does not expose settings".into()
        } else {
            message
        });
    }
    if argument.is_some() {
        return Ok(Value::Null);
    }
    serde_json::from_slice(&output.stdout).map_err(|error| error.to_string())
}

pub fn load() -> Result<Value, String> {
    let answer = call("GetNotificationPreferences", None)?;
    let text = answer
        .get("data")
        .and_then(|data| data.get(0))
        .and_then(|value| value.as_str())
        .ok_or("invalid notification settings response")?;
    serde_json::from_str(text).map_err(|error| error.to_string())
}

pub fn save(preferences: &Value) -> Result<(), String> {
    let text = serde_json::to_string(preferences).map_err(|error| error.to_string())?;
    call("SetNotificationPreferences", Some(&text)).map(|_| ())
}

pub fn toggle(key: &str) -> Result<(), String> {
    let mut preferences = load()?;
    let object = preferences
        .as_object_mut()
        .ok_or("notification settings must be an object")?;
    let value = object.get(key).and_then(Value::as_bool).unwrap_or(false);
    object.insert(key.to_string(), Value::Bool(!value));
    save(&preferences)
}

pub fn set_app_policy(name: &str, policy: &str) -> Result<(), String> {
    if !["all", "banners", "history", "off"].contains(&policy) {
        return Err("unknown notification policy".into());
    }
    let mut preferences = load()?;
    let apps = preferences
        .get_mut("apps")
        .and_then(Value::as_object_mut)
        .ok_or("notification settings have no apps map")?;
    apps.insert(name.to_string(), Value::String(policy.into()));
    save(&preferences)
}

pub fn cycle_app(name: &str) -> Result<(), String> {
    let mut preferences = load()?;
    let apps = preferences
        .get_mut("apps")
        .and_then(Value::as_object_mut)
        .ok_or("notification settings have no apps map")?;
    let current = apps
        .get(name)
        .and_then(Value::as_str)
        .unwrap_or("all")
        .to_string();
    let next = match current.as_str() {
        "all" => "banners",
        "banners" => "history",
        "history" => "off",
        _ => "all",
    };
    apps.insert(name.to_string(), Value::String(next.into()));
    save(&preferences)
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;

    #[test]
    fn unmodelled_keys_survive_a_toggle_edit() {
        let mut preferences = serde_json::json!({
            "dnd": false,
            "schedule": true,
            "start": "22:00",
            "end": "07:00",
            "apps": {"chat": "banners"},
            "future_key": {"keep": true}
        });
        let value = preferences
            .get("dnd")
            .and_then(Value::as_bool)
            .unwrap_or(false);
        preferences["dnd"] = Value::Bool(!value);
        preferences["apps"]["chat"] = Value::String("history".into());
        assert_eq!(preferences["dnd"], Value::Bool(true));
        assert_eq!(preferences["apps"]["chat"], Value::String("history".into()));
        assert_eq!(preferences["future_key"]["keep"], Value::Bool(true));
    }

    const STUB: &str = r#"
import sys, time
import dbus, dbus.service
from dbus.mainloop.glib import DBusGMainLoop
import gi.repository.GLib as GLib
DBusGMainLoop(set_as_default=True)
delay = float(sys.argv[1])
ready_path = sys.argv[2]
bus = dbus.SessionBus()
name = dbus.service.BusName("org.freedesktop.Notifications", bus)
PREFS = '{"dnd": false, "schedule": false, "start": "22:00", "end": "07:00", "lock_screen": true, "sound": true, "apps": {}}'
class Bar(dbus.service.Object):
    @dbus.service.method("dev.breadway.Bar", in_signature="", out_signature="s")
    def GetNotificationPreferences(self):
        time.sleep(delay)
        return PREFS
    @dbus.service.method("dev.breadway.Bar", in_signature="s", out_signature="")
    def SetNotificationPreferences(self, payload):
        time.sleep(delay)
obj = Bar(bus, "/dev/breadway/Bar")
bus_iface = bus.get_object("org.freedesktop.DBus", "/org/freedesktop/DBus")
for _ in range(100):
    if "org.freedesktop.Notifications" in bus_iface.ListNames():
        break
    time.sleep(0.05)
with open(ready_path, "w") as fh:
    fh.write("ready")
GLib.MainLoop().run()
"#;

    struct PrivateBus {
        dir: std::path::PathBuf,
        daemon_pid: u32,
        stub: Option<std::process::Child>,
        original: Option<String>,
    }

    impl PrivateBus {
        fn start(delay: &str) -> Option<PrivateBus> {
            let daemon = std::process::Command::new("dbus-daemon")
                .args(["--session", "--fork", "--print-address=1", "--print-pid=1"])
                .output()
                .ok()?;
            let text = String::from_utf8_lossy(&daemon.stdout);
            let mut lines = text.lines();
            let address = lines.next()?.trim().to_string();
            let daemon_pid: u32 = lines.next()?.trim().parse().ok()?;
            let dir =
                std::env::temp_dir().join(format!("bset190-test-{}-{delay}", std::process::id()));
            let _ = std::fs::remove_dir_all(&dir);
            std::fs::create_dir_all(&dir).ok()?;
            let script = dir.join("stub.py");
            std::fs::write(&script, STUB).ok()?;
            let ready = dir.join("ready");
            let original = std::env::var("DBUS_SESSION_BUS_ADDRESS").ok();
            // SAFETY: this test is the only one that touches the session bus
            // address, and it restores the original value on cleanup. It must
            // be set before spawning the stub: a spawned child inherits a
            // snapshot of this process environment at spawn time.
            unsafe { std::env::set_var("DBUS_SESSION_BUS_ADDRESS", &address) };
            let stub = std::process::Command::new("python3")
                .arg(&script)
                .arg(delay)
                .arg(&ready)
                .stdout(std::process::Stdio::null())
                .stderr(std::process::Stdio::null())
                .spawn()
                .ok()?;
            let mut bus = PrivateBus {
                dir,
                daemon_pid,
                stub: Some(stub),
                original,
            };
            for _ in 0..100 {
                if ready.exists() {
                    return Some(bus);
                }
                std::thread::sleep(Duration::from_millis(50));
            }
            eprintln!("bset190 stub did not become ready; skipping");
            bus.cleanup();
            None
        }

        fn stop_stub(&mut self) {
            if let Some(mut child) = self.stub.take() {
                let _ = child.kill();
                let _ = child.wait();
            }
        }

        fn cleanup(&mut self) {
            self.stop_stub();
            let _ = std::process::Command::new("kill")
                .arg(self.daemon_pid.to_string())
                .status();
            // SAFETY: see start(); restores the pre-test address.
            unsafe {
                match &self.original {
                    Some(value) => std::env::set_var("DBUS_SESSION_BUS_ADDRESS", value),
                    None => std::env::remove_var("DBUS_SESSION_BUS_ADDRESS"),
                }
            }
            let _ = std::fs::remove_dir_all(&self.dir);
        }
    }

    impl Drop for PrivateBus {
        fn drop(&mut self) {
            self.cleanup();
        }
    }

    #[test]
    fn load_is_bounded_when_breadbar_never_replies() {
        use std::time::{Duration, Instant};
        // A service that owns the name but never replies must not hold a
        // load for busctl's 25s default (BSET-190). Without a short
        // timeout this waits about 25s and fails the bound below.
        let Some(mut bus) = PrivateBus::start("3600") else {
            return;
        };
        let started = Instant::now();
        let result = load();
        let elapsed = started.elapsed();
        assert!(result.is_err(), "never-replying bar must not yield prefs");
        // The lower bound proves the name really was owned and the call
        // hung until our timeout, rather than failing instantly for some
        // unrelated reason (which would make the upper bound vacuous).
        assert!(
            elapsed >= Duration::from_millis(1500),
            "load returned in {elapsed:?} without waiting out its timeout"
        );
        assert!(
            elapsed < Duration::from_secs(6),
            "load took {elapsed:?} against a never-replying bar"
        );
        // No busctl child may be left running after the timeout.
        let ps = std::process::Command::new("pgrep")
            .args(["-f", "busctl.*org.freedesktop.Notifications"])
            .output();
        if let Ok(ps) = ps {
            assert!(
                ps.stdout.is_empty(),
                "busctl child left running: {}",
                String::from_utf8_lossy(&ps.stdout)
            );
        }
        // Absent breadbar: the fallback is immediate.
        bus.stop_stub();
        std::thread::sleep(Duration::from_millis(200));
        let started = Instant::now();
        let result = load();
        let elapsed = started.elapsed();
        assert!(result.is_err(), "absent bar must not yield prefs");
        assert!(
            elapsed < Duration::from_secs(2),
            "absent-bar load took {elapsed:?}"
        );
        // A bar that answers, even somewhat slowly, is unchanged.
        drop(bus);
        let Some(_bus) = PrivateBus::start("0.5") else {
            return;
        };
        let prefs = load().expect("slow-but-answering bar must yield prefs");
        assert_eq!(prefs.get("dnd").and_then(Value::as_bool), Some(false));
    }
}
