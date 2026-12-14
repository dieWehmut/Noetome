"""Synthetic summary and private-delivery checks; no frozen materials are read."""
import os
from pathlib import Path
import tempfile
import unittest

from scripts.b20 import t02_packet, t02_reader


FAILURES = (ValueError, OSError)


def make_part(start, end, *, accepted=False, failed=False, sampled=False, supported=False):
    return {"start_byte": start, "end_byte": end, "accepted": accepted,
            "failed": failed, "sampled": sampled, "supported": supported}


def make_span(start, end, parts, page=1):
    return {"page": page, "start_byte": start, "end_byte": end,
            "quote_sha256": "0" * 64, "parts": parts}


class SummaryTests(unittest.TestCase):
    def setUp(self):
        self.spans = {
            "gap-one": [
                make_span(0, 8, [
                    make_part(0, 4, accepted=True, failed=True, sampled=True, supported=True),
                    make_part(4, 8, accepted=True, sampled=True),
                ], page=1),
                make_span(8, 12, [make_part(8, 12, failed=True, supported=True)], page=2),
            ],
            "gap-two": [make_span(20, 24, [make_part(20, 24, accepted=True)])],
            "other-repeat": [
                make_span(30, 34, [make_part(30, 34, accepted=True, sampled=True)]),
                make_span(30, 34, [make_part(30, 34, accepted=True, sampled=True)]),
            ],
            "other-overlap": [make_span(30, 34, [
                make_part(30, 34, accepted=True, failed=True, supported=True),
            ])],
        }

    def test_whole_reference_status_counts_typed_bytes_and_overlaps(self):
        summary = t02_reader.summarize(self.spans, ["gap-one", "gap-two"])
        self.assertEqual(summary, {
            "all": {
                "references": 4,
                "passages": 6,
                "accepted": {"full": 3, "partial": 1, "none": 0},
                "failed": {"full": 1, "partial": 1, "none": 2},
                "sampled": {"full": 1, "partial": 1, "none": 2},
                "supported": {"full": 1, "partial": 1, "none": 2},
            },
            "necessary_gaps": {
                "references": 2,
                "passages": 3,
                "accepted": {"full": 1, "partial": 1, "none": 0},
                "failed": {"full": 0, "partial": 1, "none": 1},
                "sampled": {"full": 0, "partial": 1, "none": 1},
                "supported": {"full": 0, "partial": 1, "none": 1},
            },
            "by_gap": {
                "gap-one": {"bytes": 12, "accepted": 8, "failed": 8, "sampled": 8, "supported": 8},
                "gap-two": {"bytes": 4, "accepted": 4, "failed": 0, "sampled": 0, "supported": 0},
            },
        })

    def test_gap_ids_must_be_unique_and_known(self):
        for gaps in (["gap-one", "gap-one"], ["missing"], ["gap-one", "missing"]):
            with self.subTest(gaps=gaps), self.assertRaises(ValueError):
                t02_reader.summarize(self.spans, gaps)
        empty = t02_reader.summarize(self.spans, [])
        self.assertEqual(empty["necessary_gaps"]["references"], 0)
        self.assertEqual(empty["necessary_gaps"]["passages"], 0)
        self.assertEqual(empty["by_gap"], {})

    def test_malformed_segments_are_rejected(self):
        cases = {
            "missing-head": [make_span(0, 10, [make_part(2, 10)])],
            "missing-gap": [make_span(0, 10, [make_part(0, 4), make_part(6, 10)])],
            "missing-tail": [make_span(0, 10, [make_part(0, 4)])],
            "empty-range": [make_span(5, 5, [])],
            "empty-parts": [make_span(0, 10, [])],
            "overlap": [make_span(0, 10, [make_part(0, 6), make_part(5, 10)])],
            "duplicate": [make_span(0, 10, [make_part(0, 10), make_part(0, 10)])],
            "past-end": [make_span(0, 10, [make_part(0, 11)])],
            "negative-part": [make_span(0, 10, [make_part(-1, 10)])],
            "negative-passage": [make_span(-1, 10, [make_part(-1, 10)])],
            "bool-offset": [make_span(0, 10, [make_part(False, 10)])],
        }
        for name, passages in cases.items():
            with self.subTest(name=name), self.assertRaises(ValueError):
                t02_reader.summarize({"ref": passages}, [])

    def test_non_boolean_flags_are_rejected(self):
        for flag in ("accepted", "failed", "sampled", "supported"):
            for value in (0, 1, None, "yes"):
                malformed = make_part(0, 10)
                malformed[flag] = value
                with self.subTest(flag=flag, value=value), self.assertRaises(ValueError):
                    t02_reader.summarize({"ref": [make_span(0, 10, [malformed])]}, [])


@unittest.skipUnless(os.name == "posix", "Private reader delivery requires POSIX modes and links")
class DeliveryTests(unittest.TestCase):
    def setUp(self):
        scratch = tempfile.TemporaryDirectory()
        self.addCleanup(scratch.cleanup)
        self.parent = Path(scratch.name).resolve()
        self.root = self.parent / "reader"
        self.raw = b"<html>synthetic</html>"

    def make_reader(self, name):
        root = self.parent / name
        t02_reader.deliver(root, self.raw, create=True)
        return root

    def test_create_is_exclusive_and_private(self):
        t02_reader.deliver(self.root, self.raw, create=True)
        self.assertEqual(self.root.stat().st_mode & 0o777, 0o700)
        self.assertEqual(os.listdir(self.root), [t02_reader.FILE_NAME])
        target = self.root / t02_reader.FILE_NAME
        self.assertEqual(target.stat().st_mode & 0o777, 0o600)
        self.assertEqual(target.read_bytes(), self.raw)
        t02_reader.deliver(self.root, self.raw, create=False)
        with self.assertRaises(FAILURES):
            t02_reader.deliver(self.root, self.raw, create=True)
        self.assertEqual(target.read_bytes(), self.raw)
        occupied = self.parent / "occupied"
        occupied.write_bytes(b"keep")
        with self.assertRaises(FAILURES):
            t02_reader.deliver(occupied, self.raw, create=True)
        self.assertEqual(occupied.read_bytes(), b"keep")

    def test_create_requires_an_absolute_path(self):
        original = os.getcwd()
        self.addCleanup(os.chdir, original)
        os.chdir(self.parent)
        with self.assertRaises(FAILURES):
            t02_reader.deliver(Path("relative-reader"), self.raw, create=True)
        self.assertFalse((self.parent / "relative-reader").exists())

    def test_verify_requires_an_existing_reader(self):
        missing = self.parent / "missing"
        with self.assertRaises(FAILURES):
            t02_reader.deliver(missing, self.raw, create=False)
        self.assertFalse(missing.exists())

    def test_empty_and_oversized_raw_are_rejected(self):
        oversized = b"x" * (t02_packet.LIMIT + 1)
        for raw in (b"", oversized):
            target = self.parent / f"rejected-{len(raw)}"
            with self.subTest(size=len(raw)), self.assertRaises(FAILURES):
                t02_reader.deliver(target, raw, create=True)
            self.assertFalse(target.exists())
        t02_reader.deliver(self.root, self.raw, create=True)
        for raw in (b"", oversized):
            with self.subTest(verify_size=len(raw)), self.assertRaises(FAILURES):
                t02_reader.deliver(self.root, raw, create=False)
        self.assertEqual((self.root / t02_reader.FILE_NAME).read_bytes(), self.raw)

    def test_verify_rejects_extra_entries_links_and_changed_html(self):
        root = self.make_reader("extra")
        (root / "extra.txt").write_bytes(b"extra")
        with self.assertRaises(FAILURES):
            t02_reader.deliver(root, self.raw, create=False)

        root = self.make_reader("symlink")
        target = root / t02_reader.FILE_NAME
        outside = self.parent / "outside.html"
        outside.write_bytes(self.raw)
        target.unlink()
        target.symlink_to(outside)
        with self.assertRaises(FAILURES):
            t02_reader.deliver(root, self.raw, create=False)
        self.assertTrue(target.is_symlink())

        root = self.make_reader("hardlink")
        target = root / t02_reader.FILE_NAME
        shadow = self.parent / "shadow.html"
        os.link(target, shadow)
        with self.assertRaises(FAILURES):
            t02_reader.deliver(root, self.raw, create=False)

        root = self.make_reader("changed")
        target = root / t02_reader.FILE_NAME
        target.write_bytes(self.raw + b"!")
        with self.assertRaises(FAILURES):
            t02_reader.deliver(root, self.raw, create=False)
        self.assertEqual(target.read_bytes(), self.raw + b"!")

    def test_verify_rejects_widened_permissions(self):
        root = self.make_reader("directory-mode")
        root.chmod(0o755)
        with self.assertRaises(FAILURES):
            t02_reader.deliver(root, self.raw, create=False)

        root = self.make_reader("file-mode")
        (root / t02_reader.FILE_NAME).chmod(0o644)
        with self.assertRaises(FAILURES):
            t02_reader.deliver(root, self.raw, create=False)

    def test_windows_copy_cannot_create(self):
        with self.assertRaises(FAILURES):
            t02_reader.deliver(self.root, self.raw, create=True, windows_copy=True)
        self.assertFalse(self.root.exists())
        with self.assertRaises(FAILURES):
            t02_reader.deliver(self.root, self.raw, create=False, windows_copy=True)
        self.assertFalse(self.root.exists())
