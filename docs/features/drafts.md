# Persistent chat and ad drafts

[Developer index](../INDEX.md) · [Conversation lifecycle](conversations.md) · [Manage Data](backups.md) · [Draft JSON](../compatibility/data-formats.md#draft-json)

With draft saving enabled, unsent text belongs to a character, conversation and input mode. Chat and RP ad text can coexist in the same channel.

| Event | Expected result |
| --- | --- |
| Switch tabs, change conversations or toggle ad mode | Preserve each buffer independently |
| Close, disconnect or exit normally | Flush changes and preserve unsent text |
| Unexpected process exit | Recover the last completed autosave. Edits since that save may be lost |
| Erase or successfully send | Clear the affected draft |
| Failed send | Preserve or recover the unsent input |
| Disable saving | Leave existing files in place. Loading and saving are disabled for the session when drafts reload |

## Follow a write

[Session drafts](../../crates/fchat-core/src/session/drafts.rs) check for edits at one-second intervals during session ticks. [Outgoing handling](../../crates/fchat-core/src/session/outgoing.rs) flushes after submission. A queued send can finish after the user has started a new message. On failure, `recover_pending` restores text only if the original conversation is still open and the corresponding input is empty. Newer edits take priority.

[Draft storage](../../crates/fchat-storage/src/drafts.rs) uses the character's `drafts.txt` under the settings data directory, independently of the custom log directory. Updates preserve unrelated and unopened conversations. Horizon folder and ZIP imports fill missing drafts. Reloading after import preserves edits already present in open inputs.

## Synchronizing open chats

[LAN sync](syncing.md) compares chat and ad text independently. Both computers must enable draft saving. After a successful exchange, an open input follows a remote edit or deletion if it still matches the last local save. Unsaved typing and erasures take priority. When one device clears a draft while the other edits it, the edited text survives.

If both devices write different text in the same input, **Manage Data → Syncing** reports a conflict. Each computer keeps its own version, including across retries. To choose a version, clear the unwanted copy, allow it to autosave, then select **Sync now**. To keep parts of both, combine the text on one device before clearing the other.

## Regression checks

[Session tests](../../crates/fchat-core/src/session/tests/drafts.rs) cover restart without shutdown hooks, closing before the next save, a closed transport and a queued send followed by new text. Storage tests cover legacy names, malformed imports and independent updates. Use temporary data for process-exit tests.
