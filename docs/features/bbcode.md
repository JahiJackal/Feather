# BBCode parsing, layout and selection

[Developer index](../INDEX.md) · [Chat](chat.md) · [Profiles](profiles.md)

## Adding Feather-specific BBCode

**Other clients must see the intended text with at most italics, or nothing at all for metadata.** Prefer `[i=…]text[/i]` for visible content and `[i=…][/i]` for metadata. Keep extension syntax and encoded data out of the body. Follow the [cross-client fallback rule and test cases](../compatibility/horizon.md#bbcode-fallback-rule).

- The [FPM generator](../../crates/fchat-protocol/src/fpm.rs) writes an empty italic body. Read metadata from the original description before rendering discards the parameter.
- The [visualiser encoder](../../crates/feather-ui/src/visualiser/share.rs) writes an italic summary. Feather recognizes a nonempty `fvis1://` payload up to 3,500 bytes in the parser. The [embed renderer](../../crates/feather-ui/src/visualiser/embed.rs) can show an open button with the summary on hover when the preview is unavailable. Horizon renders the summary itself.
- Preserve ordinary italics for unrecognized parameters. Test adjacent text and Unicode in both parser modes. An extension's own size limit is separate from the chat or ad byte limit.

## Identify the parser first

The [parser](../../crates/fchat-bbcode/src/lib.rs) produces `BBCodeNode` values. Both modes accept inline styles, links, users, icons and spoilers. [Chat](../../crates/feather-ui/src/chat/feed/cache.rs) uses `BBCodeParser::chat()` with configured tag restrictions. [Profile Overview](../../crates/feather-ui/src/profile/viewer/overview.rs) uses `standard()`, which also accepts block tags such as `center`, `collapse`, `quote` and `img`. Check `is_tag_supported` and the resulting nodes before editing the renderer.

## Locate the failing step

| Symptom | Inspect |
| --- | --- |
| A tag appears literally or a title ends early | Parser mode, disallowed tags and balanced brackets in parameters. Collapse titles can contain decorative `[hr]` tags. |
| Closing a style starts a new line | [Inline layout](../../crates/feather-ui/src/bbcode/inline_layout.rs) splits explicit newlines and batches adjacent styled runs into a single egui `LayoutJob`. Hover cards and dropdown titles also use this path. |
| Nested text loses alignment or a spoiler opens unexpectedly | [Document preparation](../../crates/feather-ui/src/bbcode/render/document.rs) carries inherited styles, logical lines, icon heights and source-order IDs. Hidden descendants still occupy IDs. |
| Width or wrapping drifts between cards | The [line loop](../../crates/feather-ui/src/bbcode/render/mod.rs) draws each level. Check [blocks](../../crates/feather-ui/src/bbcode/render/blocks.rs) for container width and [rows](../../crates/feather-ui/src/bbcode/render/rows.rs) for mixed text and icons. |
| A click or copy loses formatting | Inspect [widgets](../../crates/feather-ui/src/bbcode/render/widgets.rs), [eicons](../../crates/feather-ui/src/bbcode/render/eicons.rs) and the scoped selectable atoms in [selection serialization](../../crates/feather-ui/src/bbcode_select.rs). |

Preserve prepared text across repaints. Width, theme and action-message styling belong to the draw pass. Check `BBCodeRenderCtx` for view-specific inline images, spoiler state and visualiser permissions.

## Reproduce a profile layout bug

```text
[color=blue][center][collapse=First]One[/collapse]
[collapse=Second]Two[/collapse][/center][/color]
```

Open both cards at a narrow width. Check that titles inherit blue, bodies remain centered and sibling widths agree. Add a nested spoiler and toggle an earlier card to test ID stability.

Use [renderer tests](../../crates/feather-ui/src/bbcode/render/tests.rs) to assert prepared styles and line breaks. For clipping or alignment, inspect painted shapes and selection rectangles in the headless egui harness. For copied mosaics, include [mosaic selection tests](../../crates/feather-ui/src/bbcode/render/mosaic_tests.rs).
