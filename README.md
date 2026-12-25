# Feather

My own F-Chat desktop client, made by using [Horizon](https://github.com/Fchat-Horizon/Horizon) code as a basis to build Rust code. Feather uses native code to reduce RAM usage.

## Download

Grab the latest prebuilt binary from the [GitHub Releases](https://github.com/JahiJackal/Feather/releases/latest) page:
- **Linux**: `Feather-<version>-x86_64.AppImage`
- **Windows**: `Feather-<version>-windows-x86_64.zip`
- **macOS (Apple Silicon & Intel)**: `Feather-<version>-macos-universal.zip`

> **Windows video playback** require extracting the entire ZIP. Keep `feather-ffmpeg.exe` and its license beside `feather.exe`. If upgrading from v0.9.9 or earlier, extract the ZIP manually once because the old updater only installs the main executable. Later in-app updates include the helper.

The Windows release uses a bundled FFmpeg build for common formats including H.264, HEVC, VP8 and VP9. The [build script](scripts/build-windows-ffmpeg.sh) and matching FFmpeg and zlib sources are included in the separate `Feather-ffmpeg-source.tar` release asset. Local builds without the helper use FFmpeg on `PATH`.

**macOS note**: Feather is ad-hoc signed (not notarized with a paid Apple Developer ID). On first launch after moving `Feather.app` to `/Applications`, if macOS Gatekeeper blocks it, run `xattr -cr /Applications/Feather.app` in Terminal or allow it in **System Settings → Privacy & Security**.

## Features

- **Video playback** — Click a video embed to watch the full clip at its original resolution. Use the timeline to seek, click the picture to pause or resume, and choose **Unmute** for sound. One visible clip under 10 MiB can play in full inline, muted. Other embeds use short previews. Videos over 25 MiB require a click to download and can be up to 1 GiB. Thumbnail-only links open in your browser for playback.

- **Eicon mosaics** — Select two or more eicons in chat or their BBCode in a draft, right-click, and choose **Save as mosaic**. Open **Eicon Picker → Mosaics** to append a saved layout on a fresh line at the end of your message. Mosaics are shared across characters. Right-click a preview to remove it.
- **Native Rust performance**: Much lower RAM usage — a single character in Horizon and F-Chat 3.0 already uses more RAM than 3 characters in Feather.
- **Horizon compatibility**: Backups from Horizon are compatible with Feather in both directions, so you can take your logs back and forth and keep most of your settings intact. Ads, pinned eicons, and pinned channels all come across cleanly.
- **Conversation Embeds**: In conversations with friends and bookmarks, media gets embedded directly into chat, like a modern chat app.
- **Quality of Life**: Small features like **Vanish** and **Mark** allow you to hide users across all your characters, or add bold reminders and emojis to people's names.

## Building from Source

```bash
cargo build --release
```

### Linux Desktop Install

```bash
./install.sh
```

Installs `feather` to `~/.local/bin/feather`, icons to `~/.local/share/icons/hicolor/`, and a desktop launcher entry to `~/.local/share/applications/feather.desktop`.

## Releases

Pushing a tag such as `v0.1.0` automatically triggers the GitHub Actions Release workflow to build and publish:
- **Linux**: `Feather-<version>-x86_64.AppImage`
- **Windows**: `Feather-<version>-windows-x86_64.zip`
- **macOS**: `Feather-<version>-macos-universal.zip`

## Contributing

Contributions are welcome! See [CONTRIBUTING.md](CONTRIBUTING.md) for setup and PR guidelines, [ARCHITECTURE.md](ARCHITECTURE.md) for the crate & state architecture, and [AGENTS.md](AGENTS.md) for project conventions.

## License

Feather is licensed under the [GNU General Public License v3.0](LICENSE).
