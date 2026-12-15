"""Exercise the review-desk CLI against synthetic inputs and a temporary delivery tree."""

from contextlib import ExitStack
import io
import json
import os
from pathlib import Path
import tempfile
from types import SimpleNamespace
import unittest
from unittest import mock

from scripts.b20 import t02_desk, t02_reader, t02_sources
from scripts.b20.extract_t01_fixtures import encoded


@unittest.skipUnless(os.name == "posix", "Linux owner-only staging")
class DeskCliTests(unittest.TestCase):
    def setUp(self):
        scratch = tempfile.TemporaryDirectory()
        self.addCleanup(scratch.cleanup)
        self.root = Path(scratch.name).resolve()
        self.receipt_path = self.root / "desk-receipt.json"
        self.staging = self.root / "desk-stage"
        self.delivery = self.root / "B20-T01"
        self.blind = self.delivery / "blind"
        self.target = self.root / "b20-t02-review-desk-v1"
        self.raw = b"<!doctype html><p>SYNTHETIC_DESK_BODY</p>"
        self.receipt = encoded({
            "schema_version": 1, "kind": "unsigned_named_text_desk",
            "gate_passed": False, "scientific_pass_claim": False,
        }) + b"\n"
        self.data = SimpleNamespace(freeze={"blind_review": {"materials": [
            {"id": "B4", "path": str(self.blind / "sample-index.json")},
            {"id": "B5", "path": str(self.blind / "sheets.json")},
        ]}})
        patches = ExitStack()
        self.addCleanup(patches.close)
        patches.enter_context(mock.patch.multiple(
            t02_desk, RECEIPT=self.receipt_path, STAGING=self.staging))
        self.read = patches.enter_context(
            mock.patch.object(t02_sources, "read_originals", return_value=self.data))
        self.build = patches.enter_context(
            mock.patch.object(t02_desk, "build", return_value=(self.raw, self.receipt)))

    def invoke(self, *actions):
        out = io.BytesIO()
        with mock.patch.object(t02_desk.sys, "stdout", SimpleNamespace(buffer=out)):
            t02_desk.main(list(actions))
        return out.getvalue()

    def prepare_receipt(self):
        proof = self.invoke("emit")
        self.receipt_path.write_bytes(proof)
        return proof

    def assert_undelivered(self):
        self.assertFalse(self.staging.exists())
        self.assertFalse(self.target.exists())
        self.assertFalse(self.delivery.exists())

    def state(self):
        return {str(path.relative_to(self.root)):
                (path.read_bytes() if path.is_file() else None, path.stat().st_mtime_ns)
                for path in self.root.rglob("*")}

    def test_emit_and_default_check_are_read_only(self):
        self.assertEqual(t02_desk.FILE_NAME, "文本复核工作台.html")
        proof = self.invoke("emit")
        self.assertEqual(proof, self.receipt)
        self.assertEqual(json.loads(proof)["kind"], "unsigned_named_text_desk")
        self.assertNotIn(self.raw, proof)
        self.assertFalse(self.receipt_path.exists())
        self.assert_undelivered()
        self.read.assert_called_once_with()
        self.build.assert_called_once_with(self.data)

        self.receipt_path.write_bytes(proof)
        before = self.state()
        self.assertEqual(self.invoke(), proof)
        self.assertEqual(self.invoke("check"), proof)
        self.assertEqual(self.state(), before)
        self.assert_undelivered()
        self.assertEqual(self.read.call_count, 3)
        self.assertEqual(self.build.call_count, 3)

        with mock.patch.object(t02_desk.sys, "stderr", io.StringIO()):
            for argv in (("bogus",), ("check", "extra")):
                with self.subTest(argv=argv), self.assertRaises(SystemExit):
                    self.invoke(*argv)
        self.assertEqual(self.read.call_count, 3)
        self.assertEqual(self.build.call_count, 3)

    def test_tampered_or_missing_public_receipt_blocks_delivery(self):
        proof = self.prepare_receipt()
        forged = proof.replace(b'"gate_passed":false', b'"gate_passed":true ')
        self.assertEqual(len(forged), len(proof))
        self.assertNotEqual(forged, proof)
        self.receipt_path.write_bytes(forged)
        with mock.patch.object(t02_reader, "deliver",
                               side_effect=AssertionError("unexpected delivery")) as deliver:
            for action in ("check", "stage", "verify"):
                with self.subTest(receipt="tampered", action=action):
                    with self.assertRaises(ValueError):
                        self.invoke(action)
                    self.assertEqual(self.receipt_path.read_bytes(), forged)
                    self.assert_undelivered()
            self.receipt_path.unlink()
            for action in ("check", "stage", "verify"):
                with self.subTest(receipt="missing", action=action):
                    with self.assertRaises(FileNotFoundError):
                        self.invoke(action)
                    self.assertFalse(self.receipt_path.exists())
                    self.assert_undelivered()
        deliver.assert_not_called()

    def test_existing_target_or_staging_is_preserved(self):
        self.prepare_receipt()
        self.target.mkdir()
        kept_target = self.target / "keep.txt"
        kept_target.write_bytes(b"existing target")
        with mock.patch.object(t02_reader, "deliver",
                               side_effect=AssertionError("unexpected delivery")) as deliver:
            with self.assertRaises(ValueError):
                self.invoke("stage")
        deliver.assert_not_called()
        self.assertEqual(kept_target.read_bytes(), b"existing target")
        self.assertEqual(list(self.target.iterdir()), [kept_target])
        self.assertFalse(self.staging.exists())

        kept_target.unlink()
        self.target.rmdir()
        self.staging.mkdir()
        kept_stage = self.staging / "keep.txt"
        kept_stage.write_bytes(b"existing staging")
        with self.assertRaises((ValueError, OSError)):
            self.invoke("stage")
        self.assertEqual(kept_stage.read_bytes(), b"existing staging")
        self.assertEqual(list(self.staging.iterdir()), [kept_stage])
        self.assertFalse(self.target.exists())

    def test_stage_and_verify_use_isolated_targets_and_verify_does_not_write(self):
        proof = self.prepare_receipt()
        calls = []
        real_deliver = t02_reader.deliver

        def deliver(root, raw, *, create, windows_copy=False, filename=t02_reader.FILE_NAME):
            calls.append((root, raw, create, windows_copy, filename))
            if not windows_copy:
                real_deliver(root, raw, create=create, windows_copy=windows_copy, filename=filename)

        with mock.patch.object(t02_reader, "deliver", deliver):
            self.assertEqual(self.invoke("stage"), proof)
            self.assertEqual(calls, [(self.staging, self.raw, True, False, t02_desk.FILE_NAME)])
            self.assertEqual((self.staging / t02_desk.FILE_NAME).read_bytes(), self.raw)
            self.assertFalse(self.target.exists() or self.delivery.exists())
            staged = self.state()
            self.assertEqual(self.invoke("verify"), proof)
        self.assertEqual(calls, [
            (self.staging, self.raw, True, False, t02_desk.FILE_NAME),
            (self.target, self.raw, False, True, t02_desk.FILE_NAME),
        ])
        self.assertNotEqual(self.target, self.staging)
        self.assertEqual(set(self.root.iterdir()), {self.receipt_path, self.staging})
        self.assertEqual(self.state(), staged)
        self.assertFalse(self.target.exists() or self.delivery.exists())
