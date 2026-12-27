# Building Feather

[Developer index](../INDEX.md) · [Testing](testing.md) · [Troubleshooting](troubleshooting.md)

Use stable Rust and Cargo from the repository root. [Cargo.toml](../../Cargo.toml) defines the five-crate workspace. The desktop [package](../../crates/feather-ui/Cargo.toml) is `feather-ui` and its binary is `feather`. See [Linux](../platforms/linux.md), [Windows](../platforms/windows.md) or [macOS](../platforms/macos.md) for prerequisites and packaging.

## Choose a build

| Goal | Command |
| --- | --- |
| Check the workspace without linking executables | `cargo check --workspace` |
| Launch a debug build | `cargo run -p feather-ui --bin feather` |
| Build optimized binaries from the lockfile | `cargo build --release --locked` |
| Build the optimized developer edition | `cargo build --release --locked -p feather-ui --features dev-tools` |
| Check Windows code from Linux | `cargo check --tests --target x86_64-pc-windows-gnu` |

Default artifacts live in `target/debug/` or `target/release/`. Explicit targets add the target triple between `target/` and the profile. Windows uses `feather.exe`. A feature flag can change the executable without changing its filename. Rebuild the intended variant before copying, installing or packaging.

## Build inputs and runtime data

- [build.rs](../../crates/feather-ui/build.rs) reads the silhouette manifest and SVG assets. It handles Windows icons and validates the FFmpeg bundle when targeting Windows with `portable` enabled.
- Debug and `dev-tools` builds bypass [instance detection](../../crates/feather-ui/src/instance/). Identical regular releases forward activation to the running window. Different binaries can coexist at the same package version.
- A separate process can still share user data. Check [data directory resolution](../../crates/fchat-storage/src/lib.rs) before testing migrations or resets. Prefer a disposable directory with a dedicated executable and an adjacent `feather-data` folder. Check custom log paths independently.

## Local completion

Follow [AGENTS.md](../../AGENTS.md) for verification, local installation and the maintainer's Windows VM copy. Read the [VM sync behavior](../platforms/windows.md#maintainer-vm) before running the staging script. Publishing has a separate [release procedure](releasing.md).
