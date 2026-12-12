"""Synthetic, offline contract tests for the Windows installer payload auditor.

The tests use only public synthetic bytes plus the frozen historical B17
metadata manifests.  They never execute the payload runtime and never write
outside the process temporary directory.  Hardlink and symlink cases are
skipped only when the host filesystem cannot create them.
"""

from __future__ import annotations

import copy
import hashlib
import json
import os
from pathlib import Path
import struct
import subprocess
import tempfile
import unittest
from unittest import mock

from scripts import verify_desktop_package as package_audit
from scripts import verify_windows_installer_payload as audit_module

ROOT = Path(__file__).resolve().parents[1]

B17_EVIDENCE_ROOT_ENV = "NOETOME_B17_EVIDENCE_ROOT"
B17_EVIDENCE_ROOTS = (Path("D:/Noetome/.artifacts"), Path("/mnt/d/Noetome/.artifacts"))


def _evidence(relative):
    configured = os.environ.get(B17_EVIDENCE_ROOT_ENV)
    roots = ((Path(configured),) if configured else ()) + B17_EVIDENCE_ROOTS
    for base in roots:
        path = base / relative
        if path.is_file():
            return path
    return None


B17_MANIFEST = _evidence(Path("b19-t03/release/runtime-tree-b17.json"))
B17_PAYLOAD = _evidence(Path("b17-app-20261118/payload-manifest.json"))
B17_MANIFEST_SHA = (
    "6dc9ebfeb9bc93e5dd2e56f8d0c59148b6dcd8a6acdb28cc1002c2be2b371b2b"
)
B17_TREE_SHA = (
    "df822101bd2b731505a9194b1a01a96faf930780bb0980446b22d731acf9d911"
)
B17_PAYLOAD_SHA = (
    "84675378261ca240578eab861c05af9a0fe108abb694a844b4f2ac16e77dfcc9"
)


class PayloadAuditContractTests(unittest.TestCase):
    def setUp(self):
        self.directory = tempfile.TemporaryDirectory(
            prefix="noetome-payload-audit-"
        )
        self.addCleanup(self.directory.cleanup)
        self.root = Path(self.directory.name) / "payload"
        self.root.mkdir()
        self.trusted = Path(self.directory.name) / "trusted"
        self.trusted.mkdir()
        for name, source in audit_module.repository_resources(ROOT).items():
            self.write(name, source.read_bytes())
        pe = bytearray(128)
        pe[:2] = b"MZ"
        struct.pack_into("<I", pe, 60, 64)
        pe[64:68] = b"PE\0\0"
        struct.pack_into("<H", pe, 68, 0x8664)
        for name in (
            "noetome.exe",
            "vcruntime140.dll",
            "pdf-python/python.exe",
            "pdf-python/python312.dll",
            "pdf-python/vcruntime140.dll",
        ):
            self.write(name, pe)
        for name in (
            "README.md",
            "pdf-python/LICENSE.txt",
            "pdf-python/Lib/os.py",
            "pdf-python/Lib/site.py",
        ):
            self.write(name, b"public synthetic audit vector only\n")
        lock = json.loads((self.root / "runtime-lock.json").read_bytes())
        licenses = {}
        for name in lock["packages"]:
            path = name.replace(".", "_") + ".dist-info/licenses/LICENSE"
            licenses[name] = [path]
            self.write(
                "pdf-python/Lib/site-packages/" + path,
                b"public synthetic license vector\n",
            )
        receipt = {
            "schema_version": 1,
            "producer": "noetome-locked-windows-pdf-runtime",
            "archive_sha256": audit_module.ARCHIVE_SHA,
            "python_executable_sha256": self.sha(self.root / "pdf-python/python.exe"),
            "requirements_sha256": self.sha(self.root / "requirements-lock.txt"),
            "identity": {
                "python_version": "3.12.14",
                "platform": "win32",
                "architecture": "AMD64",
                "packages": lock["packages"],
                "runtime_lock_sha256": self.sha(self.root / "runtime-lock.json"),
                "licenses": licenses,
            },
        }
        self.write("runtime-receipt.json", json.dumps(receipt).encode())
        self.regenerate()
        self.build_external_tree()

    def write(self, name, data):
        path = self.root / name
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_bytes(data)

    def sha(self, path):
        return hashlib.sha256(path.read_bytes()).hexdigest()

    def regenerate(self):
        rows = [
            {
                "path": p.relative_to(self.root).as_posix(),
                "bytes": p.stat().st_size,
                "sha256": self.sha(p),
                "source": "public-synthetic-vector",
            }
            for p in self.root.rglob("*")
            if p.is_file()
            and p.name not in (audit_module.MANIFEST, audit_module.CHECKSUM)
        ]
        rows.sort(key=lambda row: row["path"])
        self.manifest = {
            "schema_version": 1,
            "producer": audit_module.PRODUCER,
            "source_commit": "a" * 40,
            "target": "x86_64-pc-windows-msvc",
            "build_profile": "debug",
            "version": json.loads(
                (ROOT / "crates/noetome-desktop/tauri.conf.json").read_text(
                    encoding="utf-8"
                )
            )["version"],
            "source_inputs": {
                "cli": {
                    "bytes": (self.root / "noetome.exe").stat().st_size,
                    "sha256": self.sha(self.root / "noetome.exe"),
                },
                "runtime_receipt": {
                    "sha256": self.sha(self.root / "runtime-receipt.json")
                },
            },
            "totals": {"files": len(rows), "bytes": sum(row["bytes"] for row in rows)},
            "files": rows,
        }
        self.save_manifest()

    def save_manifest(self):
        self.write(
            audit_module.MANIFEST,
            (json.dumps(self.manifest, sort_keys=True, indent=2) + "\n").encode(),
        )
        self.write(
            audit_module.CHECKSUM,
            (self.sha(self.root / audit_module.MANIFEST) + "\n").encode(),
        )

    def build_external_tree(self):
        rows = []
        for name, path in audit_module.inventory(self.root).items():
            if name.startswith("pdf-python/"):
                rows.append(
                    {
                        "path": "python/" + name[len("pdf-python/") :],
                        "bytes": path.stat().st_size,
                        "sha256": self.sha(path),
                    }
                )
        receipt = self.root / "runtime-receipt.json"
        rows.append(
            {
                "path": "runtime-receipt.json",
                "bytes": receipt.stat().st_size,
                "sha256": self.sha(receipt),
            }
        )
        rows.sort(key=lambda row: row["path"].encode("utf-8"))
        manifest = {
            "root_name": "fixture-runtime",
            "files": len(rows),
            "total_bytes": sum(row["bytes"] for row in rows),
            "tree_sha256": audit_module._canonical_tree_sha256(rows),
            "generated_by": "payload-audit-test-fixture",
            "entries": rows,
        }
        self.external_path = self.trusted / "runtime-tree.json"
        self.external_path.write_bytes(
            (json.dumps(manifest, sort_keys=True, indent=2) + "\n").encode()
        )
        self.external_sha = audit_module._canonical_tree_sha256(rows)

    def result(self):
        return audit_module.audit(self.root, repo=ROOT)

    def release_result(self, **overrides):
        values = {
            "repo": ROOT,
            "manifest_sha256": self.sha(self.root / audit_module.MANIFEST),
            "runtime_tree_manifest": self.external_path,
            "runtime_tree_sha256": self.external_sha,
        }
        values.update(overrides)
        return audit_module.audit(self.root, **values)

    def check(self, result, name):
        for row in result["checks"]:
            if row["name"] == name:
                return row
        self.fail("missing check " + name + " in " + json.dumps(result["checks"]))

    def failed(self):
        self.assertGreater(self.result()["failures"], 0)

    # ---- historical static audit tests, kept unchanged in intent ----
    def test_complete_synthetic_payload_static_audit_passes(self):
        self.assertEqual(self.result()["failures"], 0, self.result())

    def test_missing_runtime_module_is_a_real_inventory_failure(self):
        (self.root / "pdf-python/Lib/site.py").unlink()
        self.failed()

    def test_tampered_cli_and_wrong_manifest_digest_are_rejected(self):
        self.write("noetome.exe", b"tampered")
        self.failed()

    def test_deleted_license_cannot_be_hidden_by_recomputed_manifest(self):
        (next((self.root / "pdf-python/Lib/site-packages").rglob("LICENSE"))).unlink()
        self.regenerate()
        self.failed()

    def test_changed_frozen_history_cannot_be_hidden_by_new_hashes(self):
        path = self.root / "fixtures/model-ledger/actual-final-ledger.json"
        data = json.loads(path.read_bytes())
        data["accounted_tokens"] = 0
        path.write_text(json.dumps(data))
        self.regenerate()
        self.failed()

    def test_wrong_package_version_with_matching_manifest_is_rejected(self):
        path = self.root / "runtime-receipt.json"
        data = json.loads(path.read_bytes())
        data["identity"]["packages"]["pdfplumber"] = "0.0.0"
        path.write_text(json.dumps(data))
        self.regenerate()
        self.failed()

    def test_vc_runtime_must_match_packaged_python_copy(self):
        self.write("vcruntime140.dll", b"wrong VC bytes")
        self.regenerate()
        self.failed()

    def test_duplicate_and_traversal_manifest_rows_are_rejected(self):
        original = copy.deepcopy(self.manifest)
        for value in ("../outside", "a\\b", "C:/outside", "./inside"):
            self.manifest = copy.deepcopy(original)
            self.manifest["files"][0]["path"] = value
            self.save_manifest()
            self.failed()
        self.manifest = original
        self.manifest["files"].append(copy.deepcopy(self.manifest["files"][0]))
        self.save_manifest()
        self.failed()

    def test_non_x64_pe_cannot_be_hidden_by_manifest_hashes(self):
        path = self.root / "noetome.exe"
        data = bytearray(path.read_bytes())
        struct.pack_into("<H", data, 68, 0x14C)
        path.write_bytes(data)
        self.regenerate()
        self.failed()

    def test_external_manifest_anchor_catches_complete_regeneration(self):
        expected = self.sha(self.root / audit_module.MANIFEST)
        self.write("README.md", b"changed")
        self.regenerate()
        result = self.release_result(manifest_sha256=expected)
        self.assertGreater(result["failures"], 0)
        self.assertEqual(
            self.check(result, "external_manifest_sha256")["status"], "failed"
        )

    def test_hardlink_is_rejected_without_following(self):
        path = self.root / "README.md"
        try:
            os.link(path, self.root / "other-link")
        except OSError as error:
            self.skipTest("hardlink creation unavailable on this host: " + str(error))
        self.failed()

    def test_symlink_is_rejected_without_following(self):
        try:
            (self.root / "directory-link").symlink_to(
                self.root / "pdf-python", target_is_directory=True
            )
        except OSError as error:
            self.skipTest("symlink creation unavailable on this host: " + str(error))
        self.failed()

    def test_an_extra_credential_file_cannot_become_a_declared_installer_resource(
        self,
    ):
        self.write("credentials/private.json", b"public fake sensitive file")
        self.regenerate()
        self.failed()

    def test_opt_in_configuration_only_overrides_bundle_and_preserves_directory_tree(
        self,
    ):
        config = json.loads(
            (ROOT / "crates/noetome-desktop/tauri.install.conf.json").read_bytes()
        )
        self.assertEqual(set(config), {"$schema", "bundle"})
        self.assertEqual(
            config["bundle"]["resources"],
            {"../../target/windows-installer-payload/": "."},
        )
        target = config["bundle"]["resources"][package_audit.INSTALLER_PAYLOAD_SOURCE]
        nested = Path("pdf-python/Lib/site-packages")
        license_file = next((self.root / nested).glob("*.dist-info/licenses/LICENSE"))
        relative = license_file.relative_to(self.root)
        self.assertEqual(relative.parent.parent.parent, nested)
        self.assertEqual(Path(target) / relative, relative)
        self.assertEqual(
            config["bundle"]["windows"]["webviewInstallMode"],
            {"type": "offlineInstaller", "silent": True},
        )
        self.assertFalse(
            (ROOT / "crates/noetome-desktop/tauri.windows.conf.json").exists()
        )

    def test_installer_payload_auditor_rejects_non_root_mappings(self):
        config = json.loads((ROOT / package_audit.INSTALL_CONFIG).read_bytes())
        overlay = self.trusted / package_audit.INSTALL_CONFIG
        overlay.parent.mkdir(parents=True)
        for relative in package_audit.INSTALLER_SURFACE[1:]:
            destination = self.trusted / relative
            destination.parent.mkdir(parents=True, exist_ok=True)
            destination.write_bytes((ROOT / relative).read_bytes())
        source = package_audit.INSTALLER_PAYLOAD_SOURCE
        for mapping in (
            {source: "."},
            {source: ""},
            {source: "app"},
            {source: ".."},
            {source: "../app"},
            {source: "payload/.."},
            {source: ".", source + "**/*": "."},
        ):
            with self.subTest(mapping=mapping):
                config["bundle"]["resources"] = mapping
                overlay.write_text(json.dumps(config), encoding="utf-8")
                report = package_audit.Report()
                package_audit.check_installer_overlay(self.trusted, report)
                self.assertEqual(
                    [item["name"] for item in report.failures],
                    [] if mapping == {source: "."} else ["installer-resource-layout"],
                )

    # ---- release scope and runtime-tree contract ----
    def test_legacy_scope_is_marked_not_release_eligible(self):
        result = self.result()
        self.assertEqual(result["failures"], 0, result)
        self.assertEqual(result["audit_scope"], audit_module.LEGACY_SCOPE)
        self.assertEqual(result["audit_scope"], "legacy-static")
        self.assertNotEqual(result["audit_scope"], "release")
        self.assertIsNone(result["audit_scope_detail"])
        self.assertIs(result["release_eligible"], False)
        self.assertGreaterEqual(result["warnings"], 1)
        self.assertEqual(
            self.check(result, "release_scope_evidence")["status"], "skipped"
        )

    def test_release_scope_with_all_pins_passes(self):
        result = self.release_result()
        self.assertEqual(result["failures"], 0, result)
        self.assertEqual(result["audit_scope"], audit_module.RELEASE_SCOPE)
        self.assertEqual(result["audit_scope"], "release")
        self.assertEqual(result["audit_scope_detail"], "exact-runtime-tree")
        self.assertIs(result["release_eligible"], True)
        self.assertEqual(result["warnings"], 0)
        self.assertEqual(
            result["evidence"]["mapped_python_set_sha256"],
            result["evidence"]["payload_python_set_sha256"],
        )
        self.assertEqual(
            result["evidence"]["runtime_tree_sha256_recomputed"],
            self.external_sha,
        )
        self.assertEqual(
            result["evidence"]["runtime_tree_unmapped_paths"],
            ["runtime-receipt.json"],
        )

    def test_json_scope_fields_match_the_build_release_gate(self):
        # The build gate compares audit_scope verbatim with "release", requires
        # release_eligible to be a JSON boolean and true, schema_version to
        # stringify as "1" and producer to be the fixed name.
        for result, scope, eligible, detail in (
            (self.release_result(), "release", True, "exact-runtime-tree"),
            (self.result(), "legacy-static", False, None),
        ):
            with self.subTest(scope=scope):
                document = json.loads(json.dumps(result))
                self.assertIs(type(document["release_eligible"]), bool)
                self.assertIs(document["release_eligible"], eligible)
                self.assertIs(type(document["audit_scope"]), str)
                self.assertEqual(document["audit_scope"], scope)
                self.assertEqual(document["audit_scope_detail"], detail)
                self.assertEqual(str(document["schema_version"]), "1")
                self.assertEqual(
                    document["producer"],
                    "noetome-windows-installer-payload-audit",
                )

    def test_failed_release_audit_never_reports_the_release_scope(self):
        # "release" is reserved for a passed, release eligible audit, so the
        # build gate cannot be satisfied by a failed audit that merely ran in
        # release scope.
        result = self.release_result(runtime_tree_sha256="0" * 64)
        self.assertGreater(result["failures"], 0)
        self.assertIs(result["release_eligible"], False)
        self.assertNotEqual(result["audit_scope"], "release")
        self.assertEqual(result["audit_scope"], audit_module.RELEASE_FAILED_SCOPE)
        self.assertEqual(result["evidence"]["requested_audit_scope"], "release")
        self.assertEqual(result["audit_scope_detail"], "exact-runtime-tree")

    def test_release_requires_all_three_pins(self):
        manifest_sha = self.sha(self.root / audit_module.MANIFEST)
        combinations = (
            {"manifest_sha256": manifest_sha},
            {"runtime_tree_manifest": self.external_path},
            {"runtime_tree_sha256": self.external_sha},
            {
                "manifest_sha256": manifest_sha,
                "runtime_tree_manifest": self.external_path,
            },
            {
                "manifest_sha256": manifest_sha,
                "runtime_tree_sha256": self.external_sha,
            },
            {
                "runtime_tree_manifest": self.external_path,
                "runtime_tree_sha256": self.external_sha,
            },
        )
        for overrides in combinations:
            with self.subTest(pins=sorted(overrides)):
                result = audit_module.audit(self.root, repo=ROOT, **overrides)
                self.assertGreater(result["failures"], 0)
                self.assertEqual(result["audit_scope"], audit_module.INVALID_SCOPE)
                self.assertFalse(result["release_eligible"])
                self.assertEqual(
                    self.check(result, "release_arguments_complete")["status"],
                    "failed",
                )

    def test_release_rejects_invalid_pin_formats(self):
        for overrides in (
            {"manifest_sha256": "A" * 64},
            {"runtime_tree_sha256": "0" * 63},
            {"runtime_tree_manifest": ""},
        ):
            with self.subTest(overrides=overrides):
                result = self.release_result(**overrides)
                self.assertGreater(result["failures"], 0)
                self.assertEqual(result["audit_scope"], audit_module.INVALID_SCOPE)
                self.assertFalse(result["release_eligible"])

    def test_runtime_tree_missing_mapped_file_fails(self):
        self.write("pdf-python/Lib/extra.py", b"extra\n")
        self.regenerate()
        self.build_external_tree()
        (self.root / "pdf-python/Lib/extra.py").unlink()
        self.regenerate()
        result = self.release_result()
        self.assertGreater(result["failures"], 0)
        check = self.check(result, "runtime_tree_exact_python_set")
        self.assertEqual(check["status"], "failed")
        self.assertIn("missing=1", check["detail"])

    def test_runtime_tree_extra_mapped_file_fails(self):
        self.write("pdf-python/Lib/extra.py", b"extra\n")
        self.regenerate()
        result = self.release_result()
        self.assertGreater(result["failures"], 0)
        check = self.check(result, "runtime_tree_exact_python_set")
        self.assertEqual(check["status"], "failed")
        self.assertIn("extra=1", check["detail"])

    def test_runtime_tree_changed_bytes_fails(self):
        self.write("pdf-python/Lib/os.py", b"changed public bytes\n")
        self.regenerate()
        result = self.release_result()
        self.assertGreater(result["failures"], 0)
        check = self.check(result, "runtime_tree_bytes_sha256")
        self.assertEqual(check["status"], "failed")
        self.assertIn("pdf-python/Lib/os.py", check["detail"])

    def test_runtime_tree_wrong_external_pin_fails(self):
        result = self.release_result(runtime_tree_sha256="0" * 64)
        self.assertGreater(result["failures"], 0)
        self.assertEqual(
            self.check(result, "runtime_tree_external_pin")["status"], "failed"
        )
        self.assertEqual(
            self.check(result, "runtime_tree_manifest_digest")["status"], "passed"
        )

    def test_runtime_tree_internal_digest_tamper_fails(self):
        manifest = json.loads(self.external_path.read_bytes())
        manifest["tree_sha256"] = "0" * 64
        self.external_path.write_bytes(
            (json.dumps(manifest, sort_keys=True, indent=2) + "\n").encode()
        )
        result = self.release_result()
        self.assertGreater(result["failures"], 0)
        self.assertEqual(
            self.check(result, "runtime_tree_manifest_digest")["status"], "failed"
        )
        self.assertEqual(
            self.check(result, "runtime_tree_external_pin")["status"], "passed"
        )

    def test_runtime_tree_receipt_identity_fails(self):
        manifest = json.loads(self.external_path.read_bytes())
        for row in manifest["entries"]:
            if row["path"] == "runtime-receipt.json":
                row["sha256"] = "0" * 64
        manifest["tree_sha256"] = audit_module._canonical_tree_sha256(
            manifest["entries"]
        )
        self.external_path.write_bytes(
            (json.dumps(manifest, sort_keys=True, indent=2) + "\n").encode()
        )
        result = self.release_result(runtime_tree_sha256=manifest["tree_sha256"])
        self.assertGreater(result["failures"], 0)
        self.assertEqual(
            self.check(result, "runtime_tree_receipt_identity")["status"], "failed"
        )
        self.assertEqual(
            self.check(result, "runtime_tree_manifest_digest")["status"], "passed"
        )
        self.assertEqual(
            self.check(result, "runtime_tree_external_pin")["status"], "passed"
        )

    def test_runtime_tree_payload_manifest_mismatch_fails(self):
        row = next(
            row
            for row in self.manifest["files"]
            if row["path"] == "pdf-python/Lib/os.py"
        )
        row["sha256"] = "0" * 64
        self.save_manifest()
        result = self.release_result()
        self.assertGreater(result["failures"], 0)
        check = self.check(result, "runtime_tree_payload_manifest")
        self.assertEqual(check["status"], "failed")
        self.assertIn("changed=1", check["detail"])

    def test_runtime_tree_manifest_inside_payload_fails(self):
        inside = self.root / "trusted-runtime-tree.json"
        inside.write_bytes(self.external_path.read_bytes())
        result = self.release_result(runtime_tree_manifest=inside)
        self.assertGreater(result["failures"], 0)
        self.assertEqual(
            self.check(result, "runtime_tree_manifest_external")["status"], "failed"
        )

    def test_runtime_tree_manifest_missing_fails(self):
        result = self.release_result(
            runtime_tree_manifest=self.trusted / "missing.json"
        )
        self.assertGreater(result["failures"], 0)
        self.assertEqual(
            self.check(result, "runtime_tree_manifest")["status"], "failed"
        )

    def test_runtime_tree_manifest_shape_is_strict(self):
        manifest = json.loads(self.external_path.read_bytes())
        manifest["unexpected"] = 1
        self.external_path.write_bytes(
            (json.dumps(manifest, sort_keys=True, indent=2) + "\n").encode()
        )
        result = self.release_result()
        self.assertGreater(result["failures"], 0)
        self.assertEqual(
            self.check(result, "runtime_tree_manifest")["status"], "failed"
        )

    # ---- probe gating; no payload runtime is ever executed here ----
    def test_probe_is_not_started_when_earlier_checks_fail(self):
        self.write("pdf-python/Lib/os.py", b"changed public bytes\n")
        self.regenerate()
        with mock.patch.object(
            audit_module, "_native_windows", return_value=True
        ), mock.patch.object(audit_module.subprocess, "run") as run:
            result = self.release_result(probe_runtime=True)
        self.assertGreater(result["failures"], 0)
        run.assert_not_called()
        check = self.check(result, "native_runtime_probe")
        self.assertEqual(check["status"], "failed")
        self.assertIn("earlier audit checks failed", check["detail"])
        self.assertFalse(result["evidence"]["probe_executed"])

    def test_probe_is_not_started_in_legacy_scope(self):
        with mock.patch.object(
            audit_module, "_native_windows", return_value=True
        ), mock.patch.object(audit_module.subprocess, "run") as run:
            result = audit_module.audit(
                self.root, repo=ROOT, probe_runtime=True
            )
        self.assertGreater(result["failures"], 0)
        run.assert_not_called()
        check = self.check(result, "native_runtime_probe")
        self.assertIn("release pins are required", check["detail"])
        self.assertFalse(result["evidence"]["probe_executed"])

    def test_probe_is_not_started_off_native_windows(self):
        with mock.patch.object(
            audit_module, "_native_windows", return_value=False
        ), mock.patch.object(audit_module.subprocess, "run") as run:
            result = self.release_result(probe_runtime=True)
        self.assertGreater(result["failures"], 0)
        run.assert_not_called()
        self.assertIn(
            "requires actual native Windows",
            self.check(result, "native_runtime_probe")["detail"],
        )
        self.assertFalse(result["evidence"]["probe_executed"])

    def test_probe_success_uses_isolated_flags_and_explicit_metadata_dir(self):
        lock = json.loads((self.root / "runtime-lock.json").read_bytes())
        observed = {
            "python": "3.12.14",
            "platform": "win32",
            "architecture": "AMD64",
            "packages": lock["packages"],
        }
        completed = subprocess.CompletedProcess(
            args=[], returncode=0, stdout=json.dumps(observed).encode(), stderr=b""
        )
        with mock.patch.object(
            audit_module, "_native_windows", return_value=True
        ), mock.patch.object(
            audit_module.subprocess, "run", return_value=completed
        ) as run:
            result = self.release_result(probe_runtime=True)
        self.assertEqual(result["failures"], 0, result)
        self.assertTrue(result["evidence"]["probe_executed"])
        argv = run.call_args.args[0]
        for flag in ("-I", "-S", "-B", "-X", "utf8"):
            self.assertIn(flag, argv)
        self.assertEqual(
            argv[-1], str(self.root / "pdf-python/Lib/site-packages")
        )
        self.assertIn("sys.path.insert(0,sys.argv[1])", argv[-2])
        self.assertEqual(run.call_args.kwargs["timeout"], 30)
        self.assertTrue(run.call_args.kwargs["capture_output"])

    def test_probe_output_mismatch_fails(self):
        lock = json.loads((self.root / "runtime-lock.json").read_bytes())
        observed = {
            "python": "3.12.7",
            "platform": "win32",
            "architecture": "AMD64",
            "packages": lock["packages"],
        }
        completed = subprocess.CompletedProcess(
            args=[], returncode=0, stdout=json.dumps(observed).encode(), stderr=b""
        )
        with mock.patch.object(
            audit_module, "_native_windows", return_value=True
        ), mock.patch.object(audit_module.subprocess, "run", return_value=completed):
            result = self.release_result(probe_runtime=True)
        self.assertGreater(result["failures"], 0)
        self.assertTrue(result["evidence"]["probe_executed"])
        self.assertEqual(
            self.check(result, "native_runtime_probe")["status"], "failed"
        )

    def test_probe_rehashes_python_before_starting(self):
        lock = json.loads((self.root / "runtime-lock.json").read_bytes())
        checks = []

        def check(name, ok, detail="", status=None):
            checks.append(
                {
                    "name": name,
                    "status": status or ("passed" if ok else "failed"),
                    "detail": detail,
                }
            )

        with mock.patch.object(audit_module.subprocess, "run") as run:
            executed, reason = audit_module._run_native_probe(
                self.root, lock, "0" * 64, check
            )
        self.assertFalse(executed)
        self.assertIsNotNone(reason)
        run.assert_not_called()
        self.assertEqual(checks[0]["name"], "native_runtime_probe")
        self.assertEqual(checks[0]["status"], "failed")


@unittest.skipUnless(
    B17_MANIFEST is not None, "B17 runtime tree manifest is unavailable"
)
class HistoricalManifestTests(unittest.TestCase):
    def test_b17_manifest_matches_trusted_pin_and_canonical_contract(self):
        manifest, raw, canonical = audit_module.load_runtime_tree_manifest(
            B17_MANIFEST
        )
        self.assertEqual(hashlib.sha256(raw).hexdigest(), B17_MANIFEST_SHA)
        self.assertEqual(canonical, B17_TREE_SHA)
        self.assertEqual(manifest["tree_sha256"], B17_TREE_SHA)
        self.assertEqual(manifest["root_name"], "b17-payload-runtime-20261118")
        self.assertEqual(
            manifest["generated_by"], "build-release.ps1 Get-DirectoryTreeManifest v1"
        )
        self.assertEqual(len(manifest["entries"]), 4323)
        python_rows = [
            row
            for row in manifest["entries"]
            if row["path"].startswith("python/")
        ]
        self.assertEqual(len(python_rows), 4322)
        self.assertEqual(sum(row["bytes"] for row in python_rows), 112304481)
        self.assertEqual(
            [row["path"] for row in manifest["entries"] if not row["path"].startswith("python/")],
            ["runtime-receipt.json"],
        )

    @unittest.skipUnless(B17_PAYLOAD is not None, "B17 payload manifest is unavailable")
    def test_b17_historical_payload_is_not_the_pinned_tree(self):
        manifest, _, _ = audit_module.load_runtime_tree_manifest(B17_MANIFEST)
        raw = B17_PAYLOAD.read_bytes()
        self.assertEqual(hashlib.sha256(raw).hexdigest(), B17_PAYLOAD_SHA)
        payload = json.loads(raw.decode("utf-8-sig"))
        mapped = {
            "pdf-python/" + row["path"][len("python/") :]: (
                row["bytes"],
                row["sha256"],
            )
            for row in manifest["entries"]
            if row["path"].startswith("python/")
        }
        rows = {
            row["path"]: (row["bytes"], row["sha256"])
            for row in payload["files"]
            if row["path"].startswith("pdf-python/")
        }
        missing = sorted(set(mapped) - set(rows))
        extra = sorted(set(rows) - set(mapped))
        changed = sorted(
            name for name in set(mapped) & set(rows) if mapped[name] != rows[name]
        )
        self.assertEqual((len(missing), len(extra), len(changed)), (1, 0, 41))
        self.assertEqual(
            missing,
            ["pdf-python/Lib/encodings/__pycache__/gbk.cpython-312.pyc"],
        )
        self.assertTrue(all(name.endswith(".pyc") for name in changed))
        for row in payload["files"]:
            if row["path"].startswith("pdf-python/"):
                self.assertEqual(
                    row["source"],
                    "runtime/python/" + row["path"][len("pdf-python/") :],
                )
