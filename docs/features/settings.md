# Settings and persistence

[Developer index](../INDEX.md) · [Themes](themes.md) · [State ownership](../architecture/state-management.md)

## Choose the owner

| Scope | Where the value belongs |
| --- | --- |
| All tabs | `GeneralSettings` in [storage](../../crates/fchat-storage/src/settings.rs), accessed through [Preferences](../../crates/feather-ui/src/settings/preferences.rs) |
| One character | The session's `char_settings` and character settings save path |
| One conversation | Character settings keyed by [conversation identity](conversations.md) |
| Incomplete editor input | Dialog or editor state until the user commits the edit |

## Find a setting

The [settings modal](../../crates/feather-ui/src/settings_modal.rs) and [search catalog](../../crates/feather-ui/src/settings/search/catalog.rs) share the [sidebar categories and labels](../../crates/feather-ui/src/settings/tabs.rs). Add entries for feature-specific settings in the [feature catalog](../../crates/feather-ui/src/settings/search/catalog/features.rs). Check Windows-only installation controls with both portable and regular builds.

| Category | Controls |
| --- | --- |
| General | Automatic update checks and the auto-idle timer. Feather preserves the timer for Horizon backups but does not yet change your status automatically. |
| Appearance | UI density, fonts, emoji, avatars, top character tab display, window controls, name colors, status symbols and list spacing |
| Chat Display | Message layout, grouping, dividers, line spacing, timestamps, system messages and the awaiting-reply indicator |
| Chat & BBCode | Composer behavior, drafts, spellcheck, inline embeds and disallowed tags |
| Data & Storage | Chat logging, log directory and shortcuts to [Manage Data](backups.md) and [Syncing](syncing.md) |

Open **Tools → [Profile Metadata](profile-metadata.md)** to create BBCode for a character description.

**Appearance → UI Density** offers **Basic** and **Compact**. Compact mode trims egui widget padding, panel and card margins, row heights, and BBCode line breaks across the app, and automatically includes compact friends lists and compact chat line breaks without overwriting their saved Basic-mode toggles. When compact friends list is active, Character Friends stay as cards by default unless the secondary **Show character friends as plain names instead of cards** (`compact_friends_as_names`) toggle is enabled.

**Appearance → Default channel member sort** sets the order for [channel member lists](channels.md#member-list-sorting) across all characters. Choose **Normal** (the initial default), **Status** or **Gender**. Changing the default leaves saved channel choices intact.

**Appearance → Top Character Tabs** chooses whether each top tab shows **Picture & Name** (default), **Picture Only** or **Text Only**. Profile pictures fill the tab height and hug its left edge; non-square portraits are center-cropped to fill the square slot. Picture-only tabs fall back to text when the picture has not loaded, so they remain identifiable and clickable. Unread alerts still highlight the tab in picture-only mode, but the numeric mention count is shown only when text is visible.

**Appearance → Integrate window controls into Feather's title bar** is on by default on Windows, macOS and Linux X11/XWayland. Settings, Manage Data, the four Tools entries and Logs move into a menu beside the Feather label. On Windows and Linux, Feather removes the system title bar and draws minimize, maximize/restore and close at the right of the top bar. On macOS, the native traffic lights stay and the content extends beneath a transparent title bar. The toggle applies immediately and is remembered. Drag empty title-bar space to move the window, double-click it to maximize or restore, and resize from the window edges. The option is hidden in native Wayland sessions. On Windows, the custom bar does not include the Windows 11 Snap Layouts flyout or the system title-bar context menu.

**Settings → Chat Display → Show dividers between messages from different users** adds a line when the sender changes in Modern and Classic chat. It defaults to off. Feather remembers your choice across tabs and restarts.

## Updates and release notes

**General → Automatically check for updates** checks GitHub at startup and every four hours while Feather stays open. **Check for Updates Now** remains available in the Settings footer during search and on every tab. The result appears in the footer.

The [update viewer](../../crates/feather-ui/src/updater/changelog.rs) shows each release since the running version, newest first. Click a screenshot to open the full image in your browser. If the tagged changelog is unavailable, the updater falls back to the GitHub release description.

After an upgrade, [What's new?](../../crates/feather-ui/src/updater/whats_new.rs) opens when the first character connects, even with automatic checks disabled. The text ships with Feather. Screenshots load from the Feather repository as they scroll into view, with alternative text on failure.

Feather records the version at successful login in `last_login_version` in the local data directory. All characters using that directory share this marker. On the first run without a marker, a matching in-app update receipt supplies the prior version. Otherwise Feather establishes a baseline silently, including for a first manual upgrade from a build that predates tracking.

To verify, sign in with a test data directory on an older build that records the marker, skip a release, then sign in on the newer build. Check that both new sections appear and the old one is absent. Reconnect or restart and verify the screen stays closed.

## Uploader

Under **Settings → Uploader**, choose an **Image uploader** and optionally a **Video uploader**. Videos default to **Same as images**. Each selected host shows its own settings. Choosing a separate video host keeps it selected when you change the image host. If it becomes unavailable, choose a replacement or reset it to **Same as images**. Feather does not retry on another host.

**Test Active** and **Test host** send a small generated WebP when WebP conversion is enabled for that host, or a PNG otherwise. The test checks image uploads only and the image may remain online. See [chat uploads](chat.md#upload-an-image-or-video) for one-time choices and history.

| Host | What to configure |
| --- | --- |
| Catbox (default) | Leave the userhash blank for anonymous uploads or enter your account hash. |
| Litterbox | Anonymous temporary uploads expire after 1, 12, 24 (default) or 72 hours. Feather omits the Catbox userhash. |
| ImgChest | Enter your bearer token. |
| [ImgBB](https://api.imgbb.com/) | Enter your API key. Choose no expiration (default) or a preset from 10 minutes to 180 days. |
| [Chevereto](https://v4-docs.chevereto.com/api/1/file-upload.html) | Enter your server’s full HTTPS upload URL, such as `https://example.org/api/1/upload`, and its API key. |
| [Freeimage.host](https://freeimage.host/api) | Enter the API key and choose a direct file or viewer link. |
| [Pixeldrain](https://pixeldrain.com/api) | Enter an API key to share a viewer link. |
| [TmpFiles](https://tmpfiles.org/api) | Pick a lifetime from one minute to two days. The default is one hour. The host accepts up to 100 MB. |
| [Zipline](https://zipline.diced.sh/docs/guides/upload-options) | Enter the HTTPS server base URL and token. Optionally set a password, hours until deletion and view limit. Link previews can consume views. |
| [Bunny.net](https://bunny.net/docs/storage/http) | Enter the storage zone name, primary region, storage zone password and public CDN base URL for that zone. Feather adds a unique prefix to avoid overwriting files. |
| [Nextcloud](https://docs.nextcloud.com/server/latest/developer_manual/client_apis/OCS/ocs-share-api.html) | Enter the HTTPS base URL, user ID and app password. Choose an existing folder or leave it blank for the root. Feather saves a uniquely named file and creates a read-only public share. An optional share password and expiration in days apply to the link. A failed share can leave the uploaded file in your account. |
| [ShareX](https://getsharex.com/docs/custom-uploader) | Import a trusted `.sxcu` file or paste its JSON. Importing selects it for images. Only import trusted configurations. |

Freeimage.host, ImgBB and Chevereto return direct file links by default. Each has a separate viewer page option. **Supports video (MP4 and WebM)** also applies per provider and defaults to on for Catbox, Litterbox, Pixeldrain, TmpFiles, Zipline, Bunny.net and Nextcloud. Check your host’s supported formats before enabling it elsewhere.

**Optimize images before upload** resizes still images above **Max dimension (px)** and defaults to **Prefer WebP for still images** (quality 90; 100 encodes lossless WebP with exact transparent RGB). Enable **Keep the original if WebP is larger** to keep smaller or equal-sized sources when no resize is needed. Uncheck **Allow WebP conversion for this host** under a selected host if that host rejects WebP; the fallback uses JPEG for opaque images and PNG for transparency. GIFs, APNGs and animated WebP files stay unchanged.

**Randomize file names before uploading** applies to all providers and defaults to off. It replaces the name sent to the host and used in ShareX templates, retaining the extension after optimization. The local file stays unchanged. This setting does not scrub embedded metadata. Local settings and native settings backups contain configured API keys and passwords in plain text. Keep both private. Share viewer passwords separately from the link.

[ShareX response handling](../../crates/feather-ui/src/uploader/response.rs) supports plain HTTP(S) links, `{response}`, `{header:Location}`, simple JSON paths such as `{json:files[0].url}`, and Rust-compatible regular expressions such as `{regex:href="([^"]+)"|1}`. Use a numbered or named group, or omit the group for the entire match. .NET lookaround and backreferences are unsupported. Feather uses `ErrorMessage` when the HTTP request fails with a server response or the expected link is missing.

Switch providers and reopen Settings to verify that each selection retains its options. Run `cargo test --workspace upload` to check request fields, response parsing, defaults and controls without contacting a host.

## Trace a missing edit

1. Inspect [open_settings and apply_settings_edits](../../crates/feather-ui/src/settings/edits.rs). Highlight words, highlighted users, disallowed tags and the custom log directory use text buffers. Closing Settings or navigating to Manage Data must commit those edits. Check the relaunch path too.
2. Use read-only references for reads. Mutable access marks preferences for comparison at autosave. Unchanged or reverted values skip the write. A failed write stays pending with a five-second retry delay. Explicit flush bypasses the delay.
3. Check whether the consumer reads preferences each frame or copies them at session initialization. For example, [draft loading](drafts.md) checks the stored saving preference when drafts reload.

## Adding a setting

Choose a backward-compatible default, test loading an older file without the field, connect the control and verify that the intended consumer changes. Reopen the dialog and restart with a temporary settings directory. For character-specific behavior, check a second tab. The preference tests cover reverted edits, nested changes and failed writes.
