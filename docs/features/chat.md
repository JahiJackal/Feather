# Chat input, messages and scrolling

[Developer index](../INDEX.md) · [Character isolation](../architecture/state-management.md) · [Notification flow](notifications.md) · [Shared Visualization in DMs](shared-visualiser.md)

## Missing channels at sign-in

Feather joins pinned and grouped channels one at a time because F-Chat error #26 omits the channel ID. When the server cannot locate the pending channel, Feather shows the warning and removes that channel from the character’s saved pins and groups. Other errors leave those settings intact. The [channel tests](../../crates/fchat-core/src/session/tests/channel_lists.rs) check saved settings and the next queued join.

## Composer controls

In AD mode, a yellow warning beside the byte counter shows the eicon count when it exceeds five. Repeated eicons count individually. The warning disappears at five or fewer and never blocks sending.

Open **Aa** and click the eye on the right of the toolbar to switch [BBCode input views](bbcode.md#input-views). The selected view keeps the original draft and keyboard shortcuts. **Settings → Chat & BBCode → Show Send button in chat composer** (`show_send_button`, hidden by default) adds a clickable **Send** button that stays available when the toolbar is collapsed and returns focus to the editor after use. Empty and whitespace-only drafts disable it.

| Press Enter to send | Send | Insert a newline |
| --- | --- | --- |
| On | Enter, Ctrl+Enter or **Send** (when enabled) | Shift+Enter |
| Off | Shift+Enter, Ctrl+Enter or **Send** (when enabled) | Enter |

Cmd+Enter also submits on macOS. The [composer tests](../../crates/feather-ui/src/app/chat_view/composer/tests.rs) cover both settings, the optional **Send** button and switching views.

## Trace a message

1. [ChatView](../../crates/feather-ui/src/app/chat_view/mod.rs) borrows the active session and tab controls. The [composer](../../crates/feather-ui/src/app/chat_view/composer.rs) edits the current conversation's input. Channel chat and RP ads have separate buffers. Check the active mode before debugging a missing draft.
2. The byte counter uses the server's `chat_max`, `lfrp_max` or `priv_max`. Test non-ASCII text near the limit. A character can occupy multiple UTF-8 bytes.
3. [ChatSession::send_input](../../crates/fchat-core/src/session/outgoing.rs) delegates to `submit_input` and flushes drafts. Inspect command handling, formatting and throttling here. A cleared input alone cannot confirm delivery. Check `process_pending_sends` and [draft recovery](../../crates/fchat-core/src/session/drafts.rs) if the connection drops while a send is queued.
4. [Incoming messages](../../crates/fchat-core/src/session/incoming/messages.rs) enter the appropriate [conversation](../../crates/fchat-core/src/conversation.rs). Start at `visible_messages()` if a channel message appears in Both but disappears in Chat or Ads. For unread indicators, follow the notification flow above.

## Upload an image or video

Drop an image, MP4 or WebM into a conversation or select it with the upload button. Feather reads the file in the background. Videos skip image optimization. With BBCode wrapping enabled, the draft link reads “Image” or “Video”. Check that a video dropped with [video support](settings.md#uploader) disabled shows a dismissible warning and leaves the draft unchanged.

Right-click the upload button on the **Aa** toolbar to open the [upload menu](../../crates/feather-ui/src/app/chat_view/upload_menu.rs). **Upload once with** selects a host for the next file picker only. Canceling it leaves your defaults unchanged. To check routing, choose a separate video host in Settings, drop an image and a video, and verify that each progress card names the intended host.

**Upload history** holds the last 50 successful chat uploads across conversations in the current character tab. Test uploads and Visualiser captures are excluded. Logging out, closing the tab or quitting clears this list. **Copy link** copies the public URL. **Forget** and **Clear local history** leave hosted files, drafts and messages alone. **Delete on host…** appears when the host supplies a separate HTTPS deletion link, including ShareX `DeletionURL`. Confirm to open it in your browser. The host may delete the file immediately. Feather cannot verify deletion.

### Paste an image

With image uploads enabled, copy a screenshot, focus a private or channel chat input and press Ctrl+V (Cmd+V on macOS) or right-click and choose Paste. Check that [the uploader](../../crates/feather-ui/src/app/chat_view/uploads.rs) sends one image to the configured host and inserts its link in the draft, just like a dropped picture. The message stays unsent. Console and modal dialogs do not accept image uploads.

Text takes priority when the clipboard offers both text and an image. Test a plain sentence and a URL to check that neither starts an upload. egui-winit consumes the paste key press, so Feather checks the V release while the shortcut modifier is held and remembers text pastes across frames.

## Status changes

The [status dialog](../../crates/feather-ui/src/status_modal.rs) and `/status` send a request. When the [presence handler](../../crates/fchat-core/src/session/incoming/presence.rs) receives a changed status or message for the current character, it updates the display and adds a Console line such as `You change status to Away: Back soon`. Clearing the message leaves only `You change status to Away`. Repeated confirmations of the same status and text stay silent.

## Trace a row

[Conversation UI](../../crates/feather-ui/src/app/chat_view/conversation.rs) selects the feed view. [FeedCache](../../crates/feather-ui/src/chat/feed/cache.rs) filters and groups visible messages and prepares [BBCode](bbcode.md). The [feed](../../crates/feather-ui/src/chat/feed/mod.rs) lays out groups using [Classic](../../crates/feather-ui/src/chat/feed/classic.rs) or [grouped](../../crates/feather-ui/src/chat/feed/group.rs) rendering. Compare both layouts before changing a shared text metric.

[Scroll anchoring](../../crates/feather-ui/src/chat/scroll_anchor.rs) keeps readers at the bottom when pinned. When reading history, it uses message identity and position to compensate for height changes above the viewport. A jump as an image loads can originate in the [reserved media dimensions](media.md#images-and-layout), row measurement or anchor correction.

## Scroll through saved history

PMs and channels open with the latest 100 local log records. Scroll within 160 points of the top to load another 100 records. Short views keep loading until they can scroll or reach the beginning. Inline Find searches loaded messages and pauses paging while the query has text. Console messages and unsaved events have no scrollback beyond the live buffer.

[Session history](../../crates/fchat-core/src/session/history.rs) tracks a separate [binary log cursor](../../crates/fchat-storage/src/logs/backlog.rs) for Chat, Ads and Both. Appending live messages leaves earlier byte offsets intact. The feed starts a new sender group at each page boundary so the old first group remains a stable scroll anchor.

## Browse logs

Opening **Logs** from the tab bar prefers the previous selection, then the active character and then the first available history. The chat header opens that specific conversation even when empty. The character switcher appears whenever another character has logs.

The [Log Viewer](../../crates/feather-ui/src/log_viewer/mod.rs) searches the selected history and starts at the newest 200 matches. Copy includes all matches. Loading older messages preserves the current reading position. [Row measurements](../../crates/feather-ui/src/log_viewer/layout.rs) let the viewer skip offscreen BBCode and avatar work even after **Load all**. [Viewer tests](../../crates/feather-ui/src/log_viewer/tests.rs) exercise this with a long history.

## Regression checks

- Scroll past 500 messages, receive a live message and return to the bottom. Scroll back again and check for gaps or duplicates. Repeat with a channel where an entire page contains only ads.

- In [feed integration tests](../../crates/feather-ui/src/chat/feed/integration_tests.rs), check sender alignment, action-name clicks and cold opening with pictures in both layouts.
- Scroll up, let an image above the viewport reload, then return to the bottom and receive a message. Check both the reading position and bottom pinning.
- Open the same recipient on two tabs. Type different drafts, switch tabs and reconnect. Verify the [draft persistence rules](drafts.md).
