# Chat input, messages and scrolling

[Developer index](../INDEX.md) · [Character isolation](../architecture/state-management.md) · [Notification flow](notifications.md)

## Trace a message

1. [ChatView](../../crates/feather-ui/src/app/chat_view/mod.rs) borrows the active session and tab controls. The [composer](../../crates/feather-ui/src/app/chat_view/composer.rs) edits the current conversation's input. Channel chat and RP ads have separate buffers. Check the active mode before debugging a missing draft.
2. The byte counter uses the server's `chat_max`, `lfrp_max` or `priv_max`. Test non-ASCII text near the limit. A character can occupy multiple UTF-8 bytes. Enter-to-send depends on the preference and Shift state.
3. [ChatSession::send_input](../../crates/fchat-core/src/session/outgoing.rs) delegates to `submit_input` and flushes drafts. Inspect command handling, formatting and throttling here. A cleared input alone cannot confirm delivery. Check `process_pending_sends` and [draft recovery](../../crates/fchat-core/src/session/drafts.rs) if the connection drops while a send is queued.
4. [Incoming messages](../../crates/fchat-core/src/session/incoming/messages.rs) enter the appropriate [conversation](../../crates/fchat-core/src/conversation.rs). Start at `visible_messages()` if a channel message appears in Both but disappears in Chat or Ads. For unread indicators, follow the notification flow above.

## Status changes

The [status dialog](../../crates/feather-ui/src/status_modal.rs) and `/status` send a request. When the [presence handler](../../crates/fchat-core/src/session/incoming/presence.rs) receives a changed status or message for the current character, it updates the display and adds a Console line such as `You change status to Away: Back soon`. Clearing the message leaves only `You change status to Away`. Repeated confirmations of the same status and text stay silent.

## Trace a row

[Conversation UI](../../crates/feather-ui/src/app/chat_view/conversation.rs) selects the feed view. [FeedCache](../../crates/feather-ui/src/chat/feed/cache.rs) filters and groups visible messages and prepares [BBCode](bbcode.md). The [feed](../../crates/feather-ui/src/chat/feed/mod.rs) lays out groups using [Classic](../../crates/feather-ui/src/chat/feed/classic.rs) or [grouped](../../crates/feather-ui/src/chat/feed/group.rs) rendering. Compare both layouts before changing a shared text metric.

[Scroll anchoring](../../crates/feather-ui/src/chat/scroll_anchor.rs) keeps readers at the bottom when pinned. When reading history, it uses message identity and position to compensate for height changes above the viewport. A jump as an image loads can originate in the [reserved media dimensions](media.md#images-and-layout), row measurement or anchor correction.

## Regression checks

- In [feed integration tests](../../crates/feather-ui/src/chat/feed/integration_tests.rs), check sender alignment, action-name clicks and cold opening with pictures in both layouts.
- Scroll up, let an image above the viewport reload, then return to the bottom and receive a message. Check both the reading position and bottom pinning.
- Open the same recipient on two tabs. Type different drafts, switch tabs and reconnect. Verify the [draft persistence rules](drafts.md).
