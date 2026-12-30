# Eicon picker and mosaics

[Developer index](../INDEX.md) · [BBCode selection](bbcode.md) · [Index lifetime](../architecture/caching.md#conversation-and-feed) · [Android picker controls](../platforms/android.md#eicons)

## Inline completion

Press **Ctrl+E** in chat, the status switcher or the ad editor to insert `[eicon][/eicon]` with the caret inside. Selected text is wrapped. The smile button still opens the full picker.

With the caret between empty tags, the [suggestion card](../../crates/feather-ui/src/bbcode/editor/completion.rs) shows the character’s five most used eicons. [Usage counts](../../crates/fchat-core/src/session/eicons.rs) start with this version and include each eicon in sent chat messages, manual ads and submitted statuses. Recent use breaks ties. Recent picker choices and pins fill any remaining slots.

Type a prefix to see up to five matching character, global and category pins. Matching ignores case and puts an exact match first. Press **Tab** for the highlighted result or click any preview. The editor replaces the name and moves the caret past the closing tag. Move outside the tags to dismiss the card.

## Search and focus

The [picker](../../crates/feather-ui/src/chat/eicon_picker.rs) displays a scrollable grid and requests textures for visible rows. [Search](../../crates/feather-ui/src/chat/eicon_picker/search.rs) ranks exact names, character pins, global pins, prefix matches and substring matches. An exact name can be offered even if the index lacks it. An empty query starts with character pins followed by global pins.

The search field normally receives focus. With the chat-focus preference enabled, opening from chat keeps the composer active so arrow keys move the insertion point. The [editor router](../../crates/feather-ui/src/bbcode/editor/eicon.rs) also handles the status switcher and ad editor. Check the return modal and widget ID when a pick lands in the wrong field.

Click replaces the selection or inserts at the caret. Shift-click keeps the picker open. Right-click manages character and global pins. Keep cursor offsets in characters when editing Unicode text.

## Pin to categories

Right-click an eicon or saved mosaic and choose **Pin to category...**. Enter a name and choose **Create & pin**, or click one or more category buttons. Highlighted buttons show where the item is pinned. Click a highlighted button to remove just that membership. Edits save immediately. **Done** or Escape returns to the picker.

After the first category is created, a scrollable row of tabs appears under both Eicons and Mosaics. **All** opens the original view. The centered tabs below **Search** show totals for the current section. **All** counts distinct character and global pins in Eicons, and all saved items in Mosaics. A nonempty search ignores the selected category and highlights **All**. Clearing the query restores the selected category. Clicking a tab clears the query and opens that tab. Category pins are independent of character and global eicon pins, so an eicon from search can belong only to a category. Drag tiles or cards to reorder under **All** or inside any category with the search cleared; each category keeps its own order for both eicons and mosaics.

[Categories](../../crates/feather-ui/src/chat/eicon_picker/categories.rs) are shared by all characters and saved in general settings. The selected tab belongs to the open picker and resets to **All** on reopening. Drag a category tab onto another tab to move it to that position in both sections. **All** stays first. Right-click a category tab to delete it after confirmation. Deleting the last category hides the tab row. Deleting a saved mosaic clears its category memberships.

## Automatic mosaics

Feather [detects rectangles](../../crates/feather-ui/src/bbcode/render/mosaics.rs) of at least two touching eicons. A single row or column counts. For multiple rows, use equal numbers of adjacent eicons on consecutive lines. A blank line separates mosaics. Detection uses explicit line breaks, so resizing the window preserves the saved arrangement.

Hover any tile to highlight the group. Right-click to pin the clicked eicon for one or all characters, or choose **Pin entire mosaic** to save it in **Mosaics** for all characters. Once a category exists in the picker, the rendered eicon menu also offers **Pin to category...**. Choose a category under the tile or the entire mosaic. Selecting a highlighted category removes that membership and keeps the saved mosaic.

The [mosaic player](../../crates/feather-ui/src/media/mosaic.rs) waits for every tile before displaying the group. Animated tiles share a start time and keep their individual frame delays. Picker previews use the same timing. If a tile fails, available tiles stay on their first frame until the missing tile loads.

## Save and insert a mosaic

Select complete rendered eicons and use the selection context menu. [Mosaic parsing](../../crates/fchat-bbcode/src/mosaic.rs) requires at least two valid tags. It accepts repeated tiles and uneven rows, preserves explicit line breaks and rejects partial tags or mixed prose. For example,

```text
[eicon]mary00[/eicon][eicon]mary01[/eicon]
[eicon]mary10[/eicon][eicon]mary11[/eicon]
```

Choosing a saved item in [Mosaics](../../crates/feather-ui/src/chat/eicon_picker/mosaics.rs) ignores the caret and selection. `append_mosaic` adds a newline if the buffer does not end in one, appends the complete code and moves the caret to the end. This also inserts a leading newline in an empty buffer.

Use the Mosaics search bar to filter saved mosaics by their eicon names (whitespace-separated terms must all match; queries containing `[` match raw BBCode). With an empty search bar, drag mosaic cards under **All** to reorder the saved list, or inside a category tab to reorder that category independently.

## Regression checks

Use the [drag-selection test](../../crates/feather-ui/src/bbcode/render/mosaic_tests.rs) and [focus test](../../crates/feather-ui/src/chat/eicon_picker/focus_tests.rs). Scroll beyond the initial grid, change pins and search again. Check that results stay aligned with their names after an index refresh.
