"""Rebuild the local chapter reader from the frozen, unsigned B20-T02 history.

Only an aggregate receipt can go to stdout. The HTML includes source material and
reference mappings. Keep it out of the repository, blind handoff and study Vault.
"""

import argparse
import os
from pathlib import Path
import sys

from . import t02, t02_packet, t02_sources
from .t02_coverage import LAYERS, citation_counts
from .extract_t01_fixtures import digest, encoded, pinned, require


FILE_NAME = "章节回读.html"
STAGING = Path.home() / ".local" / "state" / "noetome-b20-t02-reader-v1"
RECEIPT = t02.TRACE.with_name("reader-receipt.json")


def summarize(spans, gaps):
    """Classify a whole reference across all its passages for each independent layer."""
    counts = {rid: citation_counts(rows) for rid, rows in spans.items()}
    require(len(gaps) == len(set(gaps)) and set(gaps) <= counts.keys(), "invalid gap identities")

    def group(ids):
        result = {"references": len(ids), "passages": sum(len(spans[rid]) for rid in ids)}
        for key in LAYERS:
            bins = {"none": 0, "partial": 0, "full": 0}
            for rid in ids:
                row = counts[rid]
                status = "none" if not row[key] else "full" if row[key] == row["bytes"] else "partial"
                bins[status] += 1
            result[key] = bins
        return result

    return {"all": group(counts), "necessary_gaps": group(gaps),
            "by_gap": {rid: counts[rid] for rid in gaps}}


def deliver(root: Path, raw: bytes, *, create: bool, windows_copy: bool = False,
            filename: str = FILE_NAME):
    """Exclusively stage under Linux or compare an existing private copy in place."""
    require(os.name == "posix", "the delivery check requires Linux")
    require(isinstance(filename, str) and filename in (FILE_NAME, "文本复核工作台.html"),
            "invalid reader filename")
    require(isinstance(raw, bytes) and 0 < len(raw) <= t02_packet.LIMIT, "invalid reader size")
    if windows_copy:
        require(not create and root.is_relative_to("/mnt/d"), "Windows copy is verify-only")
    if create:
        with t02_packet._directory(root.parent) as parent:
            require(not os.path.lexists(root), "reader directory already exists")
            os.mkdir(root.name, 0o700, dir_fd=parent)
            with t02_packet._directory(root, private=True) as output:
                t02_packet._write(output, filename, raw)

    # DrvFS cannot attest the Windows ACL. The native copy is checked separately.
    with t02_packet._directory(root, private=not windows_copy) as output:
        require(os.listdir(output) == [filename], "unexpected reader directory contents")
        require(t02_packet._read(output, filename, private=not windows_copy) == raw, "reader changed")


def build(data):
    from .t02_coverage import coverage
    from .t02_reading import render

    trace, _, _ = t02.materials(data)
    ledger = t02.trace_bytes(trace)
    trace_sha = digest(ledger)
    require(pinned(t02.TRACE, trace_sha, len(ledger)) == ledger, "historical trace changed")
    history = trace["historical_ai"]
    spans = coverage(data, trace)
    items = [item for item in data.book["items"] if item["kind"] == "atom"]
    require(set(spans) == {item["id"] for item in items} == trace["references"].keys()
            and len(spans) == len(items), "reader reference mismatch")
    summary = summarize(spans, history["necessary_gaps"])
    raw = render(data.pages, items, trace, spans)
    require(0 < len(raw) <= t02_packet.LIMIT, "reader size limit")
    receipt = {
        "schema_version": 1,
        "kind": "historical_text_ranges",
        "run_id": history["run_id"],
        "source_sha256": history["source_sha256"],
        "trace_sha256": trace_sha,
        "coverage_sha256": digest(encoded(spans)),
        "page_bytes": {str(page): len(text) for page, text in data.pages.items()},
        "coverage": summary,
        "document": {"filename": FILE_NAME, "bytes": len(raw), "sha256": digest(raw)},
        "human_signed": 0,
        "new_run": "not_run",
        "gate_passed": False,
        "scientific_pass_claim": False,
    }
    return raw, encoded(receipt) + b"\n"


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("action", choices=("check", "emit", "stage", "verify"), nargs="?", default="check")
    action = parser.parse_args(argv).action
    data = t02_sources.read_originals()
    raw, receipt = build(data)
    if action != "emit":
        require(pinned(RECEIPT, digest(receipt), len(receipt)) == receipt, "reader receipt changed")
    if action in ("stage", "verify"):
        # Use a sibling of the T01 delivery tree, never its blind folder.
        target = t02.blind_root(data.freeze).parents[1] / "b20-t02-reader-v1"
        if action == "stage":
            require(not os.path.lexists(target), "reader already delivered")
            deliver(STAGING, raw, create=True)
        else:
            deliver(target, raw, create=False, windows_copy=True)
    sys.stdout.buffer.write(receipt)


if __name__ == "__main__":
    main()
