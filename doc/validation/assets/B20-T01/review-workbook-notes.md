# B20-T01 审阅工作簿自检记录

**性质：生成后复核记录，不是人工审阅、科学验收或质量结论。工作簿 269 条仍全部待签。**

- 生成时间（UTC）：2026-12-12T04:02:13Z
- 复核时间（UTC）：2026-12-12T04:07:51Z
- 解释器：Python 3.10.12
- 工作簿：doc/validation/assets/B20-T01/review-workbook.json
- 说明：本文件包含核对命令、输出数字与未完成事项；不复制教材原文或模型原始响应。本文件自身不列入 SHA 表（避免自指）。

## 1. 产物与输入指纹

| 文件 | 字节 | SHA-256 | 说明 |
| --- | ---: | --- | --- |
| review-workbook.json | 734597 | 1072d24bc1483de668d3880bba755496cc30dbde5349e2bcd1a8b354adc89a2f | 机器可读工作簿（269 条） |
| review-workbook.md | 56161 | ae4c0c1a55f411f7f8da52e1863f6a3f9df80b4127a7e4c43054b175896c4ac1 | 人工审阅指南与逐条索引 |
| signoff-status.json | 18370 | 7a4f3301ce2570f9f0bb164c20e1b77f655a1fea53be071e6cbf380c94645eb3 | 待签状态表与签名口径 |

输入（生成时复算，复核时再次复算）：

| 输入 | SHA-256 |
| --- | --- |
| frozen-reference.json | d0dfef79ad6bcb164a103db7d424991723975ae7e5e326216787e2c355903442 |
| errata-v1.json | cb4dfdc1ed0aeb4476bdeafef531d47eeb3974cf3076b655d2b4fcda3fd18466 |
| candidate.json | 0252bdda69229add588f2279397f6e87a29a2a8a073d1794372454dbc48682b5 |
| evaluation-validated/report.json | 4eaeaeb09a759c2d66686653d778d09e8f959e08208d6e9d32e65c693ae25f2d |
| review-workbook.json | 1072d24bc1483de668d3880bba755496cc30dbde5349e2bcd1a8b354adc89a2f |
| review-workbook.md | ae4c0c1a55f411f7f8da52e1863f6a3f9df80b4127a7e4c43054b175896c4ac1 |
| signoff-status.json | 7a4f3301ce2570f9f0bb164c20e1b77f655a1fea53be071e6cbf380c94645eb3 |

## 2. 实际运行的核对命令

### 2.1 SHA-256

~~~bash
cd /home/lyinn/project/Noetome-mainline
sha256sum .artifacts/B19-T01/reference/frozen-reference.json .artifacts/B19-T01/reference-errata/errata-v1.json .artifacts/B19-T02/review/indexed-v6-chapter/candidate.json .artifacts/B19-T02/review/indexed-v6-chapter/evaluation-validated/report.json doc/validation/assets/B20-T01/review-workbook.json doc/validation/assets/B20-T01/review-workbook.md doc/validation/assets/B20-T01/signoff-status.json
~~~

~~~text
d0dfef79ad6bcb164a103db7d424991723975ae7e5e326216787e2c355903442  .artifacts/B19-T01/reference/frozen-reference.json
cb4dfdc1ed0aeb4476bdeafef531d47eeb3974cf3076b655d2b4fcda3fd18466  .artifacts/B19-T01/reference-errata/errata-v1.json
0252bdda69229add588f2279397f6e87a29a2a8a073d1794372454dbc48682b5  .artifacts/B19-T02/review/indexed-v6-chapter/candidate.json
4eaeaeb09a759c2d66686653d778d09e8f959e08208d6e9d32e65c693ae25f2d  .artifacts/B19-T02/review/indexed-v6-chapter/evaluation-validated/report.json
1072d24bc1483de668d3880bba755496cc30dbde5349e2bcd1a8b354adc89a2f  doc/validation/assets/B20-T01/review-workbook.json
ae4c0c1a55f411f7f8da52e1863f6a3f9df80b4127a7e4c43054b175896c4ac1  doc/validation/assets/B20-T01/review-workbook.md
7a4f3301ce2570f9f0bb164c20e1b77f655a1fea53be071e6cbf380c94645eb3  doc/validation/assets/B20-T01/signoff-status.json
~~~

### 2.2 结构、追溯、待签槽位、条目哈希、页锚点、文本安全、Markdown 与签署状态

以下脚本即本次实际执行的 checks（exec 后调用 run_checks）；输出紧随其后。

~~~bash
cd /home/lyinn/project/Noetome-mainline
python3 - <<'PY'
import json, hashlib, os, re
from datetime import datetime

ROOT = "/home/lyinn/project/Noetome-mainline"
OUT = ROOT + "/doc/validation/assets/B20-T01"
REFDIR = ROOT + "/.artifacts/B19-T01/reference"
REF_P = ROOT + "/.artifacts/B19-T01/reference/frozen-reference.json"
ERR_P = ROOT + "/.artifacts/B19-T01/reference-errata/errata-v1.json"
REP_P = ROOT + "/.artifacts/B19-T02/review/indexed-v6-chapter/evaluation-validated/report.json"
CAND_P = ROOT + "/.artifacts/B19-T02/review/indexed-v6-chapter/candidate.json"
WB_P = OUT + "/review-workbook.json"
MD_P = OUT + "/review-workbook.md"
SO_P = OUT + "/signoff-status.json"
FORBIDDEN = "\u5df2\u901a\u8fc7"

TAG_ORDER = [
    "recall_missed", "necessary_gap",
    "inventory_missing", "inventory_unresolved", "required_inventory_unresolved",
    "incorrect", "unsupported", "not_localized", "note_missing",
]

def sha_bytes(b):
    return hashlib.sha256(b).hexdigest()

def sha_file(p):
    return sha_bytes(open(p, "rb").read())

def canon(o):
    return json.dumps(o, ensure_ascii=False, sort_keys=True, separators=(",", ":"))

def walk_strings(o):
    if isinstance(o, str):
        yield o
    elif isinstance(o, dict):
        for k, v in o.items():
            yield k
            for s in walk_strings(v):
                yield s
    elif isinstance(o, list):
        for v in o:
            for s in walk_strings(v):
                yield s

def count_quote_keys(o):
    n = 0
    if isinstance(o, dict):
        for k, v in o.items():
            if k == "quote":
                n += 1
            n += count_quote_keys(v)
    elif isinstance(o, list):
        for v in o:
            n += count_quote_keys(v)
    return n

def run_checks():
    wb = json.load(open(WB_P, encoding="utf-8"))
    ref = json.load(open(REF_P, encoding="utf-8"))
    err = json.load(open(ERR_P, encoding="utf-8"))
    rep = json.load(open(REP_P, encoding="utf-8"))
    cand = json.load(open(CAND_P, encoding="utf-8"))
    items = wb["items"]

    out = {"issues": []}
    out["run_at_utc"] = datetime.utcnow().isoformat(timespec="seconds") + "Z"
    out["files"] = {}
    for label, p in (("reference", REF_P), ("errata", ERR_P), ("report", REP_P), ("candidate", CAND_P), ("workbook", WB_P), ("workbook_md", MD_P), ("signoff_status", SO_P)):
        b = open(p, "rb").read()
        out["files"][label] = {"bytes": len(b), "sha256": sha_bytes(b)}

    generated_ok = True
    try:
        datetime.fromisoformat(wb["generated_at_utc"].replace("Z", "+00:00"))
    except Exception:
        generated_ok = False
    header_ok = (
        wb.get("schema_version") == 1
        and wb.get("annotator") == "ai"
        and wb.get("human_review") == "pending"
        and wb.get("reference_id") == ref["reference_id"]
        and wb.get("reference_sha256") == sha_file(REF_P)
        and wb.get("errata_sha256") == sha_file(ERR_P)
        and generated_ok
    )
    out["workbook_header"] = {
        "schema_version": wb.get("schema_version"),
        "reference_id": wb.get("reference_id"),
        "reference_sha256": wb.get("reference_sha256"),
        "errata_sha256": wb.get("errata_sha256"),
        "annotator": wb.get("annotator"),
        "human_review": wb.get("human_review"),
        "generated_at_utc": wb.get("generated_at_utc"),
    }
    out["version_binding"] = {
        "header_ok": header_ok,
        "reference_sha256_ok": wb.get("reference_sha256") == sha_file(REF_P) == err["base_reference_sha256"],
        "errata_sha256_ok": wb.get("errata_sha256") == sha_file(ERR_P),
        "report_fingerprint_ok": rep["input_fingerprints"]["reference_sha256"] == sha_file(REF_P)
            and rep["input_fingerprints"]["errata_sha256"] == sha_file(ERR_P)
            and rep["input_fingerprints"]["candidate_sha256"] == sha_file(CAND_P),
        "generated_at_parses": generated_ok,
    }

    kinds = ["atom", "visual", "formula", "unknown"]
    by_kind = {k: [x for x in items if x["kind"] == k] for k in kinds}
    out["counts"] = {k: len(v) for k, v in by_kind.items()}
    out["counts"]["total_items"] = len(items)
    out["counts"]["critical_atoms"] = sum(1 for x in by_kind["atom"] if x["classification"] == "critical")
    out["counts"]["necessary_atoms"] = sum(1 for x in by_kind["atom"] if x["classification"] == "necessary")
    out["counts"]["required_visuals"] = sum(1 for x in by_kind["visual"] if x["classification"] == "required")
    out["counts"]["required_formulas"] = sum(1 for x in by_kind["formula"] if x["classification"] == "required")
    counts_match_header = (
        wb["counts"].get("atoms") == 173
        and wb["counts"].get("critical_atoms") == 146
        and wb["counts"].get("necessary_atoms") == 27
        and wb["counts"].get("visuals") == 40
        and wb["counts"].get("required_visuals") == 39
        and wb["counts"].get("formulas") == 36
        and wb["counts"].get("required_formulas") == 36
        and wb["counts"].get("unknowns") == 20
        and wb["counts"].get("total_items") == 269
        and wb["counts"].get("ai_status_pending") == 269
        and wb["counts"].get("human_review_pending") == 269
        and wb["counts"].get("signed") == 0
    )
    frozen_counts_ok = (
        ref["counts"]["atoms"] == 173
        and ref["counts"]["critical_atoms"] == 146
        and ref["counts"]["necessary_atoms"] == 27
        and ref["counts"]["visual_inventory_items"] == 40
        and ref["counts"]["required_visual_inventory_items"] == 39
        and ref["counts"]["formula_groups"] == 36
        and ref["counts"]["unknown_items"] == 20
        and wb["frozen_reference_counts"] == ref["counts"]
    )
    out["counts_check"] = {
        "counts_ok": out["counts"] == {"atom": 173, "visual": 40, "formula": 36, "unknown": 20, "total_items": 269, "critical_atoms": 146, "necessary_atoms": 27, "required_visuals": 39, "required_formulas": 36},
        "header_counts_ok": counts_match_header,
        "frozen_counts_ok": frozen_counts_ok,
    }

    ids = [x["id"] for x in items]
    refs = [x["workbook_ref"] for x in items]
    def seq(prefix, n, width):
        return [prefix + str(i).zfill(width) for i in range(1, n + 1)]
    seq_ok = {
        "atom": [x["workbook_ref"] for x in by_kind["atom"]] == seq("A", 173, 3),
        "visual": [x["workbook_ref"] for x in by_kind["visual"]] == seq("V", 40, 2),
        "formula": [x["workbook_ref"] for x in by_kind["formula"]] == seq("F", 36, 2),
        "unknown": [x["workbook_ref"] for x in by_kind["unknown"]] == seq("U", 20, 2),
    }
    frozen_sets = {
        "atom": {a["id"] for a in ref["atoms"]},
        "visual": {v["id"] for v in ref["visuals"]},
        "formula": {f["id"] for f in ref["formulas"]},
        "unknown": {u["id"] for u in ref["unknowns"]},
    }
    missing_vs_frozen = {}
    extra_vs_frozen = {}
    for k in kinds:
        got = {x["id"] for x in by_kind[k]}
        missing_vs_frozen[k] = sorted(frozen_sets[k] - got)
        extra_vs_frozen[k] = sorted(got - frozen_sets[k])
    out["id_sets"] = {
        "unique_ids": len(set(ids)) == len(ids) == 269,
        "unique_workbook_refs": len(set(refs)) == len(refs) == 269,
        "sequences_ok": seq_ok,
        "missing_vs_frozen": missing_vs_frozen,
        "extra_vs_frozen": extra_vs_frozen,
    }

    expected = {x["id"]: x for x in rep["expected_results"]}
    inv_map = {}
    for x in rep["inventory_results"]:
        inv_map[(x["kind"], x["id"])] = x
    report_expected_missing = sorted(set(expected) - {x["id"] for x in by_kind["atom"]})
    report_inventory_missing = []
    for k in ("visual", "formula", "unknown"):
        want = {x["id"] for x in rep["inventory_results"] if x["kind"] == k}
        got = {x["id"] for x in by_kind[k]}
        report_inventory_missing.extend(sorted(want - got))
    mapping_mismatch = []
    for x in items:
        if x["kind"] == "atom":
            want = expected[x["id"]]["review"]["candidate_ids"]
        else:
            want = inv_map[(x["kind"], x["id"])]["review"]["candidate_ids"]
        if want != x["candidate_ids"]:
            mapping_mismatch.append(x["id"])
    out["report_traceability"] = {
        "expected_results": len(expected),
        "inventory_results": len(rep["inventory_results"]),
        "expected_ids_missing": report_expected_missing,
        "inventory_ids_missing": report_inventory_missing,
        "candidate_id_mapping_mismatch": mapping_mismatch,
    }

    cand_ids = {a["id"] for a in cand["atoms"]}
    report_cids = {x["id"] for x in rep["candidate_results"]}
    used_cids = sorted({cid for x in items for cid in x["candidate_ids"]})
    missing_cids = [cid for cid in used_cids if cid not in cand_ids]
    missing_report_cids = [cid for cid in used_cids if cid not in report_cids]
    flags_bad = []
    for x in items:
        flags = {"mapped": len(x["candidate_ids"]), "correct": 0, "supported": 0, "localized": 0, "note_present": 0}
        for cid in x["candidate_ids"]:
            c = {y["id"]: y for y in rep["candidate_results"]}[cid]
            for k in ("correct", "supported", "localized", "note_present"):
                if c[k]:
                    flags[k] += 1
        if flags != x["candidate_flags"]:
            flags_bad.append(x["id"])
    out["candidate_traceability"] = {
        "candidate_atoms": len(cand_ids),
        "referenced_unique": len(used_cids),
        "missing": missing_cids,
        "missing_in_report_candidate_results": missing_report_cids,
        "candidate_flags_mismatch": flags_bad,
    }

    recall_failed = set(rep["metrics"]["recall"]["failed_ids"])
    necessary_gaps = {g["id"] for g in rep["necessary_gaps"]}
    inv_failed = {k: set(rep["inventory"][k]["failed_ids"]) for k in ("visual", "formula", "unknown")}
    cand_results = {x["id"]: x for x in rep["candidate_results"]}
    tag_issues = []
    evidence_issues = []
    for x in items:
        expected_tags = set()
        if x["kind"] == "atom":
            if x["id"] in recall_failed:
                expected_tags.add("recall_missed")
            if x["id"] in necessary_gaps:
                expected_tags.add("necessary_gap")
        else:
            disp = inv_map[(x["kind"], x["id"])]["review"]["disposition"]
            failed = x["id"] in inv_failed[x["kind"]]
            required = True if x["kind"] == "unknown" else (x["classification"] == "required")
            if disp == "missing":
                expected_tags.add("inventory_missing")
            if failed:
                expected_tags.add("inventory_unresolved")
            if required and failed:
                expected_tags.add("required_inventory_unresolved")
        for cid in x["candidate_ids"]:
            c = cand_results[cid]
            if not c["correct"]:
                expected_tags.add("incorrect")
            if not c["supported"]:
                expected_tags.add("unsupported")
            if not c["localized"]:
                expected_tags.add("not_localized")
            if not c["note_present"]:
                expected_tags.add("note_missing")
        if set(x["defect_tags"]) != expected_tags:
            tag_issues.append({"id": x["id"], "got": x["defect_tags"], "want": sorted(expected_tags)})
        if x["defect_tags"] != [t for t in TAG_ORDER if t in expected_tags]:
            tag_issues.append({"id": x["id"], "issue": "tag_order"})
        for ev in x["defect_evidence"]:
            if ev["tag"] not in x["defect_tags"]:
                evidence_issues.append({"id": x["id"], "tag": ev["tag"]})
    tag_counts = {t: sum(1 for x in items if t in x["defect_tags"]) for t in TAG_ORDER}
    out["defect_tags"] = {
        "tag_issues": tag_issues,
        "evidence_issues": evidence_issues,
        "counts_match_header": tag_counts == wb["defect_tag_counts"],
        "counts": tag_counts,
    }

    required = ["id", "kind", "physical_page", "reference_summary", "classification", "ai_status", "candidate_ids", "defect_tags", "human_review"]
    kind_required = {
        "atom": ["claim", "effective_claim", "conditions", "units", "exceptions", "supports"],
        "visual": ["semantics", "conditions", "unknowns", "supports"],
        "formula": ["normalized_expression", "units", "conditions", "supports"],
        "unknown": ["pages", "issue", "status", "resolution"],
    }
    missing_fields = []
    for x in items:
        for f in required + kind_required[x["kind"]]:
            if f not in x:
                missing_fields.append([x.get("workbook_ref"), f])
    hr_keys = {"status", "reviewer", "decided_at", "decision", "reason", "signature_slot"}
    hr_bad = []
    for x in items:
        hr = x["human_review"]
        if set(hr) != hr_keys or hr["status"] != "pending" or hr["reviewer"] != "" or hr["decided_at"] is not None or hr["decision"] is not None or hr["reason"] != "" or hr["signature_slot"] != "":
            hr_bad.append(x["id"])
    out["required_fields"] = {
        "items_checked": len(items),
        "missing_fields": missing_fields,
        "human_review_bad": hr_bad,
        "pending": sum(1 for x in items if x["human_review"]["status"] == "pending"),
        "signed": sum(1 for x in items if x["human_review"]["status"] == "signed"),
        "reviewer_empty": sum(1 for x in items if x["human_review"]["reviewer"] == ""),
        "decision_null": sum(1 for x in items if x["human_review"]["decision"] is None),
    }

    hash_mismatch = []
    for x in items:
        copy = {k: v for k, v in x.items() if k not in ("human_review", "item_sha256")}
        h = sha_bytes(canon(copy).encode("utf-8"))
        if h != x.get("item_sha256"):
            hash_mismatch.append(x["id"])
    out["item_hashes"] = {"checked": len(items), "mismatch": hash_mismatch}

    anchor = {"supports": 0, "page_sha_ok": 0, "page_text_sha_ok": 0, "quote_sha_ok": 0, "page_number_in_scope": 0, "cross_page_supports": [], "missing_files": [], "mismatch": []}
    for x in items:
        for s in x["supports"]:
            anchor["supports"] += 1
            pj = os.path.join(REFDIR, s["page_json_file"])
            pt = os.path.join(REFDIR, s["page_text_file"])
            if not os.path.exists(pj) or not os.path.exists(pt):
                anchor["missing_files"].append([x["id"], s["page_json_file"], s["page_text_file"]])
                continue
            jb = open(pj, "rb").read()
            tb = open(pt, "rb").read()
            ok_page = sha_bytes(jb) == s["page_sha256"]
            ok_text = sha_bytes(tb) == s["page_text_sha256"]
            ok_quote = sha_bytes(tb[s["utf8_start"]:s["utf8_end"]]) == s["quote_sha256"]
            in_scope = 34 <= int(s["physical_page"]) <= 56
            if int(s["physical_page"]) != int(x["physical_page"]):
                anchor["cross_page_supports"].append([x["id"], s["physical_page"], x["physical_page"]])
            anchor["page_sha_ok"] += 1 if ok_page else 0
            anchor["page_text_sha_ok"] += 1 if ok_text else 0
            anchor["quote_sha_ok"] += 1 if ok_quote else 0
            anchor["page_number_in_scope"] += 1 if in_scope else 0
            if not (ok_page and ok_text and ok_quote and in_scope):
                anchor["mismatch"].append([x["id"], s["page_json_file"]])
    out["anchors"] = anchor

    errata_items = [x for x in items if x.get("errata")]
    errata_ok = len(errata_items) == 1 and errata_items[0]["id"] == "A162"
    if errata_ok:
        e = err["entries"][0]
        errata_ok = (
            errata_items[0]["effective_claim"] == e["corrected_claim"]
            and errata_items[0]["claim"] == e["original_claim"]
            and errata_items[0]["errata"]["corrected_claim"] == e["corrected_claim"]
            and errata_items[0]["errata"]["support_quote_sha256"] == e["support"]["quote_sha256"]
        )
    out["errata"] = {"items_with_errata": len(errata_items), "ok": errata_ok}

    strings = list(walk_strings(wb))
    long_strings = [s for s in strings if len(s) >= 100]
    quote_bodies = []
    for coll in ("atoms", "visuals", "formulas"):
        for item in ref[coll]:
            for s in item["supports"]:
                quote_bodies.append(s["quote"])
    embedded = [s for s in long_strings if any(s in q for q in quote_bodies)]
    out["text_safety"] = {
        "max_string_length": max(len(s) for s in strings),
        "strings_over_200": sum(1 for s in strings if len(s) > 200),
        "quote_keys": count_quote_keys(wb),
        "long_strings_embedded_in_source_quotes": len(embedded),
        "newline_strings": sum(1 for s in strings if "\n" in s),
    }

    md = open(MD_P, encoding="utf-8").read()
    md_rows = {
        "atom": len(re.findall(r"^\| A\d{3} \|", md, flags=re.M)),
        "visual": len(re.findall(r"^\| V\d{2} \|", md, flags=re.M)),
        "formula": len(re.findall(r"^\| F\d{2} \|", md, flags=re.M)),
        "unknown": len(re.findall(r"^\| U\d{2} \|", md, flags=re.M)),
    }
    out["markdown"] = {
        "rows": md_rows,
        "rows_ok": md_rows == {"atom": 173, "visual": 40, "formula": 36, "unknown": 20},
        "contains_269": "269" in md,
        "contains_pending_wording": "待签" in md,
        "contains_forbidden_phrase": FORBIDDEN in md,
        "contains_sha": wb["reference_sha256"] in md,
    }

    so = json.load(open(SO_P, encoding="utf-8"))
    so_counts = so["counts"]
    so_pending_refs = so["pending_item_refs"]
    so_pending_ids = so["pending_frozen_ids"]
    out["signoff"] = {
        "status": so["status"],
        "total_items": so_counts["total_items"],
        "pending_items": so_counts["pending_items"],
        "signed_items": so_counts["signed_items"],
        "signed_refs_empty": so["signed_item_refs"] == [],
        "signed_ids_empty": so["signed_frozen_ids"] == [],
        "by_kind_totals": {k: so_counts["by_kind"][k]["total"] for k in kinds},
        "by_kind_pending": {k: so_counts["by_kind"][k]["pending"] for k in kinds},
        "by_decision": so_counts["by_decision"],
        "by_defect_tag_match": so_counts["by_defect_tag"] == tag_counts,
        "workbook_sha_match": so["workbook"]["sha256"] == out["files"]["workbook"]["sha256"],
        "guide_sha_match": so["guide"]["sha256"] == out["files"]["workbook_md"]["sha256"],
        "pending_refs_match": len(so_pending_refs) == 269 and set(so_pending_refs) == {x["workbook_ref"] for x in items},
        "pending_ids_match": len(so_pending_ids) == 269 and set(so_pending_ids) == {x["id"] for x in items},
        "nonexistent_ids": [],
    }
    known = {x["workbook_ref"] for x in items} | {x["id"] for x in items}
    out["signoff"]["nonexistent_ids"] = sorted(set(so_pending_refs + so_pending_ids + so["signed_item_refs"] + so["signed_frozen_ids"]) - known)

    if not header_ok:
        out["issues"].append("workbook header/version binding")
    if not out["counts_check"]["counts_ok"] or not counts_match_header or not frozen_counts_ok:
        out["issues"].append("counts")
    if not all(seq_ok.values()):
        out["issues"].append("workbook_ref sequence")
    if not out["id_sets"]["unique_ids"] or not out["id_sets"]["unique_workbook_refs"]:
        out["issues"].append("duplicate ids/refs")
    if any(missing_vs_frozen.values()) or any(extra_vs_frozen.values()):
        out["issues"].append("frozen reference id set")
    if report_expected_missing or report_inventory_missing or mapping_mismatch:
        out["issues"].append("report mapping")
    if missing_cids or missing_report_cids or flags_bad:
        out["issues"].append("candidate traceability/flags")
    if tag_issues or evidence_issues or tag_counts != wb["defect_tag_counts"]:
        out["issues"].append("defect tags")
    if missing_fields or hr_bad:
        out["issues"].append("required fields/human review")
    if hash_mismatch:
        out["issues"].append("item hashes")
    if anchor["missing_files"] or anchor["mismatch"] or anchor["supports"] != 252 or anchor["page_number_in_scope"] != 252:
        out["issues"].append("page anchors")
    if not errata_ok:
        out["issues"].append("errata")
    if out["text_safety"]["quote_keys"] or out["text_safety"]["strings_over_200"] or out["text_safety"]["long_strings_embedded_in_source_quotes"]:
        out["issues"].append("text safety")
    if not out["markdown"]["rows_ok"] or out["markdown"]["contains_forbidden_phrase"] or not out["markdown"]["contains_269"]:
        out["issues"].append("markdown")
    if (so_counts["total_items"] != 269 or so_counts["pending_items"] != 269 or so_counts["signed_items"] != 0
            or not out["signoff"]["signed_refs_empty"] or not out["signoff"]["by_defect_tag_match"]
            or not out["signoff"]["workbook_sha_match"] or not out["signoff"]["guide_sha_match"]
            or not out["signoff"]["pending_refs_match"] or not out["signoff"]["pending_ids_match"]
            or out["signoff"]["nonexistent_ids"]):
        out["issues"].append("signoff status")

    return out
print(json.dumps(run_checks(), ensure_ascii=False, indent=2))
PY
~~~

~~~text
{
  "issues": [],
  "run_at_utc": "2026-12-12T04:07:51Z",
  "files": {
    "reference": {
      "bytes": 660885,
      "sha256": "d0dfef79ad6bcb164a103db7d424991723975ae7e5e326216787e2c355903442"
    },
    "errata": {
      "bytes": 1512,
      "sha256": "cb4dfdc1ed0aeb4476bdeafef531d47eeb3974cf3076b655d2b4fcda3fd18466"
    },
    "report": {
      "bytes": 3594206,
      "sha256": "4eaeaeb09a759c2d66686653d778d09e8f959e08208d6e9d32e65c693ae25f2d"
    },
    "candidate": {
      "bytes": 1300971,
      "sha256": "0252bdda69229add588f2279397f6e87a29a2a8a073d1794372454dbc48682b5"
    },
    "workbook": {
      "bytes": 734597,
      "sha256": "1072d24bc1483de668d3880bba755496cc30dbde5349e2bcd1a8b354adc89a2f"
    },
    "workbook_md": {
      "bytes": 56161,
      "sha256": "ae4c0c1a55f411f7f8da52e1863f6a3f9df80b4127a7e4c43054b175896c4ac1"
    },
    "signoff_status": {
      "bytes": 18370,
      "sha256": "7a4f3301ce2570f9f0bb164c20e1b77f655a1fea53be071e6cbf380c94645eb3"
    }
  },
  "workbook_header": {
    "schema_version": 1,
    "reference_id": "B19-T01-berg-chapter1-ai-independent-v1",
    "reference_sha256": "d0dfef79ad6bcb164a103db7d424991723975ae7e5e326216787e2c355903442",
    "errata_sha256": "cb4dfdc1ed0aeb4476bdeafef531d47eeb3974cf3076b655d2b4fcda3fd18466",
    "annotator": "ai",
    "human_review": "pending",
    "generated_at_utc": "2026-12-12T04:02:13Z"
  },
  "version_binding": {
    "header_ok": true,
    "reference_sha256_ok": true,
    "errata_sha256_ok": true,
    "report_fingerprint_ok": true,
    "generated_at_parses": true
  },
  "counts": {
    "atom": 173,
    "visual": 40,
    "formula": 36,
    "unknown": 20,
    "total_items": 269,
    "critical_atoms": 146,
    "necessary_atoms": 27,
    "required_visuals": 39,
    "required_formulas": 36
  },
  "counts_check": {
    "counts_ok": true,
    "header_counts_ok": true,
    "frozen_counts_ok": true
  },
  "id_sets": {
    "unique_ids": true,
    "unique_workbook_refs": true,
    "sequences_ok": {
      "atom": true,
      "visual": true,
      "formula": true,
      "unknown": true
    },
    "missing_vs_frozen": {
      "atom": [],
      "visual": [],
      "formula": [],
      "unknown": []
    },
    "extra_vs_frozen": {
      "atom": [],
      "visual": [],
      "formula": [],
      "unknown": []
    }
  },
  "report_traceability": {
    "expected_results": 173,
    "inventory_results": 96,
    "expected_ids_missing": [],
    "inventory_ids_missing": [],
    "candidate_id_mapping_mismatch": []
  },
  "candidate_traceability": {
    "candidate_atoms": 413,
    "referenced_unique": 254,
    "missing": [],
    "missing_in_report_candidate_results": [],
    "candidate_flags_mismatch": []
  },
  "defect_tags": {
    "tag_issues": [],
    "evidence_issues": [],
    "counts_match_header": true,
    "counts": {
      "recall_missed": 85,
      "necessary_gap": 14,
      "inventory_missing": 70,
      "inventory_unresolved": 80,
      "required_inventory_unresolved": 79,
      "incorrect": 94,
      "unsupported": 94,
      "not_localized": 3,
      "note_missing": 5
    }
  },
  "required_fields": {
    "items_checked": 269,
    "missing_fields": [],
    "human_review_bad": [],
    "pending": 269,
    "signed": 0,
    "reviewer_empty": 269,
    "decision_null": 269
  },
  "item_hashes": {
    "checked": 269,
    "mismatch": []
  },
  "anchors": {
    "supports": 252,
    "page_sha_ok": 252,
    "page_text_sha_ok": 252,
    "quote_sha_ok": 252,
    "page_number_in_scope": 252,
    "cross_page_supports": [
      [
        "A128",
        51,
        50
      ],
      [
        "A136",
        52,
        51
      ],
      [
        "A160",
        54,
        55
      ]
    ],
    "missing_files": [],
    "mismatch": []
  },
  "errata": {
    "items_with_errata": 1,
    "ok": true
  },
  "text_safety": {
    "max_string_length": 146,
    "strings_over_200": 0,
    "quote_keys": 0,
    "long_strings_embedded_in_source_quotes": 0,
    "newline_strings": 0
  },
  "markdown": {
    "rows": {
      "atom": 173,
      "visual": 40,
      "formula": 36,
      "unknown": 20
    },
    "rows_ok": true,
    "contains_269": true,
    "contains_pending_wording": true,
    "contains_forbidden_phrase": false,
    "contains_sha": true
  },
  "signoff": {
    "status": "pending_human_signatures",
    "total_items": 269,
    "pending_items": 269,
    "signed_items": 0,
    "signed_refs_empty": true,
    "signed_ids_empty": true,
    "by_kind_totals": {
      "atom": 173,
      "visual": 40,
      "formula": 36,
      "unknown": 20
    },
    "by_kind_pending": {
      "atom": 173,
      "visual": 40,
      "formula": 36,
      "unknown": 20
    },
    "by_decision": {
      "accept": 0,
      "accept_with_changes": 0,
      "reject": 0,
      "undecided": 269
    },
    "by_defect_tag_match": true,
    "workbook_sha_match": true,
    "guide_sha_match": true,
    "pending_refs_match": true,
    "pending_ids_match": true,
    "nonexistent_ids": []
  }
}
~~~

## 3. 核对结果摘要

- 条目：173 atom / 40 visual / 36 formula / 20 unknown = 269。
- 唯一性：269 个冻结 ID、269 个 workbook_ref 均唯一；四类编号序列连续。
- 冻结参考追溯：四类 missing 与 extra 均为 0。
- 复评报告追溯：173 条 expected_results 与 96 条 inventory_results 全部落到工作簿；候选映射逐条一致。
- 候选追溯：工作簿引用 254 个不同候选 ID，全部存在于 candidate.json 与 report.candidate_results；0 缺失。
- 待签槽位：pending=269、signed=0、reviewer 空=269、decision=null=269。
- 条目哈希：269/269 复算一致。
- 页锚点：252/252 条 supports 的 page_sha256、page_text_sha256、quote_sha256、physical_page 全部复算一致；其中 3 条为跨页支持（A128、A136、A160），页号仍在 34–56 内。
- 文本安全：最长字符串 146 字符；quote 键 0 个；超过 200 字符的字符串 0 个；嵌入冻结引文的字符串 0 个。
- Markdown：atom/visual/formula/unknown 行数 = 173/40/36/20；包含 269 与“待签”说明；未出现禁止的通过措辞。
- 签署状态表：total=269、pending=269、signed=0；workbook SHA 与 guide SHA 均与文件一致；pending 列表覆盖全部 269 条。
- 自检问题列表：空。

## 4. 结论与边界

- 本次复核确认：产物内部计数、ID 唯一性、冻结参考/候选/报告追溯、条目哈希、252 条页锚点、待签槽位与 Markdown 索引一致；未发现内部不一致。
- 这不是人工审阅结论：269 条 human_review 仍为 pending，reviewer 为空，decision 为 null。
- 这不是科学质量结论：参考与复评均为 AI 口径；report 的 metric_gate_passed=false、gate_passed=false、scientific_pass_claim=false、human_gold_claim=false、formal_200_atom_benchmark_claim=false。
- 这不是全产品验收：未覆盖整书编译、生产 Vault、OCR 全书、全版本 Obsidian、性能/24h/跨平台。

## 5. 仍未完成（必须由具名人工处理）

- 按 atom 173、visual 40、formula 36、unknown 20 逐条审阅并填写 human_review；当前已签 0。
- 对 accept_with_changes / reject 写明具体原因，并列未闭合项；未签前不得声称章节质量合格。
- 保存签名证据并更新 signoff-status.json 的 pending/signed 计数、decision 分类和 current_workbook_sha256。
- 若要修正参考主张，走新勘误版本并重新生成工作簿；旧签名按 signoff-invalidations 失效。

