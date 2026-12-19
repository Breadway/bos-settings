import assert from "node:assert/strict";
import {
	OFF_GUIDANCE_STEPS,
	canEnableSecureBoot,
	fallbackSecureBootStatus,
	secureBootEnableFailure,
	secureBootMessage,
	secureBootNote,
} from "./secureBoot.ts";

const base = {
	state: "unknown",
	setup_mode: "unknown",
	secure_boot: "unknown",
	keys_present: "unknown",
	signed: "unknown",
	source: "live",
	hint_message: "",
	hint_command: "",
	offered_at: "",
	error: "",
	can_enable: false,
};

assert.equal(canEnableSecureBoot("setup-mode"), true, "Setup Mode can enroll now");
assert.equal(canEnableSecureBoot("signing-failed"), true, "failed signing can be finished");
for (const state of ["enrolled", "off", "bios", "unknown", "nonsense"]) {
	assert.equal(canEnableSecureBoot(state), false, `${state} must not enable enrollment`);
}

assert.match(secureBootMessage({ ...base, state: "enrolled" }), /signed and protected/);
assert.match(secureBootMessage({ ...base, state: "off" }), /off/i);
assert.match(secureBootMessage({ ...base, state: "off" }), /Setup Mode/);
assert.match(secureBootMessage({ ...base, state: "setup-mode" }), /enrolled now/i);
assert.match(secureBootMessage({ ...base, state: "bios" }), /BIOS.*not apply/i);
assert.match(secureBootMessage({ ...base, state: "signing-failed" }), /did not finish/i);
assert.equal(
	secureBootMessage({ ...base, state: "signing-failed", hint_message: "HINT" }),
	"HINT",
	"hint message is used for signing-failed",
);
assert.match(secureBootMessage({ ...base, state: "unknown" }), /unknown/i);

assert.equal(secureBootNote({ ...base, source: "hint", hint_message: "HINT" }), "HINT");
assert.equal(secureBootNote({ ...base, source: "live", hint_message: "HINT" }), "");
assert.equal(secureBootNote({ ...base, source: "hint", state: "signing-failed", hint_message: "HINT" }), "");

// A skipped-not-setup-mode install writes hint state "off": the card must
// show the off message, Setup Mode guidance and keep the button disabled.
const skippedInstall = {
	...base,
	state: "off",
	source: "hint",
	hint_message: "BOS installed with Secure Boot off because the firmware still has factory keys.",
};
assert.match(secureBootMessage(skippedInstall), /Secure Boot is off/);
assert.match(secureBootMessage(skippedInstall), /Setup Mode/);
assert.equal(canEnableSecureBoot(skippedInstall.state), false);
assert.ok(OFF_GUIDANCE_STEPS.some((step) => /clear\/erase the Secure Boot keys/i.test(step)));

assert.ok(OFF_GUIDANCE_STEPS.length >= 4);
assert.ok(OFF_GUIDANCE_STEPS.some((step) => /firmware setup/i.test(step)));
assert.ok(OFF_GUIDANCE_STEPS.some((step) => /Setup Mode|Secure Boot keys/i.test(step)));
assert.ok(OFF_GUIDANCE_STEPS.some((step) => /bos-secureboot-enable/.test(step)));
assert.ok(OFF_GUIDANCE_STEPS.some((step) => /Enabled/i.test(step)));

const fallback = fallbackSecureBootStatus("pkexec missing");
assert.equal(fallback.state, "unknown");
assert.equal(fallback.can_enable, false);
assert.equal(fallback.error, "pkexec missing");

// Enable failures must be visible in the Secure Boot group, with a dismissed
// polkit prompt reading as a cancelled password request rather than raw stderr.
for (const raw of [
	"Error executing command as another user: Request dismissed",
	"Not authorized",
	"polkit authentication cancelled",
]) {
	const cancelled = secureBootEnableFailure(raw);
	assert.equal(cancelled.declined, true, `${raw} is a cancelled auth request`);
	assert.match(cancelled.message, /You cancelled the password request/);
	assert.match(cancelled.message, /not enabled/i);
}
const enableFailed = secureBootEnableFailure(
	"Cannot run program bos-secureboot-enable: No such file or directory",
);
assert.equal(enableFailed.declined, false, "a real helper failure stays visible");
assert.equal(
	enableFailed.message,
	"Cannot run program bos-secureboot-enable: No such file or directory",
);
const enableEmpty = secureBootEnableFailure("");
assert.equal(enableEmpty.declined, false);
assert.match(enableEmpty.message, /not enabled/i);

console.log(
	"secureBoot: state text, guidance, hint note, button enablement and enable failure mapping are covered",
);
