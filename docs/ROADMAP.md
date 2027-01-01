# Roadmap

[Developer index](INDEX.md) · [Known issues](KNOWN_ISSUES.md) · [Technical debt](TECHNICAL_DEBT.md)

These are proposed priorities for discussion. No release date or implementation commitment is implied. Promote an item to planned work when the maintainer selects it. Record completed work in the [changelog](../CHANGELOG.md).

## Android desktop feature parity

**0.21 in development.** The [Android release map](platforms/android/README.md) assigns 22 gaps between Android 0.20 and desktop 0.15.1 to milestones from 0.21 through 0.28+. Each plan describes the user flows, shared desktop dependencies, mobile adaptations, persistence and acceptance cases. Start with the [shared implementation and verification plan](platforms/android/delivery.md). See the [Android platform guide](platforms/android.md) for what the preview already supports.

## High priority · Cross-client compatibility fixtures

**Proposed.** Add a small, synthetic set of messages, profile descriptions and log pairs with expected Feather and Horizon results. Include invisible metadata, readable visualiser summaries, Unicode, an unknown formatting extension and overlapping log imports.

Start with the [fallback rule](compatibility/horizon.md#bbcode-fallback-rule) and [archive tests](../crates/fchat-storage/src/backup/tests.rs). A contributor should be able to rerun the cases without a real account, private chat data or an adjacent Horizon checkout. Record which client version produced each reference result.

## Medium priority · Repeatable memory comparison

**Proposed.** Make the [performance procedure](architecture/performance.md) reproducible with fixed chat, profile and image samples. Compare one and three tabs, repeated scrolling and post-eviction memory. Reuse `ImageCache::memory_stats` in [media.rs](../crates/feather-ui/src/media.rs).

Success means two runs on the same build report the workload, cache counts and process memory at the same checkpoints. Establish a baseline before setting a regression threshold.

## Medium priority · Visualiser interaction coverage

**Proposed.** Add a narrow-window regression case for [zoom and capture](features/visualiser.md#zoom-and-capture). At 760 × 520, exercise sidebar scrolling, zoom controls, figure selection, panning and the floating editor. Confirm that gestures reach the intended control and that sharing after zoom preserves measured values.

This is a coverage request from the earlier visualiser review. A layout defect has not been established.

## Future feature · Visualiser 3D bones, blendshapes and profile metadata customization

**Proposed.** Extend the [Visualiser](features/visualiser.md#images-and-3d-models) 3D models with **blendshapes (morph targets)** and **bones (skeletal rigging/skinning)** so users can customize model shape, proportions and poses beyond uniform/axial scaling and colors, and publish those parameters through [F-List Profile Metadata](features/profile-metadata.md) (`[i=fpm1://...][/i]`) and shared visualiser snapshots (`[i=fvis1://...]`).

### Current baseline

The current 3D model pipeline does **not** support bones or blendshapes:

- **Asset format:** Embedded static Wavefront `.obj` meshes (`johnson.obj` and `foot.obj` in `crates/feather-ui/assets/visualiser/`) loaded via `include_str!`. Parsers in [raster.rs](../crates/feather-ui/src/visualiser/model/raster.rs) and [foot.rs](../crates/feather-ui/src/visualiser/model/foot.rs) read only `v` (positions), `vn` (normals), `vt` (UVs), `f` (faces) and `g` (groups). Wavefront `.obj` has no representation for skeletons, skin weights or morph targets.
- **Rendering pipeline:** A custom CPU orthographic triangle rasterizer ([raster.rs](../crates/feather-ui/src/visualiser/model/raster.rs)) bakes static views into cached `egui` 2D textures ([model.rs](../crates/feather-ui/src/visualiser/model.rs)).
- **Supported adjustments today:** Whole-mesh rigid Euler rotations (`pitch`/`yaw`/`roll`), mirroring (`flip`), plane cropping (`BASE_CUTOFF` / `ankle_cut`), non-uniform axial scaling (length vs. width/girth) and 3-tone color/material shading.

### Technical feasibility and approach

Because the rasterizer already transforms vertex `positions` and `normals` on the CPU immediately before orthographic projection:

- **Blendshapes (morph targets):** Lightweight to add on top of the current CPU pipeline. Either load a `.glb`/`.gltf` asset (for example via the `gltf` crate) or store exported morph-target deltas, then accumulate weighted `position` and `normal` deltas before projecting into the existing `Surface` cache.
- **Bones (skeletal skinning):** Requires moving from `.obj` to a rigged format (such as `.glb`/`.gltf`), loading the joint hierarchy, inverse bind matrices and per-vertex joint indices/weights, and running a CPU linear-blend-skinning pass before projection.
- **Cache keys:** Include quantized morph weights and bone pose parameters in the projection cache keys in [model.rs](../crates/feather-ui/src/visualiser/model.rs) so cached orthographic surfaces and shaded textures stay bounded and reuse work across frames.

### Profile metadata and sharing integration

- **Profile metadata:** Expose selected bone/blendshape sliders in the [FPM wizard](../crates/feather-ui/src/settings/fpm_tab.rs) and serialize compact numeric parameters under `feather`-prefixed keys in [fpm.rs](../crates/fchat-protocol/src/fpm.rs), keeping records well within the 2,048-code-point payload limit and the [BBCode fallback rule](compatibility/horizon.md#bbcode-fallback-rule).
- **Visualiser sharing:** Carry resolved customization parameters as optional fields in [share.rs](../crates/feather-ui/src/visualiser/share.rs) so older snapshots and clients without those fields continue to decode cleanly using default neutral shapes/poses.
