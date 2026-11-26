# BOS Settings, Slint prototype

A Slint version of the settings window, built page for page against the
shipping app. It reads the same files and commands the shipping app reads, and
it writes back through those commands on the pages listed under write coverage.

```sh
cargo build --offline
./target/debug/bos-settings-slint --page updates
./target/debug/bos-settings-slint --page updates --width 960 --screenshot /tmp/updates.png
```

Without `--page` it opens on Home. `--page` accepts any sidebar id, including
the hub ids (`desktop`, `keyboard`, `privacy`, `restore`, `getapps`, `about`).
`--width` renders at that width (same aspect as the 1280x840 window) and
`--screenshot` writes one PNG after the page has loaded and exits. The shipping
app's second-instance navigation is not ported yet.

## Parity check

`parity-capture.sh` renders the shipping app and the prototype at 1920, 960 and
860 wide on the headless sway output, and `scripts/pixel-diff.py` compares them.
A pixel counts as different when its luma differs by more than 40; a page fails
when more than 1% of its pixels differ. The target is geometry parity: cards,
controls, spacing and icons lining up. Pixel parity is not claimed, and the
strict 1% limit is not met on text-heavy pages at 960 and 860 (see below).

```sh
./parity-capture.sh
scripts/pixel-diff.py /tmp/opencode/ref3 /tmp/opencode/shot3 \
    --widths 1920,960,860 --diffs /tmp/opencode/diffs
```

The shipping app's `--screenshot --width` crops a 1920 render instead of
resizing the webview, so the capture script uses a real resized window at 960
and 860. Both scripts are test tooling only; neither is part of the app.

Text is rasterized by Slint's software renderer here and by WebKit in the
shipping app. With the same layout, glyph edges still differ enough to count at
this threshold, so the difference masks on text-heavy pages show letter edges,
not displaced rows. Cards, controls, spacing and icons are compared the same way
and are expected to line up.

### The one-pixel text baseline

Slint's 13.5px and 12px line boxes place the glyph tops one pixel lower than
WebKit does for the same row geometry. Wrapping those labels in fixed 17px and
15px boxes and offsetting the text by 1px moves the glyph bounding box onto the
shipping pixels exactly (checked against "Inactive workspaces" at 1920: both
ends read 323..352, 740..959). This is a real correction, not a blur hack, and
it removes a systematic error on every page.

It does not make the 1% limit reachable at 960 or 860. Once the text sits on the
same pixels, the remaining difference is glyph antialiasing: the same letters are
drawn with different edge coverage by the two rasterizers. That error is
proportional to the amount of text, not to its placement, so the changed-pixel
fraction roughly doubles when the same page is measured at half the width. A
page with this much small text cannot pass the strict check at 860 without
using WebKit's rasterizer; the check stays strict and reports those pages.

## Deliberate divergences

These are choices, not missing work. Everything else aims to match the shipping
app at the pixel level.

- **One generic renderer.** The pages are data (`src/pagedata.rs`) drawn by
  `ui/spec.slint` with the shipping app's Group, Row, Hero, chip and device
  pieces, instead of one Svelte component per view. Shared geometry is therefore
  identical across pages, and a shipping layout change is a data change here.
- **Write coverage.** These controls run the shipping command and reload the
  page from the system: Network (Wi-Fi radio, VPN up/down, saved networks and
  their passwords), Bluetooth (power, connect, disconnect, forget), Sound
  (default output and input), Power (brightness on release, power profile),
  Memory (mode, allowed actions, profiles, protected scopes and additions,
  backends and their fields, jobs, pause), Mouse & touchpad (speed, scroll,
  tap, natural scrolling, click method, disable while typing), Accessibility
  (text size, cursor size, stronger borders, reduce motion), Lock screen
  (background mode, clock, seconds, font) and Updates (system packages through
  `pkexec pacman -Syu`, bread apps, firmware, each after a best-effort
  snapshot). Memory reads and writes `~/.config/breadram/breadram.toml`
  through a comment-preserving TOML edit with an atomic write and a `.bak`, and
  refuses to write a file it cannot parse. Saved networks go to
  `breadcrumbs/networks.toml`: 0600, written through a temp file, unknown
  per-network keys carried over, and a file that does not parse is left alone.
  Mouse and accessibility use the same managed Lua include, JSON and GTK sizes
  as the shipping app. Lock screen edits `breadlock/breadlock.toml` and keeps
  its unmodelled keys. Startup toggles `Hidden=true` in the login `.desktop`
  entry and its Edit button opens the file. Displays night light writes the
  saved state and starts or stops `hyprsunset` with an autostart entry (Always
  mode; the shipping page's schedule modes and temperature control are not
  ported yet). Notifications writes do-not-disturb, schedule, lock-screen,
  sound and per-app policies back to the bar's D-Bus API, preserving unknown
  keys. Privacy writes the breadbug upload and notify flags in
  `bread/breadbug.toml`, and Keyboard cycles the compositor layout through
  `hypr/settings.json` and reloads it. Home's airplane mode remembers which
  radios were already off and restores them when it is turned back off.
  A toggle, select, slider or chip with no write path behind it keeps what was
  asked for in `~/.local/state/bos-settings-slint/state.toml`, but only when the
  reloaded page shows that nothing changed: a control that really writes to the
  system never falls back to remembered state. Failures appear under the page
  lede instead of being swallowed.
- **Updates run in-process.** `pacman` goes through `pkexec pacman -Syu
  --noconfirm` (a polkit prompt, as in the shipping app) and bakery and fwupd
  run directly, with the output captured and its tail shown under the page
  lede on failure. Nothing is handed to a terminal window, so updating does not
  depend on which terminal is installed; live per-package progress is not shown
  while it runs.
- **Memory refresh.** Live daemon values, effective rules, capabilities and
  history load when the page opens and after an action; the shipping page also
  refreshes them every ten seconds.
- **Svelte stays.** `frontend/` remains the shipping UI until every page has the
  same write paths and dialogs here. Deleting it before then would drop
  capabilities, so the port lands page by page.
- **Icons.** `@lucide/svelte` is not installed on this machine, so a checked
  subset of Lucide paths lives in `src/extra_icons.rs` and misses nothing the
  prototype uses. An icon the subset does not know renders blank rather than
  as a wrong glyph.
- **Keyboard shortcuts.** Laid out as label and key-binding rows in the same
  groups, not as the shipping app's filterable table with kbd chips. There is
  no category filter here, so no chip row is drawn for one. The data comes from
  the same `~/.config/hypr/binds.json`.
- **Accessibility.** The Slint build enables its `accessibility` feature, so the
  window exposes an a11y tree to Orca like the shipping WebKitGTK window does.
- **Closing quits.** The close button stops the event loop; the prototype has
  no tray, so hiding the only window would leave it running with no way back.
- **Get apps.** Shows the recommended entries and the installed package count;
  there is no live repository search, because the search belongs to the write
  path.
- **Hub pages.** Render every section of the hub stacked, as the shipping Hub
  does, without the scroll-to-tab plumbing.
- **Missing hardware.** Where the shipping app shows a friendly empty state
  (`No devices found.`, `No monitors detected.`) the prototype uses the same
  copy and the same group shape.
