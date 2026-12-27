# Feather

My own F-Chat desktop client, made by using [Horizon](https://github.com/Fchat-Horizon/Horizon) code as a basis to build Rust code. Feather uses native code to reduce RAM usage.

## Download

Grab the latest prebuilt binary from the [GitHub Releases](https://github.com/JahiJackal/Feather/releases/latest) page:
- **Linux**: `Feather-<version>-x86_64.AppImage`
- **Windows**: `Feather-<version>-windows-x86_64.zip`
- **Windows Portable**: `Feather-<version>-windows-x86_64-portable.exe`
- **macOS (Apple Silicon & Intel)**: `Feather-<version>-macos-universal.zip`

### Windows setup

Extract the entire Windows ZIP and run `feather.exe`. Choose **Install and open** to add Feather to your Start menu and Windows Installed apps for your account. Choose **Not now** to keep using the extracted copy. Feather will offer installation again after 30 days. Existing portable folders continue to skip setup.

Use **Browse** to choose a drive or parent folder. Feather creates a new `Feather` program folder and can create a separate `Feather Data` folder. Changing the data location copies existing settings, chats and drafts while keeping the originals. Previously configured external log folders stay in use. Close Feather before uninstalling from Windows Settings. Your data stays on disk.

### Windows Portable

Put the portable EXE in its own writable folder. It skips installation and saves data in `feather-data` beside the EXE. Take that folder along when moving Feather to another computer. Saved passwords in Windows Credential Manager remain tied to your Windows account.

Both Windows editions include FFmpeg. The regular ZIP keeps the helper and license beside Feather. Portable extracts its embedded helper and license to a temporary folder on first playback and cleans up on normal exit. The [build script](scripts/build-windows-ffmpeg.sh) and corresponding sources are available in `Feather-ffmpeg-source.tar` on the release page.

### macOS

**macOS note**: Feather is ad-hoc signed (not notarized with a paid Apple Developer ID). On first launch after moving `Feather.app` to `/Applications`, if macOS Gatekeeper blocks it, run `xattr -cr /Applications/Feather.app` in Terminal or allow it in **System Settings → Privacy & Security**.

## Moving from Horizon

Close Horizon and open Feather. If Feather finds your Horizon data on first launch, review the character and chat counts and choose **Import from Horizon**. Feather copies your history and supported settings locally. Sign in with your F-List password when the import finishes.

Choose **Not now** to skip. You can start later from **Manage Data → From Horizon**. If your data is elsewhere, choose the folder containing your character folders. For an existing backup file, use **Manage Data → Restore ZIP**. Log out of any characters you’re importing in Feather first. Repeating the import merges chat history and skips matching messages.

## Features

- **Unsent drafts** — Reopen a chat after closing it, disconnecting or restarting Feather to continue writing. Sending or erasing the text clears that draft. Chat and ad drafts are separate. Feather saves changes locally in plain text about once a second. You can turn this off under **Settings → Chat & BBCode** for your next sign-in. Horizon folder and ZIP imports keep your existing drafts. You can exclude drafts from ZIP backups.

- **Video playback** — Click a video embed to watch the full clip at its original resolution. Use the timeline to seek, click the picture to pause or resume, and choose **Unmute** for sound. One visible clip under 10 MiB can play in full inline, muted. Other embeds use short previews. Videos over 25 MiB require a click to download and can be up to 1 GiB. Thumbnail-only links open in your browser for playback.

- **Eicon mosaics** — Select two or more eicons in chat or their BBCode in a draft, right-click, and choose **Save as mosaic**. Open **Eicon Picker → Mosaics** to append a saved layout on a fresh line at the end of your message. Mosaics are shared across characters. Right-click a preview to remove it.
- **Native Rust performance**: Much lower RAM usage — a single character in Horizon and F-Chat 3.0 already uses more RAM than 3 characters in Feather.
- **Horizon compatibility**: Backups from Horizon are compatible with Feather in both directions, so you can take your logs back and forth and keep most of your settings intact. Ads, pinned eicons, and pinned channels all come across cleanly.
- **Conversation Embeds**: In conversations with friends and bookmarks, media gets embedded directly into chat, like a modern chat app.
- **Quality of Life**: Small features like **Vanish** and **Mark** allow you to hide users across all your characters, or add bold reminders and emojis to people's names.

## Building from Source

See the [build guide](docs/development/building.md) for platform prerequisites and build variants.

```bash
cargo build --release
```

### Windows Portable build

Build the Windows FFmpeg bundle using [the helper script](scripts/build-windows-ffmpeg.sh) in a separate directory. Set `FEATHER_FFMPEG_DIR` to the absolute path of its `bundle` subfolder and build with `cargo build --release --locked -p feather-ui --features portable` on Windows. For cross-compilation on Linux, add `--target x86_64-pc-windows-gnu`. The default helper location is `target/video-helper/bundle`.

### Linux Desktop Install

The installer reuses an existing release binary. Build first to install the current checkout.

```bash
cargo build --release && ./install.sh
```

Installs `feather` to `~/.local/bin/feather`, icons to `~/.local/share/icons/hicolor/`, and a desktop launcher entry to `~/.local/share/applications/feather.desktop`.

## Releases

Pushing a version tag such as `v0.1.0` triggers GitHub Actions to build and publish the Linux AppImage, Windows ZIP, Windows Portable executable, FFmpeg sources and checksums. A separate Mac build adds the universal macOS ZIP and updates the checksums. See the [release procedure](docs/development/releasing.md) for asset names and verification.

## Contributing

Contributions are welcome! See [CONTRIBUTING.md](CONTRIBUTING.md) for setup and PR guidelines, [ARCHITECTURE.md](ARCHITECTURE.md) for the crate & state architecture, and [AGENTS.md](AGENTS.md) for project conventions.

## License

Feather is licensed under the [GNU General Public License v3.0](LICENSE).
