# Android 0.28+ · Visualiser

[Tools overview](0.28-tools.md) · [Shared checks](delivery.md) · [Desktop Visualiser](../../features/visualiser.md) · [Metadata authoring](metadata.md)

**Proposed outcome — rank 20.** Build a measured comparison from a profile, saved character or manual input. Change views, inspect fine detail, then share an interactive comparison or an image. A recipient with no saved characters should be able to open the same comparison.

**[Ask the maintainer](delivery.md#when-to-ask-the-maintainer)** When a comparison is captured, which action should be most prominent on a phone, Save PNG, Copy image or Upload? Recommend Save PNG because it works offline. Keep uploading a separate explicit choice.

The existing [Android image viewer](../../../crates/feather-android/src/live/profile/viewer.rs) handles a single image. The proposed Visualiser needs a measured stage, reference objects, independent figure controls, a camera and a portable snapshot. Use the desktop 0.15.1 behavior as the comparison target.

## 1. Resolve measurements before drawing

Provide three entry points. **Tools → Visualiser** opens a manual comparison, including offline. A recognized [profile measurement](../../../crates/feather-ui/src/profile/measurements.rs) opens a populated comparison with its owner and label. A tapped chat preview opens a working copy of the shared comparison. Preserve the originating screen and scroll position. A received comparison must never modify the saved library automatically.

| Responsibility | Reference | Android work |
| --- | --- | --- |
| Working comparison | [State](../../../crates/feather-ui/src/visualiser/state.rs) and [resolution](../../../crates/feather-ui/src/visualiser/comparison.rs) | Keep the target, ordered figures, references, view selections, display options and camera together for the lifetime of the tool |
| Measured values | [Conversions](../../../crates/feather-ui/src/visualiser/measurements.rs), [views](../../../crates/feather-ui/src/visualiser/views.rs) and [volume](../../../crates/feather-ui/src/visualiser/volume.rs) | Share the calculations and unit limits with desktop before adapting layout |
| Saved characters | [Library](../../../crates/feather-ui/src/visualiser/saved_chars.rs) and [general settings](../../../crates/fchat-storage/src/settings.rs) | Save explicitly, confirm replacement or removal and load artwork lazily |
| Stage and references | [Layout](../../../crates/feather-ui/src/visualiser/stage.rs), [defaults](../../../crates/feather-ui/src/visualiser/defaults.rs) and [reference IDs](../../../crates/feather-ui/src/visualiser/references.rs) | Preserve reference meanings and labeled scale across screen sizes |

Support Length, Weight and Volume. Parse entries in the same units as desktop and show the normalized result before applying. Keep centimeters, kilograms and liters internally where applicable. Handle the supported unlimited volume option separately from invalid numeric input. Use the existing length range of 0.01 mm to 150,000 km. Retain the previous valid comparison when an edit is incomplete or invalid.

Follow the [scale decision](../../decisions/0008-visualiser.md). Figure resizing changes measurements. Zoom only changes the viewport. Preserve the figure multiplier across view changes. Width follows the effective length ratio after clamping. Ordinary positive mass uses the cube of that ratio. Preserve the specialized estimate for the anatomical view and cubic scaling of applicable finite volumes. Restoring a snapshot must apply already resolved values exactly once.

## 2. Make the stage usable on a phone

- Keep the stage visible above a collapsible figure list. On wide screens place the list beside it. Tapping either a figure or its row selects the same identity. Offer labeled Edit, Move and Remove actions. Keep selection and colors attached to the figure through reorder and removal.
- Offer manual additions, saved characters, profile sizes and reference objects. Reuse the desktop size-appropriate reference when starting a comparison. Let users remove or change it. Disable unsupported character views with a reason when measurements are missing.
- Preserve applicable vertical, opposite-sides and left-to-right layouts. Match [view kinds](../../../crates/feather-ui/src/visualiser/view_kind.rs) for standing figures, front and side views and the four foot poses. Separate stage orientation from model pose. Show readable values in the list even when a very small figure is difficult to tap.
- Expose the [stage options](../../../crates/feather-ui/src/visualiser/ui_options.rs) for cards, avatars, grid, ruler, ground line, target line and white, black or transparent background. Distinguish a theme-derived default from an explicitly selected or shared background.
- Use pinch and labeled zoom controls from 1× to 16×, drag to pan and Reset to fit. Normalize pan to the desktop range of −1 to 1 per axis. Preserve framing across rotation and keyboard changes. A two-finger gesture must never reorder a figure, close the tool or swipe to another character.

## 3. Validate rendering and memory

Start with silhouettes, labels and reference objects. Compare geometry to desktop before enabling linked artwork or models. Use [existing projection](../../../crates/feather-ui/src/visualiser/model.rs), [foot projection](../../../crates/feather-ui/src/visualiser/model/foot.rs) and their packaged assets. Preserve orthographic bounds, clipping and the desktop diameter reference. Keep circumference conversion in profile extraction so it happens once.

Prefer eligible linked images where desktop does. Offer the existing local model override. Keep model colors independent per figure and view, including skin, tip/base and nail/sole. **Match skin tone** derives accents. **Reset** restores the applicable source colors without changing library entries or global defaults. If a remote image fails, preserve measurements and offer an available local representation.

Prototype [visible detail tiles](../../../crates/feather-ui/src/visualiser/detail.rs) on the oldest supported device before choosing an Android cache budget. Desktop uses 512-pixel tiles and a 48 MiB cache. Measure combined memory with mobile chat and image caches active. Keep preview geometry for hit testing. Prioritize visible tiles, limit concurrent projection jobs, discard outdated completions and release textures on close. Fall back to the lower-detail projection under pressure. Test seams during pan, graphics surface recreation and repeated entry while receiving chat.

## 4. Share and recover safely

Reuse [snapshot encoding](../../../crates/feather-ui/src/visualiser/share.rs) and [inline preview behavior](../../../crates/feather-ui/src/visualiser/embed.rs). Share only the active mode, resolved figures, enabled image URLs, reference IDs, applicable model colors, display options and camera. Show what will be included. The saved character library stays outside the message. Its existing [paired-device sync](../../features/syncing.md) remains independent of sharing.

The [BBCode parser](../../../crates/fchat-bbcode/src/parser.rs) recognizes a nonempty trimmed FVIS payload up to 3,500 bytes. Enforce that boundary on the encoded payload separately from the final message byte limit. The [mobile renderer](../../../crates/feather-android/src/rich.rs) currently reduces comparisons to plain text. Preserve a tappable comparison node when valid and eligible, and keep the readable fallback when unavailable or too large.

Bound incoming payloads and validate dimensions, URLs and supported fields before allocating or fetching. Honor spoilers and the conversation embed policy. Use legacy defaults for absent optional colors and camera values. For malformed, unsupported or disabled comparisons keep the [readable italic summary](../../compatibility/horizon.md#bbcode-fallback-rule). Check the complete destination byte limit. Offer just the summary if necessary. Inserting a result updates the original draft and requires a separate Send action.

For image output, freeze the [prepared capture](../../../crates/feather-ui/src/visualiser/capture.rs) and crop to the stage. Reuse the identical scene for both transparent-background passes. Cancel on timeout, changed bounds or lost surface and offer retry. Preserve a local result if upload fails. Use the [Android media review flow](0.26-media.md#upload-settings-and-history) for explicit upload consent. Exclude captures from chat upload history and verify the original character and destination again before inserting a link.

Offer **Save PNG** through the [document dispatcher](0.20.1-foundations.md#first-consumers) and **Copy image** through an acknowledged native image clipboard action independently of upload. Use the same prepared stage capture for each. Exclude editor controls and unrelated screen content. Keep the result available after cancellation or failure and never fall back to a network upload. Check that a copied image remains readable by the receiving app for the supported handoff lifetime.

## Acceptance cases

| ID | Exercise | Expected result |
| --- | --- | --- |
| VIS-A | Enter mixed units, both length boundaries, invalid edits and a doubled ordinary figure | Desktop values agree. An unclamped doubled length gives eight times the ordinary mass |
| VIS-B | Change view and layout, reorder figures, remove one and reset its neighbor's palette | Stable selection, proportions, individual colors and pose |
| VIS-C | Zoom to 16×, pan across tile edges, rotate and return to 1× | Same measured values, stable framing and no seams |
| VIS-D | Open legacy and new snapshots on a second device with an empty library | Matching references and framing, defaults for omitted fields, no double scaling |
| VIS-E | Hide an image, disable embeds, conceal a spoiler and try malformed or oversized shares | No unintended URL transfer or fetch. Summary stays readable in Horizon |
| VIS-F | Capture transparency, rotate mid-capture, cancel upload and switch characters during completion | Correct crop or recoverable failure, no leaked screen content or misdirected link |
| VIS-G | Repeat model, bitmap and vector comparisons during live chat and close each | Bounded peak usage, released jobs and textures, responsive chat and preserved draft |
| VIS-H | Test payloads of 3,500 and 3,501 bytes and a valid payload whose complete message exceeds its own limit | Only eligible nodes open. Oversized content keeps a readable summary without an invalid parameter |
| VIS-I | Save and copy a transparent PNG offline, cancel selection, revoke access and fail clipboard delivery | Only the stage appears, results are accurate, retry remains available and no upload occurs |

**Exit evidence.** Compare [snapshot fixtures](../../../crates/feather-ui/src/visualiser/share_tests.rs) and [model tests](../../../crates/feather-ui/src/visualiser/model/tests.rs) across platforms. Record phone memory measurements and verify capture on actual Android graphics surfaces.
