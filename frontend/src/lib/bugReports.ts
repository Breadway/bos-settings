// Decisions for the Bug reports page that must not drift: when saving may
// ask about the offline queue, and what the destructive confirmations say
// (BSET-133). Kept as plain functions so the behaviour is testable without
// mounting the page.

/**
 * The discard-or-keep prompt fires only on the transition from sending on
 * to sending off, while reports wait in the queue. `previous` is the last
 * saved value of the toggle (null before the first load completes): saving
 * only the storage cap or the exclusions while sending stays off must never
 * re-ask, because a mistaken Discard deletes the whole queue.
 */
export function shouldPromptDiscardQueue(
	previousUploadEnabled: boolean | null,
	uploadEnabled: boolean,
	queued: number,
): boolean {
	return previousUploadEnabled === true && !uploadEnabled && queued > 0;
}

/** Prompt text for the transition-only discard-or-keep question. */
export function discardQueueMessage(queued: number): string {
	return `${queued} report(s) are waiting to be sent. Sending is now off. Discarding deletes them; keeping them holds them until you turn sending back on.`;
}

/**
 * Local wipe confirmation. Unlike a queued report, deleted local logs and
 * crash information cannot be recovered, so the message must say that the
 * deletion cannot be undone, matching the delete-from-server dialog.
 */
export const WIPE_CONFIRM_MESSAGE =
	"Delete all the logs and crash information breadbug has stored on this computer? This cannot be undone.";
