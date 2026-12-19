import assert from "node:assert/strict";
import { previewStyleVars } from "./themePreview.ts";

const tokens = {
	bar_bg: "#0c0c0c", panel_bg: "#0c0c0c", wash: "#1a1a1a",
	bar_alpha: 0.72, panel_alpha: 0.93,
	accent: "#218fb5", accent_to: "#a7a8a8", selected: "#218fb5", selected_alpha: 0.22,
	fg: "#e8e8e8", bar_ink: "#e8e8e8", line_alpha: 0.08,
	bar_radius: 7, panel_radius: 9, search_radius: 7, row_radius: 5, row_inset: 8,
	bar_border: "full", bar_height: 16, bar_width: 1, bar_x: 0, bar_y: 0,
	bar_offset_x: 7, bar_offset_y: 5, bar_trim: 14, vertical: false,
	panel_width: 0.7, panel_top: 33, launcher_rule: "gradient", stage: false,
};
const island = previewStyleVars(tokens);
assert.equal(island["--tp-bar-x"], "calc(0% + 7px)");
assert.equal(island["--tp-bar-y"], "calc(0% + 5px)");
assert.equal(island["--tp-bar-width"], "calc(100% - 14px)");
assert.equal(island["--tp-bar-radius"], "7px");
assert.equal(island["--tp-selected-bg"], "rgba(33, 143, 181, 0.22)");
assert.equal(island["--tp-panel-bg"], "rgba(12, 12, 12, 0.93)");
assert.equal(island["--tp-wash"], "rgba(26, 26, 26, 0.24)");

const flush = previewStyleVars({ ...tokens, bar_border: "bottom", bar_radius: 0,
	bar_offset_x: 0, bar_offset_y: 0, bar_trim: 0, line_alpha: 0.07 });
assert.equal(flush["--tp-bar-width"], "calc(100% - 0px)");
assert.equal(flush["--tp-bar-y"], "calc(0% + 0px)");
assert.equal(flush["--tp-bar-border"], "rgba(232, 232, 232, 0.07)");

const pill = previewStyleVars({ ...tokens, bar_x: 0.5, bar_width: 0.56, bar_trim: 0,
	bar_offset_x: 0, selected: "#e8e8e8", selected_alpha: 0.09 });
assert.equal(pill["--tp-bar-x"], "calc(50% + 0px)");
assert.equal(pill["--tp-bar-shift"], "-50%, 0%");
assert.equal(pill["--tp-selected-bg"], "rgba(232, 232, 232, 0.09)");
console.log("themePreview ok");
