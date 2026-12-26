# bos-settings

System settings app for [BOS (Bread Operating System)](https://git.breadway.dev/Breadway/bos), written in Rust with Slint. Configures every bread\* app's config plus core system settings (network, sound, power, users, firewall, snapshots, packages, AUR, firmware, Hyprland display/appearance/autostart) non-destructively.

Distributed via `bakery`. There is one long-lived branch, `main`; see `CONTRIBUTING.md` for the single-trunk / RC-tag release model shared across the bread ecosystem.

## Building

The app lives in `slint-prototype/`. Releases install its `bos-settings-slint` binary as `bos-settings`.

```bash
cargo build --release --locked --manifest-path slint-prototype/Cargo.toml
```

`frontend/` and `src/` hold the earlier Tauri and Svelte app. It is no longer shipped, and stays until the new one has been stable for a release, because the checks in `scripts/` still compare the two.

## Packaging / releasing

Bump the `slint-prototype/Cargo.toml` version, then follow `CONTRIBUTING.md`: work lands on `main` via `feature/` / `fix/` branches (every push to `main` publishes a bakery **dev** build). Tag `vX.Y.Z-rc.N` for beta, `vX.Y.Z` for the signed stable release. Do not push to a `dev` branch; there isn't one.
