# Feather Android implementation roadmap

[Developer index](../../INDEX.md) · [Roadmap](../../ROADMAP.md) · [Current Android behavior and build guide](../android.md) · [Shared implementation and verification plan](delivery.md)

**Status — 0.22 implemented (host-verified), later milestones proposed.** These plans cover 22 desktop features in seven numbered Android releases and a group of creative tools starting at 0.28. Version labels express sequence. Dates, effort estimates, release packaging and the proposed defaults below still need validation during implementation. Nothing here records a shipped change.

The comparison uses Android `android-testing` at `a7b00a5` (manifest version 0.20, code 20) and desktop `main` at `dfb65f3` (0.15.1). Each product has its own version sequence. Relative source links refer to files in the Android checkout. Paths marked **desktop 0.15.1** refer to the pinned desktop revision, including files missing from this branch.

## Choose a release

| Target | What someone can finish on a phone | First dependency to settle |
| --- | --- | --- |
| [0.21 · Discovery](0.21-discovery.md) | Find an online character, compare profiles and open a PM without losing results | Mapping data, search reply ownership and safe shared setting edits |
| [0.22 · Advertising](0.22-advertising.md) | Write, save, post and rotate ads across eligible rooms | Desktop campaign model and distinct chat and ad input identities |
| [0.23 · Chat and safety](0.23-chat.md) | Find a past conversation, notice another character's alerts and manage unwanted contact | History reader independent of live selection, character-specific action targets |
| [0.24 · Social and rooms](0.24-social.md) | Manage requests, browse public profile sections, check site counts and administer a room | Account versus character identity, site session, permission changes |
| [0.25 · Preferences](0.25-settings.md) | Configure appearance, alerts, logging and writing behavior consistently | Settings ownership, native editor refresh and the Android logging policy |
| [0.26 · Media](0.26-media.md) | Play a clip and choose where and how to upload a file | Android playback prototype, bounded file handling and desktop uploader changes |
| [0.27 · Data and updates](0.27-data.md) | Move history without a paired machine, schedule backups and check for an Android release | Document provider access, archive safety and an Android distribution channel |
| [0.28+ · Creative tools](0.28-tools.md) | Format chat visually, draft longer works, prepare metadata, compare sizes and export eicons | Lossless editing, shared media and file operations, memory tests on a phone |

Before starting a release, check the [0.20.1 foundations](0.20.1-foundations.md) for the shared changes it needs. The foundations are in progress and will ship with 0.21. Follow [when to ask the maintainer](delivery.md#when-to-ask-the-maintainer) for unresolved product decisions. Resolved choices are recorded in the corresponding release plan.

For any release, read [delivery](delivery.md) first. Then follow the ordered work and verification tables on the release page. The 0.28+ page links five independently testable work packages. It leaves exact later version numbers open.

## Starting an implementation pass

At the comparison revision, all milestones below are proposals. Start with the [foundations needed for discovery](0.20.1-foundations.md#first-consumers), then proceed to [0.21 mapping data and navigation](0.21-discovery.md#1-prepare-labels-and-navigation). First verify that a cached mapping can label a profile after a failed refresh. Then make a search from a second character while the first is waiting, return from a profile and check that neither character lost a draft. This exercises the shared ownership rules before more account actions depend on them.

The following decisions affect multiple pages. Resolve each with its named experiment and record the result alongside the corresponding release.

| Decision | Evidence needed |
| --- | --- |
| How should a disconnected search recover? | A delayed FKS response across reconnect and a server error, including a second character's independent search |
| Can campaign presets round-trip across the two branches? | Test a capable pair editing distinct presets, then a peer without campaign support over repeated syncs. Verify retained IDs, deletion behavior and no automatic launch after restore |
| Which preferences can the phone honor? | A clean install and a desktop-derived settings file tested with real keyboards, notification channels, custom fonts and unavailable document grants |
| How large can media and creative jobs be? | Peak memory and temporary storage during playback, projection and GIF export with chat active on the least capable supported device |
| Which Android releases may be offered as upgrades? | Confirmed package, channel, signing identity, verified upgrade path and a tested migration for preview data |

Use the acceptance IDs at the end of each plan to record results. Start a new pass by checking the current branch against the baseline above and carrying forward only cases that still apply. The [shared checks](delivery.md#repeatable-release-checks) cover lifecycle and integration risks that affect every feature.

## Coverage by original priority

The rank measures the impact of a missing feature. The release order also accounts for dependencies. For example, search can use an existing session handler while campaigns need storage and scheduling changes from desktop.

| Rank | Desktop feature | Android 0.20 starting point | Completion plan |
| ---: | --- | --- | --- |
| 1 | RP ads and Ad Launcher | Incoming ads and shared runner, ad-only chat read-only | [0.22 · Posting through concurrent campaigns](0.22-advertising.md) |
| 2 | Character Search | Local friends, bookmarks and member filtering | [0.21 · Online search](0.21-discovery.md#online-search) |
| 3 | Log Viewer and Find | Older pages by scrolling an open chat | [0.23 · History](0.23-chat.md#find-and-browse-history) |
| 4 | Profile Matching and Compare Kinks | Profile tabs and shared matching library | [0.21 · Matching](0.21-discovery.md#matching-and-compare-kinks) |
| 5 | Full mobile settings | Sync, previews, account and individual chat controls | [0.25 · Settings inventory](0.25-settings.md#settings-inventory) |
| 6 | User management and safety | Ignore, bookmark and some synced visibility rules | [0.23 · Safety actions](0.23-chat.md#user-controls-and-staff-reports) |
| 7 | Friend management | Lists and outgoing requests | [0.24 · Relationships](0.24-social.md#friend-management) |
| 8 | Advanced BBCode composer | Native multiline editor with basic wrappers | [0.28+ · Composer](composer.md) |
| 9 | Video and advanced media | Still image previews and animated eicons | [0.26 · Playback](0.26-media.md#chat-previews-and-playback) |
| 10 | Cross-character alerts | OS notifications, active character counts and position dots | [0.23 · Indicators](0.23-chat.md#character-alerts-and-replies) |
| 11 | Manage Data and backups | LAN sync and private binary history | [0.27 · Data management](0.27-data.md#manage-data) |
| 12 | Full profile viewer | About, Details, Kinks, Images and standard avatars | [0.24 · Profile sections](0.24-social.md#profile-sections-and-appearance) |
| 13 | Channel management UI | Browser, membership, description and slash commands | [0.24 · Touch controls](0.24-social.md#room-management) |
| 14 | Recent Conversations | Core tracks recently closed destinations | [0.23 · Reopen](0.23-chat.md#recent-conversations) |
| 15 | Advanced uploader | Review one image and insert its URL | [0.26 · Uploads](0.26-media.md#upload-settings-and-history) |
| 16 | Themes and customization | Fixed mobile palette and synced theme data | [0.25 · Themes](0.25-settings.md#themes-and-density) |
| 17 | F-List notifications and notes | Chat alerts only in the mobile interface | [0.24 · Site counts](0.24-social.md#website-notifications-and-notes) |
| 18 | Standalone BBCode Editor | Profile rendering already available | [0.28+ · Saved works](bbcode-editor.md) |
| 19 | Profile Metadata Wizard | Protocol helpers available | [0.28+ · Metadata authoring](metadata.md) |
| 20 | Visualiser | Profile image viewer handles photos | [0.28+ · Scale and sharing](visualiser.md) |
| 21 | Eicon Studio | Picker, categories, animation and saved mosaics | [0.28+ · Tile creation](eicon-studio.md) |
| 22 | Update checks and release notes | Preview APK built and installed manually | [0.27 · Distribution](0.27-data.md#android-updates) |

## Scope and sequencing decisions

- **Website counters** sit with account actions in 0.24. **Update checks** sit with distribution in 0.27. **Metadata authoring** sits with the profile editor in 0.28+. The original release outline left those three gaps without a named milestone. Reading metadata belongs to 0.24.
- The 0.21 matching controls, 0.22 ad settings and 0.23 reply switch need small entry points as soon as their features launch. In 0.25, link them into the settings catalog and keep their original data intact. Media and backup controls join the catalog as they become available.
- Preserve phone navigation, Android input and the connection service. Desktop window chrome, tray menus, installer locations, pointer hover and OS-specific keyboard handling are outside this comparison. Carry over the actions behind right-click and hover through visible buttons or a labeled action sheet.
- Keep dependencies narrow. A blocker in Android release publishing does not prevent verifying a ZIP round trip. A slow 3D renderer does not prevent shipping a complete editor. Record split scope in this table before calling a milestone complete.
- The goal is equivalent user outcomes for these 22 items. A new desktop feature after the comparison revision needs its own scope review. Keep speculative desktop work such as rigged models separate.

## How to track progress

For each feature, record the current baseline revision, owner, unresolved decision, tested build and evidence of the acceptance cases. Use **proposed**, **in progress**, **verified** and **released** separately. A passing host test alone cannot verify a native keyboard, file picker, service, player or install path.

When a feature ships, update [current Android behavior](../android.md), the relevant feature and compatibility guides, and the changelog. Move accepted architectural choices into the [decision log](../../decisions/README.md). Keep unimplemented portions marked as proposals. Do not turn a planning default into a claim about a released APK.
