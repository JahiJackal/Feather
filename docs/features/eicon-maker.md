# Tools menu and Eicon Studio

[Developer index](../INDEX.md) · [Eicons](eicons.md) · [Visualiser](visualiser.md)

## Top-bar Tools menu

The [Tools dropdown](../../crates/feather-ui/src/app/tools_menu.rs) in the [top tab bar](../../crates/feather-ui/src/app/tab_bar.rs) is sized dynamically to fit its labels and descriptions:

- **Visualiser** — opens the Measurement Visualiser (`open_general_visualiser`).
- **Eicon Studio** — opens the centered Eicon Studio modal (`ActiveModal::EiconMaker`), available whether signed in or on the login/character-select screens.
- **BBCode Editor** — opens the centered Profile & Guestbook BBCode Editor modal (`ActiveModal::BbcodeEditor`), available whether signed in or on the login/character-select screens. See [BBCode Editor](bbcode.md#profile-and-guestbook-bbcode-editor).
- **Profile Metadata** — opens the [metadata editor](profile-metadata.md) for the active character or an offline draft.

## Creating eicons and grids

The [Eicon Studio UI](../../crates/feather-ui/src/eicon_maker/ui.rs) accepts `.gif`, `.png`, `.jpg`, `.jpeg`, and `.webp` files via **Browse** or drag-and-drop onto the open modal. Format detection is automatic (checking GIF header bytes and file extension) with no manual GIF/Image mode toggle.

- **Auto-grid & layouts**: When a file is selected or dropped, [canvas geometry](../../crates/feather-ui/src/eicon_maker/canvas.rs) automatically selects the grid layout (`2x2`, `3x2`, `2x3`, `2x1`, `1x2`, `3x1`, or `1x3`) that crops the picture the least (`2x2` for square `1:1` inputs). All 9 layouts (`1x1` through `3x3`) remain selectable manually. Each output tile is `100×100` pixels (`1.gif`..`N.gif` or `1.png`..`N.png`), saved by default to `eicon_output_<grid>` (GIF) or `eicon_image_output_<grid>` (Image) next to the input file unless a custom output folder is chosen.
- **Fit**: **Crop to grid** is the default and lets users drag directly on the live preview to pan and adjust crop zoom (`0.25×–4.0×`, plus a one-click **Fit** button to zoom out below `1.0×` with transparent padding so the full image fits inside any grid). **Exact ratio** enforces the selected grid aspect ratio within `0.03` tolerance.
- **Frame, border and overlay**: Canvas processing resizes with Lanczos3, composites any color overlay (`0–100%`), applies **Square** outer borders (`1–20` px) or **Circle** masking + circular borders (square grids only), and slices the full canvas into `100×100` tiles.
- **Compression**: [Export processing](../../crates/feather-ui/src/eicon_maker/process.rs) and [Median-Cut quantization](../../crates/feather-ui/src/eicon_maker/quantize.rs) iterate `frame_step` (`1, 2, 3, 4, 5, 6, 8, 10`) and shared global palette sizes (`256` down to `16`) until every tile fits under `499 KB`, streaming attempt sizes to the live log with cancellation support.

## State, preview memory and presets

- [Modal state](../../crates/feather-ui/src/eicon_maker/state.rs) lives on `ModalStates` so configuration and logs persist across character tab switches during a session.
- [Preview rendering](../../crates/feather-ui/src/eicon_maker/preview.rs) decodes a capped preview off the UI thread and releases GPU textures in `release_unused_media` whenever the Eicon Studio modal closes.
- [Presets](../../crates/feather-ui/src/eicon_maker/presets.rs) are stored as `eicon_presets.json` in Feather's data directory and remain compatible with legacy `eiconmaker.py` JSON files.

## Verification

Run the focused unit/layout tests and doc checker:

```sh
cargo test -p feather-ui eicon_maker
python3 scripts/check_docs.py
```

The [test suite](../../crates/feather-ui/src/eicon_maker/tests.rs) verifies 2×2 Circle GIF export under 499 KB, 3×2 Square PNG export with borders and overlays, auto-grid selection across aspect ratios, default Crop vs. Exact ratio validation, Circle non-square rejection, Median-Cut palette quantization with transparency, `eicon_presets.json` round trips, and modal column geometry across font sizes.
