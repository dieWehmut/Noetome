"""Synthetic checks for the desk filename in the private reader delivery."""

import inspect
import os
from pathlib import Path
import tempfile
import unittest

from scripts.b20 import t02_packet, t02_reader


DESK_NAME = "文本复核工作台.html"
FAILURES = (ValueError, OSError)


@unittest.skipUnless(os.name == "posix", "Private reader delivery requires POSIX modes and links")
class DeskDeliveryTests(unittest.TestCase):
    def setUp(self):
        scratch = tempfile.TemporaryDirectory()
        self.addCleanup(scratch.cleanup)
        self.workspace = Path(scratch.name).resolve()
        self.parent = self.workspace / "sandbox"
        self.parent.mkdir()
        self.raw = b"<html>synthetic desk reader</html>"

    def test_desk_name_is_keyword_only_private_and_exclusive(self):
        parameters = inspect.signature(t02_reader.deliver).parameters
        self.assertEqual(parameters["filename"].kind, inspect.Parameter.KEYWORD_ONLY)
        self.assertEqual(parameters["filename"].default, t02_reader.FILE_NAME)
        root = self.parent / "desk"
        t02_reader.deliver(root, self.raw, create=True, filename=DESK_NAME)
        self.assertEqual(root.stat().st_mode & 0o777, 0o700)
        self.assertEqual(os.listdir(root), [DESK_NAME])
        target = root / DESK_NAME
        self.assertEqual(target.stat().st_mode & 0o777, 0o600)
        self.assertEqual(target.read_bytes(), self.raw)
        t02_reader.deliver(root, self.raw, create=False, filename=DESK_NAME)
        with self.assertRaises(FAILURES):
            t02_reader.deliver(root, self.raw, create=True, filename=DESK_NAME)
        self.assertEqual(target.read_bytes(), self.raw)
        other = self.parent / "windows"
        with self.assertRaises(FAILURES):
            t02_reader.deliver(other, self.raw, create=True, windows_copy=True, filename=DESK_NAME)
        self.assertFalse(other.exists())

    def test_default_name_is_unchanged_and_names_cannot_be_mixed(self):
        root = self.parent / "default"
        t02_reader.deliver(root, self.raw, create=True)
        self.assertEqual(os.listdir(root), [t02_reader.FILE_NAME])
        for kwargs in ({"create": False, "filename": DESK_NAME},
                       {"create": True, "filename": DESK_NAME}):
            with self.subTest(create=kwargs["create"]), self.assertRaises(FAILURES):
                t02_reader.deliver(root, self.raw, **kwargs)
        self.assertEqual(os.listdir(root), [t02_reader.FILE_NAME])
        self.assertEqual((root / t02_reader.FILE_NAME).read_bytes(), self.raw)
        t02_reader.deliver(root, self.raw, create=False)

        desk = self.parent / "desk"
        t02_reader.deliver(desk, self.raw, create=True, filename=DESK_NAME)
        with self.assertRaises(FAILURES):
            t02_reader.deliver(desk, self.raw, create=False)
        self.assertEqual(os.listdir(desk), [DESK_NAME])
        self.assertEqual((desk / DESK_NAME).read_bytes(), self.raw)

    def test_invalid_filenames_are_rejected_without_writes(self):
        absolute = str(self.workspace / "outside.html")
        names = ("", ".", "..", "../章节回读.html", "subdir/章节回读.html", "./章节回读.html",
                 absolute, "章节回读.html/", "文本复核工作台.html ", "other.html",
                 "文本复核工作台.html/../章节回读.html", Path("章节回读.html"), "x" * 300)
        before = set(self.workspace.iterdir())
        for index, name in enumerate(names):
            root = self.parent / f"rejected-{index}"
            with self.subTest(filename=repr(name)), self.assertRaises(FAILURES):
                t02_reader.deliver(root, self.raw, create=True, filename=name)
            self.assertFalse(root.exists())
        self.assertEqual(set(self.workspace.iterdir()), before)
        self.assertEqual(list(self.parent.iterdir()), [])

        root = self.parent / "existing"
        t02_reader.deliver(root, self.raw, create=True)
        target = root / t02_reader.FILE_NAME
        state = (target.read_bytes(), target.stat().st_mode, target.stat().st_mtime_ns)
        for name in names:
            with self.subTest(verify=repr(name)), self.assertRaises(FAILURES):
                t02_reader.deliver(root, self.raw, create=False, filename=name)
        self.assertEqual(target.read_bytes(), state[0])
        self.assertEqual((target.stat().st_mode, target.stat().st_mtime_ns), state[1:])
        self.assertEqual(os.listdir(root), [t02_reader.FILE_NAME])

    def test_size_limits_keep_original_bytes_for_both_names(self):
        oversized = b"x" * (t02_packet.LIMIT + 1)
        for index, filename in enumerate((t02_reader.FILE_NAME, DESK_NAME)):
            root = self.parent / f"limited-{index}"
            for raw in (b"", oversized):
                with self.subTest(filename=filename, size=len(raw)), self.assertRaises(FAILURES):
                    t02_reader.deliver(root, raw, create=True, filename=filename)
                self.assertFalse(root.exists())
            t02_reader.deliver(root, self.raw, create=True, filename=filename)
            target = root / filename
            state = (target.read_bytes(), target.stat().st_mode, target.stat().st_mtime_ns)
            for raw in (b"", oversized):
                with self.subTest(verify=filename, size=len(raw)), self.assertRaises(FAILURES):
                    t02_reader.deliver(root, raw, create=False, filename=filename)
            self.assertEqual(target.read_bytes(), state[0])
            self.assertEqual((target.stat().st_mode, target.stat().st_mtime_ns), state[1:])


if __name__ == "__main__":
    unittest.main()
