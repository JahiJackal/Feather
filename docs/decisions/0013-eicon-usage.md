# 0013 Count each device’s eicon uses once

**Status** Accepted

## Context

Two computers can use the same eicon once each and produce identical totals. Taking the larger total loses one use. Adding changes since the last pairwise sync can count a use twice when it reaches another computer through two different peers.

## Decision

Keep the ranked list for the picker. At [sync time](../features/syncing.md#settings-and-drafts), attribute new uses to the local installation. Merge each installation’s counter by maximum and sum the counters for each eicon. For an older shared checkpoint, give both copies of the common count the same origin.

## Consequences

Forwarding a counter through another computer or retrying a transfer preserves the count. Metadata grows with the number of installations using each eicon and travels with native backups. Two old libraries with no common checkpoint have no record of which uses overlap. The first sync treats those counts as independent.
