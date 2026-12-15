"""Project only named-review fields from the already reconciled T02 snapshot."""
from . import t02_sources
from .extract_t01_fixtures import digest, encoded, require
from .t02_coverage import coverage


def _passage(pages, number, start, end, sha, quote):
    require(type(number) is int and number in pages, "unknown page")
    raw = pages[number]
    require(type(start) is type(end) is int and 0 <= start < end <= len(raw), "invalid quote range")
    require(isinstance(quote, str) and raw[start:end] == quote.encode() and digest(raw[start:end]) == sha,
            "quote differs from page")
    return dict(page=number, start=start, end=end, quote=quote, sha256=sha)


def _candidate(payload, row, trace, pages):
    atom = payload["atom"]
    measure = atom["measurement"]
    if measure is not None:
        require(measure["value_status"] == "known", "unexpected v6 measurement")
        measure = {key: measure[key] for key in ("value", "unit", "conditions")}
    evidence = []
    for edge in payload["evidence"]:
        ev, role = edge["evidence"], edge["relation"]
        require(role in ("supports", "qualifies", "refutes"), "unexpected evidence role")
        # page_sha256 hashes the *JSON revision*, not its text. read_originals
        # verifies the revision and unit; this slice checks every role, not just supports.
        unit = trace["units"][row["unit_id"]]
        require(ev["page_sha256"] == unit["page_sha256"] and ev["page_number"] == unit["page"],
                "candidate page revision mismatch")
        span = _passage(pages, ev["page_number"], ev["start_byte"], ev["end_byte"],
                        ev["excerpt_sha256"], ev["quote"])
        evidence.append(dict(span, relation=role))
    return dict(claim=atom["content"], qualifiers=atom["qualifiers"], measurement=measure,
                failed_checks=row["failed_checks"], failed_metrics=row["failed_metrics"], evidence=evidence)


def _item(item, reference, row, spans, pages, gaps):
    body = {k: v for k, v in item.items() if k not in ("human_review", "item_sha256")}
    require(item["item_sha256"] == row["item_sha256"] == digest(encoded(body)), "item digest mismatch")
    require(item["candidate_ids"] == row["candidate_ids"] and item["physical_page"] == row["page"]
            and item["classification"] == row["classification"], "workbook differs from trace")
    original = reason = None
    if item["errata"] is not None:
        require(item["errata"]["corrected_claim"] == item["effective_claim"], "erratum differs from claim")
        original, reason = item["claim"], item["errata"]["reason"]
    else:
        require(item["claim"] == item["effective_claim"], "claim changed without erratum")
    passages = []
    for span, source, pinned in zip(spans, reference["supports"], item["supports"], strict=True):
        number, start, end = span["page"], span["start_byte"], span["end_byte"]
        sha = span["quote_sha256"]
        require((number, start, end, sha) == (pinned["physical_page"], pinned["utf8_start"],
                                            pinned["utf8_end"], pinned["quote_sha256"])
                and digest(pages[number]) == pinned["page_text_sha256"], "workbook passage mismatch")
        passages.append(_passage(pages, number, start, end, sha, source["quote"]))
    return dict(id=item["id"], item_sha256=item["item_sha256"], page=item["physical_page"],
                classification=item["classification"], gap=item["id"] in gaps, covered=row["covered"],
                failed_checks=row["failed_checks"], claim=item["effective_claim"], original_claim=original,
                errata_reason=reason, conditions=item["conditions"], units=item["units"],
                exceptions=item["exceptions"], unknowns=item["unknowns"], passages=passages,
                candidate_ids=item["candidate_ids"])


def project(data, trace, trace_sha):
    """Preserve workbook and evidence order. Never embed blind labels or private note paths."""
    history, book = trace["historical_ai"], data.book
    workbook_sha = t02_sources.PINS["review-workbook.json"]
    require(data.status["workbook"]["sha256"] == workbook_sha, "unexpected workbook")
    binding = dict(workbook_id=book["workbook_id"], workbook_sha256=workbook_sha,
                   reference_sha256=book["reference_sha256"], errata_sha256=book["errata_sha256"],
                   trace_sha256=trace_sha, source_sha256=history["source_sha256"])
    spans = coverage(data, trace)
    refs = {atom["id"]: atom for atom in data.reference["atoms"]}
    items = [i for i in book["items"] if i["kind"] == "atom"]
    require(len(items) == len(spans) and {i["id"] for i in items} == spans.keys(), "reference mismatch")
    gaps = history["necessary_gaps"]
    require(len(gaps) == len(set(gaps)) and set(gaps) <= spans.keys(), "unknown gap")
    entries = []
    for item in items:
        rid = item["id"]
        entries.append(_item(item, refs[rid], trace["references"][rid], spans[rid], data.pages, gaps))
    payloads = {atom["id"]: atom["payload"] for atom in data.candidate["atoms"]}
    reverse = {cid: [] for cid in payloads}
    for item in entries:
        for cid in item["candidate_ids"]:
            reverse[cid].append(item["id"])
    candidates = {}
    require(payloads.keys() == trace["candidates"].keys(), "candidate mismatch")
    for cid, ids in reverse.items():
        row = trace["candidates"][cid]
        require(sorted(row["references"]) == sorted(ids), "candidate links are not reciprocal")
        if ids:
            candidates[cid] = _candidate(payloads[cid], row, trace, data.pages)
    return dict(binding=binding, pages={str(p): raw.decode() for p, raw in data.pages.items()},
                items=entries, candidates=candidates)
