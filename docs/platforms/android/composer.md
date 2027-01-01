# Android 0.28+ · Advanced BBCode composer

[Tools overview](0.28-tools.md) · [Shared checks](delivery.md) · [Standalone editor](bbcode-editor.md) · [BBCode behavior](../../features/bbcode.md)

**Proposed outcome — rank 8.** A user can write a PM, channel message, status or ad in three editing views, insert a character link by name and verify the exact source before sending. Switching views preserves the draft, selection, undo history and destination.

**[Ask the maintainer](delivery.md#when-to-ask-the-maintainer)** When wiring the view selector, should Pure, Live and Rich Text share one choice until exit, or remember separate choices for chat and longer works? Recommend the desktop session-wide choice for consistency.

## 1. Connect the existing editors

Android 0.20 uses [one native editor](../../../crates/feather-android/InlineEditor.java) with Bold, Italic, Spoiler, eicons and an image action in chat. [Field routing](../../../crates/feather-android/src/input.rs) identifies the owner and prompt. The current native selection callback exposes a caret or a sentinel for a range. Rich editing needs both endpoints and the composing range.

Use the [desktop editor](../../../crates/feather-ui/src/bbcode/editor/) as a reference. Reconcile its editing, formatting, selection, completion and view tests with **desktop 0.15.1** in `crates/feather-ui/src/bbcode/editor/`. Keep portable source transformations shared. Android owns keyboard, touch handles and presentation. Use the [chat parser](../../../crates/fchat-bbcode/src/parser.rs) with the appropriate disallowed tags. Reserve standard mode for the [standalone editor](bbcode-editor.md).

| Owner | Responsibilities |
| --- | --- |
| [Prompt and bridge](../../../crates/feather-android/src/lib.rs) | Associate every input event with field generation, source revision and character lifetime. Reject stale changes and feedback from programmatic updates |
| [Live input](../../../crates/feather-android/src/live/input.rs) | Resolve the correct draft, selection, history and send path. Keep PM, channel chat, channel ad, saved-ad editor and status independent |
| [Core drafts](../../../crates/fchat-core/src/session/drafts.rs) | Persist only the supported raw chat and ad buffers through the existing [draft lifecycle](../../features/drafts.md) |
| Native control | Report text replacements, range changes and composition commits. Preserve focus through toolbar actions, keyboard resize and rotation |

## 2. Establish a lossless editing model

Keep one authoritative BBCode string per field. Derive formatting, visible ranges and image tiles from that revision. Map Android UTF-16 positions, Unicode character positions and Rust UTF-8 boundaries in both directions. Define which adjacent visible boundary receives the caret when a tag is hidden. Preserve selection direction. Treat an invalid position as a reason to refresh the field safely.

Start by testing an Android prototype with nested tags, composition, tap placement, drag selection, backspace and undo. A hidden delimiter must never become an invisible trap for the caret. Preserve literal text when parsing fails. If the native presentation cannot safely represent a range, return to Pure with the original source and selection and explain why. Resolve recurring failures before enabling Rich Text by default for a session.

The [native activity](../../../crates/feather-android/FeatherActivity.java) coalesces edits into a single slot and clears pending results on rebind. The [render loop](../../../crates/feather-android/src/lib.rs) currently polls once per frame. Use an ordered sequence for committed edits, selection changes, undo boundaries and explicit submissions. Coalesce only replaceable full snapshots of the same field revision with no intervening action. On missing revisions, request a complete source and selection snapshot before resuming edits.

Flush the old field before a picker, notification, session change or view switch rebinds it. Bind Send to the exact submitted revision. Typing immediately afterwards creates a new revision that survives a late success or failure. Replaying the same native event must never create a second send or undo entry.

Apply a toolbar operation as one undoable edit. Keep active IME composition intact until commit. Defer transformations that would rewrite its composing range. Keep separate undo stacks per destination, bound their memory and clear private editing history on sign-out. Reparsing on a change of layout alone must never mutate the source.

## 3. Present the views and toolbar

Open **Aa** to expose a horizontally reachable toolbar. The view button opens a labeled chooser with examples. Apply the choice across BBCode fields during this app run. Default to Pure BBCode on a fresh launch. Preview opens separately and returns to the same selection.

| View | Editing contract |
| --- | --- |
| Pure BBCode | Show all source characters and native spellcheck where available. Make parameters directly editable |
| Live BBCode | Keep markup visible, dim recognized tags and show formatting while typing |
| Rich Text | Hide recognized paired delimiters. Keep unfinished, disabled and literal tags visible. Highlight spoiler text while editing and conceal it in preview |

Offer bold, italic, underline, strikethrough, text color and Default, spoiler, URL, user, icon and eicon. Respect [settings](0.25-settings.md) and destination restrictions. Show active styles at the caret and styles common to the whole selection. Toggling one keeps the selected words highlighted. At a caret, update the insertion style without changing existing words. Preserve balanced pairs when replacing a selection across styled runs.

In Rich Text, pasting a URL uses selected words as the label or the address when no text is selected. Let users edit parameters in Pure or Live. Show the Shaky shortcut in eligible PMs following [metadata rules](../../features/profile-metadata.md#draft-and-protocol-rules). Verify the [fallback](../../compatibility/horizon.md#bbcode-fallback-rule) in another client. Honor disabled animation and keep line geometry stable.

## 4. Complete names and validate submission

Reuse [UTF-16 eicon targeting](../../../crates/feather-android/src/eicons.rs) and [desktop name ranking](../../../crates/feather-ui/src/bbcode/editor/completion/people.rs). Open suggestions from the User or Icon action or a caret inside a complete pair. Match prefixes without case, remove duplicates and prioritize exact matches, active character, other owned characters, friends and bookmarks, including offline contacts. Channel inputs also include current members independently of member-list filters. Keep unrelated room members out of PM, status and standalone ad suggestions.

Show tappable rows with names and available portraits. Selection replaces only the name, moves the caret past the closing tag and dismisses suggestions. Preserve the existing eicon picker, categories and mosaics. In Rich Text show editable icon names while focused and images after the caret leaves. Delete an image tile atomically.

Review the native 2,000-unit and status 255-unit filters alongside actual destination limits. Count the complete formatted UTF-8 payload for chat and ads. Validate status separately. Reject an oversized insertion intact and preserve already loaded drafts. Keep explicit Send, Post ad, Save status and Save ad distinct. Follow [ad restrictions](0.22-advertising.md), existing queued-send recovery and typing signals. Toolbar taps, autocomplete, composition, preview and view changes never trigger submission.

## Acceptance cases

| ID | Exercise | Expected result |
| --- | --- | --- |
| 28-C1 | Switch through all views with nested styles, malformed tags, literal text, emoji and hidden parameters | Source and counters identical. Caret and undo remain usable |
| 28-C2 | Drag across formatting, toggle two styles, clear color and undo | Balanced source, selection retained and each edit reversible |
| 28-C3 | Compose accented and CJK input, rotate, open the picker and switch characters | No lost composition or change to a different draft |
| 28-C4 | Complete a duplicated offline contact, a room-only member and an eicon | Correct order, scope, replacement range and tile deletion |
| 28-C5 | Paste URLs, preview a spoiler and interrupt a queued ad with a new edit | Correct link labels, concealed preview and no overwritten newer text |
| 28-C6 | Exercise each destination at and beyond its limit with a hardware and software keyboard | Exactly one explicit valid action, no partial BBCode or silent truncation |
| 28-C7 | Commit composition, tap Send, type again and open a notification before the next render | Exactly one submitted revision. The following edit stays in the correct original field |
| 28-C8 | Drop a revision, replay an event, undo and switch views while the keyboard is composing | A full snapshot restores alignment. No duplicate operation or broken selection |

**Exit evidence.** Compare source and selection against [desktop fixtures](../../../crates/feather-ui/src/bbcode/editor/view_tests.rs). Verify keyboard and accessibility behavior on devices. Keep Pure available as the recovery path if rich presentation fails.
