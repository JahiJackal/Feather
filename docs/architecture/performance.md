# Performance investigation

[Developer index](../INDEX.md) · [Cache limits](caching.md)

## Reproduce before tuning

1. Record build mode, platform, display scale, window width, character count, channel, layout and embed settings. Compare equivalent release builds. Use a fixed message sample when possible.
2. Separate first open, repeated scrolling, switching away and back, and idle time. A cold layout can fetch and decode media. A warm view should reuse prepared text and dimensions.
3. Measure the affected process. On Linux, `ps -C feather -o pid,etime,rss,%cpu,cmd` separates running instances. For a selected PID, compare `Rss`, `Pss` and `Private_Dirty` in `/proc/<pid>/smaps_rollup`. Record any FFmpeg child separately. Process RSS includes allocations outside the texture cache and cannot directly measure GPU memory.
4. Change one variable and repeat. For suspected retention, compare several identical cycles after the relevant [idle sweep](caching.md#media). Track entry counts alongside memory usage. Allocators can retain freed pages.

## Where to look

| Symptom | First check |
| --- | --- |
| Idle CPU or repeated writes | [Frame scheduling](../../crates/feather-ui/src/app/frame.rs) requests a repaint after 200 ms with connected tabs. Check for additional immediate repaints and unnecessary mutable [preference access](../../crates/feather-ui/src/settings/preferences.rs). |
| Scrolling stutters | [Feed rendering](../../crates/feather-ui/src/chat/feed/mod.rs) uses measured heights to skip distant rows. Check geometry invalidation and whether invisible groups request media. |
| Opening a busy chat fetches old images first | [finish_frame](../../crates/feather-ui/src/app/frame.rs) waits until `!ctx.will_discard()` to dispatch pending requests and finish playback. A provisional layout can show the top before snapping to the bottom. |
| Memory grows while switching chats | Compare the [parked feed views](caching.md#conversation-and-feed) with the shared media cache. Switching character tabs resets feed state while media can remain warm. |
| Opening many profiles grows memory | Inspect protected profiles, last-use timestamps and the sweep. Check whether a parked dialog still references the profile. |

## Media work in flight

[Fetching](../../crates/feather-ui/src/media.rs) allows eight concurrent requests. [Decoding](../../crates/feather-ui/src/media/decode.rs) has two separate permits held through the blocking job, even when its caller cancels. GIF previews take at most 60 frames and use lookahead to distinguish a still image. Increasing fetch concurrency can raise peak memory while decode capacity stays fixed.

[Automatic media downloads](../../crates/feather-ui/src/media/external.rs) have a 25 MiB limit. The [FFmpeg player](../../crates/feather-ui/src/media/player/mod.rs) can use a cached video below 10 MiB inline or play a full video in the lightbox. Check the temporary seekable file, bounded RGBA queue, reusable texture and audio stream when testing teardown. Close the lightbox and scroll the source out of view before checking that playback stopped.

## Focused regression checks

Run these from the repository root. These tests verify behavior without measuring real frame time.

```sh
cargo test -p feather-ui --bin feather geometry_changes_remeasure_without_reparsing
cargo test -p feather-ui --bin feather warm_feed_only_requests_nearby_eicons_in_both_layouts
cargo test -p feather-ui --bin feather evicted_picture_reload_and_unknown_picture_arrival_cause_zero_jump
cargo test -p feather-ui --bin feather reads_refresh_lru_and_protected_entries_survive_expiry
```

For layout changes, test both Classic and grouped chat. For memory changes, record the before and after measurements with the reproduction steps.
