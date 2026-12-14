"""Reconcile the frozen, unsigned T01 baseline with the original v6 IR, pages and notes.

This reader has no live provider, budget writer, or sign-off path. A changed workbook
requires a separately identified review; the pins below identify the historical copy.
"""
from collections import Counter
import json
from pathlib import Path
from typing import NamedTuple

from scripts import evaluate_chapter as evaluation
from . import extract_t01_fixtures as t01
from .extract_t01_fixtures import digest, encoded, pinned, require


PINS = {
    "freeze-manifest.json": "c8d6b70bd8be4bbe2d8b64a2edff4ec8a909a01fe4a6a035c36019f73d357c04",
    "retest-freeze.json": "5dd61a92bd9a375834d66a77e45bd70b7808bacec12572c4cc27cc35890187f4",
    "review-workbook.json": "1072d24bc1483de668d3880bba755496cc30dbde5349e2bcd1a8b354adc89a2f",
    "review-workbook.md": "ae4c0c1a55f411f7f8da52e1863f6a3f9df80b4127a7e4c43054b175896c4ac1",
    "signoff-status.json": "7a4f3301ce2570f9f0bb164c20e1b77f655a1fea53be071e6cbf380c94645eb3",
}
NOTES = t01.PROJECT.parent / "vault-indexed-v6-chapter-768-first"


class Baseline(NamedTuple):
    manifest: dict
    freeze: dict
    book: dict
    status: dict
    reference: dict
    candidate: dict
    report: dict
    sample: dict
    pages: dict
    units: dict
    bindings: dict


def public_inputs():
    data = {name: pinned(t01.ASSETS / name, sha, 1 << 20) for name, sha in PINS.items()}
    return tuple(json.loads(data[name]) for name in
                 ("freeze-manifest.json", "retest-freeze.json", "review-workbook.json", "signoff-status.json"))


def pending_counts(book, status):
    """Reject edited slots, changed AI fields or a status projection from a different revision."""
    items = book["items"]
    require(status["workbook"]["sha256"] == PINS["review-workbook.json"]
            and status["guide"]["sha256"] == PINS["review-workbook.md"]
            and status["status"] == "pending_human_signatures"
            and status["counts"]["pending_items"] == len(items) == 269
            and status["counts"]["signed_items"] == 0
            and not status["signed_frozen_ids"] and not status["signed_item_refs"]
            and status["pending_frozen_ids"] == [i["id"] for i in items]
            and status["pending_item_refs"] == [i["workbook_ref"] for i in items]
            and len({i["workbook_ref"] for i in items}) == len(items), "pending review projection")
    require(Counter(i["kind"] for i in items) == {"atom": 173, "visual": 40, "formula": 36, "unknown": 20},
            "review census")
    blank = dict(status="pending", reviewer="", decided_at=None, decision=None, reason="", signature_slot="")
    for item in items:
        original = {k: v for k, v in item.items() if k not in {"human_review", "item_sha256"}}
        require(item["human_review"] == blank and digest(encoded(original)) == item["item_sha256"],
                "workbook item or sign-off changed")
    return {"status": "pending", "pending_items": len(items), "signed_items": 0, "pending_text": 173,
            "effective_text_denominator": 0, "added": [], "excluded": [], "current_defects": None}


def reference_locations(supports, source_id, pages, units):
    """Match reference and actual text bytes. Page JSON revisions have different source IDs."""
    require(supports, "missing reference supports")
    touched, complete = set(), set(units)
    for span in supports:
        page = span["physical_page"]
        require(span["source_id"] == source_id and type(page) is int and page in pages, "reference identity")
        data, quote = pages[page], span["quote"].encode()
        start, end = span["utf8_start"], span["utf8_end"]
        require(type(start) is type(end) is int and 0 <= start < end <= len(data)
                and digest(data) == span["page_text_sha256"] and data[start:end] == quote
                and digest(quote) == span["quote_sha256"], "reference byte binding")
        covering = set()
        for uid, unit in units.items():
            if unit["page_number"] != page:
                continue
            if unit["start_byte"] < end and unit["end_byte"] > start:
                touched.add(uid)
            if unit["start_byte"] <= start and end <= unit["end_byte"]:
                covering.add(uid)
        complete &= covering
    return sorted(touched), sorted(complete)


def check_evidence(evidence, unit, request_id):
    fields = ("unit_id", "source_id", "source_sha256", "page_number", "page_sha256")
    require(evidence["request_id"] == request_id and all(evidence[k] == unit[k] for k in fields),
            "evidence identity")
    start, end = evidence["start_byte"], evidence["end_byte"]
    text, quote = unit["text"].encode(), evidence["quote"].encode()
    require(type(start) is type(end) is int and unit["start_byte"] <= start < end <= unit["end_byte"]
            and quote and digest(quote) == evidence["excerpt_sha256"]
            and text.find(quote) == text.rfind(quote) == start - unit["start_byte"]
            and end - start == len(quote), "evidence must be unique and verbatim within the unit")


def _read_pages(manifest, compiled, corpus):
    source = manifest["source"]
    pages, units = {}, {}
    for pin in manifest["page_fingerprints"]["pages"]:
        number, sha = pin["page_number"], pin["page_sha256"]
        args = (source["source_id"], number, sha)
        rows = corpus.execute("""SELECT page_json FROM page_revisions
            WHERE source_id=? AND page_number=? AND page_sha256=?""", args).fetchall()
        require(len(rows) == 1 and digest(rows[0][0].encode()) == sha, "page revision")
        page = json.loads(rows[0][0])
        require(page["source_id"] == args[0] and page["page_number"] == number, "page identity")
        text = pages[number] = page["text"].encode()
        rows = compiled.execute("""SELECT unit_id,unit_json,unit_sha256 FROM units
            WHERE run_id=? AND source_id=? AND page_number=? ORDER BY ordinal""", (t01.RUN, args[0], number))
        for uid, raw, fingerprint in rows:
            unit = json.loads(raw)
            start, end = unit["start_byte"], unit["end_byte"]
            require(uid not in units and unit["unit_id"] == uid and digest(raw.encode()) == fingerprint
                    and unit["source_sha256"] == source["content_sha256"]
                    and (unit["source_id"], unit["page_number"], unit["page_sha256"]) == args
                    and 0 <= start < end <= len(text) and unit["text"].encode() == text[start:end],
                    "unit source or byte window")
            units[uid] = unit
    require(len(units) == 125 and set(pages) == set(range(34, 57)), "unit and page census")
    return pages, units


def _check_ir(database, manifest, candidate, units):
    """Bind both the native export and every request's persisted rows, including qualifiers."""
    by_request = {}
    for pin in manifest["attempt_index"]:
        if pin["state"] == "accepted":
            by_request[pin["request_id"]] = pin["unit_id"]
    require(len(by_request) == 100, "accepted requests")
    objects = {"atoms": [x["payload"]["atom"] for x in candidate["atoms"]],
               "concepts": candidate["native_concepts"],
               "evidence": [e["evidence"] for x in candidate["atoms"] for e in x["payload"]["evidence"]]}
    owners = {}
    for kind, field in t01.KINDS.items():
        rows = {obj[field]: obj for obj in objects[kind]}
        require(len(rows) == len(objects[kind]) == manifest["run"][kind], "native " + kind)
        for request in by_request:
            for row in t01.candidates(database, t01.RUN, request, kind).values():
                identity = row[field]
                require(rows.pop(identity, None) == row, "IR/export mismatch in " + kind)
                owners[kind, identity] = request
        require(not rows, "unbound native " + kind)
    bindings = {}
    for item in candidate["atoms"]:
        atom = item["payload"]["atom"]
        request = owners["atoms", item["id"]]
        uid = by_request[request]
        evidence = item["payload"]["evidence"]
        require(all(owners["concepts", cid] == request for cid in atom["concept_ids"])
                and any(e["relation"] == "supports" for e in evidence)
                and atom["evidence_links"] == [{"evidence_id": e["evidence"]["evidence_id"],
                                                "relation": e["relation"]} for e in evidence],
                "unbound concept or evidence link")
        for bound in evidence:
            ev = bound["evidence"]
            require(owners["evidence", ev["evidence_id"]] == request, "cross-request evidence")
            check_evidence(ev, units[uid], request)
        bindings[item["id"]] = uid
    return bindings


def _review_parts(manifest, review):
    expected = {key + "_sha256": manifest[key]["sha256"] for key in ("reference", "errata", "candidate")}
    rows = {name: Counter() for name in ("expected", "candidates", "inventory")}
    pins, listings = manifest["review_parts"], review["independent_parts"]
    require(len(pins) == len(listings) == 4, "review part count")
    require(len({pin["path"] for pin in pins}) == 4, "review part paths")
    require(len({pin["sha256"] for pin in pins}) == 4, "review part hashes")
    part_numbers = [pin["part"] for pin in pins]
    require(all(type(number) is int for number in part_numbers)
            and sorted(part_numbers) == [1, 2, 3, 4], "review part numbers")
    require(all(pin["independent"] is True for pin in pins), "review part independence")
    require(len({encoded(listed["reviewer"]) for listed in listings}) == 4, "review part reviewers")
    for pin, listed in zip(pins, listings, strict=True):
        path = t01.REPO / Path(pin["path"]).relative_to(manifest["paths"]["repo_root"])
        part = json.loads(pinned(path, pin["sha256"], pin["bytes"]))
        require(type(listed["part"]) is type(part["part"]) is int
                and pin["sha256"] == listed["review_sha256"] and pin["part"] == part["part"] == listed["part"]
                and part["reviewer"] == listed["reviewer"] and part["independent"] is True
                and pin["input_fingerprints"] == part["input_fingerprints"] == expected, "review part binding")
        for key in rows:
            require(len(part[key]) == pin["entries"][key], "review part size")
            rows[key].update(map(encoded, part[key]))
    for key in rows:
        require(rows[key] == Counter(map(encoded, review[key])), "merged review lost or changed a row")


def read_originals():
    manifest, freeze, book, status = public_inputs()
    pending_counts(book, status)
    before = t01.snapshot(manifest)
    paths = {}
    stored = {}
    for name in ("candidate", "merged_review", "report", "reference", "errata"):
        entry = manifest[name]
        path = t01.REPO / Path(entry["path"]).relative_to(manifest["paths"]["repo_root"])
        data = pinned(path, entry["sha256"], entry["bytes"])
        require(len(data) == entry["bytes"], "archived byte length")
        paths[name] = path
        if name in ("candidate", "report", "merged_review"):
            stored[name] = json.loads(data)
    _review_parts(manifest, stored["merged_review"])
    require(paths["reference"] == evaluation.DEFAULT_REFERENCE and paths["errata"] == evaluation.DEFAULT_ERRATA
            and NOTES.resolve(strict=True) == NOTES, "historical inputs")
    reference, _ = evaluation.load_reference()
    report = evaluation.evaluate_chapter(paths["candidate"], NOTES, paths["merged_review"])
    require(encoded(report) == encoded(stored["report"]) and not report["gate_passed"]
            and not report["mechanical_evidence_failures"], "historical report did not reproduce")
    candidate = stored["candidate"]
    mapping = report["source_mapping"]
    require(candidate["run_id"] == book["evaluation_inputs"]["run_id"] == t01.RUN
            and book["reference_sha256"] == manifest["reference"]["sha256"]
            and book["errata_sha256"] == manifest["errata"]["sha256"]
            and all(book["evaluation_inputs"][k + "_sha256"] == manifest[k]["sha256"]
                    for k in ("candidate", "report"))
            and mapping["reference_source_id"] == reference["source"]["source_id"] == book["source"]["source_id"]
            and mapping["actual_source_id"] == manifest["source"]["source_id"]
            and mapping["source_sha256"] == manifest["source"]["content_sha256"]
            == reference["source"]["content_sha256"] == book["source"]["content_sha256"], "baseline identity")
    with t01.readonly(t01.COMPILE) as db, t01.readonly(t01.CORPUS) as corpus:
        sample = {pin["unit_id"]: pin for _, pin in t01.frozen_cases(manifest, freeze, db)}
        pages, units = _read_pages(manifest, db, corpus)
        bindings = _check_ir(db, manifest, candidate, units)
    require(t01.snapshot(manifest) == before, "source database drift")
    return Baseline(manifest, freeze, book, status, reference, candidate, report, sample, pages, units, bindings)
