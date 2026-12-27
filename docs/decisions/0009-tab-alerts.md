# 0009 · Separate character alerts from general activity

Accepted · [Decision index](README.md)

## Context

Busy channels can keep an inactive character highlighted continuously. A user who enables frequent channel notifications still needs a way to notice a direct message or mention.

## Decision

Keep unread activity, notification counts and character alerts distinct. [Session totals](../../crates/fchat-core/src/session/conversations.rs) feed the window title and tab bar separately.

## Reasoning

The title can indicate general activity while a character tab identifies messages directed at that character. Console events and a channel's always-notify preference alone do not qualify.

## Consequences

Exercise the [notification matrix](../features/notifications.md#identify-the-affected-indicator) with two characters. Clearing a conversation should clear its contribution without changing unrelated alerts.
