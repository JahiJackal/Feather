# Shared Android implementation and verification plan

[Release map](README.md) · [Android baseline](../android.md) · [Architecture](../../../ARCHITECTURE.md) · [Testing guide](../../development/testing.md)

Each release uses these rules alongside its own cases. Items described as proposed work still need implementation. Existing paths help locate the first change and the closest tests.

## When to ask the maintainer

Each **Ask the maintainer** callout is a question for the implementing agent to raise with the person directing the work. It is separate from a confirmation shown to an app user. A recommendation in a plan is a proposal until the maintainer accepts it.

1. Read the current request, the applicable plan and [decision log](../../decisions/README.md). Reuse decisions already given. If a later source change invalidates one, explain what changed before reopening it.
2. At the point where a choice affects behavior, ask the unresolved question in the relevant plan. State the concrete trade-off, suggest one option and give a short alternative. Group closely related questions in one message. Ask only about the work in scope.
3. Continue independent implementation, mock tests and reversible prototypes while waiting. For a low-risk preference, a future agent can use a stated provisional default if the answer is unavailable. Keep unconfirmed publication, automatic sharing, data replacement and irreversible migrations pending. Silence supplies no authorization.
4. Record the answer and its scope in the affected plan when documenting the implementation. Update the corresponding acceptance cases. Move durable architectural decisions to the decision log and retire resolved prompts. Keep secrets and personal details out of these records.

Resolve protocol behavior, memory limits and error handling through source checks and measurements. When evidence leaves a user-facing trade-off, bring that choice to the maintainer. For example, report the measured cost of autoplay before asking which networks should allow it.

## Reconcile the two branches

The Android branch contains the mobile crate and a separate [sync crate](../../../crates/feather-sync/src/lib.rs). Desktop 0.15.1 has its own sync integration and later edits to shared types. Compare the two revisions by responsibility before moving features. Replacing a whole workspace, manifest or settings file can silently drop a platform.

| Needed by | Desktop 0.15.1 reference under `crates/` | Integration check |
| --- | --- | --- |
| 0.21 | `fchat-protocol/src/api/mappings.rs` and `fchat-storage/src/settings/mappings.rs` | Verify compatibility of cached labels, refresh and first-run fallback with mobile profile data |
| 0.22 | `fchat-core/src/session/ads.rs`, `session/tests/ads.rs` within that crate, campaign fields and `fchat-storage/src/backup/sync_pins/` | Exercise runner, preset, sync and restore together on both revisions |
| 0.23–0.25 | `feather-ui/src/log_viewer/`, `app/tab_bar.rs`, `settings/` and `fchat-storage/src/settings.rs` | Separate display choices from the shared settings format, reconcile five-character behavior |
| 0.26 | `feather-ui/src/uploader/` and `fchat-storage/src/settings/uploader.rs` | Check Android dependencies and feature flags. The Android crate already includes desktop uploader source by path |
| 0.27 | `fchat-storage/src/backup/import.rs` and `feather-ui/src/updater/` | Check saved campaigns, sensitive fields, version parsing and platform-specific asset selection |
| 0.28+ | `feather-ui/src/bbcode/editor/`, `bbcode_editor/`, `eicon_maker/` and `visualiser/` | Identify portable transformations and tests before adapting desktop UI, file dialogs or rendering |

For each transfer, compare the data model first, then readers and writers, then callers and tests. Keep protocol, storage and session behavior in their owning libraries. Share pure transformations when both UIs need identical output. Avoid introducing a dependency on the desktop executable, its window system or its native player. Continue to use feature directories and the [source size convention](../../../AGENTS.md).

Use the [0.20.1 foundations](0.20.1-foundations.md) to identify the first consumer of each shared change. Verify the relevant contract before enabling that feature. The foundations are an internal sequencing proposal and can ship with their first consumer.

## Ownership and lifecycle

| Lifetime | Existing owner | Proposed extension |
| --- | --- | --- |
| Installation | [Client](../../../crates/feather-android/src/client.rs), [sync panel](../../../crates/feather-android/src/syncing.rs), [settings](../../../crates/fchat-storage/src/settings.rs) | Local document permissions, device preferences, backup jobs, update receipts and signed-out tools |
| Signed-in account | [Shared sessions](../../../crates/feather-android/src/live/session.rs) and account in Client | Site counts, connection coordination, available character identities and account-level request invalidation |
| Server | [Shared state](../../../crates/fchat-core/src/shared_state.rs) | Presence and recent ad data reused only within the correct host |
| Connected character | [Live and navigation](../../../crates/feather-android/src/live/mod.rs) and [ChatSession](../../../crates/fchat-core/src/session/mod.rs) | Search state, current profile, dialogs, running campaigns, upload history and alert counts |
| Conversation and field | [Prompts](../../../crates/feather-android/src/input.rs), [input routing](../../../crates/feather-android/src/client/input.rs) and [session drafts](../../../crates/fchat-core/src/session/drafts.rs) | Separate chat, ad, editor, search and form identities, cursor ranges and pending actions |
| Native view or job | [Activity](../../../crates/feather-android/FeatherActivity.java), [bridge](../../../crates/feather-android/src/lib.rs), [native editor](../../../crates/feather-android/InlineEditor.java) | Generation-bound callbacks, player surface, document requests, cancelable operations and cleanup |

### Route delayed work safely

1. Record the initiating account and a unique connected-session lifetime. Native input now checks a unique session ID. Add a lifetime check for operations that could outlive logout and reconnection as the same name. Never identify a character by its current position in the switcher. Track each WebSocket connection independently inside that lifetime. Reconnect invalidates the old connection's pending searches, join confirmations and dispatch permissions even when the character stays signed in.
2. Capture the normalized [conversation key](../../features/conversations.md), field mode, target profile or room ID, and request generation where relevant. Keep the user's display spelling separately. A room title can change.
3. Take a small snapshot. Release the session lock before network waits, directory walks, compression, decoding, matching large inputs or waiting for a native result. Keep the background tick responsive. Bound pending jobs, combine duplicate reads and discard superseded renders.
4. On completion, recheck ownership and current permissions. A successful mutation may warrant refreshing the original account's list even after navigation. Only the still-matching view receives a dialog, focus change or inserted text. Never submit text as a consequence of navigation or an upload callback.
5. For cancellation, distinguish work stopped before dispatch from an uncertain result after dispatch. Read back state before offering another externally visible action. Drop obsolete callbacks on sign-out and release native references. Do not replay requests after process death.

### Preserve the phone interaction model

- Keep Chats, Friends and Settings as primary destinations. Use titled pages for long forms and explicit menus for short actions. Return to the same list, filter, scroll position and character. Validate each destination while unwinding the navigation stack.
- One [inline editor](../../../crates/feather-android/InlineEditor.java) occupies one measured slot. Preserve composing text and selection while the keyboard moves. Apply [insets](../../../crates/feather-android/src/insets.rs) once. Convert Java UTF-16 offsets safely to Rust text boundaries. Count the final payload in the units required by its destination.
- Back closes the keyboard or top overlay first, then the current screen. An unsaved destructive exit offers a clear way to keep editing. Keep a visible alternative to swipe, long press, drag and color-only indicators. Use readable labels for icons, visible focus, generous tap areas and text that wraps at large sizes.
- Keep the [connection service](../../../crates/feather-android/ConnectionService.java) responsible for online messaging. Treat screen-off, background, activity recreation, removal from Recents and process death as distinct events. No plan assumes an indefinitely running process.

## Persistence and compatibility

The [shared settings helper](../../../crates/feather-android/src/live/picker/library.rs) propagates picker preferences, search history and matching settings to each session on its next visible frame. Use [SettingsStore::edit_general](../../../crates/fchat-storage/src/settings/persistence.rs) to patch the latest valid file under the same lock as sync. An unreadable file must remain intact. Keep retrying a failed save separate from resubmitting a search.

Android sessions [track the last saved character settings](../../../crates/fchat-core/src/session/preferences.rs). A stale save fails without replacing a newer file. Replay the sync update on both the checkpoint and the live state before writing the merged changes. The UI offers a retry while the session remains open. Check the saved file and reopen it when testing persistence.

Classify each new value before writing it.

| Class | Examples | Expected treatment |
| --- | --- | --- |
| Device only | Sign-in shortcut, document grants, uploader credentials, selected theme, release checks | Keep private to this installation. Inspect native backup contents separately from sync exclusions |
| Shared general data | Search history, marks, vanished users, custom themes | Reuse the [curated sync fields](../../features/syncing.md). Local visual choices can differ |
| Character data | Ads, hidden ad senders, conversation preferences, drafts | Preserve character boundaries and existing merge rules. Add round-trip coverage for newly supported fields |
| Transient work | Results, pending reports, running timers, media jobs, selected tiles | Clear with the owning session or job. Persist only explicitly designed recovery data |

Test a read, edit, save and reopen from 0.20 data. Repeat against a newer desktop snapshot and an older paired client. Determine whether an older writer discards unknown keys before promising downgrade safety. Keep a disposable pre-upgrade copy. Avoid changing binary log or ZIP formats. Apply [Horizon rules](../../compatibility/horizon.md) to imports, text extensions, selection, notifications and exports. Keep credentials, reports, private text and local paths out of diagnostics and fixtures.

## Repeatable release checks

Use a synthetic account with **Aster** and **Birch** as the two viewers, **Cedar** as a shared PM partner, an official chat room, an ad-only room and a mixed private room whose ID differs from its title. Prepare an empty installation, a populated 0.20 installation and a paired desktop with overlapping history. Use fixtures for all actions with side effects. Reserve real online smoke checks for consenting test participants and permitted rooms.

| Check | Exercise | Pass condition |
| --- | --- | --- |
| Isolation | Use different drafts in the same PM on Aster and Birch. Switch during work, reconnect Aster automatically, then sign out and reconnect under the same name | No cross-delivery or stale action. With five simulated sessions, a sixth new connection is blocked while switching to any existing one still works |
| Input and layout | Narrow portrait, landscape with keyboard, tablet, large text, cutout and system bars. Enter emoji, combining marks, right-to-left text and multiline BBCode | Caret remains valid, primary actions reachable, no duplicate send or covered field |
| Navigation | Visit a nested page, follow a profile link, open a notification, press Back and close the original conversation | Valid return destination and independent unread counts, no reopened deleted target |
| Lifecycle | Screen off, background and resume, rotate, recreate activity, lose network, reconnect, sign out, then restart | No extra service, lost saved draft, replayed mutation or data from the old account |
| Storage and sync | Concurrent local and remote edits, low space, malformed input, revoked document access and retry | Latest local edit protected, failure clearly reported, valid unrelated data still readable |
| Performance | Record cold open, long scroll, repeated enter/exit, peak memory, pending jobs, cache eviction and background wakeups on the same device and dataset | Explain regressions against 0.20 and the preceding build. Repeated close releases transient allocations. Chat ticks and typing remain responsive |
| Compatibility | Open old files and new output on relevant desktop and Horizon versions, exercise unsupported content and partial data | Preserve readable fallback, timestamps, identities and editable source where supported |

### Evidence to collect before shipping

1. Run focused tests beside the changed logic. Include [Android layout](../../../crates/feather-android/src/live/tests.rs), [input routing](../../../crates/feather-android/src/client/tests.rs) and [multi-character](../../../crates/feather-android/src/live/session_tests.rs) regressions. Run the applicable warning-free workspace and platform checks from [contributor rules](../../../AGENTS.md) and [testing](../../development/testing.md).
2. Build and verify the ARM64 APK using the [Android guide](../android.md). Check the [manifest](../../../crates/feather-android/AndroidManifest.xml), version increase, package identity, intended signer, clean install and upgrade preserving data. Exercise the supported API range, including the oldest supported environment and a current target device. Record unavailable coverage explicitly.
3. Record case ID, build and desktop revision, device/API, starting data, expected and observed result, and a sanitized failure reference. Keep failed cases open. Test host logic separately from real keyboard, permissions, notifications, playback and file access.
4. Rehearse recovery with a disposable copy. Prefer a forward fix or disabling a failing new entry point while keeping data readable. Reverting a screen must not erase settings, drafts, files or remote uploads. Verify the restored behavior.
5. Update behavior guides and [documentation links](../../development/documentation.md). Record the actual shipped subset and any remaining limitations. A release is ready when its individual acceptance cases and relevant shared checks have evidence, with unresolved risks explicitly recorded.
