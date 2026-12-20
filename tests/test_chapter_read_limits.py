"""Synthetic tests for evaluate_chapter._read_bytes limits and change detection."""
from contextlib import contextmanager, redirect_stdout
import io
import json
import os
from pathlib import Path
import tempfile
import unittest
from unittest import mock

from scripts import evaluate_chapter as evaluation
from symlink_test_support import create_symlink_or_skip


def observe_read(read):
    original = Path.open

    @contextmanager
    def instrument(path, *args, **kwargs):
        with original(path, *args, **kwargs) as stream:
            proxy = mock.Mock(wraps=stream)
            proxy.read.side_effect = lambda size=-1: read(stream, size)
            yield proxy

    return mock.patch.object(Path, "open", instrument)


class ReadBytesTests(unittest.TestCase):
    def setUp(self):
        self.temp = tempfile.TemporaryDirectory()
        self.addCleanup(self.temp.cleanup)
        self.root = Path(self.temp.name)

    def file(self, name, data):
        path = self.root / name
        path.write_bytes(data)
        return path

    def test_empty_file_and_zero_limit(self):
        empty = self.file("empty.bin", b"")
        self.assertEqual(evaluation._read_bytes(empty, 0), b"")
        self.assertEqual(evaluation._read_bytes(empty, 8), b"")
        with self.assertRaises(evaluation.EvaluationError):
            evaluation._read_bytes(self.file("one.bin", b"x"), 0)

    def test_exact_limit_and_over_limit(self):
        path = self.file("exact.bin", b"abcd")
        self.assertEqual(evaluation._read_bytes(path, 4), b"abcd")
        with mock.patch.object(Path, "open", side_effect=AssertionError("opened oversized file")):
            with self.assertRaisesRegex(evaluation.EvaluationError, "size limit"):
                evaluation._read_bytes(path, 3)

    def test_rejects_directory(self):
        with self.assertRaises(evaluation.EvaluationError):
            evaluation._read_bytes(self.root, 64)

    def test_missing_input_is_not_a_regular_file(self):
        link = self.root / "link"
        with self.assertRaisesRegex(evaluation.EvaluationError, "regular input file"):
            evaluation._read_bytes(link, 9)

    def test_link_to_regular_file_is_rejected(self):
        link = self.root / "link"
        create_symlink_or_skip(link, self.file("target", b"abc"))
        with self.assertRaisesRegex(evaluation.EvaluationError, "regular input file"):
            evaluation._read_bytes(link, 9)

    def test_small_file_under_64mib_uses_bounded_read(self):
        data = b"abc"
        path = self.file("small.bin", data)
        sizes = []

        def read(stream, size):
            self.assertIsInstance(size, int)
            self.assertGreaterEqual(size, 0)
            self.assertLessEqual(size, len(data) + 1)
            sizes.append(size)
            return stream.read(size)

        with observe_read(read):
            self.assertEqual(evaluation._read_bytes(path, evaluation.MAX_JSON_BYTES), data)
        self.assertTrue(sizes)

    def test_rejects_change_after_read_and_short_or_long_reads(self):
        path = self.root / "note"

        def grow(stream, size):
            data = stream.read(size)
            with open(path, "ab") as target:
                target.write(b"x")
            return data

        for name, action in [("growth", grow),
                             ("short", lambda stream, size: stream.read(size)[:-1]),
                             ("long", lambda stream, size: stream.read(size) + b"x")]:
            with self.subTest(name):
                path.write_bytes(b"abcd")
                with observe_read(action), self.assertRaises(evaluation.EvaluationError):
                    evaluation._read_bytes(path, 10)

    def test_changed_mtime_with_unchanged_size_is_rejected(self):
        path = self.file("note", b"abc")

        def touch(stream, size):
            data = stream.read(size)
            os.utime(path, (1000000000, 1000000000))
            return data

        with observe_read(touch), self.assertRaisesRegex(evaluation.EvaluationError, "input changed"):
            evaluation._read_bytes(path, 3)

    def test_access_denied_is_not_reported_as_drift(self):
        path = self.file("note", b"abc")
        with mock.patch.object(Path, "open", side_effect=PermissionError("access denied")):
            with self.assertRaises(PermissionError):
                evaluation._read_bytes(path, 3)

    def test_cli_records_only_invalid_input_when_file_grows(self):
        reference = self.file("reference.json", b"{}")
        output = self.root / "report.json"

        def append(stream, size):
            data = stream.read(size)
            with open(reference, "ab") as target:
                target.write(b" ")
            return data

        args = ["--candidate", str(self.root / "candidate.json"),
                "--notes-root", str(self.root / "notes"), "--review", str(self.root / "review.json"),
                "--reference", str(reference), "--errata", str(self.root / "errata.json"),
                "--output", str(output)]
        with observe_read(append), redirect_stdout(io.StringIO()):
            self.assertEqual(evaluation.main(args), 2)
        report = json.loads(output.read_bytes())
        self.assertEqual(report["status"], "invalid_input")
        self.assertIn("input changed", report["errors"][0])
        for field in ("gate_passed", "human_gold_claim", "scientific_pass_claim",
                      "formal_200_atom_benchmark_claim"):
            self.assertIs(report[field], False)

    def test_rejects_growth_shrink_or_replacement_before_open(self):
        def append(target):
            with open(target, "ab") as stream:
                stream.write(b"x")

        replacement = self.file("other.bin", b"dcba")

        def substitute(target):
            mtime = target.stat().st_mtime_ns
            os.utime(replacement, ns=(mtime, mtime))
            replacement.replace(target)

        mutations = (("append", append), ("truncate", lambda p: os.truncate(p, 3)),
                     ("same length replacement", substitute))
        for name, mutate in mutations:
            with self.subTest(name):
                path, original = self.file("change.bin", b"abcd"), Path.open

                def opening(target, *args, _mutate=mutate, **kwargs):
                    _mutate(target)
                    return original(target, *args, **kwargs)

                with mock.patch.object(Path, "open", opening), self.assertRaises(evaluation.EvaluationError):
                    evaluation._read_bytes(path, 10)
