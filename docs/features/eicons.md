# Eicon picker and mosaics

[Developer index](../INDEX.md) · [BBCode selection](bbcode.md) · [Index lifetime](../architecture/caching.md#conversation-and-feed)

## Search and focus

The [picker](../../crates/feather-ui/src/chat/eicon_picker.rs) displays a scrollable grid and requests textures for visible rows. [Search](../../crates/feather-ui/src/chat/eicon_picker/search.rs) ranks exact names, character pins, global pins, prefix matches and substring matches. An exact name can be offered even if the index lacks it. An empty query starts with character pins followed by global pins.

The search field normally receives focus. With the chat-focus preference enabled, opening from chat keeps the composer active so arrow keys move the insertion point. The [editor router](../../crates/feather-ui/src/bbcode/editor/eicon.rs) also handles the status switcher and ad editor. Check the return modal and widget ID when a pick lands in the wrong field.

Click replaces the selection or inserts at the caret. Shift-click keeps the picker open. Right-click manages character and global pins. Keep cursor offsets in characters when editing Unicode text.

## Save and insert a mosaic

Select complete rendered eicons and use the selection context menu. [Mosaic parsing](../../crates/fchat-bbcode/src/mosaic.rs) requires at least two valid tags. It accepts repeated tiles and uneven rows, preserves explicit line breaks and rejects partial tags or mixed prose. For example,

```text
[eicon]mary00[/eicon][eicon]mary01[/eicon]
[eicon]mary10[/eicon][eicon]mary11[/eicon]
```

Choosing a saved item in [Mosaics](../../crates/feather-ui/src/chat/eicon_picker/mosaics.rs) ignores the caret and selection. `append_mosaic` adds a newline if the buffer does not end in one, appends the complete code and moves the caret to the end. This also inserts a leading newline in an empty buffer.

Use the Mosaics search bar to filter saved mosaics by their eicon names (whitespace-separated terms must all match; queries containing `[` match raw BBCode). When the search bar is empty, drag mosaic cards to reorder the saved list.

## Regression checks

Use the [drag-selection test](../../crates/feather-ui/src/bbcode/render/mosaic_tests.rs) and [focus test](../../crates/feather-ui/src/chat/eicon_picker/focus_tests.rs). Scroll beyond the initial grid, change pins and search again. Check that results stay aligned with their names after an index refresh.
