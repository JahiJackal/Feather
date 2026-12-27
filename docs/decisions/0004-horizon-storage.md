# 0004 · Keep Horizon data exchange reversible

Accepted · [Decision index](README.md)

## Context

People move existing histories into Feather and may later return to Horizon. Messages, display names and calendar boundaries all matter to the receiving client.

## Decision

Keep binary message and day-index pairs compatible. Export Horizon v2 entries alongside Feather-specific settings. Preserve older data roots and keep drafts independent of the log location.

## Reasoning

The index enables day lookup and backward reads depend on record lengths. A successful local read alone cannot establish that the other client can use an export.

## Consequences

Keep paired files consistent during [restore](../../crates/fchat-storage/src/backup/log_restore.rs). Test both [round-trip directions](../compatibility/horizon.md#verify-a-round-trip), including overlapping history. Document field changes in [data formats](../compatibility/data-formats.md).
