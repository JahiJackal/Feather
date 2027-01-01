# Persistent data formats

[Developer index](../INDEX.md) · [Horizon interoperability](horizon.md) · [Manage Data](../features/backups.md)

## Paths and identity

[Storage startup](../../crates/fchat-storage/src/lib.rs) checks an explicit Windows root, adjacent portable folders and the platform data directory. Existing legacy directories remain eligible when the new directory is absent. [FeatherApp](../../crates/feather-ui/src/app.rs) uses the configured custom log root when present. Otherwise the log root is the settings data directory.

| Relative path | Root | Contents |
| --- | --- | --- |
| `.sync-<device UUID>.json` | Settings | Per-peer sync checkpoint with the local log root, shared generation, last successful full check, per-conversation size and modification time keyed by hashed identifiers, and a settings baseline. For draft comparison, each chat and ad buffer has a separate SHA-256 fingerprint. The next successful sync replaces older checkpoints containing draft text. Excluded from backup exports. |
| `general_settings.json` | Settings | Shared preferences including custom themes |
| `mapping_list.json` | Settings | Atomically replaced [cache](../architecture/caching.md#profiles-and-appearance) of public F-List mappings serialized as a `MappingList`. Contains no character data. |
| `.sync-devices.json` | Settings | Private local installation ID, discovery preference and device pairing keys. Keep out of archives and other installations. See [Syncing](../features/syncing.md). |
| `<character>/character_settings.json` | Settings | Character preferences, conversation overrides and ordering |
| `<character>/drafts.txt` | Settings | JSON map of unsent chat and ad inputs |
| `<character>/logs/<key>` and `<key>.idx` in the same folder | Logs | Binary messages and local calendar day index |

Use [SettingsStore](../../crates/fchat-storage/src/settings.rs) and [LogStore](../../crates/fchat-storage/src/logs.rs) for paths. Preserve the distinction between logical keys and filesystem names. PM keys use the lowercased partner, the console uses `_`, and [channel_conv_key](../../crates/fchat-protocol/src/lib.rs) prefixes a cleaned, lowercased ID with `#`. A room title can change independently of its key.

The optional `eicon_usage` list in `character_settings.json` stores name and count pairs ordered by descending frequency, then most recent use. It defaults to empty. The optional `eicon_usage_sources` map records counts already included in that list by installation ID and lowercase eicon name. The reserved `legacy` entry represents uses from a shared older checkpoint. Native backups restore both fields with eicons. Horizon’s recent picker list remains separate.

The optional `eicon_categories` array in `general_settings.json` defaults to empty. Each [picker category](../features/eicons.md#pin-to-categories) stores a name, an ordered `eicons` list and an ordered `mosaics` list of saved BBCode strings. Category mosaic membership and order are independent of `eicon_mosaics`.

The shared `default_member_sort` in `general_settings.json` accepts `Normal` (default), `Status` or `Gender`. The optional `channel_member_sorts` map in `character_settings.json` uses channel conversation keys and the same values. Missing entries follow the shared default.

The optional `top_tab_display` field in `general_settings.json` accepts `PictureAndName` (default), `PictureOnly` or `TextOnly`. Older files without the field keep the picture-and-name tabs.

[Uploader settings](../features/settings.md#uploader) live in `general_settings.json` under `image_uploader`. The [settings model](../../crates/fchat-storage/src/settings/uploader.rs) stores the image host in `active_provider`. A missing or null `video_provider` follows that host. `video_support` holds per-host overrides, and `prefer_webp`, `webp_quality`, `webp_only_if_smaller` and `webp_disabled_hosts` control still-image WebP conversion. Litterbox and Zipline use hours, ImgBB and TmpFiles use seconds, and Nextcloud uses days. API keys, passwords and custom uploader configurations are included in native general-settings backups. The [upload history](../features/chat.md#upload-an-image-or-video) stays in memory. Treat those files as sensitive.

## Draft JSON

[Draft records](../../crates/fchat-storage/src/drafts.rs) carry their own identity. A synthetic example with two input modes follows.

```json
{
  "#lobby": {"key": "#lobby", "message": "Hi", "featherAd": "Looking for a scene"},
  "alex": {"key": "alex", "message": "See you tomorrow"}
}
```

The optional `featherAd` holds Feather's separate ad buffer. A legacy record may identify itself by `channel` instead of `key`. Resolve that display name once when opening the conversation. Outer map labels can differ from inner identity to avoid collisions. Preserve unknown conversations when updating an open chat. See [draft behavior](../features/drafts.md).

## Binary logs

[logs.rs](../../crates/fchat-storage/src/logs.rs) implements the record layout used by Horizon's `electron/filesystem.ts`. All integers below are unsigned and little-endian. String lengths count UTF-8 bytes.

| Field in write order | Size | Meaning |
| --- | --- | --- |
| Timestamp | 4 bytes | Unix seconds |
| Type | 1 byte | Message 0, Action 1, Ad 2, Roll 3, Warn 4, Event 5, Bcast 6 |
| Sender length | 1 byte | S, zero for Event |
| Sender | S bytes | UTF-8 |
| Text length | 2 bytes | T |
| Text | T bytes | UTF-8 message body |
| Body length | 2 bytes | 8 + S + T, excluding this trailing field |

A complete record occupies `10 + S + T` bytes. Backward reads depend on the trailing length. The entire body must fit in 65,535 bytes, even if the text alone fits. The restore path checks this bound. The current append and bulk writers cap individual fields and cast the combined length to `u16`. Avoid passing oversized records or splitting a multibyte character at a byte boundary.

### Day index

The index starts with a one-byte display-name length followed by that many UTF-8 bytes. Each subsequent seven-byte entry holds a two-byte local day number and a five-byte offset to the first record of that day in the data file. Offset zero is valid. Compute local days using the UTC offset at the message timestamp. A fixed offset can put messages on the wrong day across daylight-saving changes.

## Backup ZIP

[Export](../../crates/fchat-storage/src/backup/export.rs) writes a v2 `manifest.json` with `app` set to `horizon`, an RFC 3339 `createdAt`, `characters`, `includes` and `expectedFiles`. Count archive files excluding the manifest. Feather exports binary logs with `includes.jsonLogs` false.

| Archive entry | Role |
| --- | --- |
| `settings` and `characters/<name>/settings/*` | Horizon settings, including selected categories such as pins, favorites and recents |
| `fchat_rs_general_settings.json` and `characters/<name>/fchat_rs_settings.json` | Native settings for Feather round trips |
| `characters/<name>/drafts.txt` | Draft JSON, independent of log selection |
| `characters/<name>/logs/*` | Conversation files and indexes |

[Import](../../crates/fchat-storage/src/backup/import.rs) also reads Horizon JSON logs as an array or an object containing `messages` and an optional `name`. Message fields are `time`, `type`, `sender` and `text`. Display names can come from `conversation-names.json` or index headers. Restoring native general settings keeps the local custom log directory.

[Merge logic](../../crates/fchat-storage/src/backup.rs) preserves all existing records. It skips incoming duplicates using timestamp in seconds, type, sender and text, then sorts by timestamp. [Log restore](../../crates/fchat-storage/src/backup/log_restore.rs) stages changes and checks for concurrent modifications. Test incomplete records and failed publication alongside the [round-trip checks](horizon.md#verify-a-round-trip).
