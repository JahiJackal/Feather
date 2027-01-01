# 0015 · Batch shared size changes into readable actions

Accepted · [Decision index](README.md)

## Context

Both participants can resize the same figure. Sending a private message per click would interrupt conversation and compete with the chat throttle.

## Decision

After both people opt in to [Shared Visualization](../features/shared-visualiser.md), collect five seconds of local edits into one readable action. Use the [italic metadata convention](0007-bbcode.md) to carry absolute heights and per-figure revisions. Keep the automatic queue separate from draft recovery.

## Reasoning

A fixed window gives continuous adjustments a predictable send time. Absolute measurements avoid multiplying a figure twice on duplicate delivery. Independent revisions allow simultaneous adjustments to different figures. A visible action preserves the event in chat history.

## Consequences

Both clients must enforce resize permissions and ignore stale sessions. Each side may preview different sizes until delivery. Sending to the local connection cannot confirm that the other client applied the change. Disconnection pauses automatic sends. Preserve hidden action tags in ordinary DM logs to recover a confirmed comparison for 12 hours after its latest activity. Recovery requires both sides of the handshake and queues no messages. With logging disabled, only the running character session can retain the comparison.
