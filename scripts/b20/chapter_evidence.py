"""Rebuild UTF-8 locators independently of candidate support and risk decisions."""

import hashlib
import json


def _sha(text: str) -> str:
    return hashlib.sha256(text.encode("utf-8")).hexdigest()


def _need(ok: bool, message: str) -> None:
    if not ok:
        raise ValueError(message)


def _match(got: dict, want: dict, label: str, children=()) -> None:
    _need(type(got) is dict and got.keys() == want.keys() | set(children), f"{label} 字段不符")
    for key, value in want.items():
        if key not in got or type(got[key]) is not type(value) or got[key] != value:
            raise ValueError(f"{label}.{key} 不符")


def _verify(book: dict, key: str, data: dict) -> None:
    _need(isinstance(book, dict) and isinstance(data, dict), "book/data 必须为对象")
    _need(isinstance(key, str) and bool(key), "章代号无效")
    sources, candidates = book["sources"], book["candidates"]
    by_id = {}
    for source in sources:
        source_id = source["id"]
        _need(isinstance(source_id, str) and source_id not in by_id, "source id 无效或重复")
        by_id[source_id] = source

    got_sources = data["sources"]
    _need(len(got_sources) == len(sources), "sources 数量不符")
    for source, got in zip(sources, got_sources):
        raw = json.dumps(source["pages"], ensure_ascii=False, separators=(",", ":"))
        _match(got, {"run": key + "-" + source["id"]}, "source", ("scope", "pages"))
        _match(got["scope"], {"display_name": source["title"], "id": source["id"],
                              "source_sha256": _sha(raw), "example": key, "kind": "authored-1"}, "scope")
        pages = got["pages"]
        _need(len(pages) == len(source["pages"]), "pages 数量不符")
        for number, (paras, page) in enumerate(zip(source["pages"], pages), 1):
            text = "\n".join(paras)
            sha = _sha(text)
            _match(page, {"page": number, "text": text, "sha": sha,
                          "text_sha": sha, "warnings": []}, "page")

    counts, expected, rejected, seen = {}, [], [], set()
    for candidate in candidates:
        cid, sid = candidate["id"], candidate["source"]
        page_no, line_no = candidate["page"], candidate["line"]
        _need(isinstance(cid, str) and bool(cid) and cid not in seen, "candidate id 无效或重复")
        seen.add(cid)
        source = by_id[sid]
        _need(isinstance(page_no, int) and not isinstance(page_no, bool)
              and 1 <= page_no <= len(source["pages"]), "candidate page 越界")
        paras = source["pages"][page_no - 1]
        _need(isinstance(line_no, int) and not isinstance(line_no, bool)
              and 0 <= line_no <= len(paras), "candidate line 越界")
        slot = (sid, page_no)
        counts[slot] = counts.get(slot, 0) + 1
        if line_no:
            # A wrong statement can still point to a real paragraph.
            # Check the two strings independently before auditing the verdict.
            expected.append((candidate, paras, line_no, counts[slot]))
        else:
            rejected.append((candidate, page_no, counts[slot]))

    got_candidates = data["candidates"]
    _need(len(got_candidates) == len(expected), "candidates 数量不符")
    for (candidate, paras, line_no, ordinal), got in zip(expected, got_candidates):
        start = sum(len(p.encode("utf-8")) + 1 for p in paras[:line_no - 1])
        quote = paras[line_no - 1]
        conditions, exceptions = candidate["conditions"], candidate["exceptions"]
        _need(isinstance(conditions, list) and isinstance(exceptions, list)
              and isinstance(candidate["period"], str), "candidate 条件字段类型错误")
        quantity = candidate["quantity"]
        _need(quantity is None or (isinstance(quantity, dict)
              and set(quantity) == {"value", "unit"}
              and isinstance(quantity["value"], str)
              and isinstance(quantity["unit"], str)), "candidate quantity 无效")
        out = list(conditions) + list(exceptions)
        if candidate["period"]:
            out.append(candidate["period"])
        if quantity is not None and quantity["unit"] not in out:
            out.append(quantity["unit"])
        measure = None if quantity is None else {
            "value_status": "known", "value": quantity["value"],
            "unit": quantity["unit"], "conditions": list(conditions),
        }
        run = key + "-" + candidate["source"]
        unit = f"{run}-{candidate['page']}"
        _match(got, {"run": run, "unit": unit, "request": unit, "kind": "statement",
                     "page": candidate["page"],
                     "page_sha": _sha("\n".join(paras)), "atom": candidate["id"],
                     "concept": candidate["concept"], "name": candidate["name"],
                     "text": candidate["text"], "ordinal": ordinal,
                     "conditions": out, "measure": measure}, "candidate", ("evidence",))
        evidence = got["evidence"]
        _need(isinstance(evidence, list) and len(evidence) == 1, "evidence 无效")
        _match(evidence[0], {"id": candidate["id"], "start": start,
                             "end": start + len(quote.encode("utf-8")),
                             "quote": quote, "relation": "supports"}, "evidence")

    got_rejected = data["rejected"]
    _need(len(got_rejected) == len(rejected), "rejected 数量不符")
    ordered = sorted(got_rejected, key=lambda item: item["atom"]["id"])
    for (candidate, page_no, ordinal), got in zip(
            sorted(rejected, key=lambda item: item[0]["id"]), ordered):
        run = key + "-" + candidate["source"]
        unit = f"{run}-{page_no}"
        _match(got, {"run": run, "unit": unit, "request": unit, "page": page_no,
                     "ordinal": ordinal, "reason": "缺少原文定位", "atom": {
                         "id": candidate["id"], "text": candidate["text"],
                         "concept": candidate["name"]}}, "rejected")


def check_evidence(book: dict, key: str, data: dict) -> None:
    try:
        _verify(book, key, data)
    except ValueError:
        raise
    except (KeyError, TypeError, IndexError, AttributeError) as exc:
        raise ValueError(str(exc)) from exc
