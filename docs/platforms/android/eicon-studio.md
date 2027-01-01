# Android 0.28+ · Eicon Studio

[Tools overview](0.28-tools.md) · [Release map](README.md) · [Shared checks](delivery.md) · [Current Android picker](../android.md#eicons)

**Proposed outcome — rank 21.** A user can turn a local picture or GIF into a single eicon or a numbered mosaic, verify the crop and export tiles from a phone. The entire editing and export flow works offline. Publishing tiles to F-List remains a separate action.

**[Ask the maintainer](delivery.md#when-to-ask-the-maintainer)** Before implementing GIF export, should finite-loop inputs repeat indefinitely like desktop or retain their source repeat count? Recommend desktop behavior for synchronized eicons and a visible notice when this changes playback.

## 1. Separate editing from chat

Open **Tools → Eicon Studio** without requiring a connected character. Keep the numbered preview above a scrollable control area in portrait and beside it on wider screens. A source summary shows dimensions, detected format and grid. Keep Preview, Export and Cancel reachable when the keyboard is open.

Use **desktop 0.15.1** at `dfb65f3` as the reference. The following files under `crates/feather-ui/src/eicon_maker/` belong to that revision.

| Source | Responsibility to carry over |
| --- | --- |
| `mod.rs`, `canvas.rs` | Grid selection, configuration, ratio checks, crop, mask, effects and slicing |
| `preview.rs`, `state.rs`, `ui_controls.rs`, `ui_preview.rs` | Preview timing, editing actions, worker events and progress |
| `process.rs`, `quantize.rs` | PNG and GIF encoding, palette selection, shared timing and size enforcement |
| `presets.rs`, `tests.rs` | Preset compatibility and synthetic output fixtures |

Share the pure image transformations. Keep the source lease, preview textures, edit revision and export job in the mobile tool. Reuse the [Android document picker](../../../crates/feather-android/ImagePicker.java) interaction with a dedicated Studio request identity. Its result must never trigger the [chat upload flow](../../../crates/feather-android/src/live/upload.rs).

## 2. Select and preview a source

1. Accept one PNG, JPEG, WebP or GIF. Check the bytes and dimensions before allocating a full image. GIF supplies animated output. Explain any still-frame conversion for other animated formats before export. A canceled or invalid replacement preserves the last usable source.
2. Stream a bounded private working copy through the [document dispatcher](0.20.1-foundations.md#first-consumers) when a provider cannot reopen or seek reliably. Avoid the image picker's whole-file Java byte array and a second native copy for large sources. Enforce byte and scratch limits while reading even if provider size is unknown. Give each selection a new revision. Ignore a late preview from an earlier selection, even when both documents share a filename.
3. Start centered at 1× with **Crop to grid**. Suggest the grid retaining the most area, using 2×2 for square sources. Allow all nine combinations of one to three columns and rows. Apply the suggestion once per new source so an asynchronous refresh cannot reset a manual choice.
4. Label tiles from 1, left to right and top to bottom. Show transparent padding against a checkerboard. Provide play and pause for GIF previews. Keep guide lines and numbering outside the exported pixels.

Desktop previews sample up to 36 frames with a maximum source dimension of 420 pixels. Use these as ceilings, then measure on the least capable supported phone. At 420×420, 36 RGBA frames alone occupy about 24 MiB before textures. Budget preview, decoder, export and existing [chat media](../../../crates/feather-android/src/media.rs) together. Reduce sampling or show one still frame under pressure. Release inactive textures and coalesce consecutive crop edits.

## 3. Edit and save presets

- **Crop.** Drag to reposition, pinch or use a labeled zoom control from 0.25× to 4×. Offer centering, Reset and Fit. Fit can add transparent padding. Show remaining cropping for extreme aspect ratios at minimum zoom.
- **Exact ratio.** Check the original width-to-height ratio against the selected grid using desktop's absolute tolerance of 0.03. Disable crop controls in this mode. On mismatch, show both ratios and offer a matching grid or Crop to grid.
- **Effects.** Start with no border or tint. Offer preset colors and validated six-digit RGB hex values. Allow 1–20 pixel borders and 0–100% overlay opacity. Apply the overlay and then the outer border or circular mask to the complete canvas before slicing. Circle requires a square grid. Explain a return to Square on a rectangular layout.
- **Presets.** Store named configurations in app-private `eicon_presets.json`, separate from chat favorites, LAN sync and ZIP backups. Preserve grid, pan, zoom, fit mode, shape, border and overlay. Exclude images and document grants. Support load, save, confirmed replacement and confirmed deletion. Validate old presets, preserve a malformed library for recovery and retain the last saved version after write failure.

## 4. Encode and deliver a complete grid

Freeze the source and configuration when Export starts. Choose a writable folder through the [document workflow](0.27-data.md). Propose a new empty subfolder for each export to protect existing numbered files and the original image. Show the file count, type and destination before writing.

Run one cancelable worker outside the chat session lock. Generate a canvas 100 pixels per column and row, then slice 100×100 tiles. For a 3×2 still image the first row is `1.png` through `3.png` and the second is `4.png` through `6.png`.

For GIFs, bound input bytes, dimensions, frame count, decoded memory and private scratch space. Desktop collects full frames before compression. On Android, process source frames incrementally and reuse bounded, reduced canvases for repeated attempts. Reject an over-budget job with a useful reason before exhausting available space. Record verified mobile limits during device testing.

Try smaller shared palettes before increasing the frame sampling step. Apply each attempt to the whole mosaic, summing skipped frame delays consistently. Preserve transparency and disposal behavior. Match desktop 0.15.1 `eicon_maker/process.rs` for timing. Treat a zero or invalid frame delay as 40 ms. Sum the delays represented by each sampled frame, including a short final group. Enforce a 20 ms minimum per group, round to the nearest centisecond and clamp to the GIF field range. Use the identical schedule for all tiles. Desktop exports loop indefinitely even when the input stops after a finite count. Show the chosen repeat behavior before export. Show progress per phase and check cancellation during decode, compression and output. Require every encoded tile to fit **499 × 1,024 bytes**. If any tile remains too large, identify it and offer another crop or a shorter source.

Stage and validate all tiles privately before copying. Verify actual output names, sizes and count. If access is revoked or storage fills midway, list completed and missing files and offer a retry in a fresh folder. Clean only temporary files owned by the job. After interruption, discard stale completions and never restart publication automatically.

On success, show the numbered layout, tile sizes and a folder action where supported. Only after publication can the user supply real eicon names in the [mosaic editor](../../../crates/feather-android/src/live/picker/manage.rs). Local filenames never enter a draft or the synced library automatically.

## Acceptance cases

| ID | Exercise | Expected result |
| --- | --- | --- |
| ES-1 | Select two identically named sources, rotate during loading, cancel a third selection | Latest valid preview and manual grid survive. No upload begins |
| ES-2 | Export a marked still across all nine grids, including a 3×2 overlay and border | Correct dimensions, row order, outer edges and seamless reconstruction |
| ES-3 | Try mismatched Exact ratio, extreme Fit and Circle on a rectangle | Clear corrective actions and accurate preview |
| ES-4 | Load an older preset, edit, restart, simulate failed deletion and inspect synced data | Settings round-trip, failed deletion is recoverable, private data stays local |
| ES-5 | Encode a variable-delay transparent animation crossing tile boundaries | Shared timing, no stale pixels and every tile within the byte limit |
| ES-6 | Cancel under memory pressure, revoke access mid-copy and retry beside existing files | Responsive chat, accurate partial status, original files intact and temporary resources released |
| ES-7 | Export a finite-loop GIF with a zero-delay frame, short delays and a final partial sampling group | All tiles follow the same rounded schedule and the chosen repeat policy |
| ES-8 | Select a large source with no declared size, exceed a scratch limit and cancel the retry | Bounded reads, no duplicate full-size buffers, clean staging and previous valid preview preserved |

**Exit evidence.** Compare decoded pixels and playback timing with desktop fixtures. Record peak memory, elapsed export time and cancellation behavior on a phone while chat is connected. Recheck [picker tests](../../../crates/feather-android/src/live/picker/tests.rs) for saved mosaics.
