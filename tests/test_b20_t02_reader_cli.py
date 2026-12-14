"""Exercise the reader CLI against synthetic inputs and a temporary delivery tree."""

from contextlib import ExitStack
import io
import json
import os
from pathlib import Path
import sys
import tempfile
from types import SimpleNamespace
import unittest
from unittest import mock

from scripts.b20 import t02, t02_reader, t02_sources
from scripts.b20.extract_t01_fixtures import digest, encoded


@unittest.skipUnless(os.name == "posix", "Linux owner-only staging")
class ReaderCliTests(unittest.TestCase):
    def setUp(self):
        scratch = tempfile.TemporaryDirectory()
        self.addCleanup(scratch.cleanup)
        self.root = Path(scratch.name).resolve()
        self.trace_path = self.root / "text-trace.json"
        self.receipt_path = self.root / "reader-receipt.json"
        self.staging = self.root / "reader-stage"
        self.delivery = self.root / "B20-T01"
        self.blind = self.delivery / "blind"
        self.target = self.root / "b20-t02-reader-v1"
        self.pages = {1: "Synthetic page one.", 2: "Synthetic page two."}
        self.items = [
            {"id": "atom-a", "kind": "atom"},
            {"id": "atom-b", "kind": "atom"},
            {"id": "concept-a", "kind": "concept"},
        ]
        self.trace = {
            "schema_version": 1,
            "status": "blocked",
            "gate_passed": False,
            "human_gold_claim": False,
            "scientific_pass_claim": False,
            "historical_ai": {
                "run_id": "synthetic-run",
                "source_sha256": digest(b"synthetic source"),
                "necessary_gaps": ["atom-b"],
            },
            "units": {},
            "references": {"atom-a": {"page": 1}, "atom-b": {"page": 2}},
            "candidates": {},
        }
        self.spans = {
            "atom-a": [{
                "start_byte": 0,
                "end_byte": 4,
                "parts": [{"start_byte": 0, "end_byte": 4, "accepted": True, "failed": False,
                           "sampled": True, "supported": True}],
            }],
            "atom-b": [{
                "start_byte": 0,
                "end_byte": 6,
                "parts": [{"start_byte": 0, "end_byte": 6, "accepted": False, "failed": True,
                           "sampled": False, "supported": False}],
            }],
        }
        self.raw = b"<html>SYNTHETIC_READER_BODY</html>"
        self.data = SimpleNamespace(
            pages=self.pages,
            book={"items": self.items},
            freeze={"blind_review": {"materials": [
                {"id": "B4", "path": str(self.blind / "sample-index.json")},
                {"id": "B5", "path": str(self.blind / "sheets.json")},
            ]}},
        )
        self.ledger = t02.trace_bytes(self.trace)
        self.trace_path.write_bytes(self.ledger)
        self.coverage = mock.Mock(return_value=self.spans)
        self.render = mock.Mock(return_value=self.raw)
        patches = ExitStack()
        self.addCleanup(patches.close)
        patches.enter_context(mock.patch.multiple(
            t02_reader, RECEIPT=self.receipt_path, STAGING=self.staging))
        patches.enter_context(mock.patch.multiple(
            t02, TRACE=self.trace_path, materials=mock.Mock(return_value=(self.trace, {}, []))))
        patches.enter_context(mock.patch.object(t02_sources, "read_originals", return_value=self.data))
        patches.enter_context(mock.patch.dict(sys.modules, {
            "scripts.b20.t02_coverage": SimpleNamespace(coverage=self.coverage),
            "scripts.b20.t02_reading": SimpleNamespace(render=self.render),
        }))

    def invoke(self, *actions):
        out = io.BytesIO()
        with mock.patch.object(t02_reader.sys, "stdout", SimpleNamespace(buffer=out)):
            t02_reader.main(list(actions))
        return out.getvalue()

    def prepare_receipt(self):
        proof = self.invoke("emit")
        self.receipt_path.write_bytes(proof)
        return proof

    def assert_undelivered(self):
        self.assertFalse(self.staging.exists())
        self.assertFalse(self.target.exists())
        self.assertFalse(self.delivery.exists())

    def assert_actions_rejected(self, proof, actions, message):
        for action in actions:
            with self.subTest(action=action, error=message):
                with self.assertRaises(ValueError) as caught:
                    self.invoke(action)
                self.assertEqual(str(caught.exception), message)
                self.assertEqual(self.receipt_path.read_bytes(), proof)
                self.assert_undelivered()

    def test_emit_outputs_only_unsigned_receipt_and_check_is_read_only(self):
        proof = self.invoke("emit")
        receipt = json.loads(proof)
        self.assertEqual(proof, encoded(receipt) + b"\n")
        self.assertNotIn(self.raw, proof)
        for text in self.pages.values():
            self.assertNotIn(text.encode(), proof)
        self.assertEqual((receipt["schema_version"], receipt["kind"]), (1, "historical_text_ranges"))
        self.assertEqual((receipt["run_id"], receipt["source_sha256"]),
                         ("synthetic-run", digest(b"synthetic source")))
        self.assertEqual(receipt["trace_sha256"], digest(self.ledger))
        self.assertEqual(receipt["coverage_sha256"], digest(encoded(self.spans)))
        self.assertEqual(receipt["page_bytes"],
                         {str(page): len(text) for page, text in self.pages.items()})
        self.assertEqual(receipt["document"], {
            "filename": t02_reader.FILE_NAME, "bytes": len(self.raw), "sha256": digest(self.raw),
        })
        self.assertEqual(receipt["coverage"]["all"]["references"], 2)
        self.assertEqual(receipt["coverage"]["all"]["passages"], 2)
        self.assertEqual(set(receipt["coverage"]["by_gap"]), {"atom-b"})
        self.assertEqual(receipt["human_signed"], 0)
        self.assertEqual(receipt["new_run"], "not_run")
        self.assertIs(receipt["gate_passed"], False)
        self.assertIs(receipt["scientific_pass_claim"], False)
        atoms = [item for item in self.items if item["kind"] == "atom"]
        self.coverage.assert_called_once_with(self.data, self.trace)
        self.render.assert_called_once_with(self.pages, atoms, self.trace, self.spans)
        self.assertFalse(self.receipt_path.exists())
        self.assert_undelivered()

        self.receipt_path.write_bytes(proof)
        before = {path.name: (path.read_bytes(), path.stat().st_mtime_ns)
                  for path in self.root.iterdir()}
        self.assertEqual(self.invoke(), proof)
        self.assertEqual(self.invoke("check"), proof)
        after = {path.name: (path.read_bytes(), path.stat().st_mtime_ns)
                 for path in self.root.iterdir()}
        self.assertEqual(after, before)
        self.assert_undelivered()
        self.assertEqual(self.coverage.call_count, 3)
        self.assertEqual(self.render.call_count, 3)

    def test_build_validation_failures_never_deliver(self):
        proof = self.prepare_receipt()
        drifted = self.ledger.replace(b"synthetic-run", b"synthetic-rum")
        self.assertEqual(len(drifted), len(self.ledger))
        self.assertNotEqual(drifted, self.ledger)
        self.trace_path.write_bytes(drifted)
        self.assert_actions_rejected(proof, ("emit", "check", "stage", "verify"),
                                     "bad size or SHA: text-trace.json")
        self.trace_path.write_bytes(self.ledger)

        self.coverage.return_value = {"atom-a": self.spans["atom-a"]}
        self.assert_actions_rejected(proof, ("check", "stage", "verify"), "reader reference mismatch")

        self.coverage.return_value = self.spans
        self.render.return_value = b""
        self.assert_actions_rejected(proof, ("check", "stage", "verify"), "reader size limit")
        self.render.return_value = self.raw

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
                    with self.assertRaises(ValueError) as caught:
                        self.invoke(action)
                    self.assertEqual(str(caught.exception), "bad size or SHA: reader-receipt.json")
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

    def test_stage_and_verify_targets_differ_and_verify_does_not_write(self):
        proof = self.prepare_receipt()
        self.target.mkdir()
        with self.assertRaises(ValueError) as caught:
            self.invoke("stage")
        self.assertEqual(str(caught.exception), "reader already delivered")
        self.assertFalse(self.staging.exists())
        self.target.rmdir()

        self.assertEqual(self.invoke("stage"), proof)
        reader_file = self.staging / t02_reader.FILE_NAME
        self.assertEqual(reader_file.read_bytes(), self.raw)
        self.assertFalse(self.target.exists() or self.delivery.exists())

        staged = {path.name: (path.read_bytes(), path.stat().st_mtime_ns)
                  for path in self.staging.iterdir()}
        calls = []

        def verify_only(root, raw, *, create, windows_copy=False):
            calls.append((root, raw, create, windows_copy))

        with mock.patch.object(t02_reader, "deliver", verify_only):
            self.assertEqual(self.invoke("verify"), proof)
        self.assertEqual(calls, [(self.target, self.raw, False, True)])
        self.assertNotEqual(self.target, self.staging)
        self.assertEqual({path.name for path in self.root.iterdir()},
                         {"text-trace.json", "reader-receipt.json", "reader-stage"})
        self.assertEqual({path.name: (path.read_bytes(), path.stat().st_mtime_ns)
                          for path in self.staging.iterdir()}, staged)
