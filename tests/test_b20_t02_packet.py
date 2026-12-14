"""No production paths or materials. Exercise exclusive creation and sealed-label replay."""
import json
import os
from pathlib import Path
import tempfile
import unittest

from scripts.b20.extract_t01_fixtures import digest
from scripts.b20.t02_packet import packet


@unittest.skipUnless(os.name == "posix", "Owner-only sealing requires Linux file descriptors")
class PacketTests(unittest.TestCase):
    def setUp(self):
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.root = Path(temp.name).resolve()
        self.output = self.root / "blind"
        self.secret = self.root / "key"
        self.units = {"z": {"page": 2, "text": "One & <Two>."}, "a": {"page": 1, "text": "Empty."}}
        self.rows = [{"unit_id": "z", "side": side, "id": "secret-id", "claim": "<Two>",
                      "qualifiers": ["&"], "quotes": ["<Two>"]} for side in ("reference", "candidate")]
        self.trace = digest(b"synthetic ledger")
        self.args = self.output, self.secret, self.units, self.rows, self.trace

    def test_blind_output_has_no_key_and_roundtrips_only_with_untouched_sources(self):
        receipt = packet(*self.args, create=True)
        self.assertEqual(packet(*self.args, create=False), receipt)
        self.assertEqual(self.secret.stat().st_mode & 0o777, 0o700)
        self.assertEqual(self.output.stat().st_mode & 0o777, 0o700)
        self.assertEqual(set(p.name for p in self.output.iterdir()), {"sample-index.json", "sheets.json", "盲审.html"})
        for path in self.output.iterdir():
            self.assertEqual(path.stat().st_mode & 0o777, 0o600)
            self.assertNotIn(b"secret-id", path.read_bytes())
        sheets = json.loads((self.output / "sheets.json").read_bytes())
        self.assertEqual(sorted(len(s["rows"]) for s in sheets), [0, 2])
        self.assertNotIn("<Two>", (self.output / "盲审.html").read_text(encoding="utf-8"))
        self.assertIn("&lt;Two&gt;", (self.output / "盲审.html").read_text(encoding="utf-8"))
        with self.assertRaises((ValueError, FileExistsError)):
            packet(*self.args, create=True)
        self.rows[0]["claim"] = "different"
        with self.assertRaises(ValueError):
            packet(*self.args, create=False)
        self.rows[0]["claim"] = "<Two>"
        (self.output / "sheets.json").write_bytes(b"[]")
        with self.assertRaises(ValueError):
            packet(*self.args, create=False)
        self.assertEqual((self.output / "sheets.json").read_bytes(), b"[]")

    def test_existing_directories_symlinks_and_dangling_targets_are_never_reused(self):
        for target in [self.output, self.secret]:
            for existing in [self.root, self.root / "absent"]:
                target.symlink_to(existing, target_is_directory=True)
                with self.assertRaises((ValueError, OSError)):
                    packet(*self.args, create=True)
                self.assertTrue(target.is_symlink())
                target.unlink()
                self.assertEqual(list(self.root.iterdir()), [])
        self.output.mkdir()
        with self.assertRaises((ValueError, FileExistsError)):
            packet(*self.args, create=True)
        self.assertEqual(list(self.output.iterdir()), [])
        self.assertFalse(self.secret.exists())

    def test_extra_files_and_tampered_or_broadly_readable_map_fail_closed(self):
        packet(*self.args, create=True)
        extra = self.output / "identity-map.txt"
        extra.write_bytes(b"must not ship")
        with self.assertRaises(ValueError):
            packet(*self.args, create=False)
        extra.unlink()
        key, = self.secret.iterdir()
        self.assertEqual(key.stat().st_mode & 0o777, 0o600)
        key.chmod(0o644)
        with self.assertRaises(ValueError):
            packet(*self.args, create=False)
        key.chmod(0o600)
        key.write_bytes(key.read_bytes() + b" ")
        with self.assertRaises(ValueError):
            packet(*self.args, create=False)

    def test_failed_prepare_does_not_create_anything(self):
        self.rows[0]["quotes"] = ["out of window"]
        with self.assertRaises(ValueError):
            packet(*self.args, create=True)
        self.assertEqual(list(self.root.iterdir()), [])

    def test_blind_copy_must_be_disjoint_and_have_regular_unlinked_files(self):
        for key_path in (self.output, self.output / "nested", self.root):
            with self.assertRaises(ValueError):
                packet(self.output, key_path, *self.args[2:], create=True)
        self.assertEqual(list(self.root.iterdir()), [])
        packet(*self.args, create=True)
        source, shadow = self.output / "sheets.json", self.root / "shadow"
        os.link(source, shadow)
        with self.assertRaises(ValueError):
            packet(*self.args, create=False)
        source.unlink()
        source.symlink_to(shadow)
        with self.assertRaises(OSError):
            packet(*self.args, create=False)
        self.assertTrue(source.is_symlink())

    def test_replay_checks_output_modes_unless_native_windows_copy(self):
        receipt = packet(*self.args, create=True)
        self.output.chmod(0o777)
        with self.assertRaises(ValueError):
            packet(*self.args, create=False)
        self.assertEqual(packet(*self.args, create=False, native_windows_copy=True), receipt)
        self.output.chmod(0o700)
        for path in self.output.iterdir():
            path.chmod(0o666)
        with self.assertRaises(ValueError):
            packet(*self.args, create=False)
        self.assertEqual(packet(*self.args, create=False, native_windows_copy=True), receipt)
        self.secret.chmod(0o777)
        with self.assertRaises(ValueError):
            packet(*self.args, create=False, native_windows_copy=True)
        self.secret.chmod(0o700)
        key, = self.secret.iterdir()
        key.chmod(0o666)
        with self.assertRaises(ValueError):
            packet(*self.args, create=False, native_windows_copy=True)

    def test_native_windows_copy_cannot_create_or_bypass_other_checks(self):
        with self.assertRaises(ValueError):
            packet(*self.args, create=True, native_windows_copy=True)
        self.assertEqual(list(self.root.iterdir()), [])
        packet(*self.args, create=True)
        self.output.chmod(0o777)
        extra = self.output / "extra.txt"
        extra.write_bytes(b"extra")
        with self.assertRaises(ValueError):
            packet(*self.args, create=False, native_windows_copy=True)
        extra.unlink()
        source, shadow = self.output / "sheets.json", self.root / "shadow"
        raw = source.read_bytes()
        os.link(source, shadow)
        with self.assertRaises(ValueError):
            packet(*self.args, create=False, native_windows_copy=True)
        shadow.unlink()
        source.unlink()
        source.symlink_to(self.output / "sample-index.json")
        with self.assertRaises(OSError):
            packet(*self.args, create=False, native_windows_copy=True)
        self.assertTrue(source.is_symlink())
        source.unlink()
        source.write_bytes(raw + b" ")
        with self.assertRaises(ValueError):
            packet(*self.args, create=False, native_windows_copy=True)
