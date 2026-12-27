# 0002 · Route delayed results by stable tab ID

Accepted · [Decision index](README.md)

## Context

The same PM partner can appear on two characters. Switching or reordering tabs while a picker is open changes the active index before its result arrives.

## Decision

Use a stable [tab ID](../../crates/feather-ui/src/app/tabs.rs) and the relevant conversation key or request ID. Park character dialogs with their owner. Resolve the destination again on completion and discard stale results.

## Reasoning

An index identifies a position. A conversation key identifies a destination only within its session. Logout must retire the identity even if the tab slot stays open.

## Consequences

Check the [upload flow](../architecture/event-flow.md#uploading-an-image) and [tab tests](../../crates/feather-ui/src/app/tabs/tests.rs). Exercise reorder, switch and logout before completion. A delayed action must never edit a different character's draft.
