# BBCode parsing, layout and selection

[Developer index](../INDEX.md) · [Chat](chat.md) · [Profiles](profiles.md)

## Input views

Expand **Aa** in chat or use the toolbar in the status, ad, or standalone BBCode editor. Click the eye at the right end of the toolbar to choose a view. The menu opens below the eye and extends to the left. Hover over the eye to see the current mode. Hover over each option for an explanation and an example of how it displays `[b]bold[/b]`. The choice applies across all BBCode editors until Feather closes. Press **Ctrl+Shift+P** to toggle the separate preview.

| View | What you edit |
| --- | --- |
| **Pure BBCode** (default) | The original BBCode with spellchecking. |
| **Live BBCode** | Visible tags with live formatting. Try typing `[b]bold [i]and italic[/i][/b]`. |
| **Rich Text** | Formatted text with paired tags hidden. Unfinished pairs, disabled tags and literal text inside `[noparse]` stay visible. |

In Rich Text, **B**, **I**, underline and strikethrough light up at the caret. The color button shows the current shade. Select text to see which styles apply throughout the selection. Click a highlighted style to turn it off, or choose **Default** in the color picker to clear the color. The selection stays in place so you can apply multiple styles. With no selection, toggles affect what you type next, even in the middle of a word.

Pasting a URL uses the selected text as its label or shows the address if nothing is selected. Icon names stay editable during completion and turn into images when the caret leaves. Spoilers stay readable with a highlighted background. Use Pure BBCode or Live BBCode to edit hidden parameters, and the separate preview to check interactive widgets, character colors and spoiler concealment.

The [input layout](../../crates/feather-ui/src/bbcode/editor/view.rs) and [block decorations](../../crates/feather-ui/src/bbcode/editor/view_blocks.rs) use the editor's parser source ranges (`BBCodeParser::chat()` in chat/status/ads, `BBCodeParser::standard()` in the BBCode Editor) and keep a character position for every hidden character. Both **Live BBCode** and **Rich Text** render profile-only tags directly in the editor: `[heading]`/`[big]`/`[small]` scale text, `[center]`/`[right]`/`[indent]` shift rows while preserving caret and selection hit-testing, `[quote]` and `[collapse=Title]` paint left accent bars (with `[collapse=Title]` keeping its title directly editable), `[hr]` paints a horizontal rule and deletes atomically in Rich Text, and `[img=ID]` displays a badge until the caret enters it. In Rich Text, the alignment, size, heading, indent, quote, and shaky buttons highlight and toggle at the caret or selection. The [editing buffer](../../crates/feather-ui/src/bbcode/editor/editing.rs) skips hidden delimiters during navigation and deletion. Switching views leaves the original draft, undo history and byte count intact. Run `cargo test -p feather-ui editor::view` for [input tests](../../crates/feather-ui/src/bbcode/editor/view_tests.rs).

## Profile and guestbook BBCode editor

Open **Tools → BBCode Editor** (`ActiveModal::BbcodeEditor`) to draft and preview F-List profile descriptions or guestbook posts in Feather, even before signing in.

- **Reused & extended BBCode input**: [The modal UI](../../crates/feather-ui/src/bbcode_editor/ui.rs) reuses the shared `Toolbar` and `Input::Standard` (`BBCodeParser::standard()`), adding a second toolbar row for profile and guestbook tags: `[heading]`, `[big]`, `[small]`, `[left]`, `[center]`, `[right]`, `[justify]`, `[indent]`, `[quote]`, `[collapse=Title]`, `[hr]`, `[img=ID]`, and `[i=shaky]`.
- **Live Standard preview**: Switch between **Profile** (50,000-character counter, profile card preview, and signed-in character inline image lookup) and **Guestbook** (guestbook post card preview). **Load My Profile** loads the active character's F-List description into the editor, and **Copy BBCode** copies the raw markup to the clipboard.
- **Saved works**: Name and save works locally to `bbcode_works.json` in Feather's data directory via [storage](../../crates/feather-ui/src/bbcode_editor/storage.rs). Use **Save** (updates the active work in place or creates a new entry), **Save as New** (forks a separate copy), **New** (starts a blank draft), and **Saved Works** ([works_ui.rs](../../crates/feather-ui/src/bbcode_editor/works_ui.rs)) to filter, load, or delete previous profile and guestbook drafts.
- **Restore** brings back the previous text, title, Profile or Guestbook mode and saved work after clearing, starting a new draft or loading another work. A deleted work returns as an unsaved draft.
- **Library errors**: A missing file starts an empty library. If Feather cannot read the library, repair the file and click **Retry**. Saving and deleting check for external changes and replace the file atomically. Failed writes leave the saved list and current edits intact.
- **State & verification**: [Editor state](../../crates/feather-ui/src/bbcode_editor/state.rs) lives on `ModalStates` so drafts survive character tab switches and caches `PreparedText` until the draft changes. Run `cargo test -p feather-ui bbcode_editor` for [BBCode Editor tests](../../crates/feather-ui/src/bbcode_editor/tests.rs).

## Character autocomplete

Press **Ctrl+O** for `[icon][/icon]` or **Ctrl+R** for `[user][/user]`. The [suggestion card](../../crates/feather-ui/src/bbcode/editor/completion.rs) also opens when the caret moves inside an existing pair. Type a prefix to narrow the list, scroll through matches, then press **Tab** for the highlighted row or click a name or portrait. The caret moves past the closing tag.

[Name matching](../../crates/feather-ui/src/bbcode/editor/completion/people.rs) ignores case and removes duplicates. An exact match comes first, followed by the active character, other account characters, friends and bookmarks. Offline contacts are included. In a channel composer, all current members of that channel are eligible, regardless of sidebar filters. Private messages, status and the standalone ad editor use account lists only.

For **Ctrl+E** and pinned eicons, see [inline eicon completion](eicons.md#inline-completion).

## Shaky text

In a direct message, expand **Aa**. A fourth toolbar section with **Shaky** appears when the recipient's [profile metadata](profile-metadata.md#draft-and-protocol-rules) contains a validated Feather extension. Select text to wrap it or click with no selection to type between the tags. Channels and the console omit this section. You can still enter the markup manually.

Type `[i=shaky]Hello[/i]` to make letters wobble vertically with a small sideways shake. The effect leaves the font upright by default. For shaky italics, use either `[i][i=shaky]Hello[/i][/i]` or `[i=shaky][i]Hello[/i][/i]`.

Chat and profile text support both forms. Copying a selection preserves both styles and may put ordinary italics on the outside. The [animation](../../crates/feather-ui/src/bbcode/inline_layout/shaky.rs) moves painted letters while keeping line breaks and selection positions fixed. Inline widgets such as eicons stay still.

## Adding Feather-specific BBCode

**Other clients must see the intended text with at most italics, or nothing at all for metadata.** Prefer `[i=…]text[/i]` for visible content and `[i=…][/i]` for metadata. Keep extension syntax and encoded data out of the body. Follow the [cross-client fallback rule and test cases](../compatibility/horizon.md#bbcode-fallback-rule).

- The [FPM generator](../../crates/fchat-protocol/src/fpm.rs) writes an empty italic body. Read metadata from the original description before rendering discards the parameter.
- The [visualiser encoder](../../crates/feather-ui/src/visualiser/share.rs) writes an italic summary. Feather recognizes a nonempty `fvis1://` payload up to 3,500 bytes in the parser. The [embed renderer](../../crates/feather-ui/src/visualiser/embed.rs) can show an open button with the summary on hover when the preview is unavailable. Horizon renders the summary itself.
- Preserve ordinary italics for unrecognized parameters. Test adjacent text and Unicode in both parser modes. An extension's own size limit is separate from the chat or ad byte limit.

## Identify the parser first

The [parser](../../crates/fchat-bbcode/src/parser.rs) produces `BBCodeNode` values. Both modes accept inline styles, links, users, icons and spoilers. [Chat](../../crates/feather-ui/src/chat/feed/cache.rs) uses `BBCodeParser::chat()` with configured tag restrictions. [Profile Overview](../../crates/feather-ui/src/profile/viewer/overview.rs) uses `standard()`, which also accepts block tags such as `center`, `collapse`, `quote` and `img`. Check `is_tag_supported` and the resulting nodes before editing the renderer.

Both modes ignore everything after the first `=` in a matching closing tag, as Horizon does. For example, `[b]Hi[/b=Alice] there` bolds only “Hi” and hides the ping. Unmatched closing tags remain literal.

## Locate the failing step

| Symptom | Inspect |
| --- | --- |
| A tag appears literally or a title ends early | Parser mode, disallowed tags and balanced brackets in parameters. Collapse titles can contain decorative `[hr]` tags. |
| Closing a style starts a new line | [Inline layout](../../crates/feather-ui/src/bbcode/inline_layout.rs) splits explicit newlines and batches adjacent styled runs into a single egui `LayoutJob`. Hover cards and dropdown titles also use this path. |
| Nested text loses alignment or a spoiler opens unexpectedly | [Document preparation](../../crates/feather-ui/src/bbcode/render/document.rs) carries inherited styles, logical lines, icon heights and source-order IDs. Hidden descendants still occupy IDs. |
| Width or wrapping drifts between cards | The [line loop](../../crates/feather-ui/src/bbcode/render/mod.rs) draws each level. Check [blocks](../../crates/feather-ui/src/bbcode/render/blocks.rs) for container width and [rows](../../crates/feather-ui/src/bbcode/render/rows.rs) for mixed text and icons. |
| A click or copy loses formatting | Inspect [widgets](../../crates/feather-ui/src/bbcode/render/widgets.rs), [eicons](../../crates/feather-ui/src/bbcode/render/eicons.rs) and the scoped selectable atoms in [selection serialization](../../crates/feather-ui/src/bbcode_select.rs). |

Inline `[icon]` and `[eicon]` images share a 50 × 50 point square. Use `INLINE_ICON_SIZE` for loading placeholders, image slots, line heights and row widths so loading an image preserves the layout.

In chat, only the [wrapped row](../../crates/feather-ui/src/bbcode/inline_layout/wrapping.rs) containing an icon grows to fit it. Text on either side centers vertically beside the icon. The next row starts below it at the full message width. Run `cargo test -p feather-ui icon_wrap_tests` to check [wrapping and drag selection](../../crates/feather-ui/src/bbcode/render/icon_wrap_tests.rs) with leading and mid-message eicons.

Preserve prepared text across repaints. Width, theme and action-message styling belong to the draw pass. Check `BBCodeRenderCtx` for view-specific inline images, spoiler state and visualiser permissions.

## Reproduce a profile layout bug

```text
[color=blue][center][collapse=First]One[/collapse]
[collapse=Second]Two[/collapse][/center][/color]
```

Open both cards at a narrow width. Check that titles inherit blue, bodies remain centered and sibling widths agree. Add a nested spoiler and toggle an earlier card to test ID stability.

Use [renderer tests](../../crates/feather-ui/src/bbcode/render/tests.rs) to assert prepared styles and line breaks. For clipping or alignment, inspect painted shapes and selection rectangles in the headless egui harness. For copied mosaics, include [mosaic selection tests](../../crates/feather-ui/src/bbcode/render/mosaic_tests.rs).
