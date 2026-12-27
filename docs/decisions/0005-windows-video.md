# 0005 · Package FFmpeg for each Windows edition

Accepted · [Decision index](README.md)

## Context

A video that plays on a developer's Linux machine can fail on a Windows machine without FFmpeg. A portable download also needs to travel as a single executable.

## Decision

The regular ZIP ships the helper and license alongside Feather. [Portable startup and playback](../../crates/feather-ui/src/portable/mod.rs) extract embedded resources on demand. Both editions use the same decoder path for previews and full playback.

## Reasoning

The regular edition can launch the helper directly. The portable edition avoids requiring users to manage adjacent files, at the cost of a larger executable and temporary extraction.

## Consequences

Keep update assets edition-specific. Test on a machine without system FFmpeg and check preview, seek and audio. Include the corresponding source archive in the [release](../development/releasing.md#verify-the-published-assets).
