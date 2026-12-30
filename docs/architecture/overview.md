# Workspace and startup

[Developer index](../INDEX.md) · [Architecture essentials](../../ARCHITECTURE.md)

Feather builds one native desktop executable, `feather`. The crate that owns a change depends on what the change means to the application.

## Direct workspace dependencies

| Crate | Imports from this workspace | Responsibilities |
| --- | --- | --- |
| [feather-ui](../../crates/feather-ui/Cargo.toml) | All libraries including feather-sync | egui views, platform integration, background work, media and rendering |
| [feather-android](../../crates/feather-android/Cargo.toml) | All libraries including feather-sync | [Android](../platforms/android.md) login, character grid, avatars, channel navigation, chat feed, LAN sync and native composer |
| [feather-sync](../../crates/feather-sync/Cargo.toml) | fchat-storage | [Local network syncing](../features/syncing.md) discovery, SPAKE2/Noise transport and shared device list UI |
| [fchat-core](../../crates/fchat-core/Cargo.toml) | fchat-protocol, fchat-bbcode, fchat-storage | Session behavior, conversation state, commands, matching and ad coordination |
| [fchat-storage](../../crates/fchat-storage/Cargo.toml) | fchat-protocol | Settings, credentials, drafts, Horizon logs, backups and migration |
| [fchat-protocol](../../crates/fchat-protocol/Cargo.toml) | None | F-Chat wire types and commands, F-List REST and site requests, profile metadata |
| [fchat-bbcode](../../crates/fchat-bbcode/Cargo.toml) | None | Chat and standard parsers, safe truncation, notification text and mosaic parsing |

Run `cargo tree --workspace --depth 1` from the repository root to inspect direct dependencies after a manifest change.

## Startup order

1. [main.rs](../../crates/feather-ui/src/main.rs) resolves platform startup before creating a window. On Windows, [setup](../../crates/feather-ui/src/windows_setup/) can exit early or select a custom data directory. The portable build uses its own data folder and bundles FFmpeg. Keep the updater on the same edition.
2. [Instance detection](../../crates/feather-ui/src/instance/) fingerprints release executables. A matching build signals the existing window via a Unix socket or Windows event and exits. Debug and `dev-tools` builds bypass this check. Different builds can run together.
3. `eframe::run_native` creates the window. [FeatherApp](../../crates/feather-ui/src/app.rs) initializes storage, preferences, shared services and tab state. The Horizon import prompt uses a per-data-directory `.first-launch` marker, including when the user skips it. [Import workers](../../crates/feather-ui/src/app/events/horizon.rs) inspect and copy data without importing Horizon credentials.
4. [Frame processing](event-flow.md) handles first-frame auto-login and subsequent session work. For a bug specific to one character, check [state ownership](state-management.md) before editing shared startup code.

## Choosing an entry point

- **New server field** — Check the protocol representation first. Follow consumers into the session for behavior and into the UI for display. Persist the field only if it must survive a restart.
- **Rendering difference** — Compare the input and parser mode, then inspect the [BBCode rendering steps](../features/bbcode.md). The UI owns wrapping, interactions and measurement.
- **New preference** — Decide who owns it using the [state guide](state-management.md). Check how older settings deserialize and where the UI saves changes.
- **Memory or latency regression** — Identify the [cache and its lifetime](caching.md), then reproduce with the [performance checks](performance.md).

## Visualiser integration

The dialog, chat preview and exported snapshots share a resolved comparison. See the [visualiser guide](../features/visualiser.md) for measurement conventions, model selection, zoom and snapshot compatibility.
