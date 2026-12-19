//! Secure Boot status and enrollment. The BOS ISO ships
//! `bos-secureboot-enable`: `--status` prints key=value lines and the
//! no-flag form enrolls keys and signs the boot files. `bos-first-boot`
//! writes `~/.local/state/bos/secureboot-hint.json` when action is needed,
//! read here as the initial state before the live probe overrides it.
//!
//! The helper is not on every machine (it arrives with the BOS image), so a
//! missing binary or unexpected output degrades to an unknown state instead
//! of failing the Firmware page.

use std::path::{Path, PathBuf};
use std::process::Command;

const HELPER: &str = "bos-secureboot-enable";
const HINT_FILE: &str = "secureboot-hint.json";

#[derive(Clone, Debug, PartialEq)]
pub struct SecureBootStatus {
    pub state: String,
    pub setup_mode: String,
    pub secure_boot: String,
    pub keys_present: String,
    pub signed: String,
    pub source: String,
    pub hint_message: String,
    pub hint_command: String,
    pub offered_at: String,
    pub error: String,
    pub can_enable: bool,
}

#[derive(Clone, Debug, PartialEq)]
struct SecureBootHint {
    state: String,
    message: String,
    command: String,
    offered_at: String,
}

#[derive(Clone, Debug, PartialEq)]
struct ParsedStatus {
    state: String,
    setup_mode: String,
    secure_boot: String,
    keys_present: String,
    signed: String,
}

/// The helper's off/Setup Mode instructions, kept on the page so they are
/// visible before any action.
pub const OFF_GUIDANCE_STEPS: [&str; 4] = [
    "Reboot into your firmware setup (usually Del, F2, or F10 at boot).",
    "Find Secure Boot settings and clear/erase the Secure Boot keys (wording varies: \"Erase Secure Boot keys\", \"Clear PK\", \"Setup Mode\", or reset keys to \"Other\"/\"Custom\"). Save and exit. On a dual-boot Windows disk this can make BitLocker ask for its recovery key.",
    "Boot back into BOS and press Enable Secure Boot here, or run: sudo bos-secureboot-enable",
    "Reboot into firmware setup again and set Secure Boot to Enabled.",
];

fn home_dir() -> PathBuf {
    std::env::var_os("HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("/root"))
}

fn hint_path() -> PathBuf {
    home_dir().join(".local/state/bos").join(HINT_FILE)
}

fn status_invocation() -> (&'static str, [&'static str; 2]) {
    ("pkexec", [HELPER, "--status"])
}

fn enable_invocation() -> (&'static str, [&'static str; 1]) {
    ("pkexec", [HELPER])
}

/// Accept the helper's spellings plus harmless case/underscore variants.
fn normalize_state(value: &str) -> Option<String> {
    let normalized = value.trim().to_ascii_lowercase().replace(['_', ' '], "-");
    match normalized.as_str() {
        "enrolled" => Some("enrolled".into()),
        "off" => Some("off".into()),
        "setup-mode" | "setupmode" => Some("setup-mode".into()),
        "bios" => Some("bios".into()),
        "signing-failed" | "signingfailed" => Some("signing-failed".into()),
        "unknown" => Some("unknown".into()),
        _ => None,
    }
}

/// `bos-first-boot` hint vocabulary is narrower than the helper's `--status`
/// vocabulary: hint state is only enrolled, off, or signing-failed. Other
/// values are ignored so the live probe decides instead.
fn normalize_hint_state(value: &str) -> Option<String> {
    let normalized = value.trim().to_ascii_lowercase().replace(['_', ' '], "-");
    match normalized.as_str() {
        "enrolled" => Some("enrolled".into()),
        "off" => Some("off".into()),
        "signing-failed" | "signingfailed" => Some("signing-failed".into()),
        _ => None,
    }
}

fn normalize_boolish(value: &str) -> Option<String> {
    match value.trim().to_ascii_lowercase().as_str() {
        "true" | "yes" | "1" | "on" => Some("true".into()),
        "false" | "no" | "0" | "off" => Some("false".into()),
        _ => None,
    }
}

fn normalize_signed(value: &str) -> Option<String> {
    match value.trim().to_ascii_lowercase().as_str() {
        "yes" | "true" | "1" => Some("yes".into()),
        "no" | "false" | "0" => Some("no".into()),
        "unknown" => Some("unknown".into()),
        _ => None,
    }
}

fn derive_state(setup_mode: &str, secure_boot: &str) -> String {
    if setup_mode == "true" {
        "setup-mode".into()
    } else if setup_mode == "unknown" && secure_boot == "unknown" {
        "unknown".into()
    } else if secure_boot == "true" {
        "enrolled".into()
    } else {
        "off".into()
    }
}

/// Tolerant parser for `bos-secureboot-enable --status`: unknown keys and
/// garbage lines are ignored, missing values stay unknown, and a missing
/// state line is derived from setup_mode/secure_boot when possible.
fn parse_status_output(text: &str) -> ParsedStatus {
    let mut state = None;
    let mut setup_mode = None;
    let mut secure_boot = None;
    let mut keys_present = None;
    let mut signed = None;
    for line in text.lines() {
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        let key = key.trim().to_ascii_lowercase();
        let value = value
            .trim()
            .trim_matches('"')
            .trim_matches('\'')
            .to_ascii_lowercase();
        match key.as_str() {
            "state" => state = normalize_state(&value),
            "setup_mode" | "setup-mode" => setup_mode = normalize_boolish(&value),
            "secure_boot" | "secure-boot" => secure_boot = normalize_boolish(&value),
            "keys_present" | "keys-present" => keys_present = normalize_boolish(&value),
            "signed" => signed = normalize_signed(&value),
            _ => {}
        }
    }
    let setup_mode = setup_mode.unwrap_or_else(|| "unknown".into());
    let secure_boot = secure_boot.unwrap_or_else(|| "unknown".into());
    let state = state.unwrap_or_else(|| derive_state(&setup_mode, &secure_boot));
    ParsedStatus {
        state,
        setup_mode,
        secure_boot,
        keys_present: keys_present.unwrap_or_else(|| "unknown".into()),
        signed: signed.unwrap_or_else(|| "unknown".into()),
    }
}

fn probe_result(
    success: bool,
    code: Option<i32>,
    stdout: &str,
    stderr: &str,
) -> Result<ParsedStatus, String> {
    if success {
        return Ok(parse_status_output(stdout));
    }
    let stderr = stderr.trim();
    Err(if stderr.is_empty() {
        match code {
            Some(127) => "no polkit authentication agent is available in this session".to_string(),
            Some(code) => format!("pkexec exited with status {code}"),
            None => "pkexec was terminated by a signal".to_string(),
        }
    } else {
        stderr.to_string()
    })
}

fn probe_status_with(program: &str, args: &[&str]) -> Result<ParsedStatus, String> {
    let output = Command::new(program)
        .args(args)
        .output()
        .map_err(|error| format!("couldn't run {program}: {error}"))?;
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    probe_result(
        output.status.success(),
        output.status.code(),
        &stdout,
        &stderr,
    )
}

fn parse_hint(text: &str) -> Option<SecureBootHint> {
    let value: serde_json::Value = serde_json::from_str(text).ok()?;
    let state = normalize_hint_state(value.get("state")?.as_str()?)?;
    let field = |key: &str| {
        value
            .get(key)
            .and_then(|item| item.as_str())
            .unwrap_or("")
            .trim()
            .to_string()
    };
    Some(SecureBootHint {
        state,
        message: field("message"),
        command: field("command"),
        offered_at: field("offered_at"),
    })
}

fn read_hint_at(path: &Path) -> Option<SecureBootHint> {
    let text = std::fs::read_to_string(path).ok()?;
    parse_hint(&text)
}

fn read_hint() -> Option<SecureBootHint> {
    read_hint_at(&hint_path())
}

fn can_enable(state: &str) -> bool {
    matches!(state, "setup-mode" | "signing-failed")
}

fn resolve_status(
    probe: Result<ParsedStatus, String>,
    hint: Option<SecureBootHint>,
) -> SecureBootStatus {
    match probe {
        Ok(parsed) => {
            let state = parsed.state;
            let (hint_message, hint_command, offered_at) = match hint {
                Some(hint) if hint.state == state => (hint.message, hint.command, hint.offered_at),
                _ => (String::new(), String::new(), String::new()),
            };
            let can_enable = can_enable(&state);
            SecureBootStatus {
                state,
                setup_mode: parsed.setup_mode,
                secure_boot: parsed.secure_boot,
                keys_present: parsed.keys_present,
                signed: parsed.signed,
                source: "live".into(),
                hint_message,
                hint_command,
                offered_at,
                error: String::new(),
                can_enable,
            }
        }
        Err(error) => match hint {
            Some(hint) => {
                let can_enable = can_enable(&hint.state);
                SecureBootStatus {
                    state: hint.state,
                    setup_mode: "unknown".into(),
                    secure_boot: "unknown".into(),
                    keys_present: "unknown".into(),
                    signed: "unknown".into(),
                    source: "hint".into(),
                    hint_message: hint.message,
                    hint_command: hint.command,
                    offered_at: hint.offered_at,
                    error,
                    can_enable,
                }
            }
            None => SecureBootStatus {
                state: "unknown".into(),
                setup_mode: "unknown".into(),
                secure_boot: "unknown".into(),
                keys_present: "unknown".into(),
                signed: "unknown".into(),
                source: "none".into(),
                hint_message: String::new(),
                hint_command: String::new(),
                offered_at: String::new(),
                error,
                can_enable: false,
            },
        },
    }
}

pub fn plain_language(status: &SecureBootStatus) -> String {
    match status.state.as_str() {
        "enrolled" => "Secure Boot is enrolled and on. Boot files are signed and protected.".into(),
        "off" => "Secure Boot is off. Clear the firmware's Secure Boot keys to enter Setup Mode, then enroll the keys and turn Secure Boot on.".into(),
        "setup-mode" => {
            "Firmware is in Setup Mode. The Secure Boot keys can be enrolled now.".into()
        }
        "bios" => {
            "This computer booted with legacy BIOS, not UEFI. Secure Boot does not apply.".into()
        }
        "signing-failed" => {
            if status.hint_message.is_empty() {
                "Secure Boot enrollment or signing did not finish. Enable Secure Boot to finish signing the boot files.".into()
            } else {
                status.hint_message.clone()
            }
        }
        _ => "Secure Boot state is unknown. It could not be read from the firmware.".into(),
    }
}

pub fn hint_note(status: &SecureBootStatus) -> String {
    if status.source != "hint" || status.state == "signing-failed" {
        return String::new();
    }
    status.hint_message.clone()
}

pub fn enable_hint(state: &str) -> &'static str {
    match state {
        "setup-mode" => {
            "Enrolls the Secure Boot keys and signs the boot files. Needs the admin password."
        }
        "signing-failed" => {
            "Finishes enrollment and signs the boot files. Needs the admin password."
        }
        "off" => "Clear the Secure Boot keys in firmware setup first; see the steps above.",
        "bios" => "Not available on a BIOS boot.",
        "enrolled" => "Secure Boot is already enabled.",
        _ => "Check that bos-secureboot-enable and sbctl are installed.",
    }
}

pub fn get_secure_boot_status() -> SecureBootStatus {
    let (program, args) = status_invocation();
    let probe = probe_status_with(program, &args);
    resolve_status(probe, read_hint())
}

/// Runs the helper (which enrolls keys and signs boot files) and streams its
/// stdout/stderr into the shared progress log so the page shows the steps or
/// errors. Reloading the page probes --status again.
pub fn enable_secure_boot() -> Result<(), String> {
    crate::updates::stage("Enabling Secure Boot…");
    let (program, args) = enable_invocation();
    let outcome = crate::updates::run_captured(program, &args)?;
    if outcome.ok {
        Ok(())
    } else {
        Err("Secure Boot enrollment did not finish. Read the output above for the reason.".into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn status_for(state: &str) -> SecureBootStatus {
        resolve_status(Ok(parse_status_output(&format!("state={state}\n"))), None)
    }

    #[test]
    fn status_lines_are_parsed_per_helper_contract() {
        let enrolled = parse_status_output(
            "state=enrolled\nsetup_mode=false\nsecure_boot=true\nkeys_present=true\nsigned=yes\n",
        );
        assert_eq!(enrolled.state, "enrolled");
        assert_eq!(enrolled.setup_mode, "false");
        assert_eq!(enrolled.secure_boot, "true");
        assert_eq!(enrolled.keys_present, "true");
        assert_eq!(enrolled.signed, "yes");

        let setup = parse_status_output(
            "state=setup-mode\nsetup_mode=true\nsecure_boot=false\nkeys_present=false\nsigned=no\n",
        );
        assert_eq!(setup.state, "setup-mode");
        assert_eq!(setup.signed, "no");

        let bios = parse_status_output(
            "state=bios\nsetup_mode=unknown\nsecure_boot=unknown\nkeys_present=false\nsigned=unknown\n",
        );
        assert_eq!(bios.state, "bios");
        assert_eq!(bios.signed, "unknown");
    }

    #[test]
    fn malformed_or_partial_status_output_is_tolerated() {
        let garbage = parse_status_output("not key value\n\n???\nrandom=noise\n");
        assert_eq!(garbage.state, "unknown");
        assert_eq!(garbage.setup_mode, "unknown");
        assert_eq!(garbage.secure_boot, "unknown");
        assert_eq!(garbage.keys_present, "unknown");
        assert_eq!(garbage.signed, "unknown");

        let derived_setup = parse_status_output("setup_mode=true\nstate=nonsense\n");
        assert_eq!(derived_setup.state, "setup-mode");

        let derived_off = parse_status_output("setup_mode=false\nsecure_boot=false\n");
        assert_eq!(derived_off.state, "off");

        let derived_enrolled = parse_status_output("setup_mode=false\nsecure_boot=true\n");
        assert_eq!(derived_enrolled.state, "enrolled");

        let upper = parse_status_output("STATE=ENROLLED\nSIGNED=YES\n");
        assert_eq!(upper.state, "enrolled");
        assert_eq!(upper.signed, "yes");
    }

    #[test]
    fn status_command_failures_are_reported_without_panicking() {
        let polkit = probe_result(false, Some(127), "", "").unwrap_err();
        assert!(polkit.contains("polkit"), "{polkit}");
        let stderr = probe_result(false, Some(1), "", "boom\n").unwrap_err();
        assert_eq!(stderr, "boom");
        let malformed = probe_result(true, Some(0), "still garbage", "").unwrap();
        assert_eq!(malformed.state, "unknown");
    }

    #[test]
    fn missing_status_binary_degrades_to_unknown() {
        let (program, args) = status_invocation();
        assert_eq!(program, "pkexec");
        assert_eq!(args, [HELPER, "--status"]);
        let probe = probe_status_with("bos-settings-no-such-pkexec-command", &args);
        assert!(probe.is_err());
        let status = resolve_status(probe, None);
        assert_eq!(status.state, "unknown");
        assert_eq!(status.source, "none");
        assert!(!status.can_enable);
        assert!(!status.error.is_empty());
        assert!(plain_language(&status).contains("unknown"));
    }

    #[test]
    fn hint_json_fields_are_consumed() {
        let hint = parse_hint(
            r#"{
                "state": "off",
                "message": "Clear the Secure Boot keys in firmware setup.",
                "command": "bos-secureboot-enable",
                "offered_at": "2026-12-19T08:00:00+08:00"
            }"#,
        )
        .expect("valid hint");
        assert_eq!(hint.state, "off");
        assert_eq!(
            hint.message,
            "Clear the Secure Boot keys in firmware setup."
        );
        assert_eq!(hint.command, "bos-secureboot-enable");
        assert_eq!(hint.offered_at, "2026-12-19T08:00:00+08:00");

        assert!(parse_hint("not json").is_none());
        assert!(parse_hint(r#"{"state":"nonsense"}"#).is_none());
        assert!(parse_hint(r#"{"state":"setup-mode"}"#).is_none());
        assert!(parse_hint(r#"{"state":"unknown"}"#).is_none());
        assert!(parse_hint(r#"{"message":"no state"}"#).is_none());
    }

    #[test]
    fn skipped_not_setup_mode_install_hint_off_keeps_off_state_and_guidance() {
        let hint = parse_hint(
            r#"{
                "state": "off",
                "message": "BOS installed with Secure Boot off because the firmware still has factory keys. To enable: clear the Secure Boot keys in firmware setup, boot BOS, then run bos-secureboot-enable.",
                "command": "bos-secureboot-enable",
                "offered_at": "2026-12-19T08:00:00+08:00"
            }"#,
        )
        .expect("off hint");
        let status = resolve_status(Err("helper missing".into()), Some(hint));
        assert_eq!(status.state, "off");
        assert_eq!(status.source, "hint");
        assert!(!status.can_enable);
        assert!(status.hint_message.contains("firmware setup"));
        assert!(status.hint_message.contains("clear the Secure Boot keys"));
        assert!(plain_language(&status).contains("Setup Mode"));
        assert!(OFF_GUIDANCE_STEPS
            .iter()
            .any(|step| step.contains("clear/erase the Secure Boot keys")));
    }

    #[test]
    fn hint_file_reading_ignores_missing_and_malformed_files() {
        let dir = std::env::temp_dir().join(format!(
            "bos-settings-slint-secureboot-hint-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join(HINT_FILE);
        assert!(read_hint_at(&path).is_none());
        std::fs::write(&path, "{broken").unwrap();
        assert!(read_hint_at(&path).is_none());
        std::fs::write(
            &path,
            r#"{"state":"signing-failed","message":"Finish signing","command":"bos-secureboot-enable","offered_at":"now"}"#,
        )
        .unwrap();
        let hint = read_hint_at(&path).expect("read hint");
        assert_eq!(hint.state, "signing-failed");
        assert_eq!(hint.message, "Finish signing");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn live_status_overrides_hint_and_hint_is_a_fallback() {
        let hint = parse_hint(
            r#"{"state":"off","message":"hint","command":"bos-secureboot-enable","offered_at":"then"}"#,
        );
        let live = resolve_status(
            Ok(parse_status_output(
                "state=enrolled\nsetup_mode=false\nsecure_boot=true\nkeys_present=true\nsigned=yes\n",
            )),
            hint.clone(),
        );
        assert_eq!(live.state, "enrolled");
        assert_eq!(live.source, "live");
        assert!(!live.can_enable);
        assert_eq!(live.hint_message, "");

        let fallback = resolve_status(Err("helper missing".into()), hint);
        assert_eq!(fallback.state, "off");
        assert_eq!(fallback.source, "hint");
        assert_eq!(fallback.hint_message, "hint");
        assert_eq!(fallback.hint_command, "bos-secureboot-enable");
        assert_eq!(fallback.offered_at, "then");
        assert_eq!(fallback.error, "helper missing");
        assert!(!fallback.can_enable);
    }

    #[test]
    fn enable_button_only_enabled_when_enrollment_can_succeed() {
        assert!(can_enable("setup-mode"));
        assert!(can_enable("signing-failed"));
        for state in ["enrolled", "off", "bios", "unknown", "nonsense"] {
            assert!(!can_enable(state), "{state} must not enable enrollment");
            assert!(
                !status_for(state).can_enable,
                "{state} must not enable enrollment"
            );
            assert!(!enable_hint(state).is_empty());
        }
        assert_eq!(
            resolve_status(
                Err("missing".into()),
                parse_hint(r#"{"state":"signing-failed","message":"failed"}"#)
            )
            .can_enable,
            true
        );
    }

    #[test]
    fn invocations_use_pkexec_with_static_args() {
        assert_eq!(status_invocation(), ("pkexec", [HELPER, "--status"]));
        assert_eq!(enable_invocation(), ("pkexec", [HELPER]));
        assert!(!HELPER.contains(' ') && !HELPER.contains(';'));
    }
}
