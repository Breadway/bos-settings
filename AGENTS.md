# AGENTS.md: Repo hygiene

Scope: this file covers *repo hygiene*: branching, remotes, CI, cleanup. It is not project documentation.

This repo is a **Rust + Slint** settings app (one crate, at the top of the repo), bakery-distributed. It follows the branch/release workflow in `CONTRIBUTING.md`; read and follow it for any git, branch, or release work here (the single-trunk model, `feature/x`/`fix/x` branch naming, how RC tags work, etc). Don't improvise a different workflow. The short version: there is one long-lived branch, `main`; no `dev` or `beta` branch exists. `main` auto-publishes a bakery **dev-track** build on every push. "Beta" and "stable" are both just tags, not branches: push a `vX.Y.Z-rc.N` tag to publish a beta-track build, push a plain `vX.Y.Z` tag to cut the signed stable release. "Freezing" for stabilization means pausing pushes to `main`, not moving a branch.

This is not a GTK4 app. There is no `package.yml` pacman workflow here; bakery is the distribution channel.

## Layout

- `src/`: pages, and everything that reads or changes the system.
- `ui/`: the interface, in Slint.
- `scripts/gen-icons.py`: makes `src/icons.rs`.
- Comments and tests that name a `.svelte` file, `src/src/` or "the old app" say
  where a layout or rule came from: the Tauri and Svelte app, in the history up to
  `v0.10.0`. This app no longer has to match it.
- Config edits are non-destructive (`toml_edit` / `bread_utils::tomlcfg`) except for JSON files that have no comments to preserve.

## Remotes

- GitHub (`Breadway/bos-settings`) is the primary: push and open PRs there. In
  older clones it is the `github` remote, and `origin` is Forgejo.
- Forgejo is a copy, made from GitHub. Work merged only there is overwritten.

## CI

- `check.yml`: every PR, and every push to `main`, `feature/` and `fix/`.
- `dev-release-build.yml`: push to `main`.
- `rc-release-build.yml`: `vX.Y.Z-rc.N` tags.
- `release-build.yml`: other `v*` tags (signed stable).

## Don't

- Don't embed credentials in remote URLs: SSH or a credential helper only.
- Don't write Wi-Fi passwords back into `breadcrumbs.toml`. Networks live in `~/.config/breadcrumbs/networks.toml` (0600).

## Persistent memory
Read `~/.knowledge.md` at the start of a task: it points to a shared memory index at `~/.claude/memory/MEMORY.md` (also used by Claude Code). Selectively read the linked entries relevant to what you're working on.
