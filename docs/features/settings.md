# Settings and persistence

[Developer index](../INDEX.md) · [Themes](themes.md) · [State ownership](../architecture/state-management.md)

## Choose the owner

| Scope | Where the value belongs |
| --- | --- |
| All tabs | `GeneralSettings` in [storage](../../crates/fchat-storage/src/settings.rs), accessed through [Preferences](../../crates/feather-ui/src/settings/preferences.rs) |
| One character | The session's `char_settings` and character settings save path |
| One conversation | Character settings keyed by [conversation identity](conversations.md) |
| Incomplete editor input | Dialog or editor state until the user commits the edit |

The [settings modal](../../crates/feather-ui/src/settings_modal.rs) selects a section and dispatches to its renderer. Keep section identifiers aligned with the dispatch branches and the [settings search catalog](../../crates/feather-ui/src/settings/search/catalog.rs) when changing the sidebar or adding settings. Check Windows-only installation controls with both portable and regular builds.

**Check for Updates Now** is in the bottom-right corner of Settings, including during search. The result appears in the footer. **Appearance** still controls automatic checks at startup.

## Uploader

Under **Active Uploader**, **Supports video (MP4 and WebM)** applies to the selected provider. Catbox defaults to enabled. ImgChest and each custom ShareX uploader default to disabled. [Uploader settings](../../crates/fchat-storage/src/settings/uploader.rs) store overrides by provider key in `image_uploader.video_support`. Switch providers and reopen Settings to verify that each selection retains its own value.

## Trace a missing edit

1. Inspect [open_settings and apply_settings_edits](../../crates/feather-ui/src/settings/edits.rs). Highlight words, highlighted users, disallowed tags and the custom log directory use text buffers. Closing Settings or navigating to Manage Data must commit those edits. Check the relaunch path too.
2. Use read-only references for reads. Mutable access marks preferences for comparison at autosave. Unchanged or reverted values skip the write. A failed write stays pending with a five-second retry delay. Explicit flush bypasses the delay.
3. Check whether the consumer reads preferences each frame or copies them at session initialization. For example, [draft loading](drafts.md) checks the stored saving preference when drafts reload.

## Adding a setting

Choose a backward-compatible default, test loading an older file without the field, connect the control and verify that the intended consumer changes. Reopen the dialog and restart with a temporary settings directory. For character-specific behavior, check a second tab. The preference tests cover reverted edits, nested changes and failed writes.
