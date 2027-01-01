# Cache ownership and invalidation

[Developer index](../INDEX.md) · [Performance checks](performance.md)

Use this guide when a value goes stale, disappears after eviction or keeps consuming memory. Limits below describe individual stores. Protected entries and work in flight can temporarily exceed a target.

## Conversation and feed

- [Conversation](../../crates/fchat-core/src/conversation.rs) normally caps each message ring at 500 entries. [Scrolling through saved history](../features/chat.md#scroll-through-saved-history) temporarily expands the selected ring. Returning to the bottom or leaving the conversation trims the rings and preserves the log offsets needed to reload older messages. The feed skips parking views larger than 500 messages. Chat, ad and combined views can reference the same message. Persisted history and drafts have independent lifetimes.
- [FeedCache::begin_view](../../crates/feather-ui/src/chat/feed/cache.rs) keys views by character and conversation. Within the active tab it retains one active view and up to 15 parked views. Returning to a conversation can reuse prepared bodies, filters, groups and geometry. [Switching character tabs](../../crates/feather-ui/src/app/tabs.rs) resets the feed cache.
- Message IDs identify immutable bodies within a session. Check parser restrictions and message rollover when stale text appears. Search, sender grouping and read boundaries affect visible groups. Width, DPI, font, layout and other geometry changes require remeasurement. A resize alone can reuse parsed text.
- [Eicon names](../../crates/fchat-protocol/src/api/eicons.rs) share one UTF-8 buffer with 32-bit offsets. Picker matches store positions in that snapshot. [Index replacement](../../crates/feather-ui/src/app/events/sync.rs) must invalidate search results across tabs. The disk representation stays line-oriented.

## Profiles and appearance

One [startup task](../../crates/feather-ui/src/app/events/mappings.rs) loads the [last valid mapping table](../../crates/fchat-storage/src/settings/mappings.rs) for all tabs, then refreshes it from F-List. Profile fields, stock kink names and character search share the result. Failed downloads log a warning and retry after five seconds, doubling the delay up to five minutes. The first successful refresh ends the loop. Cache write failures still allow the new labels to appear in memory.

[ProfileCache](../../crates/feather-ui/src/profile/cache.rs) targets 100 full profiles. Reads refresh recency. The minute sweep expires entries idle for 30 minutes, then removes the least recently used unprotected entries above the target. [sweep_profiles](../../crates/feather-ui/src/app/frame.rs) protects signed-in characters, selected DM partners, open and parked viewers and active comparisons.

- A profile entry caches normalized choices and can hold a matching report. Reuse depends on the viewer revision and matching settings. Replacing the target replaces its entry. Mapping refresh clears cached matches.
- The DM toolbar checks for [Feather-specific metadata](../features/profile-metadata.md#draft-and-protocol-rules) once per profile entry on first use. Refreshing or evicting the profile discards the result.
- [Shared Visualization](../features/shared-visualiser.md) refreshes each figure when the profile revision changes. The [DM stage](../../crates/feather-ui/src/visualiser/comparison/dm.rs) uses a frame cache for visible profile artwork. Hiding the stage releases its image slots on the next unused frame. Silhouettes and outlines remain available while the stage is visible.
- [Appearance storage](../../crates/feather-ui/src/media/appearance.rs) retains custom portrait URLs and name colors independently. Only a successful profile fetch updates them. A cache miss or failed fetch must preserve them.
- Writers lock `appearance.lock`, merge changes into the latest JSON maps and atomically replace changed files. Running instances read the maps at startup. When diagnosing a missing portrait, check the stored URL separately from the decoded image.

[Shared server state](../../crates/fchat-core/src/shared_state.rs) also deduplicates user ads across channels. It holds up to four distinct ads per sender, 600 senders and four hours of history. Presence has its own [disconnect rules](state-management.md#sharing-server-data).

## Media

[ImageCache](../../crates/feather-ui/src/media.rs) tracks texture use and disk metadata. [Eviction policy](../../crates/feather-ui/src/cache/evict.rs) applies to RAM entries. Its byte estimate includes RGBA frames plus the capacity of any retained compressed original.

| Resource | Policy |
| --- | --- |
| RAM textures | 180 MiB or 2,400 entries triggers least-recently-used trimming with roughly 10% headroom |
| Recently displayed textures | Current and previous two frames protected from eviction |
| Idle textures | Sweep every minute. Entries of at least 512 KiB expire after 10 idle minutes, smaller entries after 60 |
| Disk avatars | Prune target 2,500 files, revalidate after 12 hours, decode to at most 512 px per side |
| Disk eicons | Prune target 1,500 files, revalidate after seven days, decode to at most 128 px per side |

Disk files retain original resolution. Keep dimensions available across texture eviction so an unloaded embed can reserve its place. Evicting a texture should leave the scroll position stable while it reloads.

For a policy change, check the eviction tests in the linked modules and the [feed integration tests](../../crates/feather-ui/src/chat/feed/integration_tests.rs). Include a recently used item, an idle item and a reload in the test case.
