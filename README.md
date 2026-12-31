# bos-settings

System settings app for [BOS (Bread Operating System)](https://git.breadway.dev/Breadway/bos), written in Rust with Slint. Configures every bread\* app's config plus core system settings (network, sound, power, users, firewall, snapshots, packages, AUR, firmware, Hyprland display/appearance/autostart) non-destructively.

Distributed via `bakery`. There is one long-lived branch, `main`; see `CONTRIBUTING.md` for the single-trunk / RC-tag release model shared across the bread ecosystem.

## Building

```bash
cargo build --release --locked
target/release/bos-settings
```

`--page updates` opens a page. `--screenshot updates --output updates.png` saves
a picture of one, with `--width` and `--height` if needed.

- `src/`: what each page shows and does. `pagedata.rs` builds the pages, and
  `desktop.rs` knows whether Hyprland or Knead is running
- `ui/`: how it looks, in Slint
- `scripts/gen-icons.py`: makes `src/icons.rs` from the Lucide icons

The Tauri and Svelte app that came before is in the history, up to `v0.10.0`.

## Packaging / releasing

Bump the version in `Cargo.toml`, then follow `CONTRIBUTING.md`: work lands on `main` via `feature/` / `fix/` branches (every push to `main` publishes a bakery **dev** build). Tag `vX.Y.Z-rc.N` for beta, `vX.Y.Z` for the signed stable release. Do not push to a `dev` branch; there isn't one.

## License

The source code in this repository is licensed under the MIT License; see
[LICENSE](LICENSE).

Third-party components and their licences are listed in
[THIRD_PARTY.md](THIRD_PARTY.md).
