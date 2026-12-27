# Technical debt

[Developer index](INDEX.md) · [Roadmap](ROADMAP.md) · [Known issues](KNOWN_ISSUES.md)

Priorities reflect maintenance risk. Pick up an extraction when work touches that area. Keep unrelated refactors separate.

## High · Share one binary record encoder

[LogStore::append and write_records](../crates/fchat-storage/src/logs.rs) independently serialize sender, text, type, timestamp and trailer. [Restore](../crates/fchat-storage/src/backup/log_restore.rs) checks lengths separately. The [record length issue](KNOWN_ISSUES.md#oversized-log-records) illustrates the cost of divergent checks.

Extract one fallible encoder. Compare append and bulk output byte-for-byte for the same synthetic records. Test event senders, UTF-8 boundaries, the maximum valid body and rejection before writing either file.

## Medium · Separate disk caching from media orchestration

[media.rs](../crates/feather-ui/src/media.rs) combines UI texture access, priority scheduling, response polling, disk routing, metadata and directory pruning. Start by moving disk helpers and their tests under `media/`. Preserve the existing public cache interface.

Verify stale-file revalidation, disk path sanitization, texture eviction and stable [image dimensions](features/media.md#images-and-layout). Compare visible feed requests before changing scheduling.

## Medium · Finish separating settings sections

[settings_modal.rs](../crates/feather-ui/src/settings_modal.rs) contains the navigation shell and renderers for appearance, notifications, logging and image uploading. Other sections already live under [settings/](../crates/feather-ui/src/settings/).

Move one section at a time while retaining stable section identifiers. Test buffered values when closing the modal, navigating to Manage Data and relaunching. Keep Windows-only sections guarded. See [settings persistence](features/settings.md).
