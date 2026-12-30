# Syncing chat logs

[Developer index](../INDEX.md) · [Manage Data](backups.md) · [Log format](../compatibility/data-formats.md#binary-logs)

## Pair computers

Update both computers to a build that supports the same sync protocol. Existing pairings remain valid. Open Feather on both computers on the same local IPv4 network. Allow local network access if prompted. Open **Manage Data → Syncing** on one computer, find the other by name and IP address, and click **Sync**. Enter the six digits shown on the other computer within two minutes and choose **Pair and sync**. Dismiss unexpected requests.

Discovery starts enabled. Nearby devices can see the computer name and installation identifier. Clear **Discover and sync on the local network** to turn it off. Feather uses Bonjour (mDNS on UDP 5353) and local broadcasts (UDP 49381) for discovery. Sync uses TCP 49381. If a firewall blocks incoming connections on one computer, start pairing **from that computer**. The other computer must accept incoming connections. Guest Wi-Fi or client isolation may block both directions.

Pair only trusted computers. Each pairing shares **all characters’ chat logs** from the active log directory (including logs received from other computers) and **curated user data** — pinned conversations (channels and PMs), sidebar folders and ordering, global and per-character pinned/favorite eicons, eicon usage counts, saved mosaics, eicon categories, pinned characters, status pins and history, saved ads, saved ad campaigns, vanished/hidden users, character prefixes, highlight words/users, disallowed tags, per-conversation overrides and channel modes, custom themes, saved Visualiser characters, custom spellcheck dictionary, saved searches, and unsent drafts (when draft saving is enabled on both computers). Device preferences, paths, uploader keys, and passwords stay local. **Forget** removes a local pairing and keeps all logs and synced data. Forget on both ends before pairing them again.

## When histories change

During an authenticated exchange, the bottom-right activity pill shows **Syncing** and the same percentage as Manage Data when available. Discovery and pairing stay quiet. When a backup runs at the same time, both activities share the pill.

The progress bar in **Manage Data → Syncing** tracks both directions. Each pass covers half the bar and counts the selected conversations. During a transfer the byte counts refer to the current conversation. After five seconds without progress, the display shows how long ago it last changed. The result identifies a full or incremental check and reports distinct conversations checked and messages added on each side.

A pair syncs on connection, after either app restarts and about every five minutes while both remain reachable. **Sync now** runs an extra pass. Offline computers keep their own histories. The next successful sync adds missing conversations and merges messages from both sides in timestamp order. A local deletion can be restored from another computer.

### Incremental and monthly checks

Each pair begins with a full check. Routine syncs and **Sync now** scan file names, sizes and modification times. Only conversations that changed on either computer need their histories read. An unchanged library should report zero conversations checked. Selected conversations are read in full locally, even when only a suffix needs to cross the network.

Feather performs the next full comparison one calendar month after the last successful full check, on the first connection when due. The date clamps to the last day of a shorter month. **Full sync** runs this immediately and restarts the interval. Use it after a restore that may preserve both sizes and modification times. Full checks validate binary message records and compare histories. A damaged file can require recovery from backup.

The [checkpoint exchange](../../crates/feather-ui/src/syncing/wire/checkpoint.rs) sends changed conversation identifiers inside the authenticated channel, including identifiers for removed files. Each computer compares its own file times. Missing or mismatched checkpoints, changed roots and clock rollback trigger a full check. Only successful transfers publish new checkpoints. Forgetting a device removes its checkpoint.

The [app service](../../crates/feather-ui/src/syncing/mod.rs) owns one device list across tabs. [Discovery](../../crates/feather-ui/src/syncing/discovery.rs) uses a launch identifier to recognize restarts. The lower installation ID tries first. The other device waits ten seconds before trying the opposite direction if no sync has started. [Transport](../../crates/feather-ui/src/syncing/wire.rs) uses SPAKE2 for pairing and Noise for encrypted sessions. Each direction compares the shared prefix and sends appended bytes or the divergent conversation.

[Storage](../../crates/fchat-storage/src/backup/sync_logs.rs) matches timestamp, type, sender and text, retaining the higher count of identical messages on either computer. Horizon stores seconds without unique message IDs, so independent identical messages in the same second can be indistinguishable. Staged replacements rebuild the local index and check for concurrent changes. Logs over 256 MiB per conversation or damaged histories can result in a partial sync. Healthy conversations can still transfer. Review the log viewer for merged history. Open live chats keep their current feed.

## Settings and drafts

[Synced data storage](../../crates/fchat-storage/src/backup/sync_pins/mod.rs) compares the selected fields with the pair’s previous checkpoint. The first sync combines the two libraries. Later syncs propagate edits, reorders and removals. The active custom theme follows its name when the list changes. Local preferences stay on each computer.

[Eicon counters](../../crates/fchat-storage/src/backup/sync_pins/usage.rs) track each installation’s contribution. The same uses can travel through several computers without increasing the total again. Older libraries share the count in their last common checkpoint. Without a checkpoint or per-device counters, Feather treats old counts as independent. See [decision 0013](../decisions/0013-eicon-usage.md).

Each channel or private chat can belong to one folder. A single move or removal wins over an unchanged assignment. If both computers choose different destinations, the computer that started the sync decides. [Connected tabs](../../crates/fchat-core/src/session/sync.rs) refresh the sidebar order and display modes immediately. Server restrictions still take priority. Character folders retain their local spelling across computers.

Both computers must enable draft saving to exchange unsent text. When either turns it off, both skip drafts and clear the draft comparison history on the next successful sync. Existing draft files stay in place. Re-enabling saving starts a fresh draft comparison. See [draft conflicts](drafts.md#synchronizing-open-chats) for recovery.

Malformed settings or draft files stop the affected sync. Restore a damaged file from backup before retrying. If a local edit overlaps an incoming update, Feather keeps the local edit and retries from a fresh snapshot. A failed log check skips settings and drafts for that pass.

## Verify

Run `cargo test -p feather-ui --features sync-socket-tests syncing`, `cargo test -p fchat-storage sync_logs` and `cargo test -p fchat-storage sync_pins`. The discovery listener polls without blocking. Session workers explicitly restore blocking mode on accepted sockets before reading the handshake. Run the delayed handshake test on Windows to exercise socket mode inheritance. The [connection tests](../../crates/feather-ui/src/syncing/tests.rs) use loopback and disposable directories. For a LAN check, create different synthetic conversations on each computer and add different messages to a common chat. Pair, inspect both log viewers, then restart one computer and verify that the next pass adds only new records. Pair a third device and check that forgetting it leaves the first pairing intact. The monthly test simulates an overdue checkpoint and a same-size edit with a preserved timestamp.
