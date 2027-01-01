# Visualiser comparisons, zoom and sharing

[Developer index](../INDEX.md) · [BBCode fallback rule](../compatibility/horizon.md#bbcode-fallback-rule) · [Profile inputs](profiles.md) · [Media](media.md) · [Shared Visualization in DMs](shared-visualiser.md)

## Follow a comparison

1. [VisualizeState](../../crates/feather-ui/src/visualiser/state.rs) holds the current comparison. [Stage modes](../../crates/feather-ui/src/visualiser/stage.rs) select length, weight or volume. A character's [view](../../crates/feather-ui/src/visualiser/view_kind.rs) determines the depicted subject and orientation. A stage layout determines how figures are arranged.
2. [Measurements](../../crates/feather-ui/src/visualiser/measurements.rs) convert displayed units to centimeters. The [length parser](../../crates/fchat-protocol/src/fpm/length.rs) defines the range from 0.01 mm to 93 billion light-years. [View calculations](../../crates/feather-ui/src/visualiser/views.rs) handle resized dimensions and weight. Figure scale changes measurements. Camera zoom changes the viewport.
3. [Comparison](../../crates/feather-ui/src/visualiser/comparison.rs) resolves figures for the dialog and inline previews. Inspect the resolved size, URL and model tones before editing the renderer. Dialog resolution can use local settings and saved characters. Inline resolution uses the shared data and default settings.
4. When adding [reference objects](../../crates/feather-ui/src/visualiser/references.rs), preserve existing IDs. Snapshots store those IDs, so changing one can reinterpret old messages. [Smart defaults](../../crates/feather-ui/src/visualiser/defaults.rs) select a single built-in reference object per length or weight bracket (and for phallic/foot views). Hovering any removable figure on the dialog stage shows a highlight and one-click remove badge via [hover.rs](../../crates/feather-ui/src/visualiser/hover.rs).

## Astronomical sizes

Open **Macro** for the Sun, planetary orbits, the Oort Cloud, nebulae, the Milky Way, galaxy groups and the observable universe. The [measurement notes](../../crates/feather-ui/assets/silhouettes/MEASUREMENTS.md#beyond-jupiter) explain which span each silhouette represents.

Select **AU** for astronomical units or **ly** for light-years. **kly**, **Mly** and **Gly** represent thousands, millions and billions of light-years. The same units work in chat measurements, visualiser links, profile size presets and shared comparisons. A ruler uses one unit across its astronomical ticks. Figures smaller than two pixels still occupy two pixels so they remain selectable.

To check the upper limit, open a comparison from `93 Gly`. The observable universe should appear at the same height. Share the comparison and reopen it to check the height and reference. Older Feather versions may clamp large values or omit unfamiliar references.

## Scale across views

A character keeps the same size multiplier when switching views. Width follows the effective length ratio after clamping. Ordinary positive mass scales with the cube of that ratio. The penis view recalculates its estimate from the resized measurements. Applicable volume values in liters scale with the cube of the multiplier.

Shares contain resolved measurements. Applying the sender’s multiplier again on restore would resize the character twice. Check the [editor tests](../../crates/feather-ui/src/visualiser/editor/controls.rs) and the [scale decision](../decisions/0008-visualiser.md) when changing this behavior.

## Images and 3D models

In **UI Options → 3D model colors**, each visible model has its own skin and accent controls. **Match skin tone** derives tip and base or nail and sole colors from the current skin. **Reset** discards edits for that model and restores its shared, profile or default colors. The two model types keep separate palettes through view changes. Edits travel with reordered inputs and are included in shared comparisons. They leave saved characters and the defaults in Settings unchanged.

The dialog prefers a linked image for a phallic figure. Without one it uses the model. The user can switch a linked figure to 3D locally. An active URL clears model tones in the resolved comparison. Saved character textures load on demand and are released when the visualiser and its settings close.

- [Model projection](../../crates/feather-ui/src/visualiser/model.rs) uses orthographic views of `assets/visualiser/johnson.obj`. Clip the bottom 25% before measuring, computing bounds or building outlines. The remaining 75% spans the requested length. The reference diameter uses the cross-section at Z = 0. [Profile extraction](../../crates/feather-ui/src/profile/measurements.rs) already converts circumference to diameter.
- [Skin tone extraction](../../crates/feather-ui/src/profile/skin_tone.rs) uses the first recognized color in the profile field. Feather keeps its natural skin swatches and accepts SVG color names, including spaced and hyphenated names such as light sky blue. Measurement actions carry the profile owner separately from the display label, including links in prose without a structured measurement. Explicit profile metadata can override skin and nail colors. The [packing example](../../crates/feather-ui/examples/pack_visualiser.rs) combines the normal map and three mask alphas into `material.png`.
- [Foot projection](../../crates/feather-ui/src/visualiser/model/foot.rs) distinguishes sole, top, upright side and resting side poses. Check the pose and stage orientation independently when a preview appears rotated.
- Static `.obj` models do not currently support bones or blendshapes; see the [future 3D customization proposal](../ROADMAP.md#future-feature--visualiser-3d-bones-blendshapes-and-profile-metadata-customization) for planned rigging, morph-target and profile metadata integration.

## Zoom and capture

[Zoom controls](../../crates/feather-ui/src/visualiser/zoom.rs) clamp the stage between 1× and 16× and store normalized camera pan (`[-1, 1]` per axis) so the viewport stays covered and keeps the same framing across dialog sizes and inline embeds. [Detail rendering](../../crates/feather-ui/src/visualiser/detail.rs) uses visible 512 px tiles for SVGs and model projections with a 48 MiB cache and one texel of internal edge padding. Preview geometry still drives picking and outlines. Enlarging a bitmap remains limited by its source pixels.

For blur or seams, compare a vector, a model and a bitmap at the same zoom. Pan across a tile boundary, then check [capture](../../crates/feather-ui/src/visualiser/capture.rs) at that position. The regression test in `detail.rs` checks tile reuse during capture.

## Sharing and compatibility

[Snapshot encoding](../../crates/feather-ui/src/visualiser/share.rs) uses `[i=fvis1://<base64url>]<summary>[/i]`. Export the active comparison, optional camera zoom/pan (`z`, `p` when zoomed past 1×), and enabled images only. Keep the saved library local. For model-backed figures omit inactive image URLs and share resolved colors through the optional `rgb` field. Older snapshots without colors or camera fields use defaults.

[Inline previews](../../crates/feather-ui/src/visualiser/embed.rs) use smaller projections, apply the shared camera zoom and pan, and respect the conversation's embed policy. To debug a mismatch, compare the resolved dialog figure, exported snapshot, decoded figure and inline rendering in order.

Use [round-trip tests](../../crates/feather-ui/src/visualiser/share_tests.rs) for legacy payloads, micro and macro references, foot poses, model colors and private URLs. [Model tests](../../crates/feather-ui/src/visualiser/model/tests.rs) cover clipping and cache release. [BBCode tests](../../crates/feather-ui/src/bbcode/render/tests.rs) cover narrow previews, media permissions and capture recovery.
