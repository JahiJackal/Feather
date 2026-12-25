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
- **`crates/fchat-storage`**: `GeneralSettings`, `CharacterSettings`, `CustomVisualiserPreset`, Horizon-compatible binary log reader/writer (`logs.rs`), two-way Horizon v2 `.zip` backup import/export (`backup.rs`), credential storage.
- **`crates/fchat-core`**:
  - `session.rs`: Per-character `ChatSession` (WebSocket task, conversations, per-character friends/ignores, log persistence, notifications).
  - `shared_state.rs`: `SharedServerState` — cross-tab shared online `characters` table and bounded `user_ads` cache (deduplicated across channels, max 4 distinct ads/sender, 600 senders, 4h TTL).
  - `conversation.rs`: `Conversation` ring buffers (`MAX_RING_MESSAGES = 500`), highlight matching, unread tracking.
  - `ads.rs`: `ChannelAdRunner` and cross-tab `GlobalAdCoordinator` (7.5s minimum spacing).
- **`crates/feather-ui`**:
  - `app.rs` owns application state, startup, and the order of work in `eframe::App::update`.
  - `app/frame.rs` handles frame setup, session ticks, notifications, shortcuts, and end-of-frame maintenance. `app/tab_bar.rs` and `app/windows.rs` render the tab strip, current view, dialogs, and overlays.
  - `app/chat_view/` assembles the three chat columns. Each panel borrows the same session and tab state through `ChatView`. Sidebar edits apply after both conversation lists finish rendering.
  - `chat/` contains reusable chat widgets, the eicon picker, and the virtualized message feed in `chat/feed/`.
  - `app/events/` routes actions and results to handlers grouped by feature, including sessions, profiles, friends, file selection, backups, synchronization, and the Visualiser.
  - `bbcode/` & `bbcode_render.rs` & `bbcode_select.rs`: Inline `LayoutJob` batching, drag-selection with exact BBCode + eicon reconstruction, measurement hover conversions.
  - `cache/evict.rs` & `media.rs`: Two-tier (RAM + disk) media/avatar/eicon/video cache with priority fetch queue (newest visible message first) and hybrid tiered idle-TTL + 180 MB byte-budget LRU eviction.
  - `media/external.rs` resolves links and caps automatic downloads at 25 MiB. Compressed originals count toward the RAM cache budget. `media/player/` runs one FFmpeg player for the lightbox or a visible inline video under 10 MiB. It uses a temporary seekable file, a bounded RGBA frame queue and a reusable texture. Closing the player releases its decoders, audio stream and file.
  - `visualiser/`: Measurement visualiser (`stage.rs`, `sidebar.rs`, `preset_cache.rs`) plus `visualize_modal.rs`, `visualize_presets.rs`, `svg_silhouettes.rs`, `unit_convert.rs`.
  - `hover_card.rs`: Click-through character hover preview card.
  - `modals.rs` routes the active dialog and handles Escape. `modals/` groups dialog implementations, shared frames and controls (`surface.rs`), and session confirmations (`confirmation.rs`).
  - `profile/viewer/` renders the profile sidebar, tabs and overlays. It shares the modal surface and handles backdrop clicks while nested overlays are open.
  - Other screens include `settings_modal.rs`, `search_modal.rs`, `status_modal.rs`, `backup_modal.rs`, `log_viewer_modal.rs`, `guestbook_tab.rs`, `friend_modal.rs`, `char_select.rs`.
  - `audio.rs`, `spellcheck.rs`, `updater.rs`, `uploader.rs`, `theme.rs`, `fonts.rs`.

## Shared vs. Per-Character State

When multiple character tabs are open (up to 3):
- **Shared once on `FeatherApp`**:
  - `shared_servers: HashMap<String, SharedServerState>` (keyed by server host): online `characters` map and `user_ads` cache. Only marks characters offline when the *last* connected tab on that host disconnects.
  - `images: ImageCache` (decoded GPU textures + disk cache metadata).
  - `profiles`, `memos`, `mappings`, `eicon_index`, `ad_coordinator`, `general` settings.
- **Per-character UI in `app/tabs.rs` and `modals/state.rs`**:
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

## Key Invariants & Gotchas

- **General preferences (`settings/preferences.rs`)**: `Preferences` tracks mutable access. Pass read-only views a `&GeneralSettings` so normal repaints skip change detection. The end-of-frame autosave compares potentially edited settings with the last successful save and writes JSON only for real changes. Quit and restart flush pending edits.
- **Click-through hover cards (`hover_card.rs`)**: `egui::Area::interactable(false)` and `Ui::new(Order::Tooltip)` still register `WidgetRect`s that can swallow clicks or cause hover-blinking. Keep hover cards painted purely via `ctx.layer_painter(LayerId::new(Order::Tooltip, ...))`.
- **Inline BBCode layout (`bbcode/inline_layout.rs`)**: Consecutive inline styled runs (`[b]`, `[i]`, `[color]`, etc.) must be batched into a single `LayoutJob` so closing tags never cause spurious line breaks while preserving drag-select BBCode reconstruction.
- **On-demand Visualiser presets (`visualiser/preset_cache.rs`)**: Custom preset textures load lazily only while the Visualiser modal or **Settings → Visualiser** tab is open, and are purged immediately on close so presets use 0 RAM/VRAM while chatting.
- **Linux saved passwords (`fchat-storage/src/settings.rs`)**: `keyring` with `linux-native` uses volatile kernel `keyutils` cleared on reboot; Linux credentials always persist to an owner-only (`0600`) `.cred_<account>` file in `data_dir`.
- **Horizon compatibility**: Keep binary chat log format, v2 `.zip` backups, and legacy `fchat-rs`/`horizon-rs` data-directory fallbacks 100% compatible.
