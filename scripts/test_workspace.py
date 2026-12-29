"""Coverage for the conditional socket test selection."""

import unittest

from workspace import BOTH, INSTANCE, SYNC, groups


class SocketGroups(unittest.TestCase):
    def test_unrelated(self):
        self.assertEqual(groups(["crates/feather-ui/src/visualiser/model.rs", "README.md"]), ())
        self.assertEqual(groups([]), ())

    def test_instance(self):
        self.assertEqual(groups(["crates/feather-ui/src/instance/unix.rs"]), (INSTANCE,))

    def test_sync(self):
        for path in [
            "crates/feather-ui/src/syncing/wire/checkpoint.rs",
            "crates/feather-ui/src/app/tabs.rs",
            "crates/fchat-core/src/session/sync.rs",
            "crates/fchat-storage/src/backup/sync_logs.rs",
            "crates/fchat-storage/src/backup/sync_pins/baseline.rs",
            "crates/fchat-storage/src/settings/persistence.rs",
            "crates/fchat-storage/src/drafts.rs",
            "crates/fchat-storage/src/backup/log_restore.rs",
            "crates/fchat-storage/src/logs.rs",
            "crates/fchat-storage/src/logs/backlog.rs",
        ]:
            with self.subTest(path=path):
                self.assertEqual(groups([path]), (SYNC,))

    def test_both(self):
        self.assertEqual(groups(["Cargo.lock"]), BOTH)
        self.assertEqual(groups(["crates/feather-ui/src/instance/mod.rs",
                                 "crates/feather-ui/src/syncing/mod.rs"]), BOTH)


if __name__ == "__main__":
    unittest.main()
