// Run with: node --experimental-strip-types frontend/src/lib/themePreview.test.mjs
import assert from "node:assert/strict";
import { previewStyleVars, rgba } from "./themePreview.ts";

assert.equal(rgba("#0c0c0c", 0.72), "rgba(12, 12, 12, 0.72)");
assert.equal(rgba("#e8e8e8", 1.5), "rgba(232, 232, 232, 1)");

// Fixtures use the live-palette defaults bread-theme ships, shaped like the
// backend payloads for liquid-motion / glass-workbench / spotlight. The
// mapping under test is generic: no theme id reaches this helper.
const base = {
	bar_bg: "#0c0c0c",
	bar_alpha: 0.72,
	panel_alpha: 0.93,
	accent: "#eab672",
	accent_to: "#7dcfff",
	selected: "#eab672",
	selected_alpha: 0.22,
	fg: "#f5f5f5",
	line: "#f5f5f5",
	line_alpha: 0.08,
	radius_bar: 16,
	radius_panel: 20,
	radius_row: 12,
	bar_border: "full",
	bar_centered: false,
	light: false,
};

const island = previewStyleVars(base);
assert.equal(island["--tp-bar-left"], "8px");
assert.equal(island["--tp-bar-right"], "8px");
assert.equal(island["--tp-bar-radius"], "10px", "16px bar radius clamps to the 72px card");
assert.equal(island["--tp-panel-radius"], "10px");
assert.equal(island["--tp-selected-bg"], "rgba(234, 182, 114, 0.22)");
assert.equal(island["--tp-bar-bg"], "rgba(12, 12, 12, 0.72)");

const flush = previewStyleVars({ ...base, radius_bar: 0, bar_border: "bottom", panel_alpha: 0.95 });
assert.equal(flush["--tp-bar-left"], "0", "flush bar runs edge to edge");
assert.equal(flush["--tp-bar-right"], "0");
assert.equal(flush["--tp-bar-top"], "0");
assert.equal(flush["--tp-bar-radius"], "0px");
assert.equal(flush["--tp-panel-bg"], "rgba(12, 12, 12, 0.95)");

const pill = previewStyleVars({
	...base,
	accent: "#e8e8e8",
	accent_to: "#e8e8e8",
	selected: "#e8e8e8",
	radius_bar: 999,
	bar_alpha: 0.8,
	bar_centered: true,
});
assert.equal(pill["--tp-bar-left"], "32%", "centered pill hugs the middle");
assert.equal(pill["--tp-bar-radius"], "10px", "999px pill radius clamps to a pill at card scale");
assert.equal(pill["--tp-accent"], "#e8e8e8", "spotlight selected fill stays the fg white");
assert.equal(pill["--tp-bar-bg"], "rgba(12, 12, 12, 0.8)");

console.log("themePreview ok");
