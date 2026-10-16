"""Tests verify.py: a changed byte, a missing file and an unrecorded file each fail, and the tools
that read the schemas refuse to run on a mismatch.
Run with `python3 -m unittest discover -s testing/schemas -p 'test_*.py'`."""
import hashlib
import os
import shutil
import subprocess
import sys
import tempfile
import unittest

import verify

HERE = os.path.dirname(os.path.abspath(__file__))
TESTING = os.path.dirname(HERE)


def sha(data):
    return hashlib.sha256(data).hexdigest()


def readme(files, notes=()):
    """A README with one section `a/` that records `files` ({name: bytes}) and lists `notes`."""
    lines = ["# Schemas", "", "## `a/`: the files", "", "| File | Namespace | SHA-256 |", "| --- | --- | --- |"]
    lines += [f"| `{name}` | `urn:{name}` | `{sha(data)}` |" for name, data in sorted(files.items())]
    if notes:
        lines += ["", "| File | Not a copy |", "| --- | --- |"] + [f"| `{n}` | written here |" for n in notes]
    return "\n".join(lines) + "\n"


class VerifyTest(unittest.TestCase):
    def setUp(self):
        self.dir = tempfile.TemporaryDirectory()
        self.root = self.dir.name
        self.files = {"one.xsd": b"<one/>\n", "sub/two.json": b'{"two": 2}\n'}
        self.notes = {"NOTE.txt": b"anything"}
        self.write()

    def tearDown(self):
        self.dir.cleanup()

    def write(self, files=None, notes=None, record=None):
        files = self.files if files is None else files
        notes = self.notes if notes is None else notes
        for name, data in {**files, **notes}.items():
            path = os.path.join(self.root, "a", name)
            os.makedirs(os.path.dirname(path), exist_ok=True)
            with open(path, "wb") as f:
                f.write(data)
        with open(os.path.join(self.root, "README.md"), "w") as f:
            f.write(readme(self.files if record is None else record, sorted(notes)))

    def test_a_tree_that_matches_its_readme_has_no_problem(self):
        self.assertEqual(verify.verify(self.root), [])

    def test_a_changed_byte_is_a_problem_naming_the_file(self):
        path = os.path.join(self.root, "a", "sub", "two.json")
        with open(path, "wb") as f:
            f.write(b'{"two": 3}\n')
        problems = verify.verify(self.root)
        self.assertEqual(len(problems), 1)
        self.assertIn("a/sub/two.json", problems[0])
        self.assertIn(sha(b'{"two": 2}\n'), problems[0])
        self.assertIn(sha(b'{"two": 3}\n'), problems[0])

    def test_a_recorded_file_that_is_missing_is_a_problem(self):
        os.remove(os.path.join(self.root, "a", "one.xsd"))
        self.assertEqual(verify.verify(self.root), ["a/one.xsd is recorded and missing"])

    def test_a_file_no_table_records_is_a_problem(self):
        with open(os.path.join(self.root, "a", "extra.xsd"), "wb") as f:
            f.write(b"<extra/>")
        self.assertEqual(verify.verify(self.root), ["a/extra.xsd is on disk and recorded in no README table"])

    def test_a_file_listed_as_not_a_copy_may_change_but_not_vanish(self):
        with open(os.path.join(self.root, "a", "NOTE.txt"), "wb") as f:
            f.write(b"changed")
        self.assertEqual(verify.verify(self.root), [])
        os.remove(os.path.join(self.root, "a", "NOTE.txt"))
        self.assertEqual(verify.verify(self.root), ["a/NOTE.txt is recorded and missing"])

    def test_a_directory_without_a_readme_section_is_a_problem(self):
        os.makedirs(os.path.join(self.root, "b"))
        with open(os.path.join(self.root, "b", "f.xsd"), "wb") as f:
            f.write(b"<f/>")
        problems = verify.verify(self.root)
        self.assertIn("b/ has no README section recording its files", problems)
        self.assertIn("b/f.xsd is on disk and recorded in no README table", problems)

    def test_a_row_without_a_hash_is_a_problem(self):
        with open(os.path.join(self.root, "README.md"), "a") as f:
            f.write("\n## `a/`: again\n\n| File | SHA-256 |\n| --- | --- |\n| `three.xsd` | not a hash |\n")
        self.assertTrue(any("three.xsd has no SHA-256" in p for p in verify.verify(self.root)))

    def test_require_exits_on_a_mismatch_in_the_directory_it_is_given(self):
        verify.require(os.path.join(self.root, "a"))
        with open(os.path.join(self.root, "a", "one.xsd"), "ab") as f:
            f.write(b" ")
        with self.assertRaises(SystemExit) as raised:
            verify.require(os.path.join(self.root, "a"))
        self.assertIn("a/one.xsd", str(raised.exception))

    def test_the_command_exits_one_and_names_the_file(self):
        path = os.path.join(self.root, "a", "one.xsd")
        run = lambda: subprocess.run([sys.executable, os.path.join(HERE, "verify.py"), self.root],
                                     capture_output=True, text=True)
        self.assertEqual(run().returncode, 0)
        with open(path, "ab") as f:
            f.write(b" ")
        done = run()
        self.assertEqual(done.returncode, 1)
        self.assertIn("a/one.xsd", done.stderr)


class CommittedSchemasTest(unittest.TestCase):
    def test_the_committed_files_match_the_readme(self):
        self.assertEqual(verify.verify(HERE), [])

    def test_the_tools_that_read_the_schemas_refuse_a_changed_byte(self):
        """rows.py and generate.py stop before reading anything when a schema differs."""
        with tempfile.TemporaryDirectory() as copy:
            shutil.copy(os.path.join(HERE, "README.md"), copy)
            for name in ("ecma-376", "open-xml-sdk"):
                shutil.copytree(os.path.join(HERE, name), os.path.join(copy, name))
            with open(os.path.join(copy, "ecma-376", "pml.xsd"), "ab") as f:
                f.write(b" ")
            ecma, sdk = os.path.join(copy, "ecma-376"), os.path.join(copy, "open-xml-sdk")
            for command in ([os.path.join(TESTING, "coverage", "rows.py"), ecma, sdk],
                            [os.path.join(TESTING, "schema-instances", "generate.py"), ecma, sdk,
                             os.path.join(copy, "out")]):
                done = subprocess.run([sys.executable] + command, capture_output=True, text=True, timeout=120)
                self.assertNotEqual(done.returncode, 0, command[0])
                self.assertIn("ecma-376/pml.xsd", done.stderr, command[0])


if __name__ == "__main__":
    unittest.main()
