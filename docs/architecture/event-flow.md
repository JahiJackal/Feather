# Frame, session and background events

[Developer index](../INDEX.md) · [State ownership](state-management.md)

## One UI update

[FeatherApp::update](../../crates/feather-ui/src/app.rs) defines the order. [frame.rs](../../crates/feather-ui/src/app/frame.rs) runs maintenance and [windows.rs](../../crates/feather-ui/src/app/windows.rs) renders the active view and dialogs.

1. `prepare_frame` handles frame setup and applies theme or font changes.
2. `tick_sessions` polls media and background results, sweeps profiles, checks uploads and periodic sync, then ticks every connected session. Only the active tab in a focused window receives the focused flag. The app dispatches pending notifications and updates the window title.
3. `render_tab_bar` runs before `render_active_tab`. In [ChatView](../../crates/feather-ui/src/app/chat_view/), the three columns borrow the same tab and session. Sidebar edits apply after both conversation lists render.
4. `render_dialogs` combines view and dialog actions and calls `execute_modal_actions`. Overlays render next. The lightbox can dispatch additional actions.
5. `finish_frame` handles maintenance and preferences. Media dispatch and off-screen playback cleanup wait for a settled layout pass. See [performance](performance.md).

## From a click to a background result

[Modal actions](../../crates/feather-ui/src/modals/actions.rs) include actions produced by BBCode interactions. The [dispatcher](../../crates/feather-ui/src/app/events/actions.rs) processes them in order and routes work to feature handlers.

Choose a helper from [app/events/mod.rs](../../crates/feather-ui/src/app/events/mod.rs).

| Work | Helper |
| --- | --- |
| Async request with a result | `spawn_result` |
| Async request where cancellation can yield nothing | `spawn_optional` |
| Blocking operation such as filesystem work | `spawn_blocking_result` |
| Multiple updates such as progress | Send each update via `ResultSender` |

`ResultSender::send` queues a `BgResult` and requests a repaint. [poll_background](../../crates/feather-ui/src/app/events/results.rs) drains the queue on the UI thread. Independent workers can finish in any order. Carry enough identity to validate the destination when a result arrives.

### Uploading an image

In [files.rs](../../crates/feather-ui/src/app/events/files.rs), `pick_image_to_upload` captures the initiating tab ID, conversation key and an uploader settings snapshot. A one-time host overrides both media defaults in this snapshot. When the picker returns, `upload_picked` checks both through `AppTab::upload_target`. Selected and dropped files use the same [preparation step](../../crates/feather-ui/src/uploader/file.rs), which checks video support before reading a path in the background. The owning tab polls its uploader and inserts the public link. Its [in-memory history](../../crates/feather-ui/src/uploader/history.rs) retains up to 50 successful chat uploads with optional deletion links. Deletion links never enter drafts automatically. A different tab can have an identical conversation key.

## From a WebSocket message to a tab highlight

1. [WebSocket transport](../../crates/fchat-core/src/session/ws.rs) feeds session events. [ChatSession::tick](../../crates/fchat-core/src/session/tick.rs) checks drafts and focused read state, drains incoming events and services timers for joins, typing and ads.
2. [Message handling](../../crates/fchat-core/src/session/incoming/messages.rs) checks ignores, focus, highlights and notification preferences. [Conversation](../../crates/fchat-core/src/conversation.rs) tracks unread activity and counts. Reading clears the counts.
3. [Session totals](../../crates/fchat-core/src/session/conversations.rs) serve different UI surfaces. The [top tabs](../../crates/feather-ui/src/app/tab_bar.rs) use `character_tab_alerts` for eligible direct messages and channel highlights. Ordinary channel traffic, console events and “always notify” alone do not light up a tab. The window title uses the broader unread and notification totals.

For a discrepancy, use the [notification matrix](../features/notifications.md) to test message classification, counters and individual UI surfaces.
