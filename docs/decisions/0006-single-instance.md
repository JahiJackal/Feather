# 0006 · Identify a running release by executable content

Accepted · [Decision index](README.md)

## Context

Frequent development builds can carry the same version string. A version-only check can send a launch to an older executable and hide the changes being tested.

## Decision

[Instance detection](../../crates/feather-ui/src/instance/mod.rs) fingerprints the executable. A matching release signals the existing window. Debug and developer builds bypass forwarding and listening.

## Reasoning

Identical release copies should focus the same window. A rebuild with different bytes should launch independently without a version bump.

## Consequences

Test identical copies, distinct binaries with the same version and a relaunch after exit. Independent builds can still use the same data directory. See [build variants](../development/building.md#choose-a-build).
