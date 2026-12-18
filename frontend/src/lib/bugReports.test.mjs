// Run with: node --experimental-strip-types frontend/src/lib/bugReports.test.mjs
import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import {
	shouldPromptDiscardQueue,
	discardQueueMessage,
	WIPE_CONFIRM_MESSAGE,
} from "./bugReports.ts";

// BSET-133: the prompt is transition-only. Turning sending off while
// reports are queued asks exactly once.
assert.equal(shouldPromptDiscardQueue(true, false, 3), true, "on to off with a queue asks");
assert.equal(shouldPromptDiscardQueue(true, false, 0), false, "on to off with an empty queue never asks");

// Saving anything else (storage cap, exclusions, notify toggle) while
// sending was already off must not re-ask: previous stays false after the
// first save, and the loaded state is the baseline.
assert.equal(shouldPromptDiscardQueue(false, false, 3), false, "already off, cap or exclusion save does not ask");
assert.equal(shouldPromptDiscardQueue(null, false, 3), false, "before first load does not ask");
assert.equal(shouldPromptDiscardQueue(false, true, 3), false, "off to on does not ask");
assert.equal(shouldPromptDiscardQueue(true, true, 3), false, "staying on does not ask");

// Keeping the queue after the prompt must not re-ask on the next save.
let previous = true;
const firstSaveAsks = shouldPromptDiscardQueue(previous, false, 2);
previous = false; // the page records the saved toggle after a successful save
assert.equal(firstSaveAsks, true);
assert.equal(shouldPromptDiscardQueue(previous, false, 2), false, "kept queue is not asked about again");

// Turning sending back on and off again is a new transition and asks again.
previous = true;
assert.equal(shouldPromptDiscardQueue(previous, false, 2), true, "a later on to off transition asks again");

assert.match(discardQueueMessage(2), /^2 report\(s\) are waiting to be sent\. Sending is now off\./);
assert.match(discardQueueMessage(2), /Discarding deletes them; keeping them holds them/);

assert.match(WIPE_CONFIRM_MESSAGE, /cannot be undone/, "wipe wording says deletion is irreversible");
assert.match(WIPE_CONFIRM_MESSAGE, /stored on this computer/, "wipe wording names what is deleted");

// Wiring: the page must actually use the tracked previous value and the
// shared wording, otherwise the unit checks above prove nothing.
const page = await readFile(new URL("./views/BugReports.svelte", import.meta.url), "utf8");
assert.match(page, /shouldPromptDiscardQueue\(/, "page gates the prompt on the transition helper");
assert.match(page, /previousUploadEnabled/, "page tracks the previous toggle value");
assert.match(page, /message:\s*WIPE_CONFIRM_MESSAGE/, "wipe confirmation uses the irreversible wording");
assert.doesNotMatch(page, /if \(!s\.upload_enabled && s\.queued > 0\)/, "page no longer asks on every save while off");

console.log("bugReports: discard prompt is transition only, wipe wording is irreversible, page wiring uses both");
