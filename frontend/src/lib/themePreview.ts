// Token fields sent by the `list_shell_themes` backend command for builtin
// shell themes: resolved from bread-theme's declarative registry
// (`ShellTheme` tokens/launcher/window + the live palette), never per-theme
// constants in this frontend. `preview: null` keeps the existing generic
// preview (custom themes).
export interface PreviewTokens {
	bar_bg: string;
	bar_alpha: number;
	panel_alpha: number;
	accent: string;
	accent_to: string;
	selected: string;
	selected_alpha: number;
	fg: string;
	line: string;
	line_alpha: number;
	radius_bar: number;
	radius_panel: number;
	radius_row: number;
	bar_border: string;
	bar_centered: boolean;
	light: boolean;
}

export function rgba(hex: string, alpha: number): string {
	const h = hex.replace(/^#/, "");
	const a = Math.min(1, Math.max(0, alpha));
	const r = parseInt(h.slice(0, 2), 16) || 0;
	const g = parseInt(h.slice(2, 4), 16) || 0;
	const b = parseInt(h.slice(4, 6), 16) || 0;
	return `rgba(${r}, ${g}, ${b}, ${a})`;
}

// Preview radii are clamped to the 72px card: a 999px pill radius and a
// 20px panel radius both read at card scale only as "fully rounded".
function clampRadius(px: number, max: number): string {
	return `${Math.min(Math.max(px, 0), max)}px`;
}

export function previewStyle(t: PreviewTokens): string {
	return Object.entries(previewStyleVars(t))
		.map(([k, v]) => `${k}: ${v}`)
		.join("; ");
}

// Map tokens to the CSS variables the token preview consumes. Bar span
// follows the theme's own bar shape: flush bars (`bar_border: "bottom"`)
// run edge to edge, centered pills (`bar_centered`, top-only anchors) hug
// the middle, floating islands inset on both sides.
export function previewStyleVars(t: PreviewTokens): Record<string, string> {
	const span =
		t.bar_border === "bottom"
			? { left: "0", right: "0", top: "0" }
			: t.bar_centered
				? { left: "32%", right: "32%", top: "6px" }
				: { left: "8px", right: "8px", top: "6px" };
	return {
		"--tp-backdrop-1": rgba(t.accent, 0.45),
		"--tp-backdrop-2": rgba(t.bar_bg, 0.92),
		"--tp-bar-bg": rgba(t.bar_bg, t.bar_alpha),
		"--tp-bar-left": span.left,
		"--tp-bar-right": span.right,
		"--tp-bar-top": span.top,
		"--tp-bar-radius": clampRadius(t.radius_bar, 10),
		"--tp-bar-border": `1px solid ${rgba(t.line, t.line_alpha)}`,
		"--tp-panel-bg": rgba(t.bar_bg, t.panel_alpha),
		"--tp-panel-radius": clampRadius(t.radius_panel, 10),
		"--tp-panel-border-color": rgba(t.fg, 0.28),
		"--tp-accent": t.accent,
		"--tp-accent-to": t.accent_to,
		"--tp-selected-bg": rgba(t.selected, t.selected_alpha),
		"--tp-selected-radius": clampRadius(t.radius_row, 6),
		"--tp-fg-dim": rgba(t.fg, 0.4),
		"--tp-fg-faint": rgba(t.fg, 0.22),
	};
}
