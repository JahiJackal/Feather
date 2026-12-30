"""Run workspace tests with the socket groups affected by this Git diff."""

import os
from pathlib import Path
import subprocess
import sys

ROOT = Path(__file__).resolve().parents[1]
INSTANCE = "feather-ui/instance-socket-tests"
SYNC = "feather-ui/sync-socket-tests"
BOTH = (INSTANCE, SYNC)
UI = "crates/feather-ui/src/"
STORAGE = "crates/fchat-storage/src/"


def groups(paths):
    selected = set()
    for path in paths:
        if path in {
            "Cargo.toml", "Cargo.lock", "rust-toolchain", "rust-toolchain.toml",
            "crates/feather-ui/Cargo.toml", "crates/feather-ui/build.rs",
            UI + "main.rs", "scripts/workspace.py", "scripts/test_workspace.py",
            ".github/workflows/ci.yml", ".github/workflows/release.yml",
            "scripts/build-macos-release.sh",
        } or path.startswith(".cargo/"):
            return BOTH
        if path.startswith((UI + "instance/", UI + "instance.rs")) or path == UI + "windows_setup/uninstall.rs":
            selected.add(INSTANCE)
        if path.startswith(("crates/feather-sync/", "crates/feather-android/", UI + "syncing/", STORAGE + "logs/", STORAGE + "backup/sync_logs/",
                            STORAGE + "backup/sync_pins/", STORAGE + "settings/",
                            STORAGE + "backup/horizon/", STORAGE + "backup/log_restore/")) or path in {
            UI + "app.rs", UI + "backup_modal.rs", "crates/fchat-storage/Cargo.toml",
            UI + "app/tabs.rs", "crates/fchat-core/src/session/sync.rs",
            STORAGE + "lib.rs", STORAGE + "logs.rs", STORAGE + "backup.rs",
            STORAGE + "settings.rs", STORAGE + "drafts.rs",
            STORAGE + "backup/sync_logs.rs", STORAGE + "backup/log_restore.rs",
            STORAGE + "backup/horizon.rs", UI + "syncing.rs",
        }:
            selected.add(SYNC)
    return tuple(group for group in BOTH if group in selected)


def changed_paths(base):
    # CI checks the PR merge commit against its base or the entire push.
    # Locally include staged, unstaged and untracked files.
    revisions = [base, "HEAD"] if base else ["HEAD"]
    paths = subprocess.check_output(
        ["git", "diff", "--no-renames", "--name-only", "-z", *revisions, "--"], cwd=ROOT
    )
    if not base:
        paths += subprocess.check_output(
            ["git", "ls-files", "--others", "--exclude-standard", "-z"], cwd=ROOT
        )
    return os.fsdecode(paths).split("\0")


def main():
    base = os.environ.get("TEST_BASE")
    if (os.environ.get("GITHUB_ACTIONS") and not base) or base == "0" * 40:
        selected = BOTH
    else:
        try:
            selected = groups(changed_paths(base))
        except (OSError, subprocess.CalledProcessError):
            print("Git comparison unavailable. Running both socket groups.", flush=True)
            selected = BOTH
    command = ["cargo", "test", "--workspace"]
    if selected:
        command.extend(["--features", ",".join(selected)])
    print(" ".join(command), flush=True)
    return subprocess.call(command, cwd=ROOT)


if __name__ == "__main__":
    sys.exit(main())
