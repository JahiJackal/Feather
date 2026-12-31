# State ownership and character isolation

[Developer index](../INDEX.md) · [Event flow](event-flow.md)

Start by asking which values two characters on the same server should see in common. Then decide what should survive a tab switch, a disconnect and a restart.

| Lifetime | Owner | Examples |
| --- | --- | --- |
| Application | [FeatherApp](../../crates/feather-ui/src/app.rs) | General preferences, media and profile caches, mappings, eicon index, backup jobs, update checks and ad coordinator |
| Server host | [SharedServerState](../../crates/fchat-core/src/shared_state.rs) in `shared_servers` | Character table, online presence and recent user ads |
| Character session | [ChatSession](../../crates/fchat-core/src/session/mod.rs) | Own identity, account characters from the connection ticket, account friends and bookmarks, joined rooms and members, PMs, console, character friends, ignores, pending notifications and character settings |
| Tab | [AppTab and ChatUi](../../crates/feather-ui/src/app/tabs.rs) | Login, character selection or connected session, chat controls, filters, spoiler visibility and upload queue |
| Character dialogs | [CharacterDialogs](../../crates/feather-ui/src/modals/state.rs) | Profile viewer, metadata draft, gallery picker and other character-specific dialogs |
| Conversation | [Conversation](../../crates/fchat-core/src/conversation.rs) | Chat and ad inputs, messages, typing state, unread counts and read position |

## Switching characters

Feather supports up to five tabs, matching F-Chat's five simultaneous character connections. The active index is a position. The stable tab ID identifies the owner of widget state, tray actions and asynchronous work. Reordering preserves the ID. Logout replaces it.

1. `select_tab` resets transient focus, selection, drag state and the feed cache when the active tab changes.
2. `AppTab::activate` parks the outgoing character's dialogs on its tab and moves the incoming dialogs into `ModalStates.character`. Switching back restores the same draft and viewer.
3. A delayed operation can finish while its tab is parked. Resolve the captured ID through `AppTab::dialogs_for` or use `upload_target` for an upload. Drop a result whose owner has gone away. See the [file picker example](event-flow.md#uploading-an-image).

For a regression test, open the same PM partner on two tabs, start an operation in A, switch to B and reorder. Check A receives the result. Repeat after closing A and check B receives nothing. See [tab tests](../../crates/feather-ui/src/app/tabs/tests.rs).

## Sharing server data

- Use `SharedServerState` accessors for presence. Keep lock guards short and release them before blocking work. Only the last connected character leaving a host clears shared online presence. Offline records retain identity, gender, overrides and relationship flags used in history. Sign-out releases status text.
- Check character-specific friend membership with `is_character_friend`. Use `friend_sources` for the names of characters whose friend lists include the person.
- [ChannelAdRunner](../../crates/fchat-core/src/ads.rs) runs automated ads per channel while [session/ads.rs](../../crates/fchat-core/src/session/ads.rs) tracks multiple concurrent campaigns, enforces channel exclusivity across running campaigns, and manages saved campaign presets in `character_settings.json`. [GlobalAdCoordinator](../../crates/fchat-core/src/lib.rs) coordinates posting across tabs with a minimum interval of 7.5 seconds.

## Persistence boundaries

- [General preferences](../../crates/feather-ui/src/settings/preferences.rs) track mutable access. Pass `&GeneralSettings` for reads. End-of-frame autosave compares edited preferences to the last successful save. Color dragging defers the write until release. Quit and restart flush edits.
- The [theme library](../features/themes.md) is shared across characters. Editing a built-in preset creates a copy.
- The [profile metadata wizard](../features/profile-metadata.md) and its gallery picker share a per-character draft.
- [Chat and ad drafts](../features/drafts.md) belong to a character and conversation. Closing or disconnecting preserves unsent text. Sending or erasing clears the affected buffer.
