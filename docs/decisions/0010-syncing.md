# 0010 Merge paired histories additively

**Status** Accepted

## Context

Two Feather installations may both log chats while disconnected. Horizon records have second-resolution timestamps and no shared message identifiers.

## Decision

[Syncing](../features/syncing.md) compares conversation prefixes and merges divergent logs by record content and occurrence count. Stage the result with a local day index. Keep pairing keys separate from portable backup contents.

## Consequences

Either computer can contribute older messages. Retries preserve duplicate counts and do not propagate deletions. Identical independent messages within one second cannot always be distinguished. Divergent conversations cost more bandwidth and memory to merge.
