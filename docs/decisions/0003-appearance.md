# 0003 · Keep appearance after profile eviction

Accepted · [Decision index](README.md)

## Context

Chat rows need custom portraits and name colors long after the full profile viewer closes. Keeping complete profiles indefinitely makes the cost grow with every profile opened.

## Decision

Bound the [full profile cache](../../crates/feather-ui/src/profile/cache.rs). Store resolved portrait URLs and name colors separately through [appearance storage](../../crates/feather-ui/src/media/appearance.rs). Update the remembered values on a successful profile response.

## Reasoning

This lets Feather reclaim profile data and decoded images independently. An eviction or failed fetch gives no evidence that the character removed a customization.

## Consequences

Test eviction, restart, failed reload and a successful profile edit that removes an override. Concurrent writers must preserve each other's updates. See [cache lifetimes](../architecture/caching.md#profiles-and-appearance).
