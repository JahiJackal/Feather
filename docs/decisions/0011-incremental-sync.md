# 0011 Skip unchanged histories between monthly checks

**Status** Accepted

## Context

Reading and hashing every conversation every five minutes makes routine sync expensive for large libraries. Each peer can change a different subset while offline.

## Decision

Keep a [checkpoint](../features/syncing.md#incremental-and-monthly-checks) per paired device. Compare local size and modification time and select the union of changed conversation identifiers. Commit matching generations after a successful exchange. Perform a full check monthly, when requested or when the baseline is unreliable.

## Consequences

Routine work scales with file count plus the bytes in changed histories. Preserved timestamps on same-size edits can delay detection until a full check. A one-sided checkpoint write causes the next session to recheck all histories. Both peers must speak the incremental protocol.
