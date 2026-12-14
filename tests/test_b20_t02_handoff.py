"""The rehearsal command must not overwrite a handoff or trust an edited receipt."""
from contextlib import ExitStack
import io
import json
import os
from pathlib import Path
import shutil
from types import SimpleNamespace
import tempfile
import unittest
from unittest import mock

from scripts.b20 import t02


@unittest.skipUnless(os.name == "posix", "Linux owner-only staging")
class HandoffTests(unittest.TestCase):
    def setUp(self):
        scratch = tempfile.TemporaryDirectory()
        self.addCleanup(scratch.cleanup)
        root = Path(scratch.name).resolve()
        self.target = root / "blind"
        self.stage = root / "sheets"
        self.secret = root / "key"
        self.receipt = root / "receipt.json"
        self.trace = root / "trace.json"
        self.materials = [{"id": key, "path": str(self.target / name)}
                          for key, name in (("B4", "sample-index.json"), ("B5", "sheets.json"))]
        data = SimpleNamespace(freeze={"blind_review": {"materials": self.materials}})
        payload = ({"units": {}, "candidates": {}, "references": {}, "status": "blocked"},
                   {"unit": {"page": 34, "text": "A synthetic example."}},
                   [{"id": "hidden", "side": "reference", "unit_id": "unit", "claim": "Example",
                     "qualifiers": [], "quotes": ["example"]}])
        patches = ExitStack()
        self.addCleanup(patches.close)
        patches.enter_context(mock.patch.multiple(t02, TRACE=self.trace, RECEIPT=self.receipt,
                                                   KEY_ROOT=self.secret, STAGING_ROOT=self.stage))
        patches.enter_context(mock.patch.object(t02.sources, "read_originals", return_value=data))
        patches.enter_context(mock.patch.object(t02, "materials", return_value=payload))
        self.trace.write_bytes(self.invoke("emit"))

    def invoke(self, *actions):
        out = io.BytesIO()
        with mock.patch.object(t02.sys, "stdout", SimpleNamespace(buffer=out)):
            t02.main(list(actions))
        return out.getvalue()

    def test_only_seal_creates_a_packet_and_verify_requires_the_delivered_copy(self):
        self.assertEqual(json.loads(self.invoke())["new_run"], "not_run")
        self.assertFalse(self.stage.exists() or self.secret.exists() or self.target.exists())
        proof = self.invoke("seal")
        self.assertNotIn(b"hidden", proof)
        self.assertEqual(json.loads(proof)["packet"]["signoff"], "pending")
        self.assertFalse(self.target.exists())
        self.receipt.write_bytes(proof)
        with self.assertRaises(OSError):
            self.invoke("verify")
        shutil.copytree(self.stage, self.target)
        self.assertEqual(self.invoke("verify"), proof)
        self.receipt.write_bytes(proof.replace(b"pending", b"signed"))
        with self.assertRaises(ValueError):
            self.invoke("verify")
        self.receipt.write_bytes(proof)
        (self.target / "盲审.html").write_bytes(b"edited")
        with self.assertRaises(ValueError):
            self.invoke("verify")
        self.assertEqual((self.target / "盲审.html").read_bytes(), b"edited")

    def test_changed_trace_redirect_expired_deadline_or_prior_delivery_prevent_staging(self):
        raw = self.trace.read_bytes()
        self.trace.write_bytes(raw + b" ")
        with self.assertRaises(ValueError):
            self.invoke("seal")
        self.trace.write_bytes(raw)
        self.materials[0]["path"] = str(self.target.parent / "sample-index.json")
        with self.assertRaises(ValueError):
            self.invoke("seal")
        self.materials[0]["path"] = str(self.target / "sample-index.json")
        with mock.patch.object(t02.time, "monotonic", side_effect=[0, 2700]), self.assertRaises(ValueError):
            self.invoke("seal")
        for entry in (self.receipt, self.target):
            entry.write_bytes(b"existing")
            with self.assertRaises(ValueError):
                self.invoke("seal")
            self.assertEqual(entry.read_bytes(), b"existing")
            entry.unlink()
        self.assertFalse(self.stage.exists() or self.secret.exists())

    def test_offline_limit_rejects_all_actions_without_staging_or_results(self):
        trace = self.trace.read_bytes()
        for action in ("emit", "check", "seal", "verify"):
            with self.subTest(action=action):
                with mock.patch.object(t02.time, "monotonic", side_effect=[0, 2700]):
                    with self.assertRaises(ValueError) as caught:
                        self.invoke(action)
                self.assertEqual(str(caught.exception), "offline time limit")
                self.assertEqual(self.trace.read_bytes(), trace)
                self.assertFalse(self.stage.exists() or self.secret.exists()
                                 or self.target.exists() or self.receipt.exists())
