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
    call_with_program("busctl", method, argument, timeout, is_write, &[])
}

/// One pipe-drain message. The EOF markers let the caller stop waiting as
/// soon as both streams close, without ever blocking on a pipe held open
/// by a surviving grandchild.
enum PipeMsg {
    Stdout(Vec<u8>),
    Stderr(Vec<u8>),
    StdoutEof,
    StderrEof,
}

/// Upper bound on captured output kept in memory. Anything past this is
/// still drained (so the child never blocks on a full pipe) and dropped;
/// notification replies are a few hundred bytes, far below this.
const MAX_CAPTURED: usize = 8 * 1024 * 1024;
/// How long to keep draining after the child exits, for a grandchild that
/// inherited the pipes but will not close them. Bounded on purpose: the
/// child's own output is already in flight by then.
const DRAIN_GRACE: Duration = Duration::from_millis(500);
/// How long to wait for the killed child to actually exit before giving
/// up ownership of the result (the timeout error is returned regardless).
const REAP_GRACE: Duration = Duration::from_secs(1);

fn spawn_reader<R: std::io::Read + Send + 'static>(
    mut source: R,
    sender: std::sync::mpsc::SyncSender<PipeMsg>,
    is_stdout: bool,
) {
    let mut buffer = [0u8; 8192];
    loop {
        match source.read(&mut buffer) {
            Ok(0) | Err(_) => {
                let _ = sender.send(if is_stdout {
                    PipeMsg::StdoutEof
                } else {
                    PipeMsg::StderrEof
                });
                return;
            }
            Ok(count) => {
                let chunk = buffer[..count].to_vec();
                let message = if is_stdout {
                    PipeMsg::Stdout(chunk)
                } else {
                    PipeMsg::Stderr(chunk)
                };
                if sender.send(message).is_err() {
                    return;
                }
            }
        }
    }
}

/// Kill a whole process group. The child is made a group leader at spawn
/// (`process_group(0)`), so `-pgid` reaches any grandchild that inherited
/// the pipes as well as the child itself.
fn kill_process_group(pgid: i32) {
    // SAFETY: pgid is our own child's pid, made a process-group leader at
    // spawn, and this is only called while that child is still running,
    // so the group cannot have been recycled.
    unsafe {
        libc::kill(-pgid, libc::SIGKILL);
    }
}

fn call_with_program(
    program: &str,
    method: &str,
    argument: Option<&str>,
    timeout: Duration,
    is_write: bool,
    envs: &[(&str, &str)],
) -> Result<Value, String> {
    use std::os::unix::process::CommandExt;

    let timeout_arg = format!("--timeout={}", timeout.as_secs());
    let mut command = Command::new(program);
    command
        .args([
            timeout_arg.as_str(),
            "--user",
            "--json=short",
            "call",
            "org.freedesktop.Notifications",
            "/dev/breadway/Bar",
            "dev.breadway.Bar",
            method,
        ])
        .envs(envs.iter().copied())
        .process_group(0);
    if let Some(argument) = argument {
        command.arg("s").arg(argument);
    }
    let mut child = command
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|error| error.to_string())?;
    let pgid = child.id() as i32;

    // Drain both pipes on reader threads from the start. Reading only
    // after exit would deadlock a child whose reply exceeds the pipe
    // buffer, and would block forever on a pipe a grandchild inherited.
    let (sender, receiver) = std::sync::mpsc::sync_channel::<PipeMsg>(64);
    if let Some(stdout) = child.stdout.take() {
        let sender = sender.clone();
        std::thread::Builder::new()
            .name("bset190-stdout-drain".into())
            .spawn(move || spawn_reader(stdout, sender, true))
            .map_err(|error| error.to_string())?;
    }
    if let Some(stderr) = child.stderr.take() {
        std::thread::Builder::new()
            .name("bset190-stderr-drain".into())
            .spawn(move || spawn_reader(stderr, sender, false))
            .map_err(|error| error.to_string())?;
    }

    let mut captured_stdout: Vec<u8> = Vec::new();
    let mut captured_stderr: Vec<u8> = Vec::new();
    let mut stdout_eof = false;
    let mut stderr_eof = false;
    let drain = |msg: PipeMsg,
                 out: &mut Vec<u8>,
                 err: &mut Vec<u8>,
                 out_eof: &mut bool,
                 err_eof: &mut bool| {
        match msg {
            PipeMsg::Stdout(chunk) => {
                if out.len() < MAX_CAPTURED {
                    let keep = (MAX_CAPTURED - out.len()).min(chunk.len());
                    out.extend_from_slice(&chunk[..keep]);
                }
            }
            PipeMsg::Stderr(chunk) => {
                if err.len() < MAX_CAPTURED {
                    let keep = (MAX_CAPTURED - err.len()).min(chunk.len());
                    err.extend_from_slice(&chunk[..keep]);
                }
            }
            PipeMsg::StdoutEof => *out_eof = true,
            PipeMsg::StderrEof => *err_eof = true,
        }
    };
    macro_rules! pump {
        () => {
            while let Ok(msg) = receiver.try_recv() {
                drain(
                    msg,
                    &mut captured_stdout,
                    &mut captured_stderr,
                    &mut stdout_eof,
                    &mut stderr_eof,
                )
            }
        };
    }

    let hard_deadline = Instant::now() + timeout + HARD_GRACE;
    let mut status = None;
    let mut exited_at: Option<Instant> = None;
    let mut killed_for_timeout = false;
    loop {
        pump!();
        if status.is_none() {
            match child.try_wait() {
                Ok(Some(exited)) => {
                    status = Some(exited);
                    exited_at = Some(Instant::now());
                }
                Ok(None) => {
                    if Instant::now() >= hard_deadline {
                        killed_for_timeout = true;
                        kill_process_group(pgid);
                        break;
                    }
                }
                Err(error) => {
                    kill_process_group(pgid);
                    return Err(error.to_string());
                }
            }
        }
        if stdout_eof && stderr_eof {
            break;
        }
        if let Some(exited) = exited_at {
            if exited.elapsed() >= DRAIN_GRACE {
                break;
            }
        }
        std::thread::sleep(Duration::from_millis(10));
    }

    if killed_for_timeout {
        // Reap the direct child with a bounded wait (a SIGKILLed child
        // exits promptly); the group kill above already took down any
        // pipe-holding grandchildren, so the readers see EOF and the
        // drain threads finish on their own.
        let reap_deadline = Instant::now() + REAP_GRACE;
        loop {
            pump!();
            match child.try_wait() {
                Ok(Some(_)) => break,
                _ if Instant::now() < reap_deadline => {
                    std::thread::sleep(Duration::from_millis(10));
                }
                _ => break,
            }
        }
        return Err(timeout_message(is_write, timeout));
    }

    let status = status.expect("loop only exits with a status or a kill");
    pump!();
    if !status.success() {
        let message = String::from_utf8_lossy(&captured_stderr).trim().to_string();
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
    serde_json::from_slice(&captured_stdout).map_err(|error| error.to_string())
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

    fn unique_dir(tag: &str) -> std::path::PathBuf {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let dir =
            std::env::temp_dir().join(format!("bset190-{tag}-{}-{nanos}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("create temp dir");
        dir
    }

    fn write_executable(dir: &std::path::Path, name: &str, body: &str) -> std::path::PathBuf {
        use std::os::unix::fs::PermissionsExt;
        let path = dir.join(name);
        std::fs::write(&path, body).expect("write fake program");
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755))
            .expect("chmod fake program");
        path
    }

    /// A fake busctl that emits a valid reply larger than the 64 KiB pipe
    /// buffer. Reading pipes only after exit (the old code) deadlocks
    /// here: the writer blocks mid-reply and is killed at the deadline.
    #[test]
    fn large_reply_is_drained_concurrently() {
        let dir = unique_dir("large");
        let fake = write_executable(
            &dir,
            "fake-busctl",
            "#!/usr/bin/env python3\n\
             import json, sys\n\
             pad = 'x' * 200000\n\
             prefs = json.dumps({'dnd': True, 'pad': pad})\n\
             sys.stdout.write(json.dumps({'data': [prefs]}))\n",
        );
        let result = call_with_program(
            fake.to_str().expect("utf8 path"),
            "GetNotificationPreferences",
            None,
            Duration::from_secs(2),
            false,
            &[],
        );
        let _ = std::fs::remove_dir_all(&dir);
        let value = result.expect("large reply must be drained and parsed");
        let text = value
            .get("data")
            .and_then(Value::as_array)
            .and_then(|a| a.first())
            .and_then(Value::as_str)
            .expect("data[0] string");
        assert!(
            text.len() > 128 * 1024,
            "reply was truncated: {}",
            text.len()
        );
        let prefs: Value = serde_json::from_str(text).expect("inner prefs parse");
        assert_eq!(prefs.get("dnd").and_then(Value::as_bool), Some(true));
    }

    /// A fake busctl that spawns a `sleep` grandchild inheriting its
    /// pipes, then hangs. The deadline kill must take the whole process
    /// group down, return promptly, and leave neither process behind.
    /// Scoped assertions: only the recorded child and grandchild pids.
    #[test]
    fn deadline_kills_process_group_and_pipe_holder() {
        let dir = unique_dir("grandchild");
        let fake = write_executable(
            &dir,
            "fake-busctl",
            "#!/usr/bin/env python3\n\
             import os, subprocess, time\n\
             d = os.environ['BSET190_FAKE_DIR']\n\
             gc = subprocess.Popen(['sleep', '60'])\n\
             open(os.path.join(d, 'child.pid'), 'w').write(str(os.getpid()))\n\
             open(os.path.join(d, 'grandchild.pid'), 'w').write(str(gc.pid))\n\
             time.sleep(60)\n",
        );
        let start = Instant::now();
        let result = call_with_program(
            fake.to_str().expect("utf8 path"),
            "SetNotificationPreferences",
            Some("{}"),
            Duration::from_secs(1),
            true,
            &[("BSET190_FAKE_DIR", dir.to_str().expect("utf8 dir"))],
        );
        let elapsed = start.elapsed();
        let read_pid = |name: &str| -> u32 {
            std::fs::read_to_string(dir.join(name))
                .unwrap_or_else(|e| panic!("{name} written by fake: {e}"))
                .trim()
                .parse()
                .expect("pid file contents")
        };
        let child_pid = read_pid("child.pid");
        let grandchild_pid = read_pid("grandchild.pid");
        assert_pid_gone(child_pid, "direct child");
        assert_pid_gone(grandchild_pid, "grandchild");
        let _ = std::fs::remove_dir_all(&dir);
        let error = result.expect_err("hanging write must time out, not hang");
        assert!(
            error.contains("may or may not have been applied"),
            "write timeout must warn it may have applied, got: {error}"
        );
        assert!(
            elapsed < Duration::from_secs(5),
            "killing the group took {elapsed:?}"
        );
    }

    fn assert_pid_gone(pid: u32, what: &str) {
        // Only this specific pid is inspected (no machine-wide matching).
        // /proc/<pid> disappears once the process is reaped (direct child)
        // or reaped by init after the group kill (grandchild).
        let proc_path = format!("/proc/{pid}");
        let proc = std::path::Path::new(&proc_path);
        for _ in 0..40 {
            if !proc.exists() {
                return;
            }
            std::thread::sleep(Duration::from_millis(50));
        }
        panic!("{what} (pid {pid}) still exists after the kill");
    }

    /// Genuine busctl timeouts keep the clean messages: reads plain,
    /// writes with the may-have-applied warning, other errors verbatim.
    #[test]
    fn busctl_error_classification_is_preserved() {
        let dir = unique_dir("classify");
        let fake = write_executable(
            &dir,
            "fake-busctl",
            "#!/usr/bin/env python3\n\
             import sys\n\
             if 'FakeTimeout' in sys.argv:\n\
             \x20   sys.stderr.write('Call failed: Connection timed out')\n\
             \x20   sys.exit(1)\n\
             sys.stderr.write('Call failed: something broke')\n\
             sys.exit(1)\n",
        );
        let program = fake.to_str().expect("utf8 path");
        let read_timeout = call_with_program(
            program,
            "FakeTimeout",
            None,
            Duration::from_secs(1),
            false,
            &[],
        )
        .expect_err("read timeout");
        assert_eq!(read_timeout, "breadbar did not reply within 1s");
        let write_timeout = call_with_program(
            program,
            "FakeTimeout",
            Some("{}"),
            Duration::from_secs(1),
            true,
            &[],
        )
        .expect_err("write timeout");
        assert!(
            write_timeout.contains("may or may not have been applied"),
            "got: {write_timeout}"
        );
        let other = call_with_program(
            program,
            "FakeOther",
            None,
            Duration::from_secs(1),
            false,
            &[],
        )
        .expect_err("other busctl error");
        assert_eq!(other, "Call failed: something broke");
        let _ = std::fs::remove_dir_all(&dir);
    }

    const STUB: &str = r#"#!/usr/bin/env python3
import sys, time, dbus, dbus.service
from dbus.mainloop.glib import DBusGMainLoop
import gi.repository.GLib as GLib
DBusGMainLoop(set_as_default=True)
delay = float(sys.argv[1])
ready_path = sys.argv[2]
bus = dbus.SessionBus()
name = dbus.service.BusName("org.freedesktop.Notifications", bus)
class Bar(dbus.service.Object):
    @dbus.service.method("dev.breadway.Bar", in_signature="", out_signature="s")
    def GetNotificationPreferences(self):
        time.sleep(delay)
        return '{"dnd": false, "background": true, "lock_screen": true, "sound": 1, "apps": []}'
    @dbus.service.method("dev.breadway.Bar", in_signature="s", out_signature="")
    def SetNotificationPreferences(self, _arg):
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
    fn require_prereqs() {
        let daemon = std::process::Command::new("dbus-daemon")
            .arg("--version")
            .output();
        assert!(
            daemon.is_ok_and(|o| o.status.success()),
            "required test prerequisite missing: dbus-daemon not runnable"
        );
        let py = std::process::Command::new("python3")
            .args(["-c", "import dbus, gi.repository.GLib"])
            .output();
        assert!(
            py.is_ok_and(|o| o.status.success()),
            "required test prerequisite missing: python3 with dbus and gi modules"
        );
    }

    struct PrivateBus {
        dir: std::path::PathBuf,
        daemon_pid: u32,
        stub: Option<std::process::Child>,
        address: String,
    }

    impl PrivateBus {
        fn start(delay: &str) -> Result<Self, String> {
            let out = std::process::Command::new("dbus-daemon")
                .args(["--session", "--fork", "--print-address=1", "--print-pid=1"])
                .output()
                .map_err(|e| format!("spawn dbus-daemon: {e}"))?;
            let text = String::from_utf8_lossy(&out.stdout);
            let mut lines = text.lines();
            let address = lines.next().unwrap_or_default().trim().to_string();
            let daemon_pid: u32 = lines
                .next()
                .and_then(|l| l.trim().parse().ok())
                .unwrap_or(0);
            if address.is_empty() || daemon_pid == 0 {
                if daemon_pid != 0 {
                    let _ = std::process::Command::new("kill")
                        .args(["-TERM", &daemon_pid.to_string()])
                        .output();
                }
                return Err(format!("dbus-daemon gave no address/pid: {text}"));
            }
            let dir = unique_dir(&format!("bus-{delay}"));
            let mut bus = Self {
                dir,
                daemon_pid,
                stub: None,
                address,
            };
            match bus.start_stub(delay) {
                Ok(()) => Ok(bus),
                Err(e) => {
                    bus.cleanup();
                    Err(e)
                }
            }
        }

        fn start_stub(&mut self, delay: &str) -> Result<(), String> {
            std::fs::create_dir_all(&self.dir).map_err(|e| e.to_string())?;
            std::fs::write(self.dir.join("stub.py"), STUB).map_err(|e| e.to_string())?;
            let ready = self.dir.join("ready");
            let child = std::process::Command::new("python3")
                .args([
                    self.dir.join("stub.py").to_string_lossy().as_ref(),
                    delay,
                    ready.to_string_lossy().as_ref(),
                ])
                .env("DBUS_SESSION_BUS_ADDRESS", &self.address)
                .stdout(std::process::Stdio::null())
                .stderr(std::process::Stdio::null())
                .spawn()
                .map_err(|e| format!("spawn stub: {e}"))?;
            self.stub = Some(child);
            for _ in 0..100 {
                if ready.exists() {
                    return Ok(());
                }
                if let Some(stub) = self.stub.as_mut() {
                    if stub.try_wait().map_err(|e| e.to_string())?.is_some() {
                        return Err("stub exited before becoming ready".into());
                    }
                }
                std::thread::sleep(Duration::from_millis(50));
            }
            Err("stub did not become ready within 5s".into())
        }

        fn stop_stub(&mut self) {
            if let Some(mut stub) = self.stub.take() {
                let _ = stub.kill();
                let _ = stub.wait();
            }
        }

        fn cleanup(&mut self) {
            self.stop_stub();
            let _ = std::process::Command::new("kill")
                .args(["-TERM", &self.daemon_pid.to_string()])
                .output();
            let _ = std::fs::remove_dir_all(&self.dir);
        }
    }

    impl Drop for PrivateBus {
        fn drop(&mut self) {
            self.cleanup();
        }
    }

    fn run_helper(address: &str, mode: &str) -> (Duration, bool, String) {
        let exe = std::env::current_exe().expect("current exe");
        let output = std::process::Command::new(exe)
            .args([
                "--exact",
                "notifications::tests::helper_loads_once",
                "--nocapture",
                "--test-threads=1",
            ])
            .env("DBUS_SESSION_BUS_ADDRESS", address)
            .env("BSET190_HELPER_MODE", mode)
            .output()
            .expect("run helper load process");
        assert!(
            output.status.success(),
            "helper load process failed: {output:?}"
        );
        let text = String::from_utf8_lossy(&output.stdout);
        let line = text
            .lines()
            .find(|l| l.contains("BSET190_RESULT"))
            .unwrap_or_else(|| panic!("helper printed no result; output: {text}"));
        let field = |name: &str| -> String {
            line.split_whitespace()
                .find_map(|part| part.strip_prefix(&format!("{name}=")))
                .unwrap_or_else(|| panic!("missing {name} in: {line}"))
                .to_string()
        };
        let elapsed_ms: u128 = field("elapsed_ms").parse().expect("elapsed_ms number");
        let ok = field("ok") == "true";
        let dnd = field("dnd");
        (Duration::from_millis(elapsed_ms as u64), ok, dnd)
    }

    #[test]
    fn load_is_bounded_when_breadbar_never_replies() {
        require_prereqs();
        let mut bus = PrivateBus::start("3600").expect("never-reply private bus");
        let (elapsed, ok, _) = run_helper(&bus.address, "never");
        assert!(!ok, "never-replying bar must not yield prefs");
        assert!(
            elapsed >= Duration::from_millis(1500),
            "load returned in {elapsed:?} without waiting out its timeout"
        );
        assert!(
            elapsed < Duration::from_secs(6),
            "load took {elapsed:?} against a never-replying bar"
        );
        bus.stop_stub();
        std::thread::sleep(Duration::from_millis(300));
        let (elapsed, ok, _) = run_helper(&bus.address, "absent");
        assert!(!ok, "absent bar must not yield prefs");
        assert!(
            elapsed < Duration::from_secs(2),
            "absent-bar load took {elapsed:?}; fallback must be immediate"
        );
        drop(bus);
        let bus = PrivateBus::start("0.5").expect("slow private bus");
        let (_elapsed, ok, dnd) = run_helper(&bus.address, "slow");
        assert!(ok, "slow-but-answering bar must yield prefs");
        assert_eq!(dnd, "false");
    }
    #[test]
    fn helper_loads_once() {
        // Runs for real only inside the dedicated child process spawned by
        // load_is_bounded_when_breadbar_never_replies, which sets the bus
        // address in that child's environment only. In the parent suite this
        // returns immediately without touching any bus.
        let Ok(mode) = std::env::var("BSET190_HELPER_MODE") else {
            return;
        };
        let _ = mode;
        let start = Instant::now();
        let result = load();
        let elapsed = start.elapsed();
        let (ok, dnd) = match &result {
            Ok(prefs) => (
                true,
                prefs
                    .get("dnd")
                    .and_then(Value::as_bool)
                    .map_or_else(|| "none".to_string(), |v| v.to_string()),
            ),
            Err(_) => (false, "none".to_string()),
        };
        println!(
            "BSET190_RESULT elapsed_ms={} ok={ok} dnd={dnd}",
            elapsed.as_millis()
        );
    }
}
