# BOS Settings Slint port

Slint is a separate binary. BOS still ships the Tauri/Svelte frontend until
the remaining capability differences are resolved and verified.

```sh
cargo build --locked --manifest-path slint-prototype/Cargo.toml
slint-prototype/target/debug/bos-settings-slint --page updates
slint-prototype/target/debug/bos-settings-slint --screenshot updates --output /tmp/updates.png --width 960 --height 1200
```

## Parity checks

Run these from the repository root. The checks answer different questions:

1. **Inventory:** `python3 scripts/parity_check.py` compares `PORT_STATUS.md`
   with the Svelte views and Rust commands and catches some unreachable Slint
   implementations. A green inventory does not show that a control behaves
   the same, or that every control in a view exists.
   Two additional measurements make those gaps visible without pretending to
   close them: `python3 scripts/view_command_parity.py` checks that every
   backend command each Svelte view can reach has a Slint implementation, and
   `python3 scripts/control_parity.py` matches each labelled Svelte control
   against the labels, hints and options the Slint page data actually reports
   (`bos-settings-slint --dump-page <id>`). The control check is a coverage
   proxy, and it undercounts controls rendered by custom Slint components.
2. **Behavior:** `cargo test --locked --manifest-path src/Cargo.toml
   svelte_and_slint_write_identical_desktop_preferences` feeds both backends
   identical fixtures and changes natural scrolling in both directions. It
   compares the saved JSON, managed Hyprland Lua, and both GTK configurations
   byte for byte. It checks preservation of an unrelated setting and does not
   reload the compositor. This proves the tested write path; it does not cover
   UI input, system services, or the other settings pages. End-to-end click
   tests are not yet possible in the sandbox: the headless compositor focuses
   the window but delivers neither pointer nor keyboard input.
3. **Visual:** Build the actual Svelte and Slint binaries, then capture both on
   a private Sway compositor at 1920, 960 and 860 pixels wide. The harness
   requires Bubblewrap, Sway, grim, jq, and Pillow. It creates a fresh private
   home and D-Bus session, removes access to the host compositor and system
   D-Bus sockets, and disables networking. Use an unused capture directory.

```sh
npm --prefix frontend ci
npm --prefix frontend run build
cargo build --locked --manifest-path src/Cargo.toml
cargo build --locked --manifest-path slint-prototype/Cargo.toml
slint-prototype/parity-capture.sh src/target/debug/bos-settings \
  slint-prototype/target/debug/bos-settings-slint /tmp/bos-parity
python3 slint-prototype/scripts/pixel-diff.py /tmp/bos-parity/svelte \
  /tmp/bos-parity/slint --views /tmp/bos-parity/views.txt --diffs /tmp/bos-parity/diffs
python3 slint-prototype/scripts/look_parity.py /tmp/bos-parity --views /tmp/bos-parity/views.txt
```

The capture script defaults to the sidebar views. Optional view IDs after the
output directory select a smaller set. The comparator fails on missing views,
unequal dimensions, or more than 1% of pixels differing by over 40 luma. This
threshold remains strict. `look_parity.py` reports windowed SSIM instead, which
tolerates glyph antialiasing but still penalizes a moved or missing control; it
rejects blank captures outright, since SSIM alone rewards two empty pages.
Compare the masks and measure the affected controls before attributing a
failure to different WebKit and Slint text rasterization.

## Known replacement gaps

- The shortcut editor still lacks the Svelte layout and media-key editors,
  key capture, conflict resolution, and advanced action fields (BSET-134).
- The two frontends differ visually, particularly at narrow widths (BSET-135).
- Update and restore logs, some destructive-action confirmations, and
  breadbug report settings still differ (BSET-136).
- Settings search and exact hub or control destinations are missing (BSET-137).
  Launch aliases route to the page or hub. A second Slint launch forwards to
  the running window; compositor focus is not verified.
