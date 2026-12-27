# Maintaining Feather documentation

[Developer index](../INDEX.md) · [Contributor rules](../../AGENTS.md) · [Testing](testing.md)

## Choose the page

Start at the index and follow the task closest to the change. Check the implementation and its tests before carrying claims forward from old conversations. Update the relevant page in the same change. Link to the page that owns a rule wherever another guide depends on it.

| What changed | Where it belongs |
| --- | --- |
| User behavior, settings or feature flow | `docs/features/` |
| Crate boundaries, state ownership, event flow or caching | `docs/architecture/` and the [overview](../../ARCHITECTURE.md) if the high-level design changed |
| Storage formats, migration or other clients' behavior | `docs/compatibility/`, including the [BBCode fallback rule](../compatibility/horizon.md#bbcode-fallback-rule) |
| Build, test, release or contributor workflow | `docs/development/` |
| Operating system integration | `docs/platforms/` |
| Reason for a durable design choice | [Decision log](../decisions/README.md) |

## Adding a feature guide

Extend a nearby guide when it already covers the workflow. For a distinct feature, add a short page under `docs/features/` and link it directly from a task in the [index](../INDEX.md). Give the next contributor enough information to answer these questions.

1. What can the user do, and what happens by default?
2. Which modules own the state, UI and persistence? Link to the source with relative paths.
3. What happens when switching characters, reconnecting or restarting, where relevant?
4. Which compatibility, privacy or performance constraints apply?
5. Which focused tests and manual steps verify the behavior? Include the expected result.

When moving files or renaming headings, update inbound links. Use synthetic examples and keep private profiles, messages, tokens and machine-specific paths out of checked-in examples.

## Recording decisions and follow-up work

For an accepted trade-off that a future contributor might reverse accidentally, use the next unused four-digit number and a short filename in `docs/decisions/`. Follow [the BBCode example](../decisions/0007-bbcode.md). Include status, context, decision, reasoning and consequences. Add it to the decision log. When replacing a decision, mark the old one superseded and link both records to each other.

- Add proposals to the [roadmap](../ROADMAP.md). Mark a commitment only when confirmed.
- Put structural problems and measurable completion criteria in [technical debt](../TECHNICAL_DEBT.md).
- Put verified failures or limitations in [known issues](../KNOWN_ISSUES.md). Include the trigger, evidence, impact and a safe way to check the fix.

After verification, remove resolved entries from active lists and preserve durable behavior in the relevant guide. Keep release history in the [changelog](../../CHANGELOG.md).

## Pausing unfinished work

If a task needs a local handoff, use one temporary `HANDOFF.md` at the repository root. Include the goal, relevant guides, changed files, unrelated local edits to preserve, checks run and their results, remaining decisions and the next safe step. Omit secrets and conversation history. Once the task is complete, fold lasting information into the guides and retire the temporary note.

## Verification

Run the offline scan from the repository root with Python 3.9 or newer.

```sh
python3 scripts/check_docs.py
```

The [checker](../../scripts/check_docs.py) scans Markdown under `docs/` and `.github/` plus the root entry points listed in the script. It checks common single-line inline links, images, reference destinations and Markdown heading fragments using hash-prefixed headings. It skips external URLs and code examples. Every documentation page must be reachable from the index. Feature pages require direct links.

When editing the checker, also run its [fixture tests](../../scripts/test_check_docs.py).

```sh
python3 -B scripts/test_check_docs.py
```

The [CI workflow](../../.github/workflows/ci.yml) runs both commands. Review changed instructions and source references by hand as well. A valid link can still lead to outdated advice.
