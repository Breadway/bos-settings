/// Keep one frontend error report bounded and non-empty before sending it to
/// the Rust side, which forwards it to breadd's local store.
export function cleanFrontendError(message: string, source?: string | null): { message: string; source: string | null } | null {
	const text = (message ?? "").trim().slice(0, 2000);
	if (!text) return null;
	const src = (source ?? "").trim().slice(0, 200);
	return { message: text, source: src || null };
}

export function reportFrontendError(message: string, source?: string | null): void {
	const cleaned = cleanFrontendError(message, source);
	if (!cleaned) return;
	void import("@tauri-apps/api/core")
		.then(({ invoke }) => invoke("report_frontend_error", cleaned))
		.catch(() => {});
}

export function installFrontendErrorReporting(win: Window = window): () => void {
	const onError = (event: ErrorEvent) => {
		reportFrontendError(event.message || String(event.error ?? "frontend error"), event.filename);
	};
	const onRejection = (event: PromiseRejectionEvent) => {
		const reason = event.reason instanceof Error ? event.reason.message : String(event.reason);
		reportFrontendError(reason, "unhandledrejection");
	};
	win.addEventListener("error", onError);
	win.addEventListener("unhandledrejection", onRejection as EventListener);
	return () => {
		win.removeEventListener("error", onError);
		win.removeEventListener("unhandledrejection", onRejection as EventListener);
	};
}
