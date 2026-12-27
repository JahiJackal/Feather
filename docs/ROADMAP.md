# Roadmap

[Developer index](INDEX.md) · [Known issues](KNOWN_ISSUES.md) · [Technical debt](TECHNICAL_DEBT.md)

These are proposed priorities for discussion. No release date or implementation commitment is implied. Promote an item to planned work when the maintainer selects it. Record completed work in the [changelog](../CHANGELOG.md).

## High priority · Cross-client compatibility fixtures

**Proposed.** Add a small, synthetic set of messages, profile descriptions and log pairs with expected Feather and Horizon results. Include invisible metadata, readable visualiser summaries, Unicode, an unknown formatting extension and overlapping log imports.

Start with the [fallback rule](compatibility/horizon.md#bbcode-fallback-rule) and [archive tests](../crates/fchat-storage/src/backup/tests.rs). A contributor should be able to rerun the cases without a real account, private chat data or an adjacent Horizon checkout. Record which client version produced each reference result.

## Medium priority · Repeatable memory comparison

**Proposed.** Make the [performance procedure](architecture/performance.md) reproducible with fixed chat, profile and image samples. Compare one and three tabs, repeated scrolling and post-eviction memory. Reuse `ImageCache::memory_stats` in [media.rs](../crates/feather-ui/src/media.rs).

Success means two runs on the same build report the workload, cache counts and process memory at the same checkpoints. Establish a baseline before setting a regression threshold.

## Medium priority · Visualiser interaction coverage

**Proposed.** Add a narrow-window regression case for [zoom and capture](features/visualiser.md#zoom-and-capture). At 760 × 520, exercise sidebar scrolling, zoom controls, figure selection, panning and the floating editor. Confirm that gestures reach the intended control and that sharing after zoom preserves measured values.

This is a coverage request from the earlier visualiser review. A layout defect has not been established.
