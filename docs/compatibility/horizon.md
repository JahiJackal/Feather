# Horizon interoperability

[Developer index](../INDEX.md) · [BBCode rendering](../features/bbcode.md) · [Data formats](data-formats.md)

## BBCode fallback rule

**Every Feather BBCode extension must hide its implementation details from readers using Horizon or another client.** Metadata should add nothing visible. Formatting must preserve the author's words, with at most ordinary italics. An interactive feature needs a short, useful text alternative. Keep surrounding text, punctuation and line breaks intact.

Prefer the existing `[i=…]…[/i]` convention. Put versioned extension data in the opening tag's parameter. The body is exactly what a reader without the feature should see.

| Purpose | BBCode shape | Expected display without Feather support |
| --- | --- | --- |
| [Profile metadata](../features/profile-metadata.md) | `[i=fpm1://namecolor=cyan][/i]` | No visible text or extra space |
| [Visualiser comparison](../features/visualiser.md) | `[i=fvis1://<payload>]Comparison: A (1 m)[/i]` | *Comparison: A (1 m)* |
| [Shared DM action](../features/shared-visualiser.md) | `/me quadrupled in size.[i=fcv1://<payload>][/i]` | An ordinary action with no extra text |
| [Shaky text](../features/bbcode.md#shaky-text) | `[i=shaky]Hello 世界[/i]` | *Hello 世界* |

The visualiser placeholder represents encoded data. Use italic tag parameters for special formatting. Avoid standalone custom tags, visible payloads and instructions to install Feather. If a destination strips or exposes the parameter, send the readable fallback alone or omit metadata there.

In the Horizon checkout, `bbcode/core.ts` registers `i` as an `em` element. `BBCodeSimpleTag` in `bbcode/parser.ts` renders its children and can report an unexpected parameter when warnings are enabled. The parameter stays out of the displayed text. Raw BBCode, logs and exports can still contain it. Never embed secrets or private local state.

### Checks for a new extension

1. Reuse a standard tag the destination accepts. Choose a distinct versioned prefix, bound the payload and encode data so brackets cannot terminate the tag. Preserve ordinary `[i]` behavior.
2. Generate the complete message and check the destination's byte limit, including markup. On overflow, keep readable text and drop the optional enhancement. Never truncate inside the parameter.
3. Test Feather's supported, disabled, unknown-version and malformed cases. Confirm a failed decode preserves the intended fallback. Check copy, selection and notification text as well as the rendered view.
4. Render the exact generated BBCode in Horizon and other relevant clients for the intended context. Put visible characters immediately before and after the tag. Check for stray brackets, payloads, added lines or style spilling past `[/i]`. A screenshot from Feather alone cannot verify this rule.

## Data exchange

Keep Horizon's binary log pairs and v2 backup archives readable in both directions. Check the [file layouts](data-formats.md) before changing readers, writers or migration code.

- **Folder import** — [Source discovery](../../crates/fchat-storage/src/backup/horizon.rs) handles installed, portable and manually selected data. Preserve Horizon's files and credentials. Direct migration copies supported data into Feather. To return data to Horizon, use a compatible ZIP.
- **Archive exchange** — Keep Horizon-readable entries alongside Feather-specific settings. Preserve log names, sender, type, timestamps and Unicode text. Test both JSON input and binary pairs. A log viewer export is a separate format.
- **Drafts** — Horizon has a single message input. Feather keeps an additional ad field. Do not assume that rewriting a draft in another client will preserve Feather-only fields.
- **Profiles** — [Portrait extraction](../../crates/fchat-protocol/src/lib.rs) prefers valid FPM data and supports the legacy Horizon/Rising portrait convention. Keep URL validation and legacy fixtures when extending metadata.

## Verify a round trip

Use disposable directories and synthetic characters. Include a PM, a channel, an event, two local calendar days, a draft and pinned eicons. Import into Feather, export a fresh ZIP, restore it in Horizon and inspect the actual conversations and settings. Repeat in reverse. Retry a merge with overlapping history. Compare message counts and content, including identical messages sent in the same second.

Start with [archive tests](../../crates/fchat-storage/src/backup/tests.rs), [folder migration tests](../../crates/fchat-storage/src/backup/horizon/tests.rs) and [Manage Data](../features/backups.md). Record which client versions and directions were exercised.
