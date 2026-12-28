# Testing Feather

[Developer index](../INDEX.md) · [Building](building.md) · [CI workflow](../../.github/workflows/ci.yml)

## Start with the affected behavior

Run commands from the workspace root. Cargo's test filter matches substrings. Check the number of tests run, especially after renaming a module.

```sh
cargo test -p fchat-core test_incoming
cargo test -p fchat-storage backup::
cargo test -p fchat-bbcode test_collapse_title
cargo test -p feather-ui --bin feather sibling_cards_keep_the_original_width
```

For a rendering bug, start with the [headless egui tests](../../crates/feather-ui/src/bbcode/render/tests.rs). Assert painted bounds, selection or actions at the affected width. For persistence, use temporary directories and verify a second load. For asynchronous UI work, complete the operation after switching or closing the originating tab.

## Documentation checks

The independent Documentation job runs the [checker tests and local link scan](documentation.md#verification) on pushes and pull requests targeting `main`. Run both commands locally after changing the checker.

## Workspace checks

[CI](../../.github/workflows/ci.yml) runs workspace tests on pushes and pull requests targeting `main`, using stable Rust. Both jobs deny warnings. The Windows job also requests static CRT linkage. The [release workflow](../../.github/workflows/release.yml) has separate packaging checks.

Five local-socket tests (one Unix single-instance launch test and four TCP sync tests) are gated behind `feather-ui/instance-socket-tests` and `feather-ui/sync-socket-tests`. Plain `cargo test --workspace` skips them so sandboxed environments pass. In CI, [scripts/workspace.py](../../scripts/workspace.py) inspects the Git diff and enables only the affected socket test groups; [release builds](../../.github/workflows/release.yml) and [macOS release packaging](../../scripts/build-macos-release.sh) always enable both groups.

Linux shell, including the project's release build check

```sh
RUSTFLAGS="-D warnings" cargo test --workspace
RUSTFLAGS="-D warnings" python3 scripts/workspace.py
RUSTFLAGS="-D warnings" cargo build --release
```

To run all socket tests explicitly:

```sh
RUSTFLAGS="-D warnings" cargo test --workspace --features feather-ui/instance-socket-tests,feather-ui/sync-socket-tests
```

Native Windows PowerShell, in a dedicated shell

```powershell
$env:RUSTFLAGS = "-D warnings -C target-feature=+crt-static"
cargo test --workspace
cargo build --release
```

For cross-platform changes, use the [Windows checks](../platforms/windows.md) for regular and portable branches. Cross-checking compiles code. Record native execution, Wine and VM testing separately. The [Mac packaging script](../platforms/macos.md) runs host tests before building both architectures.

## Manual checks by change

| Change | Exercise |
| --- | --- |
| Chat and dialogs | Two characters, same PM partner, tab switch, narrow window, close and reopen |
| Storage | [Horizon import](../features/backups.md) twice, export and restore to a fresh directory, compare history and drafts |
| Media | [Preview, full playback, seek and teardown](../features/media.md) with and without the helper |
| Startup | Run the same regular release twice, then launch a distinct build. Verify which window receives focus |
| Performance | Use the [repeatable measurement steps](../architecture/performance.md) with equivalent optimized builds |

Report the commands, failures and any untested platforms. A successful file comparison verifies the staged copy only.
