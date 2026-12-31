# Unread activity and alerts

[Developer index](../INDEX.md) · [Session event flow](../architecture/event-flow.md#from-a-websocket-message-to-a-tab-highlight)

## Identify the affected indicator

[Incoming messages](../../crates/fchat-core/src/session/incoming/messages.rs) classify activity before [conversation state](../../crates/fchat-core/src/conversation.rs) records it. The table assumes an unfocused destination, an unmuted conversation and enabled notifications.

| Incoming activity | Conversation | Inactive character tab |
| --- | --- | --- |
| Ordinary channel chat outside Ads-only view | Unread | No alert |
| Channel message with “always notify” alone | Counted notification | No alert |
| Channel mention or configured highlight | Counted notification | Alert |
| Direct message | Counted notification | Alert |
| Console notification | Can increment console count | No alert |

[Session totals](../../crates/fchat-core/src/session/conversations.rs) expose separate values. [Top tabs](../../crates/feather-ui/src/app/tab_bar.rs) use `character_tab_alerts`. The [window title](../../crates/feather-ui/src/app/frame.rs) uses broader totals, including the console, and can show a dot for ordinary unread activity. Reading clears both counters.

The numeric tab count is part of the tab label, so **Picture Only** tabs keep the alert highlight and outline without the number. See [Appearance settings](settings.md).

## Trace a missing or extra alert

1. Check ignored senders, mute and conversation notification overrides. A disabled notification can still leave ordinary unread activity. Ads-only mode suppresses the ordinary channel chat marker.
2. Check the character-name toggle, configured words and highlighted senders. Conversation settings can disable inherited defaults. Word matching is case-insensitive and treats Unicode letters, numbers and underscores as word characters.
3. For sound or desktop behavior, inspect [push_notification](../../crates/fchat-core/src/session/logging.rs). Do Not Disturb suppresses queued notifications. The general `always_notify` preference permits delivery while focused. This is separate from a channel's “always notify” rule.
4. [Audio and desktop dispatch](../../crates/feather-ui/src/audio.rs) check their own switches. For color alone, inspect [sidebar styling](../../crates/feather-ui/src/sidebar_list.rs) and the [theme](themes.md).

Test with two tabs and a focused window. Send one ordinary channel message, one highlight and one DM. Read each destination separately. Repeat with channel notifications forced on, then disabled, and compare the title, sidebar and top tab.
