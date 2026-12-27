---
description: Code organization, file size limits, and Feather project conventions for AI agents and contributors.
---

# Feather Agent & Contributor Rules

## Starting a task

1. For non-trivial changes, read [ARCHITECTURE.md](ARCHITECTURE.md) for the five crates, state ownership, event flow and platform constraints.
2. Find the task in the [developer index](docs/INDEX.md). Follow only the relevant links. Read the whole documentation tree only for a project-wide review.
3. Check the current source, nearby tests and local changes before editing. Use handoffs for unfinished work and the changelog for release history when relevant.

Use [CONTRIBUTING.md](CONTRIBUTING.md) for setup and build commands. Keep shared agent instructions here so Codex, Claude and Gemini follow the same rules.

## Code Organization & Modularity
- **500-Line File Cap**: Treat ~500 lines as the upper threshold for any source file. If a file approaches or passes 500 lines, split it into smaller, focused modules.
- **Feature Subfolders**: Group related modules into subfolders by domain/feature (e.g. `visualiser/`, `profile/`, `settings/`, `chat/`, `media/`, `cache/`, `bbcode/`, `backup/`) instead of adding flat files directly under `src/`.
- **Incremental Extraction**: Do not rewrite unrelated legacy files unprompted, but whenever adding features or fixing bugs in an oversized file (`app.rs`, `modals.rs`, `session.rs`), extract the code being worked on into modular files inside the appropriate feature subfolder.

## Build, Verification & Compatibility
- **Zero Warnings**: Keep `cargo test --workspace` and `cargo build --release` 100% warning-free on both Linux and Windows (`RUSTFLAGS="-D warnings"` is enforced in CI).
- **Platform Guards**: Gate OS-specific imports and code cleanly with `#[cfg(target_os = "linux")]` / `#[cfg(target_os = "windows")]` so Windows cross-compilation (`cargo check --target x86_64-pc-windows-gnu`) stays warning-free.
- **Unit Tests**: Add focused unit tests for new logic, parsers, eviction rules, or bug regressions.
- **BBCode compatibility** — Every new Feather extension must hide its syntax and payload in other clients. Metadata must render invisibly. Preserve visible text with at most ordinary italics. Prefer `[i=…]…[/i]` and check the [fallback rule and examples](docs/compatibility/horizon.md#bbcode-fallback-rule) before shipping.
- **Horizon Compatibility**: Binary chat logs (`<key>` + `<key>.idx`) and `.zip` backup import/export must remain 100% two-way compatible with Horizon.
- **Local Linux Install**: After UI or feature changes, rebuild release and reinstall locally via `./install.sh` (or test the Windows build in Wine via `./run-wine.sh`).
- **Local Windows VM**: When building Feather on this workstation, also run `./scripts/build-windows-vm.sh` to build and verify `$HOME/VMShare/Feather.exe`. Use `--portable` to refresh the separate portable copy as well.

## Documentation maintenance

- Use the [developer index](docs/INDEX.md) to select relevant guides. Update them in the same change as behavior, architecture, storage, compatibility or platform changes.
- Link each new feature guide directly from the index. Record lasting trade-offs in the [decision log](docs/decisions/README.md). Keep ongoing instructions in the guides and reserve handoffs for unfinished work.
- Follow the [maintenance guide](docs/development/documentation.md) and run `python3 scripts/check_docs.py` after documentation changes.
