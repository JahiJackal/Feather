# 0007 · Preserve readable BBCode across clients

Accepted · [Decision index](README.md)

## Context

A Feather message or profile can appear in Horizon, another client, notifications or history. A custom tag can expose encoded data or obscure the original message.

## Decision

Follow the [BBCode fallback rule](../compatibility/horizon.md#bbcode-fallback-rule). Keep extension data in the standard italic tag's parameter. Use an empty body for metadata and a readable body for visible content. Share the [layout pipeline](../features/bbcode.md#locate-the-failing-step) across views.

## Reasoning

An unaware renderer can display the intended words in italics. Shared preparation keeps nesting, wrapping, selection and spoiler identities consistent while allowing different parser modes.

## Consequences

Verify surrounding text and Unicode in an unaware renderer. Preserve ordinary italic tags and unknown versions. Raw sources remain readable, so keep secrets out of payloads.
