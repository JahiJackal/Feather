# Build and launch troubleshooting

[Developer index](../INDEX.md) · [Build options](building.md) · [Test commands](testing.md)

| Symptom | First check |
| --- | --- |
| Linux compilation fails in a native dependency | Compare the missing pkg-config package with [Linux prerequisites](../platforms/linux.md#prerequisites). |
| Desktop launcher opens old code | [Rebuild and install](../platforms/linux.md#install-a-fresh-release), compare binaries and restart the running process. Check for a custom Cargo target directory. |
| A second launch focuses the existing window | Identical regular binaries share an instance. Use a debug or developer build for simultaneous sessions and separate data for destructive tests. |
| Unix instance tests fail at socket creation | Check local socket permissions, writable temporary storage and path length. [The test](../../crates/feather-ui/src/instance/unix.rs) uses a short temporary path on macOS. |
| A filtered test run is green but says zero tests | Check the package, binary name, test substring and platform guards. List tests with `cargo test -p feather-ui --bin feather -- --list`. |
| Windows portable compilation cannot find FFmpeg | Point `FEATHER_FFMPEG_DIR` at the [bundle](../platforms/windows.md#build-inputs) containing both the executable and its license. |
| Windows setup disappears or data appears empty | Check the edition, setup reminder and adjacent portable folders before migrating anything. Inspect [data directory precedence](../../crates/fchat-storage/src/lib.rs) and the configured log directory. |
| Windows host copy verifies but the guest still has an older version | Check the [guest sync output](../platforms/windows.md#maintainer-vm), guest agent and share visibility. |
| Release exists without a Mac asset | Check the [separate Mac job](../platforms/macos.md#release-integration) and the final checksum list. |

For a feature regression after a successful launch, use the [feature index](../INDEX.md#feature-guides). Include the platform, build variant, exact failing step and smallest reproduction. Redact credentials and private chat or profile data from logs.
