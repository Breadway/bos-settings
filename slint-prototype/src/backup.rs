//! File backups through restic, plus snapper snapshots.

use std::io::{BufReader, Read};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

#[derive(Clone, Debug, Default)]
pub struct Config {
    pub repo: String,
    pub has_password: bool,
    password: String,
}

#[derive(Clone, Debug)]
pub struct Snapshot {
    pub number: String,
    pub date: String,
    pub description: String,
}

#[derive(Clone, Debug)]
pub struct ResticSnapshot {
    pub id: String,
    pub time: String,
    pub paths: Vec<String>,
}

fn home() -> PathBuf {
    std::env::var_os("HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("/"))
}

fn config_dir() -> PathBuf {
    std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".config")))
        .unwrap_or_else(|| PathBuf::from(".config"))
}

fn dir_path() -> PathBuf {
    config_dir().join("bos-settings")
}

pub fn config_path() -> PathBuf {
    dir_path().join("backup.toml")
}

pub fn load() -> Config {
    let Ok(text) = std::fs::read_to_string(config_path()) else {
        return Config::default();
    };
    let doc = text.parse::<toml_edit::DocumentMut>().unwrap_or_default();
    let repo = doc
        .get("repo")
        .and_then(|item| item.as_str())
        .unwrap_or("")
        .to_string();
    let password = doc
        .get("password")
        .and_then(|item| item.as_str())
        .unwrap_or("")
        .to_string();
    Config {
        repo,
        has_password: !password.is_empty(),
        password,
    }
}

pub fn save(repo: &str, password: Option<&str>) -> Result<(), String> {
    if !valid_repo(repo) {
        return Err("repo must be an absolute path or sftp:user@host:path".into());
    }
    let existing = load();
    let secret = password
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(str::to_string)
        .or_else(|| {
            if existing.password.is_empty() {
                None
            } else {
                Some(existing.password)
            }
        });
    let mut doc = match std::fs::read_to_string(config_path()) {
        Ok(text) => text
            .parse::<toml_edit::DocumentMut>()
            .map_err(|error| error.to_string())?,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => toml_edit::DocumentMut::new(),
        Err(error) => return Err(error.to_string()),
    };
    doc.insert("repo", toml_edit::value(repo.trim()));
    if let Some(secret) = secret {
        doc.insert("password", toml_edit::value(secret));
    }
    crate::util::write_secure(&config_path(), &doc.to_string())
}

pub fn valid_repo(repo: &str) -> bool {
    let repo = repo.trim();
    if repo.is_empty() || repo.len() > 512 || repo.contains('\n') || repo.contains('\0') {
        return false;
    }
    if let Some(rest) = repo.strip_prefix("sftp:") {
        return !rest.is_empty() && rest.contains('@') && rest.contains(':') && !rest.contains(' ');
    }
    Path::new(repo).is_absolute()
}

pub fn valid_restore_target(path: &str) -> bool {
    if path.len() > 512
        || path.contains(['\n', '\0'])
        || !Path::new(path).is_absolute()
        || Path::new(path)
            .components()
            .any(|part| part == std::path::Component::ParentDir)
    {
        return false;
    }
    let mut normalized = PathBuf::from("/");
    for component in Path::new(path).components() {
        match component {
            std::path::Component::Normal(part) => normalized.push(part),
            std::path::Component::ParentDir => {
                normalized.pop();
            }
            _ => {}
        }
    }
    if normalized == Path::new("/") || normalized == home() {
        return false;
    }
    if let Ok(resolved) = std::fs::canonicalize(path) {
        let resolved_home = std::fs::canonicalize(home()).unwrap_or_else(|_| home());
        return resolved != Path::new("/") && resolved != resolved_home;
    }
    true
}

pub fn restic_snapshots() -> Result<Vec<ResticSnapshot>, String> {
    let config = load();
    if !valid_repo(&config.repo) || !config.has_password {
        return Err("set a repository and password first".into());
    }
    let out = Command::new("restic")
        .args(["--repo", &config.repo, "snapshots", "--json"])
        .env("RESTIC_PASSWORD", &config.password)
        .output()
        .map_err(|error| error.to_string())?;
    if !out.status.success() {
        return Err(String::from_utf8_lossy(&out.stderr).trim().to_string());
    }
    let Ok(rows) = serde_json::from_slice::<serde_json::Value>(&out.stdout) else {
        return Err("restic returned unreadable output".into());
    };
    Ok(rows
        .as_array()
        .map(|rows| {
            rows.iter()
                .filter_map(|row| {
                    let id = row
                        .get("id")
                        .or_else(|| row.get("short_id"))?
                        .as_str()?
                        .to_string();
                    if id.is_empty() || !id.bytes().all(|byte| byte.is_ascii_hexdigit()) {
                        return None;
                    }
                    Some(ResticSnapshot {
                        id,
                        time: row.get("time")?.as_str()?.to_string(),
                        paths: row
                            .get("paths")
                            .and_then(|paths| paths.as_array())
                            .into_iter()
                            .flatten()
                            .filter_map(|path| path.as_str().map(String::from))
                            .collect(),
                    })
                })
                .collect()
        })
        .unwrap_or_default())
}

/// Drain one output stream to the shared progress log line by line (like
/// the update runner), collecting the full text for the caller.
fn stream_lines(reader: impl Read) -> String {
    let mut text = String::new();
    let mut bytes: Vec<u8> = Vec::new();
    let mut record = |bytes: &mut Vec<u8>, text: &mut String| {
        let line = crate::util::strip_ansi(&String::from_utf8_lossy(bytes));
        text.push_str(&line);
        text.push('\n');
        if !line.trim().is_empty() {
            crate::updates::log_line(line);
        }
        bytes.clear();
    };
    for byte in BufReader::new(reader).bytes().map_while(Result::ok) {
        match byte {
            b'\r' | b'\n' => record(&mut bytes, &mut text),
            byte if bytes.len() < 4096 => bytes.push(byte),
            _ => {}
        }
    }
    record(&mut bytes, &mut text);
    text
}

fn run_restic(action: &str, args: &[String], config: &Config) -> Result<String, String> {
    // Streamed like updates (BSET-136): the restore page shows the lines
    // as restic produces them instead of one final failure string. Both
    // streams drain concurrently so a full pipe cannot stall the child.
    let mut child = Command::new("restic")
        .args(["--repo", &config.repo])
        .args(args)
        .env("RESTIC_PASSWORD", &config.password)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|error| format!("couldn't start {action}: {error}"))?;
    let stdout = child.stdout.take().unwrap();
    let stderr = child.stderr.take().unwrap();
    let (status, stdout, stderr) = std::thread::scope(|scope| {
        let out_thread = scope.spawn(|| stream_lines(stdout));
        let err_thread = scope.spawn(|| stream_lines(stderr));
        (
            child.wait(),
            out_thread.join().unwrap(),
            err_thread.join().unwrap(),
        )
    });
    let status = status.map_err(|error| error.to_string())?;
    if status.success() {
        Ok(format!("{stdout}{stderr}"))
    } else {
        Err(format!("{action} failed: {}", stderr.trim()))
    }
}

pub fn restic_init() -> Result<String, String> {
    let config = load();
    if !valid_repo(&config.repo) || !config.has_password {
        return Err("set a repository and password first".into());
    }
    run_restic("restic init", &["init".into()], &config)
}

pub fn restic_backup() -> Result<String, String> {
    let config = load();
    if !valid_repo(&config.repo) || !config.has_password {
        return Err("set a repository and password first".into());
    }
    let args = backup_args();
    match run_restic("restic backup", &args, &config) {
        // restic's explicit repository-not-found diagnostic. Authentication,
        // network and permissions failures must not trigger initialization.
        Err(error) if error.contains("repository does not exist") => {
            restic_init()?;
            run_restic("restic backup", &args, &config)
        }
        result => result,
    }
}

fn backup_args() -> Vec<String> {
    let home = home();
    let mut args = vec!["backup".into(), "--exclude-caches".into()];
    for name in ["node_modules", "target", ".git"] {
        args.extend(["--exclude".into(), name.into()]);
    }
    for path in [
        ".cache",
        ".local/share/Trash",
        ".local/share/Steam",
        ".local/share/containers",
        ".npm",
        ".cargo/registry",
        ".cargo/git",
        ".rustup",
        ".var/app",
    ] {
        args.extend([
            "--exclude".into(),
            home.join(path).to_string_lossy().into_owned(),
        ]);
    }
    args.push(home.to_string_lossy().into_owned());
    args
}

pub fn scheduled_backup() -> Result<(), String> {
    let config = load();
    if !valid_repo(&config.repo) || !config.has_password {
        return Err("set a repository and password first".into());
    }
    let exit = Command::new("restic")
        .args(["--repo", &config.repo])
        .args(backup_args())
        .env("RESTIC_PASSWORD", config.password)
        .stdin(std::process::Stdio::null())
        .status()
        .map_err(|error| error.to_string())?;
    if exit.success() {
        Ok(())
    } else {
        Err("Scheduled backup failed; inspect the user service journal".into())
    }
}

pub fn restic_restore(snapshot: &str, target: &str, dry_run: bool) -> Result<String, String> {
    restore_files(snapshot, target, dry_run, &load())
}

fn restore_files(
    snapshot: &str,
    target: &str,
    dry_run: bool,
    config: &Config,
) -> Result<String, String> {
    if snapshot != "latest"
        && (snapshot.is_empty()
            || snapshot.len() > 64
            || !snapshot.bytes().all(|byte| byte.is_ascii_hexdigit()))
    {
        return Err("invalid snapshot id".into());
    }
    if !valid_restore_target(target) {
        return Err(
            "Choose a new or empty absolute folder, excluding your home folder itself.".into(),
        );
    }
    if !valid_repo(&config.repo) || !config.has_password {
        return Err("set a repository and password first".into());
    }
    // Refuse an existing link or a nonempty directory. A restore never needs
    // to overwrite files; if a previous attempt left files, pick a new folder.
    match std::fs::symlink_metadata(target) {
        Ok(metadata) if metadata.is_dir() => {
            if std::fs::read_dir(target)
                .map_err(|error| error.to_string())?
                .next()
                .is_some()
            {
                return Err("The destination isn't empty. Choose a new or empty folder.".into());
            }
        }
        Ok(_) => {
            return Err("The destination must be a directory, not a file or symbolic link.".into())
        }
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
        Err(error) => return Err(error.to_string()),
    }
    let mut args = vec![
        "--no-cache".to_string(),
        "restore".to_string(),
        snapshot.to_string(),
        "--target".into(),
        target.into(),
    ];
    if dry_run {
        args.push("--dry-run".into());
    }
    run_restic("restic restore", &args, config)
}

pub fn default_restore_dir(snapshot: &str) -> String {
    home()
        .join(format!("bos-restore-{snapshot}"))
        .to_string_lossy()
        .into_owned()
}

pub fn schedule() -> String {
    let enabled = Command::new("systemctl")
        .args(["--user", "is-enabled", "bos-settings-backup.timer"])
        .output()
        .map(|out| out.status.success())
        .unwrap_or(false);
    if !enabled {
        return "off".into();
    }
    let text = std::fs::read_to_string(config_dir().join("systemd/user/bos-settings-backup.timer"))
        .unwrap_or_default();
    if text.contains("OnCalendar=weekly") {
        "weekly".into()
    } else {
        "daily".into()
    }
}

pub fn set_schedule(value: &str) -> Result<(), String> {
    if value == "off" {
        let out = Command::new("systemctl")
            .args(["--user", "disable", "--now", "bos-settings-backup.timer"])
            .output()
            .map_err(|error| error.to_string())?;
        return if out.status.success() {
            Ok(())
        } else {
            Err(String::from_utf8_lossy(&out.stderr).trim().to_string())
        };
    }
    if !["daily", "weekly"].contains(&value) {
        return Err("unknown schedule".into());
    }
    let config = load();
    if !valid_repo(&config.repo) || !config.has_password {
        return Err("set a repository and password first".into());
    }
    let dir = config_dir().join("systemd/user");
    std::fs::create_dir_all(&dir).map_err(|error| error.to_string())?;
    let exe = std::env::current_exe().map_err(|error| error.to_string())?;
    let exe = exe.to_str().ok_or("The executable path is not UTF-8")?;
    if exe.contains(['\n', '\r', '\0']) {
        return Err("Invalid executable path".into());
    }
    let exe = exe
        .replace('\\', "\\\\")
        .replace('"', "\\\"")
        .replace('%', "%%");
    let service = format!(
        "[Unit]\nDescription=BOS personal file backup\n[Service]\nType=oneshot\nNice=10\nExecStart=\"{exe}\" --scheduled-backup\n"
    );
    let timer = format!(
        "[Unit]\nDescription=Scheduled BOS personal file backup\n[Timer]\nOnCalendar={value}\nPersistent=true\nRandomizedDelaySec=15m\n[Install]\nWantedBy=timers.target\n"
    );
    std::fs::write(dir.join("bos-settings-backup.service"), service)
        .map_err(|error| error.to_string())?;
    std::fs::write(dir.join("bos-settings-backup.timer"), timer)
        .map_err(|error| error.to_string())?;
    for args in [
        vec!["--user", "daemon-reload"],
        vec!["--user", "enable", "--now", "bos-settings-backup.timer"],
    ] {
        let out = Command::new("systemctl")
            .args(args)
            .output()
            .map_err(|error| error.to_string())?;
        if !out.status.success() {
            return Err(String::from_utf8_lossy(&out.stderr).trim().to_string());
        }
    }
    Ok(())
}

pub fn snapshot_available() -> (bool, bool) {
    let config = Path::new("/etc/snapper/configs/root").is_file();
    let live = Path::new("/run/archiso").exists();
    (config, live)
}

pub fn snapshots() -> Result<Vec<Snapshot>, String> {
    let out = Command::new("snapper")
        .args(["--jsonout", "list"])
        .output()
        .map_err(|error| error.to_string())?;
    if !out.status.success() {
        return Err(String::from_utf8_lossy(&out.stderr).trim().to_string());
    }
    let Ok(root) = serde_json::from_slice::<serde_json::Value>(&out.stdout) else {
        return Err("snapper returned unreadable output".into());
    };
    let rows = root
        .get("root")
        .and_then(|rows| rows.as_array())
        .ok_or("Snapper did not return a root snapshot list")?;
    Ok(rows
        .iter()
        .filter_map(|row| {
            let number = row.get("number")?.as_u64()?;
            if number == 0 {
                return None;
            }
            Some(Snapshot {
                number: number.to_string(),
                date: row
                    .get("date")
                    .and_then(|value| value.as_str())
                    .unwrap_or("")
                    .to_string(),
                description: row
                    .get("description")
                    .and_then(|value| value.as_str())
                    .unwrap_or("Snapshot")
                    .to_string(),
            })
        })
        .collect())
}

pub fn create_snapshot(description: &str) -> Result<Option<String>, String> {
    if !Path::new("/etc/snapper/configs/root").is_file() {
        return Ok(None);
    }
    let out = Command::new("pkexec")
        .args([
            "snapper",
            "-c",
            "root",
            "create",
            "--type",
            "single",
            "--description",
            description,
            "--cleanup-algorithm",
            "number",
            "--print-number",
        ])
        .output()
        .map_err(|error| error.to_string())?;
    if !out.status.success() {
        return Err(crate::util::fail_output(&out, "Creating a safety snapshot"));
    }
    let number = String::from_utf8_lossy(&out.stdout).trim().to_string();
    if !crate::util::valid_number_id(&number) {
        return Err("Snapper did not return a snapshot number".into());
    }
    Ok(Some(number))
}

pub fn create_update_snapshot() -> Result<Option<String>, String> {
    create_snapshot("Before BOS Settings update")
}

pub fn create_manual_snapshot() -> Result<String, String> {
    ensure_snapshots_available()?;
    create_snapshot("Manual BOS Settings snapshot")
        .map_err(|error| error.to_string())?
        .ok_or_else(|| "No root snapshot configuration exists".to_string())
}

fn ensure_snapshots_available() -> Result<(), String> {
    if snapshot_available() != (true, false) {
        return Err("System snapshots are unavailable".into());
    }
    snapshots().map(|_| ())
}

pub fn restore_snapshot(number: &str) -> Result<(), String> {
    if !crate::util::valid_number_id(number) || number.starts_with('0') {
        return Err("invalid snapshot number".into());
    }
    ensure_snapshots_available()?;
    let confirmation = format!("RESTORE {number}\n");
    if crate::util::run_with_stdin(&["pkexec", "bos-restore-snapshot", number], &confirmation) {
        Ok(())
    } else {
        Err(
            "The snapshot could not be restored. The password prompt may have been cancelled."
                .into(),
        )
    }
}

pub fn delete_snapshot(number: &str) -> Result<(), String> {
    if !crate::util::valid_number_id(number) || number.starts_with('0') {
        return Err("invalid snapshot number".into());
    }
    ensure_snapshots_available()?;
    let out = Command::new("snapper")
        .args(["delete", number])
        .output()
        .map_err(|error| error.to_string())?;
    if out.status.success() {
        Ok(())
    } else {
        Err(String::from_utf8_lossy(&out.stderr).trim().to_string())
    }
}

pub fn reboot() {
    let _ = Command::new("systemctl").arg("reboot").spawn();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn streamed_lines_are_collected_in_order() {
        let text = stream_lines(std::io::Cursor::new(b"one\ntwo\rthree".to_vec()));
        assert!(text.starts_with("one\ntwo\nthree"), "{text:?}");
    }

    #[test]
    fn repo_validation_is_strict() {
        assert!(valid_repo("/mnt/backup"));
        assert!(valid_repo("sftp:me@host:/backup"));
        assert!(!valid_repo("relative/path"));
        assert!(!valid_repo("sftp:host:/backup"));
    }

    #[test]
    fn restore_targets_must_be_absolute() {
        assert!(valid_restore_target("/home/me/restored"));
        assert!(!valid_restore_target("restored"));
        assert!(!valid_restore_target("/home/me/../../"));
    }

    #[test]
    fn restic_preview_does_not_write_and_restore_copies_the_file() {
        if !crate::util::command_exists("restic") {
            eprintln!("Skipping restic integration test: restic is not installed");
            return;
        }
        let fixture =
            std::env::temp_dir().join(format!("bos-settings-restic-test-{}", std::process::id()));
        std::fs::create_dir(&fixture).unwrap();
        let _cleanup = Fixture(fixture.clone());
        let input = fixture.join("input.txt");
        std::fs::write(&input, "file restore test").unwrap();
        let config = Config {
            repo: fixture.join("repo").to_string_lossy().into_owned(),
            has_password: true,
            password: "test fixture only".into(),
        };
        run_restic("init", &["--no-cache".into(), "init".into()], &config).unwrap();
        run_restic(
            "backup",
            &[
                "--no-cache".into(),
                "backup".into(),
                input.to_string_lossy().into_owned(),
            ],
            &config,
        )
        .unwrap();
        let target = fixture.join("restored");
        let path = target.to_str().unwrap();
        restore_files("latest", path, true, &config).unwrap();
        assert!(!target.exists());
        restore_files("latest", path, false, &config).unwrap();
        let restored = target.join(input.strip_prefix("/").unwrap());
        assert_eq!(
            std::fs::read_to_string(restored).unwrap(),
            "file restore test"
        );
        assert!(restore_files("latest", path, false, &config)
            .unwrap_err()
            .contains("isn't empty"));
    }

    struct Fixture(PathBuf);

    impl Drop for Fixture {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }
}
