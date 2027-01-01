# Android 0.28+ · Profile and guestbook BBCode Editor

[Tools overview](0.28-tools.md) · [Shared checks](delivery.md) · [Composer](composer.md) · [Profile metadata](metadata.md)

**Proposed outcome — rank 18.** Someone can start a profile or guestbook draft before signing in, preview it, save independent versions, load their own profile when connected and copy the finished BBCode for publication on F-List.

**[Ask the maintainer](delivery.md#when-to-ask-the-maintainer)** Before finalizing Saved Works, should existing works be accessible on the signed-out screen or require a local unlock? Recommend protecting existing works on shared devices while allowing new offline drafts. Apply the same access choice to previews, search results and Restore.

## 1. Establish the workspace

The standalone desktop tool is absent from the Android 0.20 checkout. Use **desktop 0.15.1** under `crates/feather-ui/src/bbcode_editor/` as the behavioral reference. Compare `state.rs`, `storage.rs` and `tests.rs` first. Then adapt the actions in `ui.rs`, `works_ui.rs` and `preview.rs` for touch.

| Mobile integration | Responsibility |
| --- | --- |
| [Client](../../../crates/feather-android/src/client.rs) and [login surface](../../../crates/feather-android/LoginScreen.java) | Provide a Tools entry before and after sign-in. Return to the previous screen without starting a chat session |
| [Input prompts](../../../crates/feather-android/src/input.rs) and [advanced composer](composer.md) | Give body, title, filter, image ID and collapse title their own input identities. Apply the editor's three views and Undo to the body |
| [Document renderer](../../../crates/feather-android/src/bbcode_doc/mod.rs) | Render a standard-mode preview with isolated spoiler, collapse, image and scroll state |
| [Profile state](../../../crates/feather-android/src/live/profile/state.rs) | Resolve the explicitly selected own character and its image references. Discard stale profile callbacks |
| Installation storage | Share the Saved Works library across local editing sessions, with one writer and a separate working copy per open editor context |

Keep signed-out work independent from each connected character's in-memory draft. Preserve an editor on character switches. On sign-out, offer to save or discard pending edits before releasing character data. Explain that saved works are accessible from the signed-out tool on this device. A process restart recovers the last successful saves. Make the risk of unsaved edits visible on exit.

## 2. Compose and preview

Open in Profile mode. Provide Edit and Preview on a phone, with an optional split view on a tablet. Keep mode, title, dirty state, counter and Save reachable when the keyboard opens. Tapping Back dismisses the current popup or keyboard first. A person checking a preview must return to the previous caret and scroll position.

Choose Profile or Guestbook without rewriting the text. Apply the [standard parser](../../../crates/fchat-bbcode/src/parser.rs) in both. Use a profile description card or guestbook post card to show the correct context. Count Unicode scalar values and UTF-8 bytes for the entire source including markup. For profiles, show the 50,000-character limit, warn above 90 percent and mark overflow above the limit. Keep over-limit work editable and saveable. Guestbook displays both counts without assuming the profile limit. Remove the chat field's short native length restriction from this input.

Extend the inline toolbar with headings, larger and smaller type, left, center, right and justified alignment, indentation, quotes, collapsible sections, horizontal rules, inline images and Shaky. Follow **desktop 0.15.1** `crates/feather-ui/src/bbcode/editor/view_blocks.rs` for decorated rows. Keep collapse titles editable and image IDs accessible by tapping a badge. Preserve caret placement in shifted and resized text. Remove horizontal rules as a unit in Rich Text.

The [document renderer](../../../crates/feather-android/src/bbcode_doc/mod.rs) currently requires a live chat session for presence dots. Separate optional presence and media lookups from document layout. Signed-out preview uses local resources and placeholders, with no automatic requests, invented presence or synthetic chat session. Links that require a session should explain the restriction when tapped.

Give the [picker](../../../crates/feather-android/src/live/picker/mod.rs) a standalone work target with its own insertion policy. Its current Feed and Status assumptions impose 2,000 or 255 UTF-16 units even if the native text limit is removed. Revalidate the selected work and revision on return. Preserve the complete source, including over-limit drafts, and show the applicable document warning.

Prepare the document once per source revision. Reflow for width, theme or font changes. Discard stale background results, cap pending work and test near the profile limit. Use placeholders for unknown image IDs or unavailable network data. Keep text editing and local preview usable offline. Honor spoiler visibility and media settings. Preview must never post, upload or modify the profile.

## 3. Load, replace and recover

**Load My Profile** is available when a character is connected. Display its name and snapshot the initiating session, source revision and target. Fetch its description through the existing profile API. Confirm replacement of edited content, including edits made during the request. Leave the current text available on failure. Prevent a late response from overwriting a newly selected work. Preserve invisible metadata exactly through loading, editing nearby words and copying.

| Action | Expected transition |
| --- | --- |
| Clear | Empty the body and retain the title, target and work identity |
| New | Start an untitled, unbound draft with the same target |
| Load | Open the selected saved ID, title, content and target |
| Restore | Recover the previous nonempty snapshot after Clear, New, Load or profile replacement. Recover deleted IDs as unbound drafts |
| Copy BBCode | Copy the complete raw source on explicit request. Confirm only after the [native clipboard result](0.20.1-foundations.md#first-consumers) for that revision succeeds. Preserve the work and offer retry on failure. Publishing remains a separate user action |

Keep Restore separate from typing Undo. A snapshot includes the work ID even when two works have identical text. Warn when replacing unsaved work and allow Cancel. Never put draft text or clipboard content into logs.

## 4. Persist Saved Works

Use the desktop-compatible `bbcode_works.json` in private app storage. Each record carries a unique nonempty ID, title, target, original content and update timestamp. Sort newest first with a case-insensitive title tie-breaker. Filter by title, body or target. Distinguish an empty library, no matches and an unreadable file.

- Save creates a work when unbound and updates the active ID otherwise. Save as New assigns a fresh ID. Reject whitespace-only bodies. Trim titles and propose the target plus local date and time for a blank name.
- Confirm deletion by ID and title. If the active work is deleted, keep its current text unbound. Cancel leaves the library unchanged.
- A missing file means an empty library. Invalid data, duplicate IDs or read failure disable mutations and offer Retry. Preserve the draft and Copy action.
- Serialize writes off the UI thread. Stage a complete replacement beside the original, flush it and compare the current disk contents with the last loaded library before atomic replacement. Reject stale writes. Publish list changes only after success. If the user kept typing, mark the newer revision unsaved.
- Preserve the desktop scope. Saved Works stay local and outside conversation drafts, automatic LAN sync and Horizon ZIP exchange. Treat a future portable export as a separate decision.

## Acceptance cases

| ID | Exercise | Expected result |
| --- | --- | --- |
| 28-E1 | Start offline, switch targets, edit a collapse title and view an unresolved image | Usable preview, no required login and unchanged source on mode switch |
| 28-E2 | Paste 49,999, 50,000 and 50,001 characters including emoji | Accurate counters and warnings, no truncation or accidental send |
| 28-E3 | Start Load My Profile, edit, switch characters and receive the response | No stale overwrite. Original work remains recoverable |
| 28-E4 | Save, fork, rename, filter, reopen, delete and Restore identical bodies | Correct identity and target. Deleted work returns unbound |
| 28-E5 | Use a malformed library, concurrent external edit and simulated full storage | Earlier data and current edit stay intact. Retry works after recovery |
| 28-E6 | Restart after a successful save, reopen on a narrow phone and copy the source | Exact raw text including metadata. No publication or inclusion in chat backups |
| 28-E7 | Preview a signed-out work containing icons, eicons, inline images and links, then insert an eicon after 2,000 UTF-16 units | No forced login or automatic network activity. Independent editor limits and selection apply |
| 28-E8 | Fail a clipboard write and complete an older copy after switching works | Only a confirmed copy of the intended revision shows success. No draft is lost |

**Exit evidence.** Round-trip synthetic desktop library fixtures through the mobile storage path. Compare rendered documents, selection behavior and Save failures against the pinned desktop tests. Verify safe signed-out access, keyboard handling and offline preview on a device.
