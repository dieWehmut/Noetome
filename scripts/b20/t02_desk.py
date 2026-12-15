"""Build the local, unsigned named-review desk from the verified v6 snapshot.

From the repository root: python -B -m scripts.b20.t02_desk [check|emit|stage|verify].
The receipt never contains source passages, drafts or signatures.
"""
import argparse
import base64
import hashlib
import os
from pathlib import Path
import sys

from . import t02, t02_desk_data, t02_packet, t02_reader, t02_sources
from .extract_t01_fixtures import digest, encoded, pinned, require


FILE_NAME = "文本复核工作台.html"
STAGING = Path.home() / ".local" / "state" / "noetome-b20-t02-review-desk-v1"
RECEIPT = t02.TRACE.with_name("desk-receipt.json")


def _asset(name):
    return Path(__file__).with_name(name).read_text(encoding="utf-8")


def _hash(text):
    return "'sha256-" + base64.b64encode(hashlib.sha256(text.encode()).digest()).decode("ascii") + "'"


def render(desk):
    # Text from the frozen sources never becomes executable code or markup.
    payload = encoded(desk).decode().replace("<", r"\u003c").replace(">", r"\u003e").replace("&", r"\u0026")
    css = _asset("t02_desk.css")
    script = "\n".join((
        '"use strict";',
        'const desk = JSON.parse(document.getElementById("desk-data").textContent);',
        _asset("t02_draft.js"), _asset("t02_evidence.js"), _asset("t02_desk.js"),
    ))
    require("</script" not in script.lower() and "</style" not in css.lower(), "unexpected end tag")
    policy = ("default-src 'none'; base-uri 'none'; form-action 'none'; connect-src 'none'; "
              f"script-src {_hash(script)}; style-src {_hash(css)}")
    markup = f"""<!doctype html>
<html lang="zh-CN"><head><meta charset="utf-8">
<meta http-equiv="Content-Security-Policy" content="{policy}">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>文本复核工作台 · Noetome</title>
<style>{css}</style></head><body id="top">
{_asset("t02_desk.html")}
<script type="application/json" id="desk-data">{payload}</script>
<script>{script}</script></body></html>
"""
    return markup.encode()


def build(data):
    trace, _, _ = t02.materials(data)
    ledger = t02.trace_bytes(trace)
    trace_sha = digest(ledger)
    require(pinned(t02.TRACE, trace_sha, len(ledger)) == ledger, "historical trace changed")
    desk = t02_desk_data.project(data, trace, trace_sha)
    items, candidates = desk["items"], desk["candidates"]
    links = [cid for item in items for cid in item["candidate_ids"]]
    counts = {
        "pages": len(desk["pages"]),
        "references": len(items),
        "passages": sum(len(i["passages"]) for i in items),
        "necessary_gaps": sum(i["gap"] for i in items),
        "unmapped": sum(not i["candidate_ids"] for i in items),
        "linked_candidates": len(candidates),
        "candidate_links": len(links),
        "evidence_displays": sum(len(candidates[cid]["evidence"]) for cid in links),
        "errata": [i["id"] for i in items if i["original_claim"] is not None],
    }
    require(counts == dict(pages=23, references=173, passages=176, necessary_gaps=14, unmapped=34,
                           linked_candidates=223, candidate_links=239, evidence_displays=383,
                           errata=["A162"]), "incomplete named review desk")
    raw = render(desk)
    require(0 < len(raw) <= t02_packet.LIMIT, "desk size limit")
    receipt = {
        "schema_version": 1, "kind": "unsigned_named_text_desk", "blind": False,
        "binding": desk["binding"], "counts": counts, "run_id": trace["historical_ai"]["run_id"],
        "document": {"filename": FILE_NAME, "bytes": len(raw), "sha256": digest(raw)},
        "human_signed": 0, "new_run": "not_run", "gate_passed": False, "scientific_pass_claim": False,
    }
    return raw, encoded(receipt) + b"\n"


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("action", choices=("check", "emit", "stage", "verify"), nargs="?", default="check")
    action = parser.parse_args(argv).action
    data = t02_sources.read_originals()
    raw, receipt = build(data)
    if action != "emit":
        require(pinned(RECEIPT, digest(receipt), len(receipt)) == receipt, "desk receipt changed")
    if action in ("stage", "verify"):
        target = t02.blind_root(data.freeze).parents[1] / "b20-t02-review-desk-v1"
        if action == "stage":
            require(not os.path.lexists(target), "desk already delivered")
            t02_reader.deliver(STAGING, raw, create=True, filename=FILE_NAME)
        else:
            t02_reader.deliver(target, raw, create=False, windows_copy=True, filename=FILE_NAME)
    sys.stdout.buffer.write(receipt)


if __name__ == "__main__":
    main()
