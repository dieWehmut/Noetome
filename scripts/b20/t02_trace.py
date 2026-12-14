"""Cross-reference the pinned AI verdicts without promoting them to human decisions."""
from .extract_t01_fixtures import require


def _failures(row):
    review = row["review"]
    require(row["id"] == review["id"], "review identity differs from report row")
    checks = review["checks"]
    require(all(value in ("pass", "fail", "not_applicable") for value in checks.values()),
            "unexpected verdict in frozen review")
    return sorted(name for name, value in checks.items() if value == "fail")


def _links(ids, candidates):
    require(isinstance(ids, list) and len(ids) == len(set(ids)) and all(cid in candidates for cid in ids),
            "duplicate or unknown candidate link")
    return ids


def build_trace(report, workbook):
    """Join an already reproduced report to the workbook in both directions.

    A failed metric may reflect a linked reference check or another metric.
    Retain the three explanations separately, including unlinked candidates.
    """
    candidates, references = {}, {}
    for row in report["candidate_results"]:
        cid = row["id"]
        require(cid not in candidates, "duplicate candidate result")
        candidates[cid] = dict(references=[], inventory=[], failed_metrics=[],
                               failed_checks=_failures(row), inherited={})

    remaining = {(item["kind"], item["id"]): item for item in workbook["items"]}
    require(len(remaining) == len(workbook["items"]), "duplicate workbook identity")
    for table in ("expected_results", "inventory_results"):
        for row in report[table]:
            kind = "atom" if table == "expected_results" else row["kind"]
            require(table == "expected_results" or kind in ("visual", "formula", "unknown"),
                    "unexpected inventory kind")
            rid, review = row["id"], row["review"]
            item = remaining.pop((kind, rid), None)
            require(item is not None, "missing workbook item or duplicate result")
            failed = _failures(row)
            ids = _links(review["candidate_ids"], candidates)
            require(item["ai_checks"] == review["checks"] and item["candidate_ids"] == ids,
                    "review and workbook differ")
            if kind == "atom":
                require(type(row["covered"]) is bool, "invalid coverage flag")
                references[rid] = dict(classification=item["classification"], item_sha256=item["item_sha256"],
                                       candidate_ids=ids.copy(), covered=row["covered"], failed_checks=failed)
            name = kind + ":" + rid
            for cid in ids:
                linked = candidates[cid]
                if kind == "atom":
                    linked["references"].append(rid)
                else:
                    linked["inventory"].append(name)
                if failed:
                    linked["inherited"][name] = failed
    require(not remaining, "workbook item without a result")

    for name, metric in report["metrics"].items():
        if name not in ("recall", "critical_recall", "necessary_recall"):
            for cid in _links(metric["failed_ids"], candidates):
                candidates[cid]["failed_metrics"].append(name)
    for candidate in candidates.values():
        for field in ("references", "inventory", "failed_metrics"):
            candidate[field].sort()
    return {"references": references, "candidates": candidates}
