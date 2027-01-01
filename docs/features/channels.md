# Channel browser and membership

[Developer index](../INDEX.md) · [Conversations](conversations.md) · [Notifications](notifications.md)

## Discovery

The [channel sidebar](../../crates/feather-ui/src/app/chat_view/channels.rs) resets the refresh deadline when opening the browser. The [browser](../../crates/feather-ui/src/modals/channels.rs) sends both `CHA` and `ORS` on opening and every 60 seconds while displayed. The deadline prevents repeated requests on ordinary repaints.

[Incoming channel handlers](../../crates/fchat-core/src/session/incoming/channels.rs) populate two session lists. Both sort by descending user count. Ties use lowercase official names or private room titles. The centered filter matches either ID or title, ignoring case. Filtering happens locally and leaves the session lists intact.

## Joining, leaving and creating

Checkboxes reflect membership from `channel_convs`. The browser records a requested change while iterating the borrowed list, then applies it after drawing. Joining sends `Jch` with the channel ID. Leaving routes through `close_conversation` with the normalized key. Confirm the server event and local membership before debugging a stale checkbox.

Creating a private room sends `Ccr`. Keep the creation controls reachable when the list grows. The membership list in the chat sidebar uses the character's saved order independently of browser popularity.

## Member list sorting

Open **Sort & Filter** in the Members panel to choose **Normal**, **Status** or **Gender**. Feather remembers an explicit choice for that channel and character across restarts, even when it matches the current default. **Reset** clears the status and gender filters and returns the channel to the [Appearance default](settings.md#find-a-setting). Search and filters remain temporary.

## Check a change

[Browser tests](../../crates/feather-ui/src/modals/channels/tests.rs) cover immediate refresh, the interval, centered filtering and footer visibility at two window heights. Also try a private room whose ID differs from its title. Search each value, join, close the browser, reopen and leave. Verify the selected conversation after leaving.
