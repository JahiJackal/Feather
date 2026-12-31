# Windows editions, builds and VM testing

[Developer index](../INDEX.md) · [Testing](../development/testing.md) · [Video troubleshooting](../features/media.md#troubleshooting-ffmpeg)

## Select the edition

| Edition | Startup and data | Video helper |
| --- | --- | --- |
| Regular ZIP | [Setup](../../crates/feather-ui/src/windows_setup/) offers per-user installation and a data location. Existing portable folders skip setup. | Extract the executable, helper and license together. |
| Portable EXE | [Portable startup](../../crates/feather-ui/src/portable/mod.rs) skips setup and checks a writable sibling data folder. | Embedded helper and license extract to a temporary directory on first use. |

Keep the editions in separate folders. A sibling `feather-data` can change where a regular build saves data. [Updater selection](../../crates/feather-ui/src/updater/windows_zip.rs) follows the compiled edition. Check paths and installation status in Settings → Installation.

## Window controls

**Appearance → Integrate window controls into Feather's title bar** hides the system frame and draws minimize, maximize/restore and close in the top bar. Settings, Manage Data, Tools and Logs move into a menu beside the Feather label. The first-run setup window always keeps its native frame.

Test the toggle, the menu and all four Tools entries, tab reordering, title-bar drag and double-click, every edge and corner, minimize, maximize/restore, and the quit confirmation. Restart to check that the setting persists. Windows 11 Snap Layouts and the system title-bar context menu are not yet part of the custom bar; use the keyboard shortcuts or drag a window to a screen edge instead.

## Alt codes

With Num Lock on, focus a text field, hold left Alt, type decimal digits on the numeric keypad and release Alt. Windows chooses the character using the system code pages. Keep any leading zero. The number row above the letters does not start a code.

The [Windows input hook](../../crates/feather-ui/src/app/windows_alt_codes.rs) passes the keystrokes through to Windows. On Alt release it forwards the resulting printable `WM_CHAR` to egui as text. This covers a gap in winit 0.30, which expects characters to accompany a key press. Recheck this path when upgrading winit.

Run `cargo test -p feather-ui windows_alt_codes` on any host for simulated message sequences. On Windows, try these checks in the chat composer and a search field.

- Place the caret between two letters. Enter `Alt+0169` and immediately type another letter. On a Western Windows setup, expect one © followed by the new letter, with no digits inserted.
- Select text and use `Alt+3` to replace it with ♥. Compare other codes with a standard Windows text field on the same machine.
- Check ordinary keypad typing, Alt+Left and Alt+Right in chat, and switching away during a code. No unfinished code should carry into the next field.

## Build inputs

Native Windows builds use stable Rust with the MSVC compiler, linker and Windows SDK. [Cargo configuration](../../.cargo/config.toml) enables static CRT linkage for MSVC and specifies MinGW tools for the GNU cross-target.

On Debian or Ubuntu with a native build toolchain, prepare the GNU target and check the regular build from the repository root.

```sh
sudo apt-get install -y mingw-w64 nasm
rustup target add x86_64-pc-windows-gnu
RUSTFLAGS="-D warnings" cargo check --tests --target x86_64-pc-windows-gnu
```

For the portable target, [build.rs](../../crates/feather-ui/build.rs) requires both `feather-ffmpeg.exe` and `feather-ffmpeg-LICENSE.txt`. If absent, the [helper script](../../scripts/build-windows-ffmpeg.sh) downloads and verifies source archives and builds them in its working directory. Use a dedicated Linux directory with curl, tar, make and the cross-toolchain available.

```sh
mkdir -p target/video-helper
(cd target/video-helper && ../../scripts/build-windows-ffmpeg.sh)
export FEATHER_FFMPEG_DIR="$PWD/target/video-helper/bundle"
RUSTFLAGS="-D warnings" cargo check --tests --features portable --target x86_64-pc-windows-gnu
```

For native portable builds, copy the bundle to the same relative location on Windows or set `FEATHER_FFMPEG_DIR` to its absolute path. Run `cargo test --locked -p feather-ui --features portable portable::` and `cargo build --release --locked -p feather-ui --features portable`. Copy the output before building the other edition.

## Wine

With Wine installed, [run-wine.sh](../../run-wine.sh) accepts `--build` to rebuild the regular executable. It stages it under `target/wine-test/` with a sibling data folder and starts Wine. This exercises folder-based portable behavior. The script copies only the executable. Test embedded FFmpeg with the portable feature build.

## Maintainer VM

**Save guest work first.** [build-windows-vm.sh](../../scripts/build-windows-vm.sh) automatically attempts [guest sync](../../scripts/sync-windows-vm.sh) after staging. If it finds an installed copy in a reachable guest, sync force-stops running Feather processes and overwrites the discovered installations.

- On the maintainer workstation, `./scripts/build-windows-vm.sh` builds the regular GNU release, copies it to `$HOME/VMShare/Feather.exe` and verifies it with `cmp`. The share directory must exist. `FEATHER_VM_SHARE` overrides its path.
- `--portable` also stages `Portable/Feather-Portable.exe` first. The regular helper and license are copied if available.
- Sync defaults to `win11-ltsc` on `qemu:///system`. It requires virsh, the guest agent and an accessible share. A skipped sync can leave a verified host copy. Check the guest separately before reporting an installed or tested build.
