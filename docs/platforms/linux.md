# Linux development and installation

[Developer index](../INDEX.md) · [Testing](../development/testing.md) · [Windows cross-builds](windows.md)

## Prerequisites

Use stable Rust and the native build dependencies listed in [CI](../../.github/workflows/ci.yml). On Debian or Ubuntu with a compiler and linker installed, run

```sh
sudo apt-get update
sudo apt-get install -y libasound2-dev libdbus-1-dev libssl-dev libwayland-dev libxkbcommon-dev pkg-config
```

Install system FFmpeg for [video playback](../features/media.md). The local installer uses `rsvg-convert` from `librsvg2-bin` for multiple icon sizes when available and otherwise installs the provided PNG.

## Install a fresh release

Run from the repository root as the desktop user. [install.sh](../../install.sh) reuses an existing release executable, so build first.

```sh
cargo build --release --locked && ./install.sh
cmp target/release/feather "$HOME/.local/bin/feather"
```

The launcher goes to `~/.local/share/applications/feather.desktop` and icons to `~/.local/share/icons/hicolor/`. The script also removes legacy `horizon-rs` and `fchat-rs` launchers and binaries from these user locations. It expects the default Cargo output directory.

`./install.sh --dev` builds and installs an optimized developer edition at the same path. Rebuild without the feature before returning to regular single-instance behavior. Restart the application to run a replacement binary.

## Linux-specific checks

- [Startup](../../crates/feather-ui/src/main.rs) prefers X11 or XWayland when `DISPLAY` exists, to support file drops. Setting `FCHAT_FORCE_WAYLAND=1` suppresses that explicit X11 choice. Test drag and drop under the actual session backend.
- **Integrated window controls (X11/XWayland).** **Appearance → Integrate window controls into Feather's title bar** hides the system frame and draws minimize, maximize and close in the top bar. Test the menu (Settings, Manage Data, the four Tools entries and Logs), tab reordering, title-bar drag and double-click, all window edges and corners, and the quit confirmation. The setting is absent in native Wayland sessions, including when `FCHAT_FORCE_WAYLAND=1` is set.
- [Instance activation](../../crates/feather-ui/src/instance/unix.rs) uses a Unix datagram socket in the user runtime directory, falling back to the cache directory.
- [Release packaging](../../.github/workflows/release.yml) stages the executable, icons, launcher and `AppRun` into an x86_64 AppImage. The [updater](../../crates/feather-ui/src/updater/install.rs) uses `APPIMAGE` to identify that installation. Refresh a source installation with the build and install steps above.
