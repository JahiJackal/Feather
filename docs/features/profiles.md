# Character profiles

[Developer index](../INDEX.md) · [Profile cache](../architecture/caching.md#profiles-and-appearance) · [F-List API](../compatibility/flist-api.md#profile-distinctions) · [BBCode](bbcode.md)

## Opening and navigating

[open_profile_modal](../../crates/feather-ui/src/app/events/profile.rs) records navigation in the current character's dialogs, trims forward history on a new branch, keeps up to 30 entries and selects Overview. Opening from character search preserves a return destination. A cache miss triggers a request keyed by lowercase name. `loading_profiles` suppresses duplicate fetches.

A successful fetch updates remembered appearance and the shared [profile cache](../../crates/feather-ui/src/profile/cache.rs). Keep the displayed target separate from the profile that just finished loading. Use the originating tab ID for dialog-specific results, including guestbook pages and memo edits. See [character isolation](../architecture/state-management.md#switching-characters).

## Which view owns the issue?

The sidebar and Info tab [resolve list values](../../crates/feather-ui/src/profile/viewer/info.rs) using [shared F-List mappings](../architecture/caching.md#profiles-and-appearance). With no cache, the sidebar shows **Loading…** for numeric choices while keeping age and species readable. The Info tab waits for field names. Once the table arrives, both views update from the open profile. An unknown choice or one from a different list shows **Unavailable**.

| Area | Entry point and behavior |
| --- | --- |
| Dialog frame and sidebar | [Viewer](../../crates/feather-ui/src/profile/viewer/mod.rs) coordinates the surface and nested overlays. Check backdrop clicks while a child dialog is open. |
| Overview | [Description](../../crates/feather-ui/src/profile/viewer/overview.rs) uses standard BBCode, profile inline images and a profile-specific selection scope. Visualiser embeds are disabled here. |
| Width and clipping | [Layout helpers](../../crates/feather-ui/src/profile/mod.rs) compute the viewer rectangle, available Overview width and kink columns. Check the last column after a wide dropdown. |
| Info and Images | [Info](../../crates/feather-ui/src/profile/viewer/info.rs) renders profile fields. [Tabs](../../crates/feather-ui/src/profile/viewer/tabs.rs) reset gallery selection when the target changes, hide adding bookmarks for self or `prevent_bookmarks` profiles, and filter images through [gallery helpers](../../crates/feather-ui/src/profile/gallery_tabs.rs). |
| Friends | A public list requires `show_friends` and a nonzero profile ID. [FriendsState](../../crates/feather-ui/src/profile/viewer/friends.rs) tracks the character and a request UUID. Ignore late results after refresh or navigation. Display friends as an avatar grid. |

## Matching and Compare Kinks

Overview compares the active character with the target locally. See [Matching](matching.md) for category scoring, missing evidence and individual pair colors. To edit the active character's description, follow the [profile metadata wizard](profile-metadata.md).

## Regression checks

Start with [profile cache tests](../../crates/feather-ui/src/profile/cache.rs) for stale results. In the UI, open two public friend lists in quick succession, then a private one. Check the previous grid disappears. Compare the same target from two characters with different preferences and verify that changing character changes the report.
