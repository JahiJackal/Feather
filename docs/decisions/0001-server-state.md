# 0001 · Share presence per server

Accepted · [Decision index](README.md)

## Context

Several characters can connect to the same host. Each receives overlapping character lists, sign-outs and advertisements. A separate copy of every online character per tab would increase memory and leave multiple versions of the same presence information.

## Decision

Keep presence and the bounded recent-ad history in [SharedServerState](../../crates/fchat-core/src/shared_state.rs), keyed by host on the app. Sessions keep their own channel membership, friends, ignores and unread state.

## Reasoning

A sign-out on one connection cannot establish that the other connections have gone away. The shared host tracks which characters remain connected.

## Consequences

Test two tabs on the same host. Disconnect one and check that presence survives until the last one disconnects. Verify duplicate ads from several rooms occupy one slot. See [state ownership](../architecture/state-management.md#sharing-server-data).
