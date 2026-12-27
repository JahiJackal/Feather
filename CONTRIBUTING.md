# Contributing to Feather

Thank you for your interest in contributing to **Feather**!

Start with the [developer index](docs/INDEX.md) to find the code and guidance for your task.

## Prerequisites

Install stable Rust using [rustup](https://rustup.rs/). Follow the native setup guide for [Linux](docs/platforms/linux.md), [Windows](docs/platforms/windows.md) or [macOS](docs/platforms/macos.md). The Windows guide also covers Linux cross-compilation, Wine and the maintainer VM.

## Development Workflow

Run commands from the repository root. Start with a focused test, then verify the workspace and optimized build.

```sh
cargo test --workspace
cargo build --release
```

See [build variants](docs/development/building.md), [warning-free CI checks](docs/development/testing.md) and [troubleshooting](docs/development/troubleshooting.md). Maintainers can follow the [release procedure](docs/development/releasing.md) for packaging and publication.

## Coding Conventions

- Read [AGENTS.md](AGENTS.md) and [ARCHITECTURE.md](ARCHITECTURE.md) before making changes.
- **Modularity**: Keep new or edited modules under ~500 lines and place feature code in domain subfolders under `crates/feather-ui/src/` (e.g. `chat/`, `visualiser/`, `bbcode/`, `cache/`).
- **Zero warnings**: Both Linux and Windows builds must compile cleanly with zero warnings.
- **Tests**: Add unit tests for new parsing, state, caching, or UI-logic behavior.
- **Horizon compatibility**: Do not break two-way compatibility with Horizon binary logs or v2 `.zip` backups.
- **Formatting**: Format Rust code with `cargo fmt` (see [rustfmt.toml](rustfmt.toml)).

## Pull Requests

1. Keep PRs focused on a single feature or bug fix.
2. Verify `cargo test --workspace` and `cargo build --release` pass with zero warnings.
3. Add a brief summary of user-facing changes (and note if you tested on Linux, Windows, or Wine).
4. Update the [affected guides and index](docs/INDEX.md) alongside behavior or design changes. Follow the [documentation guide](docs/development/documentation.md) and run `python3 scripts/check_docs.py`.
