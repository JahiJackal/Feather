"""Small isolated repositories for the documentation checker."""

from pathlib import Path
import tempfile
import unittest

from check_docs import check


class DocumentationChecks(unittest.TestCase):
    def setUp(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.root = Path(folder.name)
        (self.root / "docs/features").mkdir(parents=True)

    def write(self, name, body):
        (self.root / name).write_text(body, encoding="utf-8")

    def test_fragments_duplicates_escaped_paths_and_sources(self):
        self.write("docs/INDEX.md", "[Guide](features/my%20guide.md#one--two-1)")
        self.write("docs/features/my guide.md", """# One & Two
## One & Two
[First](#one--two) [Source](../../demo.rs)
![Image](<../../a b.png>)
[ref]: ../INDEX.md
""")
        self.write("demo.rs", "")
        self.write("a b.png", "")
        self.assertEqual(check(self.root), (2, 5, []))

    def test_examples_and_external_urls_are_ignored(self):
        self.write("docs/INDEX.md", """[Site](https://example.org)
`[inline](example)`
```text
[example](bad)
```
~~~
[example](bad)
~~~
""")
        self.assertEqual(check(self.root), (1, 0, []))

    def test_errors_include_file_and_line(self):
        self.write("docs/INDEX.md", """# Index
[Gone](missing.rs)
[Old title](#old)
[Outside](../../outside.md)
""")
        errors = check(self.root)[2]
        self.assertEqual(len(errors), 3)
        for number, error in enumerate(errors, 2):
            self.assertIn(f"docs/INDEX.md:{number}:", error)

    def test_cycles_and_indirect_feature_links(self):
        self.write("docs/INDEX.md", "[Guide](guide.md)")
        self.write("docs/guide.md", "[Feature](features/chat.md)")
        self.write("docs/features/chat.md", "[Guide](../guide.md)")
        self.write("docs/lost.md", "[Self](lost.md)")
        errors = check(self.root)[2]
        self.assertEqual(len(errors), 2)
        self.assertIn("direct link", errors[0])
        self.assertIn("unreachable", errors[1])


if __name__ == "__main__":
    unittest.main()
