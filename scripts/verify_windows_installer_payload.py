"""Read-only byte, runtime-tree and resource audit for the opt-in Windows payload.

The historical static audit is kept, but release evidence now requires an
externally pinned runtime tree manifest in addition to the payload manifest
pin:

    --manifest-sha256 HASH
    --runtime-tree-manifest PATH
    --runtime-tree-sha256 HASH

The runtime-tree arguments are a pair.  Supplying any release pin without the
complete set is an audit failure; the auditor never silently falls back to the
legacy prefix-only check.  Calling with no external pins keeps the historical
static checks but is reported as audit_scope=legacy-static and
release_eligible=false.

audit_scope carries only the coarse release gate word.  It is "release" if and
only if every pin was supplied, every check passed and release_eligible is true;
a release audit that found a failure reports "release-failed", and the other
values are "legacy-static" and "invalid-arguments".  The narrower scope name
describes what was actually audited and is reported separately in
audit_scope_detail ("exact-runtime-tree" for a release audit).

Runtime tree manifest v1 is the B17 format: a strict JSON object with exactly
root_name, files, total_bytes, tree_sha256, generated_by and entries.  Every
entry has exactly path, bytes and sha256.  The tree digest is the SHA-256 of the
UTF-8 ordinal path, TAB, decimal bytes, TAB, lowercase SHA-256 and LF for every
entry, in that order.  The external manifest must live outside the audited
payload root.  python/** entries map one-to-one to pdf-python/**; every mapped
path, byte count and hash is compared with the actual payload and with the
payload manifest.  The single non-python runtime-receipt.json row is compared
with the payload root receipt.

The optional native probe runs only after every static and runtime-tree check
has passed, only in release scope, and only on native Windows.  It is launched
with -I -S -B and an explicit site-packages path supplied through argv, so the
audited runtime cannot see user site-packages, environment configuration or the
current directory.  A failed audit never starts a subprocess.
"""

from __future__ import annotations
import argparse
import hashlib
import json
import os
from pathlib import Path, PurePosixPath
import re
import stat
import struct
import subprocess
import sys

ROOT = Path(__file__).resolve().parents[1]
PRODUCER = "noetome-windows-installer-payload"
ARCHIVE_SHA = "f38e68f4d612ade6dd50c894fc80b14c0be0c3b5201145d6fff5f20b9323204d"
MANIFEST = "payload-manifest.json"
CHECKSUM = "payload-manifest.sha256"
HELPERS = (
    "invoke_text_api_credential.ps1",
    "invoke_compile_credential.ps1",
    "text_api_support.ps1",
    "text_model_profile.ps1",
    "set_text_api_credential.ps1",
)
TREES = ("run-checkpoint-v1", "text-compare-v1", "pdf-text-v1")
LEDGER = "doc/validation/assets/B06V-T02/recognition/vision-live-final/actual-final-ledger.json"
PROOF = "doc/validation/assets/B06V-T02/review/continuation-current-ledger.json"
RUNTIME_TREE_KEYS = {
    "root_name",
    "files",
    "total_bytes",
    "tree_sha256",
    "generated_by",
    "entries",
}
RUNTIME_TREE_ENTRY_KEYS = {"path", "bytes", "sha256"}
# The build gate compares audit_scope verbatim against the single word
# "release" (build-release Assert-PayloadAuditReleaseScope), so the exact
# narrower scope name lives in audit_scope_detail instead.
LEGACY_SCOPE = "legacy-static"
RELEASE_SCOPE = "release"
RELEASE_FAILED_SCOPE = "release-failed"
RELEASE_SCOPE_DETAIL = "exact-runtime-tree"
INVALID_SCOPE = "invalid-arguments"


def digest(data):
    return hashlib.sha256(data).hexdigest()


def strict_json(data):
    def pairs(items):
        result = {}
        for key, value in items:
            if key in result:
                raise ValueError("duplicate JSON key")
            result[key] = value
        return result

    return json.loads(data.decode("utf-8-sig"), object_pairs_hook=pairs)


def plain(path):
    info = path.lstat()
    if stat.S_ISLNK(info.st_mode) or getattr(info, "st_file_attributes", 0) & 0x400:
        raise ValueError(f"linked/reparse path: {path.name}")
    if not (stat.S_ISREG(info.st_mode) or stat.S_ISDIR(info.st_mode)):
        raise ValueError(f"nonordinary path: {path.name}")
    if stat.S_ISREG(info.st_mode) and info.st_nlink != 1:
        raise ValueError(f"hardlinked file: {path.name}")
    return info


def inventory(root):
    for parent in (root, *root.parents):
        plain(parent)
    result = {}
    stack = [root]
    while stack:
        parent = stack.pop()
        for path in parent.iterdir():
            info = plain(path)
            if stat.S_ISDIR(info.st_mode):
                stack.append(path)
            else:
                result[path.relative_to(root).as_posix()] = path
    return result


def safe_relative(value):
    if (
        not isinstance(value, str)
        or not value
        or "\\" in value
        or ":" in value
        or "\0" in value
    ):
        return False
    p = PurePosixPath(value)
    return (
        not p.is_absolute()
        and str(p) == value
        and all(
            part not in (".", "..") and not part.endswith((".", " "))
            for part in p.parts
        )
    )


def pe_x64(data):
    if len(data) < 64 or data[:2] != b"MZ":
        return False
    offset = struct.unpack_from("<I", data, 60)[0]
    return (
        offset + 6 <= len(data)
        and data[offset : offset + 4] == b"PE\0\0"
        and struct.unpack_from("<H", data, offset + 4)[0] == 0x8664
    )


def sha256_text(value):
    return isinstance(value, str) and bool(re.fullmatch("[0-9a-f]{64}", value))


def _first(items, limit=8):
    items = list(items)
    if not items:
        return ""
    shown = ", ".join(items[:limit])
    if len(items) > limit:
        shown += f" (+{len(items) - limit} more)"
    return shown


def _canonical_tree_sha256(rows):
    digest_value = hashlib.sha256()
    for row in sorted(rows, key=lambda item: item["path"].encode("utf-8")):
        digest_value.update(
            row["path"].encode("utf-8")
            + b"\t"
            + str(row["bytes"]).encode("ascii")
            + b"\t"
            + row["sha256"].lower().encode("ascii")
            + b"\n"
        )
    return digest_value.hexdigest()


def _is_relative_to(path, parent):
    try:
        path.relative_to(parent)
        return True
    except ValueError:
        return False


def load_runtime_tree_manifest(path):
    path = Path(path)
    info = plain(path)
    for parent in path.parents:
        plain(parent)
    if not stat.S_ISREG(info.st_mode):
        raise ValueError("runtime tree manifest is not a regular file")
    raw = path.read_bytes()
    manifest = strict_json(raw)
    if not isinstance(manifest, dict) or set(manifest) != RUNTIME_TREE_KEYS:
        raise ValueError("runtime tree manifest keys are not the fixed v1 shape")
    if not isinstance(manifest["root_name"], str) or not manifest["root_name"]:
        raise ValueError("runtime tree root_name is invalid")
    if not isinstance(manifest["generated_by"], str) or not manifest["generated_by"]:
        raise ValueError("runtime tree generated_by is invalid")
    if type(manifest["files"]) is not int or manifest["files"] < 0:
        raise ValueError("runtime tree files count is invalid")
    if type(manifest["total_bytes"]) is not int or manifest["total_bytes"] < 0:
        raise ValueError("runtime tree total_bytes is invalid")
    if not sha256_text(manifest["tree_sha256"]):
        raise ValueError("runtime tree tree_sha256 is invalid")
    entries = manifest["entries"]
    if not isinstance(entries, list):
        raise ValueError("runtime tree entries must be an array")
    names = []
    total = 0
    for row in entries:
        if not isinstance(row, dict) or set(row) != RUNTIME_TREE_ENTRY_KEYS:
            raise ValueError("runtime tree entry shape is invalid")
        name = row["path"]
        if not safe_relative(name):
            raise ValueError("runtime tree entry path is unsafe: " + repr(name))
        if type(row["bytes"]) is not int or row["bytes"] < 0:
            raise ValueError("runtime tree entry bytes is invalid: " + name)
        if not sha256_text(row["sha256"]):
            raise ValueError("runtime tree entry sha256 is invalid: " + name)
        names.append(name)
        total += row["bytes"]
    if names != sorted(names, key=lambda name: name.encode("utf-8")):
        raise ValueError("runtime tree entries are not sorted by ordinal path")
    if len(set(names)) != len(names):
        raise ValueError("runtime tree entries contain duplicate paths")
    if manifest["files"] != len(entries):
        raise ValueError("runtime tree files count does not match entries")
    if manifest["total_bytes"] != total:
        raise ValueError("runtime tree total_bytes does not match entries")
    return manifest, raw, _canonical_tree_sha256(entries)


def audit_runtime_tree(
    root, actual, entries, actual_digests, manifest_path, expected_sha256, check
):
    evidence = {
        "runtime_tree_manifest_path": str(manifest_path),
        "runtime_tree_sha256_expected": expected_sha256,
    }
    try:
        path = Path(manifest_path)
        check(
            "runtime_tree_manifest_external",
            not _is_relative_to(path.resolve(), Path(root).resolve()),
            "external trusted manifest must live outside the audited payload root",
        )
        manifest, raw, canonical = load_runtime_tree_manifest(path)
    except (OSError, ValueError, KeyError, TypeError) as error:
        check("runtime_tree_manifest", False, str(error))
        return evidence
    evidence.update(
        {
            "runtime_tree_manifest_file_sha256": digest(raw),
            "runtime_tree_sha256_declared": manifest["tree_sha256"],
            "runtime_tree_sha256_recomputed": canonical,
            "runtime_tree_entries": len(manifest["entries"]),
            "runtime_tree_bytes": manifest["total_bytes"],
            "runtime_tree_root_name": manifest["root_name"],
            "runtime_tree_generated_by": manifest["generated_by"],
        }
    )
    check(
        "runtime_tree_manifest_digest",
        canonical == manifest["tree_sha256"],
        "declared=" + manifest["tree_sha256"] + " recomputed=" + canonical,
    )
    check(
        "runtime_tree_external_pin",
        canonical == expected_sha256,
        "expected=" + str(expected_sha256) + " recomputed=" + canonical,
    )
    mapped = {}
    unmapped = []
    invalid = []
    for row in manifest["entries"]:
        name = row["path"]
        if name.startswith("python/"):
            rest = name[len("python/") :]
            if not rest:
                invalid.append(name)
            else:
                mapped["pdf-python/" + rest] = {
                    "path": "pdf-python/" + rest,
                    "bytes": row["bytes"],
                    "sha256": row["sha256"],
                }
        else:
            unmapped.append(name)
    unexpected_unmapped = [name for name in unmapped if name != "runtime-receipt.json"]
    mapping_detail = (
        f"mapped={len(mapped)} unmapped={len(unmapped)}"
        + (" invalid=" + _first(invalid) if invalid else "")
        + (
            " unexpected_unmapped=" + _first(unexpected_unmapped)
            if unexpected_unmapped
            else ""
        )
    )
    check(
        "runtime_tree_python_mapping",
        bool(mapped) and not invalid and not unexpected_unmapped,
        mapping_detail,
    )
    actual_python = {
        name: path for name, path in actual.items() if name.startswith("pdf-python/")
    }
    payload_manifest_python = {
        row["path"]: row for row in entries if row["path"].startswith("pdf-python/")
    }
    missing = sorted(set(mapped) - set(actual_python))
    extra = sorted(set(actual_python) - set(mapped))
    set_detail = f"missing={len(missing)} extra={len(extra)}"
    if missing:
        set_detail += " missing_paths=" + _first(missing)
    if extra:
        set_detail += " extra_paths=" + _first(extra)
    check("runtime_tree_exact_python_set", not missing and not extra, set_detail)

    def observed(name):
        if name in actual_digests:
            return actual_digests[name]
        data = actual_python[name].read_bytes()
        return len(data), digest(data)

    mismatches = []
    for name in sorted(set(mapped) & set(actual_python)):
        expected = mapped[name]
        size, sha = observed(name)
        if size != expected["bytes"] or sha != expected["sha256"]:
            mismatches.append(name)
    check(
        "runtime_tree_bytes_sha256",
        not mismatches,
        "mismatches="
        + str(len(mismatches))
        + (" paths=" + _first(mismatches) if mismatches else ""),
    )
    manifest_missing = sorted(set(mapped) - set(payload_manifest_python))
    manifest_extra = sorted(set(payload_manifest_python) - set(mapped))
    manifest_changed = sorted(
        name
        for name in set(mapped) & set(payload_manifest_python)
        if (
            mapped[name]["bytes"],
            mapped[name]["sha256"],
        )
        != (
            payload_manifest_python[name]["bytes"],
            payload_manifest_python[name]["sha256"],
        )
    )
    manifest_detail = (
        f"missing={len(manifest_missing)} extra={len(manifest_extra)} "
        f"changed={len(manifest_changed)}"
    )
    if manifest_missing:
        manifest_detail += " missing_paths=" + _first(manifest_missing)
    if manifest_extra:
        manifest_detail += " extra_paths=" + _first(manifest_extra)
    if manifest_changed:
        manifest_detail += " changed_paths=" + _first(manifest_changed)
    check(
        "runtime_tree_payload_manifest",
        not manifest_missing and not manifest_extra and not manifest_changed,
        manifest_detail,
    )
    external_receipt = next(
        (row for row in manifest["entries"] if row["path"] == "runtime-receipt.json"),
        None,
    )
    payload_receipt = actual.get("runtime-receipt.json")
    if external_receipt is None or payload_receipt is None:
        check(
            "runtime_tree_receipt_identity",
            False,
            "external or payload runtime-receipt.json is missing",
        )
        evidence["runtime_tree_receipt_external"] = (
            {"bytes": external_receipt["bytes"], "sha256": external_receipt["sha256"]}
            if external_receipt is not None
            else None
        )
        evidence["runtime_tree_receipt_payload"] = None
    else:
        size, sha = actual_digests.get(
            "runtime-receipt.json",
            (payload_receipt.stat().st_size, digest(payload_receipt.read_bytes())),
        )
        receipt_ok = (
            size == external_receipt["bytes"] and sha == external_receipt["sha256"]
        )
        check(
            "runtime_tree_receipt_identity",
            receipt_ok,
            "external="
            + str(external_receipt["bytes"])
            + "/"
            + external_receipt["sha256"]
            + " payload="
            + str(size)
            + "/"
            + sha,
        )
        evidence["runtime_tree_receipt_external"] = {
            "bytes": external_receipt["bytes"],
            "sha256": external_receipt["sha256"],
        }
        evidence["runtime_tree_receipt_payload"] = {"bytes": size, "sha256": sha}
    mapped_rows = list(mapped.values())
    payload_rows = []
    for name in sorted(actual_python):
        size, sha = observed(name)
        payload_rows.append({"path": name, "bytes": size, "sha256": sha})
    evidence.update(
        {
            "runtime_tree_python_entries": len(mapped),
            "runtime_tree_unmapped_entries": len(unmapped),
            "runtime_tree_unmapped_paths": unmapped[:20],
            "payload_python_entries": len(actual_python),
            "payload_python_bytes": sum(
                path.stat().st_size for path in actual_python.values()
            ),
            "payload_python_manifest_entries": len(payload_manifest_python),
            "mapped_python_set_sha256": (
                _canonical_tree_sha256(mapped_rows) if mapped_rows else None
            ),
            "payload_python_set_sha256": (
                _canonical_tree_sha256(payload_rows) if payload_rows else None
            ),
        }
    )
    return evidence


def _native_windows():
    return os.name == "nt"


def _run_native_probe(root, lock, expected_python_sha256, check):
    python_path = root / "pdf-python/python.exe"
    metadata_dir = root / "pdf-python/Lib/site-packages"
    try:
        info = plain(python_path)
        if not stat.S_ISREG(info.st_mode):
            raise ValueError("payload python.exe is not a regular file")
        data = python_path.read_bytes()
        if digest(data) != expected_python_sha256:
            raise ValueError("payload python.exe does not match the runtime receipt")
        if not pe_x64(data):
            raise ValueError("payload python.exe is not x64 PE")
        metadata_info = plain(metadata_dir)
        if not stat.S_ISDIR(metadata_info.st_mode):
            raise ValueError("payload site-packages is not a directory")
    except (OSError, ValueError) as error:
        check("native_runtime_probe", False, "not started: " + str(error))
        return False, str(error)
    code = (
        "import importlib.metadata,json,platform,sys;"
        "sys.path.insert(0,sys.argv[1]);"
        "print(json.dumps({'python':sys.version.split()[0],"
        "'platform':sys.platform,"
        "'architecture':platform.machine(),"
        "'packages':{n:importlib.metadata.version(n) for n in "
        + repr(list(lock["packages"]))
        + "}}))"
    )
    try:
        process = subprocess.run(
            [
                str(python_path),
                "-I",
                "-S",
                "-B",
                "-X",
                "utf8",
                "-c",
                code,
                str(metadata_dir),
            ],
            capture_output=True,
            timeout=30,
        )
    except subprocess.TimeoutExpired:
        check("native_runtime_probe", False, "timed out after 30 seconds")
        return True, "timeout"
    except OSError as error:
        check("native_runtime_probe", False, "could not start: " + str(error))
        return False, "could not start"
    try:
        observed = strict_json(process.stdout) if process.returncode == 0 else {}
    except (ValueError, TypeError) as error:
        check("native_runtime_probe", False, "unparseable probe output: " + str(error))
        return True, "unparseable probe output"
    ok = (
        process.returncode == 0
        and observed.get("python") == lock["python_version"]
        and observed.get("platform") == "win32"
        and observed.get("architecture", "").lower() in ("amd64", "x86_64")
        and observed.get("packages") == lock["packages"]
    )
    detail = process.stderr.decode("utf-8", "replace")[-2000:]
    if not ok:
        detail = (
            "returncode="
            + str(process.returncode)
            + " stdout="
            + process.stdout.decode("utf-8", "replace")[-1000:]
            + " stderr="
            + detail
        )
    check("native_runtime_probe", ok, detail)
    return True, None if ok else "probe output mismatch"


def _result(checks, evidence):
    failed = sum(row["status"] == "failed" for row in checks)
    skipped = sum(row["status"] == "skipped" for row in checks)
    status = "passed" if failed == 0 else "failed"
    requested_scope = evidence.get("audit_scope")
    release_eligible = status == "passed" and requested_scope == RELEASE_SCOPE
    # audit_scope is the release gate word, so a release audit that found any
    # failure must not report it: "release" is reserved for a passed audit that
    # is release eligible.  The requested scope stays visible in the evidence.
    audit_scope = requested_scope
    if requested_scope == RELEASE_SCOPE and not release_eligible:
        audit_scope = RELEASE_FAILED_SCOPE
    evidence["release_eligible"] = release_eligible
    evidence["requested_audit_scope"] = requested_scope
    return {
        "schema_version": 1,
        "producer": "noetome-windows-installer-payload-audit",
        "status": status,
        "failures": failed,
        "warnings": skipped,
        "audit_scope": audit_scope,
        "audit_scope_detail": evidence.get("audit_scope_detail"),
        "release_eligible": release_eligible,
        "checks": checks,
        "evidence": evidence,
    }


def repository_resources(repo):
    result = {f"helpers/{name}": repo / "scripts" / name for name in HELPERS}
    result.update(
        {
            "fixtures/model-ledger/actual-final-ledger.json": repo / LEDGER,
            "fixtures/model-ledger/continuation-current-ledger.json": repo / PROOF,
            "samples/single-page.pdf": repo / "fixtures/pdf-text-v1/single-page.pdf",
            "QUICKSTART.zh-CN.md": repo / "doc/windows/QUICKSTART.zh-CN.md",
            "licenses/winsafe-0.0.29-MIT.md": repo / "doc/licenses/winsafe-0.0.29-MIT.md",
            "runtime-lock.json": repo / "sidecars/pdf_parser/runtime-lock.json",
            "requirements-lock.txt": repo / "sidecars/pdf_parser/requirements-lock.txt",
        }
    )
    result["samples/scanned-page.pdf"] = repo / "fixtures/pdf-text-v1/scanned-page.pdf"
    for tree in TREES:
        parent = repo / "fixtures" / tree
        for name, path in inventory(parent).items():
            result[f"fixtures/{tree}/{name}"] = path
    return result


def audit(
    root,
    *,
    repo=ROOT,
    probe_runtime=False,
    manifest_sha256=None,
    runtime_tree_manifest=None,
    runtime_tree_sha256=None,
):
    checks = []

    def check(name, ok, detail="", status=None):
        checks.append(
            {
                "name": name,
                "status": status if status is not None else ("passed" if ok else "failed"),
                "detail": detail,
            }
        )

    provided = {
        "manifest_sha256": bool(manifest_sha256),
        "runtime_tree_manifest": bool(runtime_tree_manifest),
        "runtime_tree_sha256": bool(runtime_tree_sha256),
    }
    labels = {
        "manifest_sha256": "--manifest-sha256",
        "runtime_tree_manifest": "--runtime-tree-manifest",
        "runtime_tree_sha256": "--runtime-tree-sha256",
    }
    any_provided = any(provided.values())
    release_scope = any_provided and all(provided.values())
    evidence = {
        "audit_scope": LEGACY_SCOPE,
        "audit_scope_detail": None,
        "release_eligible": False,
        "payload_manifest_sha256_expected": manifest_sha256,
        "payload_manifest_sha256_actual": None,
        "runtime_tree_manifest_path": (
            str(runtime_tree_manifest) if runtime_tree_manifest is not None else None
        ),
        "runtime_tree_sha256_expected": runtime_tree_sha256,
        "probe_requested": bool(probe_runtime),
        "probe_executed": False,
        "probe_skipped_reason": None,
    }
    probe_attempted = False
    if any_provided and not release_scope:
        missing = [labels[name] for name, present in provided.items() if not present]
        check(
            "release_arguments_complete",
            False,
            "missing release pin(s): " + ", ".join(missing),
        )
        evidence["audit_scope"] = INVALID_SCOPE
        if probe_runtime:
            check(
                "native_runtime_probe",
                False,
                "not started: invalid release arguments",
            )
            evidence["probe_skipped_reason"] = "invalid release arguments"
        return _result(checks, evidence)
    if release_scope:
        if not sha256_text(manifest_sha256):
            check(
                "manifest_sha256_format",
                False,
                "expected 64 lowercase hex characters",
            )
        if not sha256_text(runtime_tree_sha256):
            check(
                "runtime_tree_sha256_format",
                False,
                "expected 64 lowercase hex characters",
            )
        if not isinstance(runtime_tree_manifest, (str, os.PathLike)) or not str(
            runtime_tree_manifest
        ).strip():
            check(
                "runtime_tree_manifest_path_format",
                False,
                "expected a non-empty filesystem path",
            )
        if any(row["status"] == "failed" for row in checks):
            evidence["audit_scope"] = INVALID_SCOPE
            if probe_runtime:
                check(
                    "native_runtime_probe",
                    False,
                    "not started: invalid release arguments",
                )
                evidence["probe_skipped_reason"] = "invalid release arguments"
            return _result(checks, evidence)
        evidence["audit_scope"] = RELEASE_SCOPE
        evidence["audit_scope_detail"] = RELEASE_SCOPE_DETAIL
    else:
        check(
            "release_scope_evidence",
            False,
            "legacy static audit only; pass --manifest-sha256 and "
            "--runtime-tree-manifest/--runtime-tree-sha256 for release evidence",
            status="skipped",
        )
    try:
        actual = inventory(root)
        actual_digests = {}
        raw = actual[MANIFEST].read_bytes()
        manifest = strict_json(raw)
        evidence["payload_manifest_sha256_actual"] = digest(raw)
        check(
            "manifest_checksum",
            actual[CHECKSUM].read_bytes() == (digest(raw) + "\n").encode("ascii"),
        )
        if manifest_sha256:
            check(
                "external_manifest_sha256",
                digest(raw) == manifest_sha256,
                "expected=" + str(manifest_sha256) + " actual=" + digest(raw),
            )
        check(
            "manifest_shape",
            set(manifest)
            == {
                "schema_version",
                "producer",
                "source_commit",
                "target",
                "build_profile",
                "version",
                "source_inputs",
                "totals",
                "files",
            },
        )
        check(
            "manifest_identity",
            manifest["schema_version"] == 1
            and manifest["producer"] == PRODUCER
            and manifest["target"] == "x86_64-pc-windows-msvc"
            and manifest["build_profile"] in ("release", "debug")
            and bool(re.fullmatch("[0-9a-f]{40}", manifest["source_commit"])),
        )
        entries = manifest["files"]
        if not isinstance(entries, list):
            raise ValueError("files must be an array")
        names = [row["path"] for row in entries]
        check(
            "paths_sorted_unique_safe",
            names == sorted(set(names)) and all(safe_relative(name) for name in names),
        )
        check("exact_file_inventory", set(names) == set(actual) - {MANIFEST, CHECKSUM})
        trusted_resources = repository_resources(repo)
        allowed = set(trusted_resources) | {
            "noetome.exe",
            "vcruntime140.dll",
            "README.md",
            "runtime-receipt.json",
        }
        check(
            "only_declared_resource_roots",
            all(name in allowed or name.startswith("pdf-python/") for name in names),
        )
        check(
            "windows_case_unique",
            len({name.casefold() for name in names}) == len(names),
        )
        check(
            "version_matches_source",
            manifest["version"]
            == strict_json(
                (repo / "crates/noetome-desktop/tauri.conf.json").read_bytes()
            )["version"],
        )

        for row in entries:
            if set(row) != {"path", "bytes", "sha256", "source"} or not safe_relative(
                row["path"]
            ):
                raise ValueError("invalid file row")
            data = actual[row["path"]].read_bytes()
            data_sha = digest(data)
            actual_digests[row["path"]] = (len(data), data_sha)
            check(
                "bytes:" + row["path"],
                type(row["bytes"]) is int
                and row["bytes"] >= 0
                and len(data) == row["bytes"]
                and bool(re.fullmatch("[0-9a-f]{64}", row["sha256"]))
                and data_sha == row["sha256"]
                and isinstance(row["source"], str)
                and bool(row["source"]),
            )
        check(
            "totals",
            manifest["totals"]
            == {"files": len(entries), "bytes": sum(row["bytes"] for row in entries)},
        )
        evidence["payload_manifest_files"] = len(entries)
        evidence["payload_manifest_bytes"] = sum(row["bytes"] for row in entries)
        if release_scope:
            evidence.update(
                audit_runtime_tree(
                    root,
                    actual,
                    entries,
                    actual_digests,
                    runtime_tree_manifest,
                    runtime_tree_sha256,
                    check,
                )
            )
        for name, source in trusted_resources.items():
            check(
                "source:" + name,
                name in actual and actual[name].read_bytes() == source.read_bytes(),
            )
        opening_ledger = actual[
            "fixtures/model-ledger/actual-final-ledger.json"
        ].read_bytes()
        check(
            "frozen_full_ledger_anchor",
            len(opening_ledger) == 23989
            and digest(opening_ledger)
            == "ea6b32432cb8bc1c325be48be01ce42f1dde933f2fc35f8c739c9d3fc07d8ffd",
        )
        required = (
            "noetome.exe",
            "vcruntime140.dll",
            "README.md",
            "runtime-receipt.json",
            "pdf-python/python.exe",
            "pdf-python/python312.dll",
            "pdf-python/vcruntime140.dll",
            "pdf-python/LICENSE.txt",
            "pdf-python/Lib/os.py",
            "pdf-python/Lib/site.py",
        )
        for name in required:
            check("required:" + name, name in actual)
        for name in (
            "noetome.exe",
            "pdf-python/python.exe",
            "pdf-python/python312.dll",
            "vcruntime140.dll",
        ):
            check(
                "pe_x64:" + name, name in actual and pe_x64(actual[name].read_bytes())
            )
        check(
            "vc_runtime_same_trusted_tree",
            actual["vcruntime140.dll"].read_bytes()
            == actual["pdf-python/vcruntime140.dll"].read_bytes(),
        )
        lock = strict_json(actual["runtime-lock.json"].read_bytes())
        receipt = strict_json(actual["runtime-receipt.json"].read_bytes())
        identity = receipt["identity"]
        check(
            "runtime_pin",
            receipt["schema_version"] == 1
            and receipt["producer"] == "noetome-locked-windows-pdf-runtime"
            and receipt["archive_sha256"] == ARCHIVE_SHA
            and receipt["python_executable_sha256"]
            == digest(actual["pdf-python/python.exe"].read_bytes())
            and receipt["requirements_sha256"]
            == digest(actual["requirements-lock.txt"].read_bytes())
            and identity["runtime_lock_sha256"]
            == digest(actual["runtime-lock.json"].read_bytes())
            and identity["python_version"] == lock["python_version"] == "3.12.14"
            and identity["platform"] == "win32"
            and identity["architecture"].lower() in ("amd64", "x86_64")
            and identity["packages"] == lock["packages"],
        )
        licenses = identity["licenses"]
        check("license_packages", set(licenses) == set(lock["packages"]))
        for package in lock["packages"]:
            paths = licenses.get(package, [])
            check(
                "licenses:" + package,
                bool(paths)
                and all(
                    safe_relative(path)
                    and "pdf-python/Lib/site-packages/" + path in actual
                    for path in paths
                ),
            )
        inputs = manifest["source_inputs"]
        check(
            "source_inputs",
            inputs["cli"]["sha256"] == digest(actual["noetome.exe"].read_bytes())
            and inputs["cli"]["bytes"] == len(actual["noetome.exe"].read_bytes())
            and inputs["runtime_receipt"]["sha256"]
            == digest(actual["runtime-receipt.json"].read_bytes()),
        )
        if probe_runtime:
            probe_attempted = True
            if any(row["status"] == "failed" for row in checks):
                check(
                    "native_runtime_probe",
                    False,
                    "not started: earlier audit checks failed",
                )
                evidence["probe_skipped_reason"] = "earlier audit checks failed"
            elif not release_scope:
                check(
                    "native_runtime_probe",
                    False,
                    "not started: release pins are required before executing "
                    "the payload runtime",
                )
                evidence["probe_skipped_reason"] = "release pins missing"
            elif not _native_windows():
                check(
                    "native_runtime_probe",
                    False,
                    "requires actual native Windows",
                )
                evidence["probe_skipped_reason"] = "not native Windows"
            else:
                executed, reason = _run_native_probe(
                    root,
                    lock,
                    receipt["python_executable_sha256"],
                    check,
                )
                evidence["probe_executed"] = executed
                evidence["probe_skipped_reason"] = reason
    except (
        OSError,
        ValueError,
        KeyError,
        TypeError,
        struct.error,
        subprocess.TimeoutExpired,
    ) as error:
        check("audit_exception", False, str(error))
    if probe_runtime and not probe_attempted:
        check(
            "native_runtime_probe",
            False,
            "not started: audit exception before probe gate",
        )
        evidence["probe_skipped_reason"] = "audit exception before probe gate"
    return _result(checks, evidence)


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("root", type=Path)
    parser.add_argument("--json", action="store_true")
    parser.add_argument("--probe-runtime", action="store_true")
    parser.add_argument("--manifest-sha256")
    parser.add_argument("--runtime-tree-manifest", type=Path)
    parser.add_argument("--runtime-tree-sha256")
    parser.add_argument(
        "--repo",
        type=Path,
        default=ROOT,
        help="repository root; the deployed default is the parent of scripts/",
    )
    args = parser.parse_args(argv)
    result = audit(
        args.root,
        repo=args.repo,
        probe_runtime=args.probe_runtime,
        manifest_sha256=args.manifest_sha256,
        runtime_tree_manifest=args.runtime_tree_manifest,
        runtime_tree_sha256=args.runtime_tree_sha256,
    )
    print(
        json.dumps(result, ensure_ascii=False, indent=2)
        if args.json
        else (
            f"{result['status']}: {result['failures']} failures, "
            f"{len(result['checks'])} checks, scope={result['audit_scope']}, "
            f"release_eligible={str(result['release_eligible']).lower()}"
        )
    )
    if result["audit_scope"] == LEGACY_SCOPE:
        print(
            "warning: legacy static audit only; this is not release evidence",
            file=sys.stderr,
        )
    return 0 if result["failures"] == 0 else 1


if __name__ == "__main__":
    raise SystemExit(main())
