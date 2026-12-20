"""Independent acceptance of the offline examples. Never opens a work DB."""

import argparse
import hashlib
import json
import re
import stat
import sys
from pathlib import Path

if __package__:
    from .chapter_attempts import check_attempts
    from .chapter_evidence import check_evidence
    from .chapter_links import inspect_links
    from .chapter_notes import check_notes
else:
    from chapter_attempts import check_attempts
    from chapter_evidence import check_evidence
    from chapter_links import inspect_links
    from chapter_notes import check_notes

FIXTURES = Path(__file__).resolve().parents[2] / "fixtures" / "study-chapters-v1"
PINS = {
    "atlas": ("5d6229ff9dba468b9c39207275271aba43a9e5e0c9d015969ade554eeb956c31",
              "fe4fc6d65665f40378272120e5c4afa6dff2cc9c6524e8e137b602767cb519fc"),
    "echo": ("a0faf088a5454bcfeaad334f245f08d4ae1f62a18b1c17905f414d90abd19e0f",
             "4cb2d98d03c9723f43bb61987cc600825f241625c0a4202e103b2153d241460f"),
    "context": ("c9f155c529659a31274a487589297bcc04e17765b3f49947de9012bcbb5c1b19",
                "4047220a59d3a3c7c489559e7afae4b41136c86fa641470eeb04b82712d83576"),
}


def require(ok, reason):
    if not ok:
        raise ValueError(reason)


def check(actual, expected, label):
    def encode(obj):
        return json.dumps(obj, ensure_ascii=False, sort_keys=True, allow_nan=False)
    require(encode(actual) == encode(expected), label)


def read(path, sha=None):
    info = path.lstat()
    require(stat.S_ISREG(info.st_mode) and info.st_nlink == 1
            and not getattr(info, "st_file_attributes", 0) & stat.FILE_ATTRIBUTE_REPARSE_POINT
            and info.st_size <= 1 << 20, "文件类型、链接或大小不符")
    with path.open("rb") as stream:
        data = stream.read((1 << 20) + 1)
    require(len(data) == info.st_size, "读取时文件变化")
    if sha is not None:
        require(hashlib.sha256(data).hexdigest() == sha, f"{path.name} 摘要不符")
    return data.decode("utf-8")


def unique(pairs):
    obj = dict(pairs)
    require(len(obj) == len(pairs), "JSON 字段重复")
    return obj


def load_example(key):
    require(key in PINS, "未知样例")
    return tuple(json.loads(read(FIXTURES / (key + suffix), pin), object_pairs_hook=unique)
                 for suffix, pin in zip((".json", ".expected.json"), PINS[key]))


def check_counts(key, book, m):
    require(set(m["input"]) == {"sources", "candidates", "rejected", "units", "attempts"}, "输入字段")
    runs = []
    for s in book["sources"]:
        rows = [c for c in book["candidates"] if c["source"] == s["id"]]
        stored = sum(c["line"] > 0 for c in rows)
        good = len({c["page"] for c in rows})
        failed = sum(f["source"] == s["id"] for f in book["failures"])
        runs.append(dict(run=f"{key}-{s['id']}", pages=len(s["pages"]), units=good+failed,
                         confirmed=good, failed=failed, attempts=good+failed,
                         missing_receipts=good+failed, unparsed=failed, parsed_candidates=len(rows),
                         stored=stored, not_stored=len(rows)-stored, evidence=stored))
    status = m["status"]
    require(set(status) == {"claims", "concepts", "example", "forecast", "head", "human_review",
            "isolated", "job", "mode", "reviewed_batches", "revision", "runs", "sections", "stage",
            "supplement", "support_review", "topics", "version"}, "作业字段不符")
    require(re.fullmatch(r"[0-9a-f]{8}-[0-9a-f]{4}-4[0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12}",
                         status["job"]) and re.fullmatch("[0-9a-f]{64}", status["head"]), "作业标记")
    check([status[k] for k in ("version", "sections", "supplement", "support_review")],
          [1, None, False, {"completed": 0, "total": 0}], "工程样例不得伪造外部核对")
    batches = status["reviewed_batches"]
    require(type(batches) is int and 0 < batches <= len(book["candidates"]), "批次计数")
    check(status["revision"], batches + 2, "核对、协调和编排事件分母")
    check(status["runs"], runs, "各资料分母")
    check(status["forecast"], {"requests": 0, "reserve": 0}, "工程样例不能占用模型预算")
    check(status["example"], dict(key=key, kind="authored-1", title=book["chapter"], model_calls=0,
          materials="原创工程样例", review="逐段原文摘录，按给定的概念身份与主题前提协调"), "样例身份")
    require(status["stage"] == "ready" and status["mode"] == "offline_unverified"
            and status["human_review"] == "pending" and m["notice"] == "学习草稿 · 待人工复核"
            and m["scope"] == "原创工程样例，未调用模型。概念身份和主题前提由作者提供，正文为逐段摘录。科学质量未验。",
            "样例或人工待核标记不符")


def check_plan(expected, numbers, m):
    require(set(m["coordination"]) == {"ticket", "groups"} and set(m["plan"]) == {"ticket", "topics"},
            "编排或协调字段")
    heads = {t["id"]: numbers[t["roots"][0]] for t in expected["topics"]}
    plan = [[heads[t["id"]], [numbers[cid] for cid in t["roots"]], [heads[h] for h in t["after"]]]
            for t in expected["topics"]]
    check(m["plan"]["topics"], plan, "主题、代表、成员或先修顺序不符")
    relations = [*expected["members"],
                 *([a, b, "conflict"] for a, b in expected["conflicts"]),
                 *([a, b, "insufficient"] for a, b in expected.get("insufficient", ()))]
    grouped = {}
    for a, b, kind in relations:
        grouped.setdefault(numbers[a], []).append([numbers[b], kind])
    actual = []
    for head, members in m["coordination"]["groups"]:
        for _, _, reason in members:
            require(isinstance(reason, str) and len(re.findall("[一-龥]", reason)) >= 4, "协调缺少依据")
        actual.append([head, [[cid, kind] for cid, kind, _ in members]])
    check(actual, sorted(grouped.items()), "重复、互补、时序、条件、冲突或缺证关系不符")
    for packet in ("coordination", "plan"):
        require(re.fullmatch(r"[0-9a-f]{16}", m[packet]["ticket"]), "缺少批次票据")


def check_dispositions(key, book, expected, m, names):
    rows = {r["id"]: r for r in book["candidates"] if r["line"]}
    numbers = {cid: i for i, cid in enumerate(rows, 1)}
    check_plan(expected, numbers, m)
    destinations = {cid: names[t["id"]] for t in expected["topics"] for cid in t["roots"]}
    parents = {cid: cid for cid in destinations}
    parents.update({b: a for a, b, _ in expected["members"]})
    risks = dict(expected["risks"])
    for pairs, kind in [(expected["conflicts"], "conflict"), (expected.get("insufficient", ()), "insufficient")]:
        for pair in pairs:
            for cid in pair:
                require(cid not in risks, "重复的风险处置")
                risks[cid] = kind
    require(set(rows) == set(parents) | set(risks) and set(parents).isdisjoint(risks), "处置分母")
    check([r["id"] for r in book["candidates"] if not r["line"]], expected["unlocated"], "缺定位")
    check([[s["id"], n] for s in book["sources"] for n, p in enumerate(s["pages"], 1) if not p],
          expected["blank"], "空页分母")
    check([[f["source"], f["page"], f["line"]] for f in book["failures"]], expected["failures"], "失败段")
    for a, b in expected["different_senses"]:
        require(rows[a]["name"] == rows[b]["name"] and rows[a]["concept"] != rows[b]["concept"]
                and parents[a] != parents[b], "同名异义被合并")
    check([m["covered"], m["partial"], len(m["claims"])], [len(parents), 0, len(rows)], "入库及覆盖")
    for field, want in (("claims", len(rows)), ("topics", len(names)),
                        ("concepts", len(destinations)), ("isolated", len(risks))):
        check(m["status"][field], want, field)
    stable, proof = {}, {}
    for cid, r in rows.items():
        run = key + "-" + r["source"]
        identity = f"{run}:{cid}:{r['concept']}:0"
        stable[cid] = "c-" + hashlib.sha256(identity.encode()).hexdigest()[:24]
        proof[cid] = "e-" + hashlib.sha256(f"{run}:{cid}:{cid}:1".encode()).hexdigest()[:24]
    for cid, r in rows.items():
        n = numbers[cid]
        entry, item = m["claims"][n-1], m["input"]["candidates"][n-1]
        require(set(entry) == {"atom", "claim", "result", "review", "stable_id"}, "主张字段")
        check([entry["atom"], entry["claim"], entry["stable_id"]], [cid, n, stable[cid]], "候选和主张错位")
        verdict, doubt, reason = {
            None: ("ok", "", None),
            "quantity": ("ok", "", "量值与条件待核"),
            "formula": ("formula", "公式与适用条件待核", "公式与适用条件待核"),
            "unsupported": ("unrelated", "定位存在，但原段不支持该段摘录", "定位存在，但原段不支持该段摘录"),
            "conflict": ("ok", "", "同一条件下说法冲突，双方待核"),
            "insufficient": ("ok", "", "缺证，无法确定适用条件或时期是否相同"),
        }[risks.get(cid)]
        quote = item["evidence"][0]["quote"]
        require((r["text"] == quote) == (verdict != "unrelated"), "摘录支持关系不符")
        check(entry["review"], dict(verdict=verdict, subject=r["name"], relation=r["relation"],
              object=r["object"], detail=r["text"], refs=[1], excerpt=quote, doubt=doubt), f"{cid} 核对")
        target = (dict(risk=reason) if reason else
                  dict(note=destinations[parents[cid]][:-3], canonical=stable[parents[cid]]))
        check(entry["result"], target, f"{cid} 规范位置或风险不符")
    return stable, proof


def _verify(key, vault):
    book, expected = load_example(key)
    titles = {t["id"]: t["title"] for t in book["topics"]}
    names = {}
    for i, topic in enumerate(expected["topics"], 1):
        slug = re.sub("[^A-Za-z0-9一-鿿]", "", titles[topic["id"]])[:14]
        names[topic["id"]] = f"{i:02d}-{slug}.md"
    files = {*names.values(), "首页.md", "来源索引.md", "风险清单.md", "按资料阅读.md", "对账.md"}
    info = vault.lstat()
    require(stat.S_ISDIR(info.st_mode) and not getattr(info, "st_file_attributes", 0)
            & stat.FILE_ATTRIBUTE_REPARSE_POINT, "需要普通隔离目录")
    require({f.name for f in vault.iterdir()} == files | {"对账.json"}, "笔记文件集合不符")
    m = json.loads(read(vault / "对账.json"), object_pairs_hook=unique)
    require(set(m) == {"notice", "scope", "status", "files", "input", "claims",
                       "covered", "partial", "coordination", "plan"}, "对账结构")
    require(set(m["files"]) == files and all(re.fullmatch("[a-f0-9]{64}", digest)
            for digest in m["files"].values()), "笔记清单不符")
    notes = {name: read(vault / name, m["files"][name]) for name in sorted(files)}
    links = inspect_links(notes)
    check_attempts(book, key, m["input"])
    check_evidence(book, key, m["input"])
    check_counts(key, book, m)
    stable, proof = check_dispositions(key, book, expected, m, names)
    check_notes(key, book, expected, m, notes, names, stable, proof)
    return dict(example=key, model_calls=0, human_review="pending", sources=len(book["sources"]),
                pages=sum(len(s["pages"]) for s in book["sources"]), blank=len(expected["blank"]),
                raw=len(book["candidates"]), stored=len(stable), isolated=m["status"]["isolated"],
                unlocated=len(expected["unlocated"]), failed=len(book["failures"]), covered=m["covered"],
                concepts=m["status"]["concepts"], topics=len(names), relations=len(expected["members"]),
                conflicts=len(expected["conflicts"]), insufficient=len(expected.get("insufficient", ())),
                files=len(files)+1, evidence=len(proof),
                links=links["links"], blocks=links["blocks"])


def verify(key, vault):
    try:
        return _verify(key, Path(vault))
    except (KeyError, IndexError, AttributeError, TypeError, RecursionError) as exc:
        raise ValueError("对账字段缺失或格式无效") from exc


def main():
    parser = argparse.ArgumentParser(description="从冻结原件和独立预期验收未打开的工程样例 Vault")
    parser.add_argument("key", choices=PINS)
    parser.add_argument("vault", type=Path)
    args = parser.parse_args()
    try:
        print(json.dumps(verify(args.key, args.vault), ensure_ascii=False))
    except (ValueError, OSError) as exc:
        print(f"校验失败 · {exc}", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
