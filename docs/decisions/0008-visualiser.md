# 0008 · Separate measured scale from visualiser zoom

Accepted · [Decision index](README.md)

## Context

A user can change a character's size, switch to a different view or zoom in to inspect detail. Only the first action should change the underlying comparison scale.

## Decision

Carry the character's multiplier across views. Resolve actual dimensions in [comparison.rs](../../crates/feather-ui/src/visualiser/comparison.rs) before sharing. Use [visible detail tiles](../../crates/feather-ui/src/visualiser/detail.rs) for enlarged vectors and models while preserving preview geometry for picking.

## Reasoning

A recipient can reconstruct the measured scene without the sender's saved library. Drawing visible regions bounds the cost of zooming in on large projections.

## Consequences

Test changing units, switching views and reopening a share on a fresh profile. Verify zoom leaves dimensions unchanged. Preserve the [model cutoff](../features/visualiser.md#images-and-3d-models) because attachment geometry lies outside the measured length.
