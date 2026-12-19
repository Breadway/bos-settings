// Mirrored from src/src/shell_preview.rs. Geometry is scaled in Rust so
// the two renderers use the same anchors, proportions and token values.
export interface PreviewTokens {
	bar_bg: string;
	panel_bg: string;
	wash: string;
	bar_alpha: number;
	panel_alpha: number;
	accent: string;
	accent_to: string;
	selected: string;
	selected_alpha: number;
	fg: string;
	bar_ink: string;
	line_alpha: number;
	bar_radius: number;
	panel_radius: number;
	search_radius: number;
	row_radius: number;
	row_inset: number;
	bar_border: string;
	bar_height: number;
	bar_width: number;
	bar_x: number;
	bar_y: number;
	bar_offset_x: number;
	bar_offset_y: number;
	bar_trim: number;
	vertical: boolean;
	panel_width: number;
	panel_top: number;
	launcher_rule: string;
	stage: boolean;
}

function rgba(hex: string, alpha: number): string {
	const channels = [1, 3, 5].map((offset) => parseInt(hex.slice(offset, offset + 2), 16));
	return `rgba(${channels.join(", ")}, ${alpha})`;
}

export function previewStyle(t: PreviewTokens): string {
	return Object.entries(previewStyleVars(t)).map(([k, v]) => `${k}: ${v}`).join("; ");
}

export function previewStyleVars(t: PreviewTokens): Record<string, string> {
	const px = (value: number) => `${value}px`;
	const percent = (value: number) => `${value * 100}%`;
	const barWidth = t.vertical ? px(t.bar_height) : `calc(${percent(t.bar_width)} - ${px(t.bar_trim)})`;
	const barHeight = t.vertical ? `calc(100% - ${px(t.bar_offset_y)})` : px(t.bar_height);
	return {
		"--tp-wash": rgba(t.wash, 0.24),
		"--tp-halo": rgba(t.accent, 0.20),
		"--tp-glass": rgba(t.fg, 0.10),
		"--tp-bar-bg": rgba(t.bar_bg, t.bar_alpha),
		"--tp-bar-width": barWidth,
		"--tp-bar-height": barHeight,
		"--tp-bar-x": `calc(${percent(t.bar_x)} + ${px(t.bar_offset_x)})`,
		"--tp-bar-y": `calc(${percent(t.bar_y)} + ${px(t.bar_offset_y)})`,
		"--tp-bar-shift": `${percent(-t.bar_x)}, ${percent(-t.bar_y)}`,
		"--tp-bar-radius": px(t.bar_radius),
		"--tp-bar-border": rgba(t.bar_ink, t.line_alpha),
		"--tp-panel-bg": rgba(t.panel_bg, t.panel_alpha),
		"--tp-panel-width": percent(t.panel_width),
		"--tp-panel-top": px(t.panel_top),
		"--tp-panel-radius": px(t.panel_radius),
		"--tp-panel-line": rgba(t.fg, 0.16),
		"--tp-search-radius": px(t.search_radius),
		"--tp-row-radius": px(t.row_radius),
		"--tp-row-inset": px(t.row_inset),
		"--tp-accent": t.accent,
		"--tp-accent-to": t.accent_to,
		"--tp-selected": t.selected,
		"--tp-selected-bg": rgba(t.selected, t.selected_alpha),
		"--tp-bar-dim": rgba(t.bar_ink, 0.36),
		"--tp-bar-label": rgba(t.bar_ink, 0.72),
		"--tp-ink": rgba(t.fg, 0.72),
		"--tp-dim": rgba(t.fg, 0.36),
		"--tp-faint": rgba(t.fg, 0.16),
	};
}
