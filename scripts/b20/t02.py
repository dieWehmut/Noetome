"""Rebuild the unsigned text audit or prepare its local blind rehearsal.

Run from the repository root with python -B -m scripts.b20.t02. The default is a
read-only check. Only emit writes a public, text-free ledger to standard output.
The seal command exclusively creates the B4/B5 payload and its separate key on
the private Linux filesystem. Verify reads the delivered copy at T01's frozen
path. Neither the historical packet nor its integrity check is a vote.
"""
import argparse
from collections import Counter
import json
import os
from pathlib import Path
import sys
import time

from . import t02_sources as sources
from .extract_t01_fixtures import ASSETS, RUN, digest, encoded, pinned, require


TRACE = ASSETS.parent / "B20-T02" / "text-trace.json"
RECEIPT = TRACE.with_name("blind-receipt.json")
KEY_ROOT = Path.home() / ".local" / "state" / "noetome-b20-t02-blind-v1"
STAGING_ROOT = KEY_ROOT.with_name("noetome-b20-t02-sheets-v1")
BASELINE = {"recall": (88, 173), "critical_recall": (75, 146), "necessary_recall": (13, 27),
            "accuracy": (315, 413), "evidence_support": (310, 413), "localization": (411, 413),
            "note_presence": (407, 413), "claim_fidelity": (379, 413), "conditions_fidelity": (382, 413),
            "units_fidelity": (397, 413), "symbols_fidelity": (400, 413), "details_fidelity": (332, 413)}


def _references(data, trace, entries):
    book = {item["id"]: item for item in data.book["items"] if item["kind"] == "atom"}
    for ref in data.reference["atoms"]:
        rid, supports = ref["id"], ref["supports"]
        item = book[rid]
        require(item["effective_claim"] == ref["claim"] and item["classification"] == ref["priority"]
                and all(item[key] == ref[key] for key in ("conditions", "units", "exceptions", "unknowns"))
                and len(item["supports"]) == len(supports)
                and all(all(span[key] == value for key, value in observed.items())
                        for span, observed in zip(supports, item["supports"], strict=True)),
                "workbook differs from effective reference")
        touched, complete = sources.reference_locations(supports, data.reference["source"]["source_id"],
                                                        data.pages, data.units)
        trace[rid].update(page=item["physical_page"], intersecting_units=touched, containing_units=complete)
        # A focus or partial overlap is useful for navigation only. It cannot
        # stand in for the complete cited passage in a single-unit judgment.
        if len(complete) == 1 and complete[0] in data.sample:
            details = [*ref["conditions"], *ref["units"]]
            details.extend("例外 · " + part for part in ref["exceptions"])
            details.extend("未知 · " + part for part in ref["unknowns"])
            entries.append(dict(side="reference", unit_id=complete[0], id=rid, claim=ref["claim"],
                                qualifiers=details, quotes=[s["quote"] for s in supports]))


def _candidates(data, trace, entries):
    notes = {item["path"]: item["sha256"] for item in data.report["reviewed_note_files"]}
    for item in data.candidate["atoms"]:
        cid = item["id"]
        uid = data.bindings[cid]
        atom = item["payload"]["atom"]
        evidence = item["payload"]["evidence"]
        ids = atom["concept_ids"]
        require(item["note_paths"] == [f"知识/{identity}.md" for identity in ids], "note association changed")
        trace[cid].update(unit_id=uid, evidence_ids=[e["evidence"]["evidence_id"] for e in evidence],
                          concept_ids=ids, note_sha256=[notes[path] for path in item["note_paths"]])
        if uid not in data.sample:
            continue
        details = list(atom["qualifiers"])
        measurement = atom["measurement"]
        if measurement is not None:
            require(measurement["value_status"] == "known", "unexpected v6 measurement")
            details.append(measurement["value"] + " " + measurement["unit"])
            details.extend(measurement["conditions"])
        for number, entry in enumerate(evidence, 1):
            if entry["relation"] != "supports":
                role = {"qualifies": "限定", "refutes": "反证"}[entry["relation"]]
                details.append(f"第 {number} 段引文为{role}依据")
        entries.append(dict(side="candidate", unit_id=uid, id=cid, claim=atom["content"],
                            qualifiers=list(dict.fromkeys(details)), quotes=[e["evidence"]["quote"] for e in evidence]))


def materials(data):
    from .t02_trace import build_trace

    human = sources.pending_counts(data.book, data.status)
    require({k: (v["numerator"], v["denominator"]) for k, v in data.report["metrics"].items()} == BASELINE,
            "historical metric drift")
    trace = build_trace(data.report, data.book)
    entries = []
    _references(data, trace["references"], entries)
    _candidates(data, trace["candidates"], entries)
    chosen = [c for group in data.freeze["sample"].values() for c in group]
    cases = {c["unit_id"]: c for c in chosen}
    require(set(cases) == set(data.sample) and len(cases) == len(chosen) == 48, "sample identity")
    for uid, case in cases.items():
        pin = data.sample[uid]
        require(all(case[k] == pin[k] for k in ("request_id", "page", "ordinal", "response_bytes", "response_sha256"))
                and pin["state"] == case["observed_state"] and pin["failure_code"] == case["observed_failure_code"]
                and pin["request_sha256"] == case["persisted_request_sha256"], "sample request binding")
    attempts = {}
    for pin in data.manifest["attempt_index"]:
        uid = pin["unit_id"]
        unit = data.units[uid]
        row = {key: pin[key] for key in ("request_id", "page", "ordinal", "state", "failure_code")}
        require(uid not in attempts and pin["page"] == unit["page_number"], "attempt binding")
        attempts[uid] = dict(row, start_byte=unit["start_byte"], end_byte=unit["end_byte"],
                             page_sha256=unit["page_sha256"], text_sha256=digest(unit["text"].encode()),
                             frozen_stratum=cases[uid]["stratum"] if uid in cases else None)
    require(set(attempts) == set(data.units), "unit without historical attempt")
    units = {uid: {"page": data.units[uid]["page_number"], "text": data.units[uid]["text"]} for uid in cases}
    counts = Counter(entry["unit_id"] for entry in entries if entry["side"] == "candidate")
    quotes = Counter(entry["unit_id"] for entry in entries if entry["side"] == "candidate" for _ in entry["quotes"])
    require(sum(counts.values()) == 102 and len(counts) == 23
            and all(counts[uid] == case["observed_atoms"] == case["observed_concepts"]
                    and quotes[uid] == case["observed_evidence"] for uid, case in cases.items())
            and sum(quotes.values()) == 138
            and len(entries) == 108, "blind sheet census")
    gaps = data.report["metrics"]["necessary_recall"]["failed_ids"]
    require(set(gaps) == {row["id"] for row in data.report["necessary_gaps"]}, "necessary gap drift")
    with_rows = {e["unit_id"] for e in entries}
    ledger = {
        "schema_version": 1, "status": "blocked", "gate_passed": False, "human_gold_claim": False,
        "scientific_pass_claim": False, "fixed_inputs_sha256": sources.PINS,
        "historical_inputs_sha256": {k: data.manifest[k]["sha256"]
                                     for k in ("reference", "errata", "candidate", "merged_review", "report")},
        "historical_ai": {"run_id": RUN, "reference_atoms": len(trace["references"]),
                          "candidate_atoms": len(trace["candidates"]), "units": len(data.units),
                          "attempts": len(attempts), "necessary_gaps": gaps,
                          "source_sha256": data.manifest["source"]["content_sha256"],
                          "metrics": data.report["metrics"]},
        "human_gold": human,
        "blind_rehearsal": {"source": "historical_ai", "units": len(units), "signed_units": 0,
                            "units_without_candidates": len(units) - len(counts),
                            "units_without_rows": len(units) - len(with_rows),
                            "candidate_rows": sum(counts.values()), "reference_rows": len(entries) - sum(counts.values()),
                            "reference_rule": "all_complete_supports_inside_one_frozen_unit"},
        "new_run": {"status": "not_run", "run_id": None, "source_commit": None, "program_sha256": None,
                    "cumulative_budget_receipt": None, "attempts": 0, "units_evaluated": 0,
                    "tokens_spent": 0, "candidate_denominator": None, "metrics": None},
        "blocking": ["product_stop_after_request_127", "unsigned_reference", "unsigned_blind_review",
                     "no_authorized_retest", "necessary_gaps_unresolved", "unverified_scientific_quality"],
        "units": attempts, "references": trace["references"], "candidates": trace["candidates"],
    }
    return ledger, units, entries


def trace_bytes(ledger):
    """One line per identity keeps a large, generated crosswalk diffable."""
    tables = ("units", "references", "candidates")
    header = {k: v for k, v in ledger.items() if k not in tables}
    lines = [json.dumps(header, ensure_ascii=False, indent=2, sort_keys=True)[:-2]]
    for key in tables:
        rows = ["    " + json.dumps(identity) + ": " + encoded(row).decode()
                for identity, row in sorted(ledger[key].items())]
        lines.append(f'  "{key}": {{\n' + ",\n".join(rows) + "\n  }")
    return (",\n".join(lines) + "\n}\n").encode()


def blind_root(freeze):
    paths = {row["id"]: Path(row["path"]) for row in freeze["blind_review"]["materials"]}
    require(paths["B4"].name == "sample-index.json" and paths["B5"].name == "sheets.json"
            and paths["B4"].parent == paths["B5"].parent and paths["B4"].parent.name == "blind",
            "unexpected B4/B5 target")
    return paths["B4"].parent


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("action", choices=("check", "emit", "seal", "verify"), nargs="?", default="check")
    args = parser.parse_args(argv)
    started = time.monotonic()
    data = sources.read_originals()
    ledger, units, entries = materials(data)
    raw = trace_bytes(ledger)
    require(json.loads(raw) == ledger, "non-roundtripping ledger")
    require(time.monotonic() - started < 45 * 60, "offline time limit")
    if args.action == "emit":
        sys.stdout.buffer.write(raw)
        return
    require(pinned(TRACE, digest(raw), len(raw)) == raw, "trace differs")
    result = {"trace_sha256": digest(raw), "new_run": "not_run", "human_signed": 0, "gate_passed": False}
    if args.action in ("seal", "verify"):
        from .t02_packet import packet
        require(time.monotonic() - started < 45 * 60, "offline time limit")
        root = blind_root(data.freeze)
        if args.action == "seal":
            # DrvFS modes alone cannot restrict inherited Windows ACLs. Deliver
            # only the staged sheets under the owner's ACL, then verify there.
            require(not os.path.lexists(root) and not os.path.lexists(RECEIPT), "already delivered or recorded")
            root = STAGING_ROOT
        # The frozen Windows copy has a separately checked user-only NTFS ACL.
        # Linux owner/mode checks still apply to both the key and staging tree.
        windows_copy = args.action == "verify" and root.is_relative_to("/mnt/d")
        result["packet"] = packet(root, KEY_ROOT, units, entries, digest(raw),
                                  create=args.action == "seal", native_windows_copy=windows_copy)
        if args.action == "verify":
            archived = encoded(result) + b"\n"
            require(pinned(RECEIPT, digest(archived), len(archived)) == archived, "sealed receipt mismatch")
    require(time.monotonic() - started < 45 * 60, "offline time limit")
    sys.stdout.buffer.write(encoded(result) + b"\n")


if __name__ == "__main__":
    main()
