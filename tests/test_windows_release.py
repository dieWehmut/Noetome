import hashlib
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest

ROOT = Path(__file__).resolve().parents[1]
SCRIPT = ROOT / "scripts" / "build_windows_release.ps1"
COMMIT = "a" * 40


def manifest_for(root: Path) -> dict:
    files = []
    for path in sorted(p for p in root.rglob("*") if p.is_file()):
        data = path.read_bytes()
        files.append({"path": path.relative_to(root).as_posix(), "bytes": len(data), "sha256": hashlib.sha256(data).hexdigest()})
    return {"schema_version": 1, "commit": COMMIT, "files": files}


@unittest.skipUnless(os.name == "nt", "native Windows Job Object and PowerShell 5.1 required")
class WindowsReleaseTests(unittest.TestCase):
    def fixture(self, root: Path):
        source = root / "source"
        source.mkdir()
        documents = {
            "package.json": {"version": "0.3.0"},
            "package-lock.json": {"name": "offline-fixture"},
            "crates/noetome-desktop/tauri.conf.json": {"version": "0.3.0"},
            "crates/noetome-desktop/tauri.install.conf.json": {"bundle": {"resources": {"../../target/windows-installer-payload/": "."}}},
            "scripts/prepare_windows_installer_payload.ps1": "# fixture\n",
            "sidecars/pdf_parser/runtime-lock.json": {"python_version": "3.12.14"},
        }
        for name, value in documents.items():
            path = source / name
            path.parent.mkdir(parents=True, exist_ok=True)
            path.write_text(json.dumps(value), encoding="utf-8")
        (source / "Cargo.toml").write_text('[workspace.package]\nversion = "0.3.0"\n', encoding="utf-8")
        runtime = root / "runtime"
        (runtime / "python").mkdir(parents=True)
        (runtime / "python" / "python.exe").write_bytes(b"fixture")
        (runtime / "runtime-receipt.json").write_text(json.dumps({"identity": {"python_version": "3.12.14"}}), encoding="utf-8")
        tools = root / "tools"
        tools.mkdir()
        for name in ("npm.cmd", "cargo.exe", "tauri.cmd"):
            (tools / name).write_bytes(b"fixture")
        manifest = root / "source-manifest.json"
        manifest.write_text(json.dumps(manifest_for(source)), encoding="utf-8")
        return source, manifest, runtime, tools

    def invoke(self, root: Path, source: Path, manifest: Path, runtime: Path, tools: Path, extra=None):
        extra = list(extra or [])
        target = str(extra[extra.index("-TargetDir") + 1]) if "-TargetDir" in extra else str(root / "target")
        command = [
            "powershell.exe", "-NoProfile", "-ExecutionPolicy", "Bypass", "-File", str(SCRIPT),
            "-SourceTree", str(source), "-SourceManifestPath", str(manifest),
            "-OutputRoot", str(root / "output"), "-TargetDir", target,
            "-RuntimeDir", str(runtime), "-NpmCmd", str(tools / "npm.cmd"),
            "-CargoExe", str(tools / "cargo.exe"), "-TauriCmd", str(tools / "tauri.cmd"), "-ValidateOnly",
        ]
        for tool_name, tool_file in (("-NpmCmd", "npm.cmd"), ("-CargoExe", "cargo.exe"), ("-TauriCmd", "tauri.cmd")):
            if tool_name in extra:
                command[command.index(str(tools / tool_file))] = extra[extra.index(tool_name) + 1]
                del extra[extra.index(tool_name):extra.index(tool_name) + 2]
        if "-TargetDir" in extra:
            del extra[extra.index("-TargetDir"):extra.index("-TargetDir") + 2]
        if extra:
            command.remove("-ValidateOnly")
            command.extend(extra)
        return subprocess.run(command, capture_output=True, text=True, encoding="utf-8", errors="replace", timeout=30)

    def test_validate_only_positive_and_source_negative(self):
        with tempfile.TemporaryDirectory(prefix="noetome-release-") as temporary:
            root = Path(temporary)
            source, manifest, runtime, tools = self.fixture(root)
            result = self.invoke(root, source, manifest, runtime, tools)
            self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
            receipt = json.loads(result.stdout)
            self.assertEqual(receipt["status"], "validated_only")
            self.assertFalse(receipt["real_build_started"])
            expected_payload = Path(source) / "target" / "windows-installer-payload"
            self.assertEqual(receipt["payload_dir"], str(expected_payload))
            self.assertFalse((root / "output").exists())
            unknown = source / "unexpected.bin"
            unknown.write_bytes(b"not in the committed snapshot")
            result = self.invoke(root, source, manifest, runtime, tools)
            self.assertNotEqual(result.returncode, 0)
            self.assertIn("SOURCE_MANIFEST_UNKNOWN_FILE:unexpected.bin", result.stdout + result.stderr)

    def test_rejects_nested_or_unc_manifest_and_existing_target(self):
        with tempfile.TemporaryDirectory(prefix="noetome-release-paths-") as temporary:
            root = Path(temporary)
            source, manifest, runtime, tools = self.fixture(root)
            nested = Path(source) / "evidence" / "nested" / "manifest.json"
            nested.parent.mkdir(parents=True)
            nested.write_text(manifest.read_text(encoding="utf-8"), encoding="utf-8")
            cases = [
                (nested, "SourceManifestPath must be outside SourceTree"),
                (Path("//server/share/manifest.json"), "SourceManifestPath must be a native absolute Windows path, not UNC"),
            ]
            for candidate, message in cases:
                with self.subTest(candidate=str(candidate)):
                    result = self.invoke(root, str(source), str(candidate), runtime, tools, ["-ValidateOnly"])
                    self.assertNotEqual(result.returncode, 0)
                    self.assertIn(message, result.stdout + result.stderr)
            target = Path(root) / "existing-target"
            target.mkdir()
            sentinel = target / "keep.txt"
            sentinel.write_text("unchanged", encoding="utf-8")
            result = self.invoke(root, str(source), manifest, runtime, tools, ["-ValidateOnly", "-TargetDir", str(target)])
            self.assertNotEqual(result.returncode, 0)
            self.assertIn("TargetDir already exists", result.stdout + result.stderr)
            self.assertEqual(sentinel.read_text(encoding="utf-8"), "unchanged")

    def test_rejects_changed_source_sha(self):
        with tempfile.TemporaryDirectory(prefix="noetome-release-sha-") as temporary:
            root = Path(temporary)
            source, manifest, runtime, tools = self.fixture(root)
            original = json.loads(manifest.read_text(encoding="utf-8"))
            original["files"][0]["sha256"] = "0" * 64
            manifest.write_text(json.dumps(original), encoding="utf-8")
            result = self.invoke(root, source, manifest, runtime, tools)
            self.assertNotEqual(result.returncode, 0)
            self.assertIn("SOURCE_SHA256_MISMATCH", result.stdout + result.stderr)
            self.assertFalse((root / "output").exists())

    def test_missing_source_file_fails_closed(self):
        with tempfile.TemporaryDirectory(prefix="noetome-release-missing-") as temporary:
            root = Path(temporary)
            source, manifest, runtime, tools = self.fixture(root)
            (source / "package-lock.json").unlink()
            result = self.invoke(root, source, manifest, runtime, tools)
            self.assertNotEqual(result.returncode, 0)
            self.assertTrue(
                "Missing required file" in result.stdout + result.stderr
                or "SOURCE_MANIFEST_FILE_COUNT" in result.stdout + result.stderr
            )
            self.assertFalse((root / "output").exists())

    def test_timeout_terminates_owned_process(self):
        with tempfile.TemporaryDirectory(prefix="noetome-release-timeout-") as temporary:
            root = Path(temporary)
            source, manifest, runtime, tools = self.fixture(root)
            result = self.invoke(root, source, manifest, runtime, tools, ["-SelfTest", "timeout", "-TimeoutSeconds", "1"])
            self.assertNotEqual(result.returncode, 0)
            self.assertIn("BUILD_TIMEOUT", result.stdout + result.stderr)
            self.assertRegex(result.stdout + result.stderr, r"BUILD_TIMEOUT_PID step=selftest-timeout pid=\d+")
            self.assertNotIn("BUILD_TIMEOUT_CHILD_ALIVE", result.stdout + result.stderr)
            self.assertNotIn("BUILD_TIMEOUT_UNCONFIRMED", result.stdout + result.stderr)

    def test_tool_paths_must_be_explicit_and_native(self):
        script = SCRIPT.read_text(encoding="utf-8")
        for name in ("NpmCmd", "CargoExe", "TauriCmd"):
            self.assertIn(f"[Parameter(Mandatory=$true)][string]${name}", script)
        self.assertNotIn("D:\\Noetome\\node_modules", script)
        self.assertIn("Build tools must use native absolute Windows paths", script)
        self.assertNotIn("Join-Path $ToolDir", script)
        with tempfile.TemporaryDirectory(prefix="noetome-release-tools-") as temporary:
            root = Path(temporary)
            source, manifest, runtime, tools = self.fixture(root)
            result = self.invoke(
                root, source, manifest, runtime, tools,
                ["-TauriCmd", "\\\\server\\tools\\tauri.cmd"],
            )
            self.assertNotEqual(result.returncode, 0)
            self.assertIn("native absolute Windows paths", result.stdout + result.stderr)
            self.assertFalse((root / "output").exists())

    def test_bounded_process_uses_job_and_deadline(self):
        script = SCRIPT.read_text(encoding="utf-8")
        self.assertIn("New-Object Noetome.TextInvokeJob", script)
        self.assertIn("Add-Type -AssemblyName System.Net", script)
        self.assertIn("$job.Assign($process)", script)
        self.assertIn("$job.Terminate()", script)
        self.assertIn("WaitForExit(100)", script)
        self.assertNotIn("WaitForExit()", script)
        self.assertIn("BUILD_TIMEOUT", script)
        support = (ROOT / "scripts" / "text_api_support.ps1").read_text(encoding="utf-8")
        self.assertIn("TerminateJobObject", support)
        self.assertIn("WaitEmpty(5000)", support)


@unittest.skipUnless(os.name == "nt", "native Windows payload preparation required")
class WindowsPayloadPreparationTests(unittest.TestCase):
    def test_payload_parent_is_created_without_allowing_existing_output(self):
        script = (ROOT / "scripts" / "prepare_windows_installer_payload.ps1").read_text(encoding="utf-8")
        parent_creation = "New-Item -ItemType Directory -Path ([IO.Path]::GetDirectoryName($OutputDir)) -Force"
        self.assertLess(script.index(parent_creation), script.index("out.mkdir()") if "out.mkdir()" in script else script.index("$taskCode=@'"))
        self.assertIn("Existing files are never replaced.", script)
        with tempfile.TemporaryDirectory(prefix="noetome-payload-parent-") as temporary:
            output = Path(temporary) / "missing-parent" / "payload"
            output.parent.mkdir(parents=True)
            output.mkdir()
            sentinel = output / "keep.txt"
            sentinel.write_text("unchanged", encoding="utf-8")
            result = subprocess.run(
                ["powershell.exe", "-NoProfile", "-ExecutionPolicy", "Bypass", "-File", str(ROOT / "scripts" / "prepare_windows_installer_payload.ps1"), "-CliBinary", str(ROOT / "Cargo.toml"), "-RuntimeDir", str(ROOT), "-SourceCommit", "a" * 40, "-OutputDir", str(output)],
                capture_output=True, text=True, encoding="utf-8", errors="replace", timeout=30,
            )
            self.assertNotEqual(result.returncode, 0)
            self.assertIn("Existing files are never replaced", result.stdout + result.stderr)
            self.assertEqual(sentinel.read_text(encoding="utf-8"), "unchanged")


if __name__ == "__main__":
    unittest.main()
