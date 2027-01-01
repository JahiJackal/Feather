# Feather developer index

Start with [project conventions](../AGENTS.md) and the [architecture overview](../ARCHITECTURE.md).
Pick the row closest to the change. The links lead to existing guides or source files.
For a bug, check nearby tests for the expected behavior before following calls into other crates.

## Decisions and planning

| Task | Where to start |
| --- | --- |
| Understand why a constraint exists | [Architecture decisions](decisions/README.md) |
| Explore proposals or possible future features | [Roadmap](ROADMAP.md) |
| Plan Android parity with desktop | [Release map and 22 feature gaps](platforms/android/README.md) · [0.20.1 Foundations](platforms/android/0.20.1-foundations.md) · [When to ask the maintainer](platforms/android/delivery.md#when-to-ask-the-maintainer) · [Shared checks](platforms/android/delivery.md) |
| Plan Android discovery, campaigns, history or social features | [0.21 Discovery](platforms/android/0.21-discovery.md) · [0.22 Advertising](platforms/android/0.22-advertising.md) · [0.23 Chat and safety](platforms/android/0.23-chat.md) · [0.24 Social and rooms](platforms/android/0.24-social.md) |
| Plan Android preferences, media, data or creative tools | [0.25 Settings](platforms/android/0.25-settings.md) · [0.26 Media](platforms/android/0.26-media.md) · [0.27 Data and updates](platforms/android/0.27-data.md) · [0.28+ Creative tools](platforms/android/0.28-tools.md) |
| Plan a refactor | [Technical debt](TECHNICAL_DEBT.md) |
| Check a known failure or limitation | [Known issues](KNOWN_ISSUES.md) |
| Add a guide, record a decision or hand off unfinished work | [Maintaining documentation](development/documentation.md) |

## Application and state

| Task | Where to start |
| --- | --- |
| Find the owning crate or trace startup | [Dependencies and startup](architecture/overview.md) |
| Switch characters or isolate tab state | [State ownership](architecture/state-management.md), [tabs](../crates/feather-ui/src/app/tabs.rs), [dialog state](../crates/feather-ui/src/modals/state.rs) |
| Trace a UI action or background result | [Event flow](architecture/event-flow.md), [event handlers](../crates/feather-ui/src/app/events/), [frame loop](../crates/feather-ui/src/app/frame.rs) |
| Build a modal or change its layout | [UI conventions](../ARCHITECTURE.md#key-invariants--gotchas), [modal surfaces](../crates/feather-ui/src/modals/surface.rs) |
| Investigate RAM or rendering costs | [Performance checks](architecture/performance.md), [cache lifetimes](architecture/caching.md) |
| Trace cache implementations | [Shared server state](../crates/fchat-core/src/shared_state.rs), [media caches](../crates/feather-ui/src/cache/), [feed cache](../crates/feather-ui/src/chat/feed/cache.rs) |

## Feature guides

| Task | Start here |
| --- | --- |
| Debug sending, layout or scroll jumps | [Chat](features/chat.md) |
| Fix conversation identity, history or sidebar order | [Conversations](features/conversations.md) |
| Browse, join or leave a room | [Channels](features/channels.md) |
| Trace unread counts, character tabs, desktop alerts or sounds | [Notifications](features/notifications.md) |
| Recover unsent chat or RP ad text | [Drafts](features/drafts.md) |
| Change picker focus, search, pins or mosaics | [Eicons](features/eicons.md) |
| Trace a tag, dropdown, alignment or copied selection | [BBCode](features/bbcode.md) |
| Change profile navigation, galleries or public friends | [Profiles](features/profiles.md) |
| Investigate compatibility ratings or Compare Kinks | [Matching](features/matching.md) |
| Edit profile metadata, gallery fields or generated tags | [Profile metadata](features/profile-metadata.md) |
| Diagnose missing images, video quality or FFmpeg | [Media](features/media.md) |
| Change measurements, zoom, model views or shared comparisons | [Visualiser](features/visualiser.md) |
| Add a preference or trace a missing edit | [Settings](features/settings.md) |
| Change palette fields or theme JSON | [Themes](features/themes.md) |
| Migrate Horizon data, restore a ZIP or schedule backups | [Manage Data](features/backups.md) |
| Pair computers or merge logs over a local network | [Syncing](features/syncing.md) |

## Data and compatibility

| Task | Where to start |
| --- | --- |
| Trace a message or connection | [Session lifecycle](../crates/fchat-core/src/session/mod.rs), [incoming events](../crates/fchat-core/src/session/incoming/), [outgoing messages](../crates/fchat-core/src/session/outgoing.rs) |
| Add BBCode that remains readable in other clients | [BBCode fallback rule](compatibility/horizon.md#bbcode-fallback-rule) |
| Check Horizon imports, exports and round trips | [Horizon compatibility](compatibility/horizon.md) |
| Inspect settings, drafts, log records, indexes or ZIP entries | [Persistent data formats](compatibility/data-formats.md) |
| Trace API tickets, profile requests or WebSocket commands | [F-List integration](compatibility/flist-api.md) |

## Development and distribution

| Task | Start here |
| --- | --- |
| Choose build options and locate output | [Building](development/building.md) |
| Run focused checks or reproduce CI | [Testing](development/testing.md) |
| Diagnose a build, startup or staging issue | [Troubleshooting](development/troubleshooting.md) |
| Prepare a tag, publish or verify assets | [Releasing](development/releasing.md) |
| Build the ARM64 APK and test live or offline chat | [Android](platforms/android.md) |
| Set up dependencies, reinstall or check AppImage behavior | [Linux](platforms/linux.md) |
| Build regular or portable editions, use Wine or sync the VM | [Windows](platforms/windows.md) |
| Diagnose Windows Alt+numpad input | [Alt codes](platforms/windows.md#alt-codes) |
| Package the universal app or check the Mac upload | [macOS](platforms/macos.md) |
| Review contribution rules and release history | [Contributing](../CONTRIBUTING.md), [changelog](../CHANGELOG.md) |
