import { isPolkitCancelled } from "./firewallCheck.ts";

/** Secure Boot state from bos-secureboot-enable --status and secureboot-hint.json. */
export interface SecureBootStatus {
	state: string;
	setup_mode: string;
	secure_boot: string;
	keys_present: string;
	signed: string;
	source: string;
	hint_message: string;
	hint_command: string;
	offered_at: string;
	error: string;
	can_enable: boolean;
}

/** The helper's off/Setup Mode instructions, kept in the page so they are visible before any action. */
export const OFF_GUIDANCE_STEPS = [
	"Reboot into your firmware setup (usually Del, F2, or F10 at boot).",
	'Find Secure Boot settings and clear/erase the Secure Boot keys (wording varies: "Erase Secure Boot keys", "Clear PK", "Setup Mode", or reset keys to "Other"/"Custom"). Save and exit. On a dual-boot Windows disk this can make BitLocker ask for its recovery key.',
	"Boot back into BOS and press Enable Secure Boot here, or run: sudo bos-secureboot-enable",
	"Reboot into firmware setup again and set Secure Boot to Enabled.",
];

/** Enrollment can only succeed in Setup Mode, or to finish a failed install signing. */
export function canEnableSecureBoot(state: string): boolean {
	return state === "setup-mode" || state === "signing-failed";
}

export function secureBootMessage(status: SecureBootStatus): string {
	switch (status.state) {
		case "enrolled":
			return "Secure Boot is enrolled and on. Boot files are signed and protected.";
		case "off":
			return "Secure Boot is off. Clear the firmware's Secure Boot keys to enter Setup Mode, then enroll the keys and turn Secure Boot on.";
		case "setup-mode":
			return "Firmware is in Setup Mode. The Secure Boot keys can be enrolled now.";
		case "bios":
			return "This computer booted with legacy BIOS, not UEFI. Secure Boot does not apply.";
		case "signing-failed":
			return (
				status.hint_message ||
				"Secure Boot enrollment or signing did not finish. Enable Secure Boot to finish signing the boot files."
			);
		default:
			return "Secure Boot state is unknown. It could not be read from the firmware.";
	}
}

/** A hint file message is only shown when it is still the state being displayed. */
export function secureBootNote(status: SecureBootStatus): string {
	if (status.source !== "hint" || status.state === "signing-failed") return "";
	return status.hint_message || "";
}

export interface SecureBootFailure {
	declined: boolean;
	message: string;
}

/**
 * Turn a failed Enable Secure Boot run into plain language. A dismissed
 * polkit prompt is the user cancelling the password request; anything else
 * keeps the helper's output so the reason is visible in the alert.
 */
export function secureBootEnableFailure(raw: string): SecureBootFailure {
	const text = String(raw ?? "");
	if (isPolkitCancelled(text)) {
		return {
			declined: true,
			message: "Secure Boot was not enabled. You cancelled the password request.",
		};
	}
	return {
		declined: false,
		message: text.trim() || "Secure Boot was not enabled. The helper didn't report a reason.",
	};
}

export function fallbackSecureBootStatus(error: string): SecureBootStatus {
	return {
		state: "unknown",
		setup_mode: "unknown",
		secure_boot: "unknown",
		keys_present: "unknown",
		signed: "unknown",
		source: "none",
		hint_message: "",
		hint_command: "",
		offered_at: "",
		error: String(error ?? ""),
		can_enable: false,
	};
}
