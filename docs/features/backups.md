# Manage Data, Horizon migration and backups

[Developer index](../INDEX.md) · [Drafts](drafts.md) · [Archive layout](../compatibility/data-formats.md#backup-zip) · [Horizon round trips](../compatibility/horizon.md#verify-a-round-trip) · [Syncing](syncing.md)

## Pick the correct import path

| Source | Entry points | Scope |
| --- | --- | --- |
| Horizon data folder | [Welcome and folder UI](../../crates/feather-ui/src/backup_modal/horizon.rs), [workers](../../crates/feather-ui/src/app/events/horizon.rs), [discovery](../../crates/fchat-storage/src/backup/horizon.rs) | Copies supported data for all characters in the chosen source and merges chat histories |
| Horizon-compatible ZIP | [Restore UI](../../crates/feather-ui/src/backup_modal/restore.rs), [backup actions](../../crates/feather-ui/src/app/events/backup.rs), [archive import](../../crates/fchat-storage/src/backup/import.rs) | Inspects the archive, then applies selected characters, categories and log options |

First launch uses a marker in the Feather data directory. The welcome prompt requires detected data, an idle login screen and no other active modal. Skipping copies nothing. Reopen Manage Data to retry or select a custom source. Horizon credentials stay in Horizon.

## Protect existing data

- Check connected characters across every tab. Folder import checks all source characters. ZIP restore checks selected characters when logs are included. A matching character must log out before importing its history.
- Preserve each binary log and its index together. [Log restore](../../crates/fchat-storage/src/backup/log_restore.rs) stages replacements and checks for concurrent changes. Keep rollback coverage when changing publication order.
- Draft imports fill missing work. The ZIP workflow flushes session drafts before importing and reloads drafts afterward. Text entered while the operation runs must survive.
- Select **Ads and saved campaigns** to restore saved ads and campaign presets from a Feather ZIP. Presets are stored in the native character settings and retain the IDs of the ads they reference. Older archives without presets leave local campaigns in place. Restoring a preset never starts it.
- BBCode Editor Saved Works and Eicon Studio presets live in separate local files outside the ZIP backup.

## Automatic backups

The [schedule controls](../../crates/feather-ui/src/backup_modal/automatic.rs) set the frequency and retention count. The [frame loop](../../crates/feather-ui/src/app/frame.rs) checks roughly once a minute while Feather is running. It skips checks during imports and active automatic backups. A configured interval becomes due when there is no previous backup timestamp or the interval has elapsed.

The [activity pill](../../crates/feather-ui/src/app/activity.rs) appears in the bottom-right corner of the Feather window while a scheduled backup or **Back Up Now** runs. It shares one indicator with log syncing, fades under the pointer and leaves controls clickable.

[Export](../../crates/fchat-storage/src/backup/export.rs) builds automatic archives from the local character inventory and configured categories. After export, retention prunes older automatic archives. Test with a separate manual ZIP in the same temporary folder to catch accidental deletion.

## Verification

Use disposable directories and synthetic records. [Folder tests](../../crates/fchat-storage/src/backup/horizon/tests.rs) exercise first launch, custom locations, repeated imports and damaged logs. [Archive tests](../../crates/fchat-storage/src/backup/tests.rs) cover v2 round trips, merges and rejection of log-viewer exports. Verify that a retry preserves existing chats and that the source remains readable.
