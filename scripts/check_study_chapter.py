"""Independent, offline reconciliation of chapter files. Does not change a Vault."""
import argparse
import hashlib
import json
import re
from collections import Counter
from pathlib import Path

if __package__:
    from .check_study_markdown import scan
else:
    from check_study_markdown import scan

NOTES = ("主题笔记", "章节导读", "编排对账", "待核对", "来源索引")


def require(ok, reason):
    if not ok:
        raise ValueError(reason)


def unique(pairs):
    result = dict(pairs)
    require(len(pairs) == len(result), "duplicate JSON field")
    return result


def sha(raw):
    return hashlib.sha256(raw).hexdigest()


def read(path, limit):
    require(path.is_file() and not path.is_symlink(), "regular files required")
    with path.open("rb") as file:
        raw = file.read(limit + 1)
    require(len(raw) <= limit, "file too large")
    return raw


def span(row, raw):
    start, end = row["start_byte"], row["end_byte"]
    require(type(start) is type(end) is int and 0 <= start < end <= len(raw), "invalid span")
    return raw[start:end].decode("utf-8")


def audit(root, pin):
    raw = read(root / ".noetome-study.json", 64 << 20)
    idx = json.loads(raw.decode("utf-8"), object_pairs_hook=unique)
    report, data = idx["report"], idx["input"]
    require(report["schema_version"] == 2 and report["pin"] == pin, "wrong chapter")
    files = {name + ".md": read(root / (name + ".md"), 16 << 20) for name in NOTES}
    require(report["files"] == {k: sha(v) for k, v in files.items()}, "file digest mismatch")
    body = files["主题笔记.md"]
    text = body.decode("utf-8")
    require(not any(scan(text).values()), "provenance or control marker in reading text")
    guide = files["章节导读.md"].decode("utf-8")
    require("AI 学习草稿，待核对" in guide, "missing draft notice")
    heads = re.findall(r"^## (.+)$", text, re.M)
    links = re.findall(r"\[\[主题笔记#([^|\]]+)\|([^\]]+)\]\]", guide)
    require(heads and links == [(h, h) for h in heads], "unresolved chapter navigation")
    require(len(heads) == len(set(heads)) == report["topics"], "ambiguous headings")
    for h in heads:
        require(len(h) <= 24 and not re.search(r"[?？]|如何|为何|怎么|是否|为什么|[吗呢]$", h), "question heading")
    for target in re.findall(r"\[\[([^|#\]]+)", guide):
        require(target + ".md" in files, "unknown link target")
    order = data["order"]
    records, coverage = data["records"], idx["coverage"]
    require(len(order) == len(set(order)) == report["atoms"], "wrong input count")
    require(set(records) == set(order) == set(coverage), "input or output omitted")
    pages = {(p["source_id"], p["page_number"]): p for p in data["pages"]}
    require(len(pages) == len(data["pages"]) == len(data["selection"]["pages"])
            and set(pages) == {tuple(x) for x in data["selection"]["pages"]}, "wrong pages")
    withheld = {tuple(x) for x in idx["profile"]["review_only"]}
    mapped, used, locations = set(), set(), set()
    cross = 0
    paragraphs = []
    for n, p in enumerate(idx["paragraphs"]):
        line = span(p, body)
        paragraphs.append(line)
        require(p["path"] == "主题笔记.md" and sha(line.encode()) == p["sha256"], "line hash")
        require(p["heading"] == heads[p["topic"]], "heading mismatch")
        require(line in files["来源索引.md"].decode("utf-8"), "missing lookup excerpt")
        covered = bytearray(len(line.encode()))
        loc = set()
        for key in p["atom_ids"]:
            row = coverage[key]
            require(key not in mapped and row["paragraph"] == n, "ambiguous primary destination")
            require(span(row, body) == row["claim"]["phrase"], "claim text differs")
            require(row["claim"]["atom_id"] == key, "wrong input")
            a, b = row["start_byte"] - p["start_byte"], row["end_byte"] - p["start_byte"]
            require(0 <= a < b <= len(covered), "claim outside paragraph")
            covered[a:b] = b"\x01" * (b - a)
            d = records[key]["decision"]
            loc.add((d["source_id"], d["page_number"]))
            mapped.add(key)
        require(all(covered), "unmapped prose")
        cross += len(loc) > 1
    require(paragraphs == [s for s in text.splitlines() if s and not s.startswith("#")],
            "unindexed paragraph")
    counts = Counter()
    values, qualifiers = [0, 0], [0, 0]
    for key, row in coverage.items():
        dest = row["destination"]
        require(dest in {"body", "merged", "pending"}, "unknown destination")
        counts[dest] += 1
        held = dest == "pending"
        require(held == (key not in mapped), "wrong destination")
        if dest == "merged":
            rep = coverage[row["claim"]["merge_into"]]
            require(rep["destination"] == "body" and rep["paragraph"] == row["paragraph"]
                    and row["claim"]["phrase"] in rep["claim"]["phrase"], "invalid merge")
        item = records[key]
        d, atom = item["decision"], item["atom"]
        loc = d["source_id"], d["page_number"]
        locations.add(loc)
        require(d["atom_id"] == atom["atom_id"] == key and d["disposition"] == "accepted",
                "not an accepted input")
        require(d["run_id"] == data["selection"]["run_id"] and loc in pages, "foreign input")
        if loc in withheld:
            require(held and "content" not in atom, "excluded content copied")
        qualifiers[held] += atom.get("qualifier_count", len(atom.get("qualifiers", [])))
        values[held] += atom.get("known", (atom.get("measurement") or {}).get("value_status") == "known")
        if not held:
            require([q[0] for q in row["claim"]["conditions"]] == atom["qualifiers"], "lost condition")
            require(all(q[1] in row["claim"]["phrase"] for q in row["claim"]["conditions"]),
                    "condition not in sentence")
        for link in atom["evidence_links"]:
            eid = link["evidence_id"]
            used.add(eid)
            ev = data["evidence"][eid]
            require(ev["evidence_id"] == eid and ev["request_id"] == d["request_id"]
                    and ev["unit_id"] == d["unit_id"], "wrong evidence identity")
            for k in ("source_id", "source_sha256", "page_number", "page_sha256"):
                require(ev[k] == d[k] == pages[loc][k], "different source revision")
            require(held or link["relation"] != "refutes", "refutation in ordinary text")
            if loc in withheld:
                require(ev["quote"] is None, "excluded quote copied")
            else:
                quote = ev["quote"].encode("utf-8")
                require(sha(quote) == ev["excerpt_sha256"]
                        and len(quote) == ev["end_byte"] - ev["start_byte"], "quote mismatch")
    require(set(data["evidence"]) == used and len(used) == report["evidence"], "unowned evidence")
    require(set(pages) - locations == {tuple(x) for x in data["no_atoms"]}, "unreported page")
    result = dict(adopted=counts["body"], merged=counts["merged"], pending=counts["pending"],
                  unassigned=0, no_atoms=len(data["no_atoms"]), evidence=len(used),
                  cross_page_paragraphs=cross, qualifiers_body_pending=qualifiers,
                  known_body_pending=values)
    require(result == report["audit"], "audit disagrees")
    return dict(result, topics=len(heads), paragraphs=len(paragraphs), links=len(heads) + 3)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("vault", type=Path)
    parser.add_argument("pin")
    args = parser.parse_args()
    print(json.dumps(audit(args.vault, args.pin), ensure_ascii=False, sort_keys=True))
