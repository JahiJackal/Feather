# Feather architecture

Feather is a native Rust F-Chat 2.0 desktop client using egui, eframe and Tokio.
Use the [developer index](docs/INDEX.md) for feature paths. Follow the guide for the change you are making.

## Workspace Crates

| Crate | Owns |
| --- | --- |
| `feather-ui` | Desktop executable, platform setup, views, background tasks and media |
| `feather-android` | [Android preview](docs/platforms/android.md) with a native composer and one shared-core chat session per connected character |
| `feather-sync` | [Local network syncing](docs/features/syncing.md) discovery, pairing, encrypted transfer and device list UI |
| `fchat-core` | Character sessions, conversations, matching and shared server state |
| `fchat-storage` | Preferences, drafts, credentials, logs and backups |
| `fchat-protocol` | F-Chat wire commands, F-List API and site data |
| `fchat-bbcode` | Parsing and text transformations |

The desktop UI imports all four libraries. Core imports storage, protocol and BBCode. Storage also imports protocol. See [dependencies and startup](docs/architecture/overview.md).

## Shared vs. Per-Character State

`FeatherApp` shares preferences and caches. Each server host shares presence and recent ads. Each connected character owns a `ChatSession`. Each tab owns chat controls and parks its character dialogs when inactive. Use stable tab IDs for delayed work. See [state ownership and persistence](docs/architecture/state-management.md).

## UI & Event Loop Flow

Each update prepares the frame, polls background work, ticks all connected sessions, renders the tab bar and active view, then handles dialogs, overlays and maintenance. Capture the originating tab and conversation before starting asynchronous work. Validate both when the result arrives. See [event flow](docs/architecture/event-flow.md).

## Memory and rendering

Check [cache ownership and eviction](docs/architecture/caching.md) before changing retention. Use [performance checks](docs/architecture/performance.md) to distinguish first-open costs from repeated work.

## Tracking down BBCode rendering differences

Check the parser mode before changing layout. Chat and profile views accept different tags. The [BBCode guide](docs/features/bbcode.md) maps symptoms to parsing, preparation, drawing and selection tests.

## Key Invariants & Gotchas

- **Dialogs** — Use [shared modal surfaces](crates/feather-ui/src/modals/surface.rs). Center the title with a close button. Use header tabs for two sections and sidebar navigation for three or more.
- **Hover cards** — Paint through `ctx.layer_painter` on the tooltip layer. Even a noninteractive egui area can register widget rectangles that intercept clicks or cause flicker.
- **Inline styles** — Batch adjacent styled runs in one `LayoutJob` to preserve wrapping and BBCode selection.
- **Visualiser** — Keep saved libraries local. Check [measurement and sharing rules](docs/features/visualiser.md) before changing projections or exports.
- **Linux credentials** — The native kernel keyring is volatile across reboots. Preserve the owner-only (`0600`) `.cred_<account>` file in the data directory.
- **Horizon compatibility** — Preserve binary log pairs, v2 ZIP round trips and legacy `fchat-rs` and `horizon-rs` data-directory fallbacks.
