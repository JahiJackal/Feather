# Conversation identity, navigation and closing

[Developer index](../INDEX.md) · [Chat](chat.md) · [Drafts](drafts.md)

## Identify the target

Each [session](../../crates/fchat-core/src/session/mod.rs) owns its console, private conversations and channel conversations. A conversation key identifies a destination within that session.

| Destination | Key | Watch for |
| --- | --- | --- |
| Console | `CONSOLE_KEY` (`_`) | Always available as a fallback |
| Direct message | Lowercase partner name | Keep display capitalization separately |
| Channel | [channel_conv_key](../../crates/fchat-protocol/src/lib.rs) applied to the channel ID | A private room's title can differ from its ID |

For delayed actions, keep the stable tab ID alongside the conversation key. Two characters can have a conversation with the same partner. See the [upload example](../architecture/event-flow.md#uploading-an-image).

## Follow a sidebar change

[Session conversation methods](../../crates/fchat-core/src/session/conversations.rs) handle selection, back and forward navigation, ordering and closing. Selecting a different conversation marks the old and new conversations read. Selecting the current one clears its unread state. Navigation history is capped at 50 entries.

The [private](../../crates/feather-ui/src/app/chat_view/private.rs) and [channel](../../crates/feather-ui/src/app/chat_view/channels.rs) lists have independent orders. Check saved order merging before changing drag behavior. A closed conversation can retain a saved position.

Closing flushes drafts first. Closing a PM clears outgoing typing when needed and moves the partner to the front of the character's recent list, deduplicated and capped at 50. Closing a channel also changes membership. The console cannot be closed.

## Check a change

Use [session tests](../../crates/fchat-core/src/session/tests.rs) for saved ordering, navigation and losing membership. Open the same PM from two characters, reorder it in one, close and reopen it through [Recent Conversations](../../crates/feather-ui/src/modals/recent.rs). Check both characters' drafts and unread state independently.
