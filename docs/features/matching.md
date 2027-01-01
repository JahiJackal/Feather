# Profile matching and Compare Kinks

[Developer index](../INDEX.md) · [Profile navigation](profiles.md) · [Cache invalidation](../architecture/caching.md#profiles-and-appearance)

The [Android comparison](../../crates/feather-android/src/live/profile/comparison.rs) uses the same core report. Each session caches one viewer and target pair. Replacing a profile or the mapping snapshot clears the pair. A change to matching preferences triggers a fresh comparison. See [Android discovery](../platforms/android.md#discovery-and-compatibility) for the controls.

## Trace the report

[Overview](../../crates/feather-ui/src/profile/viewer/overview.rs) invokes the panel in `profile/viewer/matching.rs`. It skips self profiles and needs the viewer's profile. Check the enabled and summary settings, available evidence and [report cache](../../crates/feather-ui/src/profile/cache.rs) if the panel is absent. General kink scoring requires the F-List mappings. Other categories can still produce findings.

The [core library](../../crates/fchat-core/src/lib.rs) implements matching under `src/matching/`. Evaluate both directions because one character's preferences may differ from the other's.

| Module | Responsibility |
| --- | --- |
| `preferences.rs` | Gender and orientation, body type, dominance and submission, position, post length and age. Explicit gender preferences take precedence. Age preferences apply only when both parsed ages are 18–80 and differ by at least eight years. |
| `species.rs` | Species and human or anthro pairing. Multiple forms can yield different best matches in each direction. |
| `kinks.rs` | Resolve inherited choices and explicit overrides, pair complementary preferences when enabled and apply exclusions before weighting. |
| `mod.rs` | Collect findings and summarize enabled categories. Missing evidence stays unrated. |

## Interpret the numbers

General kink counts can appear below the scoring threshold. A rating requires at least ten comparable entries and a nonzero weighted score. Scores at or above 16 are Strong. Other positive scores are Good. Scores at or below −16 are Conflict. Other negative scores are Hesitant.

The overall summary takes the least favorable known direction per category. Strong, Good, Hesitant and Conflict contribute +2, +1, −1 and −2 respectively. Evaluate these rules in order.

1. No rated categories gives Unknown. A negative sum gives Low.
2. Fewer than two rated categories or an empty direction gives Limited.
3. A sum at least as large as the number of rated categories gives Good. Otherwise the result is Mixed.

[Compare Kinks](../../crates/feather-ui/src/profile/viewer/kinks.rs) uses the active character's normalized choices. [Pair colors](../../crates/feather-ui/src/profile/kink_compare.rs) flag Yes or Favorite against No in either direction. A category conflict and an individual pair conflict have separate counts.

Use `matching/tests.rs` in the core crate for scoring boundaries and missing evidence. Verify report invalidation after switching viewers, replacing a profile, changing settings and refreshing mappings.
