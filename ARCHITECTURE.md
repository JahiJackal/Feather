# Feather Architecture

Feather is a native Rust F-Chat 2.0 desktop client built with `egui`/`eframe` and `tokio`.

## Workspace Crates

Dependencies flow strictly downward:

```text
feather-ui        (binary: `feather` — egui/eframe UI, rendering, media cache, modals)
   └── fchat-core      (WebSocket sessions, shared server state, conversations, commands, ad coordinator)
        ├── fchat-storage   (JSON settings, Horizon-compatible binary logs, v2 zip backups, credentials)
        ├── fchat-bbcode    (BBCode AST parser, sanitization, notification stripping)
        └── fchat-protocol  (F-Chat 2.0 WebSocket wire commands, F-List REST API, site session, types)
```

- **`crates/fchat-protocol`**: Wire codecs (`ServerCommand`, `ClientCommand`), F-List API client (`ApiClient`), `Character`/`Channel` types, Horizon portrait & name-color extractors, F-List site notification/note counter.
- **`crates/fchat-bbcode`**: Pure BBCode parser (`BBCodeParser::chat()` / `standard()`), unaccepted-tag hiding, safe truncation, notification text stripping.
- **`crates/fchat-storage`**: `GeneralSettings`, `CharacterSettings`, `SavedVisualiserCharacter`, Horizon-compatible binary log reader/writer (`logs.rs`), two-way Horizon v2 `.zip` backup import/export (`backup/`), direct Horizon migration (`backup/horizon/`), credential storage.
- **`crates/fchat-core`**:
  - `session/`: Per-character `ChatSession` split into focused modules — `mod.rs` (core state, connection lifecycle, character/ad helpers), `conversations.rs` (selection, history, ordering, close/read), `outgoing.rs` (slash commands, formatting, throttle queue), `tick.rs` (event drain, staggered joins, typing pause, auto-ads), `logging.rs` (PM status cards, console events, log persistence, notifications), `ws.rs` (WebSocket loop & event handling), `incoming/` (`mod.rs`, `presence.rs`, `channels.rs`, `messages.rs`), and `tests.rs`.
  - `shared_state.rs`: `SharedServerState` — cross-tab shared online `characters` table and bounded `user_ads` cache (deduplicated across channels, max 4 distinct ads/sender, 600 senders, 4h TTL).
  - `conversation.rs`: `Conversation` ring buffers (`MAX_RING_MESSAGES = 500`), highlight matching, unread tracking.
  - `ads.rs`: `ChannelAdRunner` and cross-tab `GlobalAdCoordinator` (7.5s minimum spacing).
- **`crates/feather-ui`**:
  - `windows_setup/` runs before `FeatherApp` initializes storage or checks for Horizon. The regular Windows release uses per-user Start menu shortcuts and an Installed apps entry. A separate setup preference remembers the custom data path and dismissal deadline. The Windows `portable` feature excludes setup, uses a sibling data directory and embeds FFmpeg via `build.rs`. The updater selects the matching edition.
  - `instance/` identifies release binaries by a fingerprint of the executable before creating a window. A second launch of an identical binary signals the original window via a per-user Unix socket or a Windows session event. Different builds can run together even with the same package version. Debug builds and builds with `dev-tools` skip both the check and the listener.
  - `app.rs` owns application state, startup, and the order of work in `eframe::App::update`.
  - `app/frame.rs` handles frame setup, session ticks, notifications, shortcuts, and end-of-frame maintenance. `app/tab_bar.rs` and `app/windows.rs` render the tab strip, current view, dialogs, and overlays.
  - `app/chat_view/` assembles the three chat columns. Each panel borrows the same session and tab state through `ChatView`. Sidebar edits apply after both conversation lists finish rendering.
  - `chat/` contains reusable chat widgets, the eicon picker, and the virtualized message feed in `chat/feed/`.
  - `fchat-protocol/src/api/eicons.rs` packs eicon names into one UTF-8 string with 32-bit byte offsets. Background sync shares the immutable index. Picker matches are 32-bit positions in that snapshot, so `app/events/sync.rs` clears each tab's search when replacing it. The disk cache remains line-oriented text.
  - `app/events/` routes actions and results to handlers grouped by feature, including sessions, profiles, friends, file selection, backups, synchronization, and the Visualiser.
  - `bbcode/render/` and `bbcode_select.rs` handle interactive rendering, measurement previews and BBCode-preserving selection.
  - `cache/evict.rs` & `media.rs`: Two-tier (RAM + disk) media/avatar/eicon/video cache with priority fetch queue (newest visible message first) and hybrid tiered idle-TTL + 180 MB byte-budget LRU eviction.
  - `media/decode.rs` allows two concurrent image decodes. GIF previews read at most 60 frames, with one frame of lookahead to distinguish still images. Cached eicon and avatar textures use maximum dimensions of 128 and 512 pixels respectively. Disk files retain their original resolution.
  - `media/external.rs` resolves links and caps automatic downloads at 25 MiB. Compressed originals count toward the RAM cache budget. `media/player/` runs one FFmpeg player for the lightbox or a visible inline video under 10 MiB. It uses a temporary seekable file, a bounded RGBA frame queue and a reusable texture. Closing the player releases its decoders, audio stream and file.
  - `visualiser/` contains the measurement visualiser. `state.rs` and `views.rs` manage comparison state. `comparison.rs` resolves the visible figures for the dialog, chat preview and BBCode export. `share.rs` handles snapshot compatibility, `embed.rs` caches resolved previews, and `capture.rs` coordinates screenshot requests. `visualize_modal.rs` hosts the dialog.
  - `hover_card.rs`: Click-through character hover preview card.
  - `modals.rs` routes the active dialog and handles Escape. `modals/` groups dialog implementations, shared frames and controls (`surface.rs`), and session confirmations (`confirmation.rs`).
  - `backup_modal/` shares the Horizon import flow between first launch and Manage Data. `app/events/horizon.rs` runs folder inspection and copying on background workers. A per-data-directory `.first-launch` marker prevents repeat prompts, including after a skip. The importer streams new binary logs and merges overlapping histories one conversation at a time. Horizon credentials stay with Horizon.
  - `settings/fpm_tab.rs` hosts a four-step Profile Metadata editor with a progress bar across the top. The editor and its gallery picker share a per-character draft in `CharacterDialogs`. Gallery thumbnails use the media cache. The generated tag contains full image URLs. Copying the tag can also open F-List in a browser, where the user saves the edit.
  - `profile/viewer/` renders the profile sidebar, tabs and overlays. It shares the modal surface and handles backdrop clicks while nested overlays are open.
  - Other screens include `settings_modal.rs`, `search_modal.rs`, `status_modal.rs`, `backup_modal.rs`, `log_viewer_modal.rs`, `guestbook_tab.rs`, `friend_modal.rs`, `char_select.rs`.
  - `audio.rs`, `spellcheck.rs`, `updater.rs`, `uploader.rs`, `theme.rs`, `fonts.rs`.

## Shared vs. Per-Character State

When multiple character tabs are open (up to 3):
- **Shared once on `FeatherApp`**:
  - `shared_servers: HashMap<String, SharedServerState>` (keyed by server host): online `characters` map and `user_ads` cache. Only marks characters offline when the *last* connected tab on that host disconnects.
  - `images: ImageCache` (decoded GPU textures + disk cache metadata).
  - `profiles`, `memos`, `mappings`, `eicon_index`, `ad_coordinator`, `general` settings.
  - `profile/cache.rs` tracks the 100 most recently used full profiles. A sweep every minute expires entries idle for 30 minutes. `app/frame.rs` protects logged-in characters, selected DM partners, visible or parked profile viewers and active profile comparisons. Evicted profiles load again on demand.
  - `media/appearance.rs` retains custom portrait URLs and name colors independently. Only a successful profile fetch changes these values. Background writers lock `appearance.lock`, merge the fetched characters into the latest JSON maps and atomically replace each changed file. Running instances read the maps at startup.
  - Offline characters keep their names, gender, overrides and relationship flags for chat history. Sign-out releases status text. Disconnecting a tab clears shared presence only after the last tab on that server disconnects.
- **Per-character UI in `app/tabs.rs` and `modals/state.rs`**:
  - `session/drafts.rs` checks chat and ad inputs once a second and flushes changes on send, erase, chat close, disconnect and session drop. `fchat-storage/src/drafts.rs` updates only changed conversations in the character’s local `drafts.txt` under the settings root, independent of log paths. Horizon folder and ZIP imports fill missing drafts. Opening a conversation copies text into empty inputs without consuming or sending it.
  - Each tab owns its chat controls, sidebar filters, spoiler and embed visibility, and conversation upload queue. The active tab's dialogs live in `ModalStates.character`. Switching tabs parks those dialogs on the outgoing tab and restores the incoming tab's drafts. Settings, backup jobs and update checks stay shared.
  - Use the stable tab ID for widget state, tray actions and asynchronous dialog results. Reordering preserves this ID and logout replaces it. The feed cache keeps only the active view.
- **Per-character on `ChatSession`**:
  - `own_character`, `channels` (joined rooms & members), `channel_convs`, `private_convs`, `console`.
  - `character_friend_list` & `character_friends_set` (O(1) `sess.is_character_friend(name)`), `friend_sources` (for `"★ Friend of <characters>"`), `ignore_list`, `char_settings`, `pending_notifications`.

## UI & Event Loop Flow

1. Views emit `ModalAction` values. `modals/actions.rs` converts BBCode interactions into these actions. `app/events/actions.rs` dispatches them in order.
2. Use `spawn_result` for async work, `spawn_optional` when cancellation can produce no result, and `spawn_blocking_result` for blocking operations. `ResultSender` queues each result and requests an egui repaint. Multi-step tasks such as updater progress can send several results directly.
3. `app/events/results.rs` drains the queue during `tick_sessions`. Capture the initiating tab ID before launching character-specific work and look it up again on completion. A closed tab must never redirect a result to another character.
4. Per-tab WebSocket events still go through `ChatSession::tick`. The frame loop dispatches notifications, updates the window title, and renders the active character.

## Tracking down BBCode rendering differences

Start with the smallest failing example and the parser mode used by the view. Chat and profiles accept different tags. Check the parsed nodes in `fchat-bbcode` before changing layout.

- `bbcode/inline_layout.rs` applies inline styles and splits explicit newlines. Hover cards and dropdown titles also use this step.
- `bbcode/render/document.rs` prepares logical lines, inherited block styles, icon heights and source-order IDs for dropdowns and spoilers. Hidden descendants keep their IDs. Chat can cache this structure across frames.
- `bbcode/render/mod.rs` draws every level with the same line loop. It applies the current width, theme and action-message styling at draw time. `rows.rs` measures mixed text and icon rows. `blocks.rs` draws containers and dropdown headers. `widgets.rs` and `eicons.rs` handle individual interactive elements.
- For style or line breaks, assert against `PreparedText` in `bbcode/render/tests.rs`. For clipping, alignment or interaction, use the headless egui harness there to check painted shapes or selection rectangles at the affected width.

## Key Invariants & Gotchas

- **Modal layout convention (`modals/surface.rs`)**: Standard modals (`show_centered_modal`) center their title horizontally in the top header bar alongside the `✕` close button. Modals with **2 sections** use `show_centered_modal_tabs` to place a centered segmented tab bar directly in the top header bar (Ads, EIcon Picker, Channel Browser, Recent Conversations). Modals with **3 or more sections** use a left-sidebar navigation layout (Settings, Backup Center).
- **General preferences (`settings/preferences.rs`)**: `Preferences` tracks mutable access. Pass read-only views a `&GeneralSettings` so normal repaints skip change detection. The end-of-frame autosave compares potentially edited settings with the last successful save and writes JSON only for real changes. Quit and restart flush pending edits.
- **Click-through hover cards (`hover_card.rs`)**: `egui::Area::interactable(false)` and `Ui::new(Order::Tooltip)` still register `WidgetRect`s that can swallow clicks or cause hover-blinking. Keep hover cards painted purely via `ctx.layer_painter(LayerId::new(Order::Tooltip, ...))`.
- **Inline BBCode layout (`bbcode/inline_layout.rs`)**: Consecutive inline styled runs (`[b]`, `[i]`, `[color]`, etc.) must be batched into a single `LayoutJob` so closing tags never cause spurious line breaks while preserving drag-select BBCode reconstruction.
- **Visualiser media**. Saved character textures load on demand and are released when the visualiser and its settings close. Inline comparisons use the shared media cache only when the conversation allows embeds. Share resolved visible measurements and active images only. Keep the saved character library local. The 3D model in `visualiser/model.rs` projects `assets/visualiser/johnson.obj` orthographically. Length spans the top 75% of the original OBJ. Both views clip the bottom 25% before computing layout bounds and outlines. Girth uses the cross-section at Z = 0. The `pack_visualiser` example packs the normal map and three mask alphas into `material.png`. Cache both depth-tested views while the visualiser or its settings are open. Profile extraction already converts circumference to diameter. The dialog prefers each phallic figure’s active linked image, falling back to 3D when absent. Selecting a linked figure allows a local 3D override. Model-backed figures omit their image URLs from shared BBCode. Profile skin tones use the first recognized word in the skin color infotag. Share only the resolved RGB palette for visible models in the optional `rgb` field on each figure. Inline previews use smaller cached projections of the same models. Older shares without colors use defaults.
- **Linux saved passwords (`fchat-storage/src/settings.rs`)**: `keyring` with `linux-native` uses volatile kernel `keyutils` cleared on reboot; Linux credentials always persist to an owner-only (`0600`) `.cred_<account>` file in `data_dir`.
- **Horizon compatibility**: Keep binary chat log format, v2 `.zip` backups, and legacy `fchat-rs`/`horizon-rs` data-directory fallbacks 100% compatible.
