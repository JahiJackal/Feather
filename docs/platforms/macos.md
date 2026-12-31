# macOS build and distribution

[Developer index](../INDEX.md) · [Release procedure](../development/releasing.md)

## Local development

Use stable Rust and Apple's command-line build tools. Run `cargo test --workspace` and `cargo build --release` for the current checkout and host architecture. [Video playback](../features/media.md) uses FFmpeg from the application's PATH.

## Integrated title bar

**Appearance → Integrate window controls into Feather's title bar** extends the app content beneath a transparent title bar and keeps the native macOS traffic lights. Settings, Manage Data, the four Tools entries and Logs move into the menu beside the Feather label. The toggle applies immediately.

Test toggling both ways, the menu and all four Tools entries, the native traffic lights, title-bar drag and double-click, native window resizing, and fullscreen (the traffic-light inset should disappear while the native buttons are hidden). Restart to check that the setting persists.

## Universal app

**Use a dedicated release checkout.** [build-macos-release.sh](../../scripts/build-macos-release.sh) force-fetches tags and force-checks out the requested tag, even with `--no-upload`. It replaces the generated app, icon set and matching ZIP in that checkout. Local edits can be lost.

To package an existing remote tag locally, substitute its actual name in `bash scripts/build-macos-release.sh vX.Y.Z --no-upload`. The script installs both Rust targets, runs host tests and builds `aarch64-apple-darwin` and `x86_64-apple-darwin`. It combines the binaries with `lipo`, builds the icon and Info.plist, signs ad hoc and archives `Feather.app` using `ditto`. The bundle declares macOS 11.0 as its minimum. This process does not notarize the app.

Inspect the local bundle before distributing it.

```sh
lipo -archs Feather.app/Contents/MacOS/feather
codesign --verify --deep --strict Feather.app
```

## Release integration

The [Linux release helper](../../scripts/release.sh) reads `MAC_SSH` and `MAC_REPO_DIR` from the environment or the gitignored `.release.local.env`. Point them at the release Mac and its dedicated checkout. This file is sourced as shell code. Keep machine-specific values local.

Publishing requires an authenticated GitHub CLI on the Mac. By default the script waits up to 900 seconds for the GitHub release. `--create-release` allows it to create the release itself. Uploads replace same-named assets.

The Mac script downloads the existing checksum list, replaces the Mac ZIP entry and uploads the list again. **If download fails, it starts with an empty list.** Verify that all Linux, Windows and source archive entries remain alongside the Mac entry. See [asset verification](../development/releasing.md#verify-the-published-assets).
