"""Read the actual Markdown. No product imports or projection database access."""

import html


def _expect(ok, reason):
    if not ok:
        raise ValueError(reason)


def _limits(row):
    terms = []
    for field, title in (("conditions", "条件"), ("exceptions", "例外")):
        if row[field]:
            terms.append(title + " · " + "、".join(row[field]))
    if row["period"]:
        terms.append("时期 · " + row["period"])
    if row["quantity"]:
        terms.append("量值 · {value} {unit}".format(**row["quantity"]))
    return " **限定** " + "；".join(terms) if terms else ""


def _lines(notes, name, title, manifest):
    lines = notes[name].splitlines()
    _expect(lines[:4] == [f"# {title}", "", f"> **{manifest['notice']}** {manifest['scope']}", ""],
            f"{name} 标题或待审提示")
    for i, line in enumerate(lines):
        if " ^" in line:
            _expect(i > 0 and not lines[i-1] and i+1 < len(lines) and not lines[i+1],
                    f"{name} 第 {i+1} 行的块没有独立成段")
    return [html.unescape(line) for line in lines[4:] if line]


def _compare(got, expected, note):
    for i, (one, other) in enumerate(zip(got, expected), 1):
        _expect(one == other, f"{note} 第 {i} 个非空内容行不符")
    _expect(len(got) == len(expected), f"{note} 多出或遗漏内容")


def check_notes(key, book, expected, m, notes, names, stable, proof):
    raw = {c["id"]: c for c in book["candidates"]}
    ids = {cid: n for n, cid in enumerate(stable, 1)}
    siblings = {other: (root, kind) for root, other, kind in expected["members"]}
    titles = {t["id"]: t["title"] for t in book["topics"]}
    sources = {s["id"]: s["title"] for s in book["sources"]}
    topics = [t["id"] for t in expected["topics"]]
    role = {"duplicate": "重复来源", "complement": "互补", "condition": "条件差异", "history": "历史变化"}

    def link(tid):
        return f"[[{names[tid][:-3]}|{titles[tid]}]]"

    def caption(cid):
        return "{name} · {relation} {object}".format(**raw[cid])

    def ref(cid):
        return f"[[来源索引#^{proof[cid]}|〔{ids[cid]}〕]] ^{stable[cid]}"

    def canonical(cid):
        root = siblings.get(cid, (cid, None))[0]
        return f"[[{names[raw[root]['topic']][:-3]}#^{stable[root]}|{caption(root)}]]"

    def page(sid, num):
        return f"[[按资料阅读#^page-{key}-{sid}-{num}|{sources[sid]} · 第 {num} 页]]"

    def note(name, title=None):
        return _lines(notes, name + ".md", title or name, m)

    summary = (f"正文涉及 {m['covered']} / {len(ids)} 个已存候选，其中 0 个仅部分收录。"
               f"共 {len(ids)} 条主张，隔离 {m['status']['isolated']} 条。")
    _compare(note("首页", "学习路径"), [
        "## " + book["chapter"], "[[按资料阅读]] · 按资料名和页码查找原段及去向。",
        "从第一节开始，按“下一节”顺读。点〔编号〕查看原文与页码。",
        *(f"{i}. {link(t)}" for i, t in enumerate(topics, 1)),
        summary, "[[来源索引]] · [[风险清单]] · [[对账]]"], "首页")
    account = ["[[首页]] · [[风险清单]]", "尝试记录均为模拟，未产生服务回执或模型费用。失败段未取得候选，另列于风险清单。"]
    for run in m["status"]["runs"]:
        account.append(("{run} · {pages} 页，{units} 单元：成功 {confirmed}，失败 {failed}。"
                        "{attempts} 次尝试，缺回执 {missing_receipts}，不可解析或缺失 {unparsed}。"
                        "可解析候选 {parsed_candidates}，入库 {stored}，未入库 {not_stored}，证据 {evidence}。").format(**run))
    _compare(note("对账", "导入与核对对账"), account + [summary], "对账")
    body = {}
    for i, t in enumerate(expected["topics"]):
        tid, roots = t["id"], t["roots"]
        visible = _lines(notes, names[tid], titles[tid], m)
        lesson = ["[[首页|学习路径]]"]
        if t["after"]:
            lesson.append("先掌握 " + " · ".join(map(link, t["after"])))
        for root in roots:
            lesson.append("## " + caption(root))
            for cid in [root] + [c for c, (parent, _) in siblings.items() if parent == root]:
                row, kind = raw[cid], siblings.get(cid, (None, None))[1]
                label = f"**{role[kind]}** {row['name']}" if kind else ""
                words = "" if kind == "duplicate" else ("　" if kind else "") + row["text"] + _limits(row)
                lesson.append(f"{label}{words} {ref(cid)}")
                body[cid] = names[tid][:-3]
        lesson.append("本节回看 " + " · ".join(map(canonical, roots)))
        if i:
            lesson.append("上一节 " + link(topics[i-1]))
        if i+1 < len(topics):
            lesson.append("下一节 " + link(topics[i+1]))
        _compare(visible, lesson, names[tid])

    source = ["[[首页]] · 按物理页定位，原页 UTF-8 字节范围左闭右开。换行等控制字符显示为空格，逐字原文见对账文件。"]
    for s in m["input"]["sources"]:
        source.append(f"{s['scope']['display_name']} · {s['scope']['source_sha256']} · {s['run']}")
    risk = ["[[首页]] · 以下内容仅供定位，不能作为正文依据。图表、公式、版面及缺字须对照原书核验。"]
    peers = {}
    for pairs, label in [(expected["conflicts"], "冲突"), (expected.get("insufficient", ()), "缺证")]:
        for a, b in pairs:
            peers[a], peers[b] = (b, label), (a, label)
    for cid, n in ids.items():
        row, item = raw[cid], m["input"]["candidates"][n-1]
        e, name, number = item["evidence"][0], row["name"], row["page"]
        linked = canonical(cid) if cid in body else f"[[风险清单#^{stable[cid]}|隔离 {n}]]"
        description = "原段与摘录一致" if cid in body else "原段待核"
        if e["quote"] != row["text"]:
            description = "仅定位，原段不支持"
        source.extend([
            f"## {n} · 第 {number} 页 · {name}",
            f"**原主张** {row['text']}{_limits(row)} · {item['run']} ^a-{n}",
            "去向 " + linked,
            f"〔{n}〕 {page(row['source'], number)} · 字节 {e['start']} 至 {e['end']} · "
            f"{description}：{e['quote']} ^{proof[cid]}"])
        if cid not in body:
            reason = m["claims"][n-1]["result"]["risk"]
            dest = f"[[来源索引#^a-{n}|原主张]]"
            if cid in peers:
                other, label = peers[cid]
                dest += f" · [[风险清单#^{stable[other]}|对照{label}项 {ids[other]}]]"
            risk.append(f"**隔离 {n}** {name} · {row['text']}{_limits(row)} **原因** {reason} {dest} {ref(cid)}")
    _compare(note("来源索引"), source, "来源索引")
    risk.append("## 原始失败、缺回执和未入库候选")
    for f in book["failures"]:
        sid, n = f["source"], f["page"]
        unit = f"{key}-{sid}-{n}-{f['line']}"
        risk.append(f"**历史失败** 第 {n} 页 · 历史请求 · {f['reason']} · {unit} · {page(sid, n)} ^failed-{unit}")
    for item in m["input"]["rejected"]:
        row, n = raw[item["atom"]["id"]], item["page"]
        risk.append(f"**未入库** 第 {n} 页 · {row['name']} · 缺少原文定位 · {item['request']} · "
                    f"{row['text']} · {page(row['source'], n)} ^unlocated-{item['request']}-{item['ordinal']}")
    _compare(note("风险清单"), risk, "风险清单")

    materials = ["[[首页]] · [[来源索引]] · [[风险清单]]",
                 "以下是两份样例的原段。按资料和物理页排列。点击段后的链接，查看摘录去向或隔离原因。"]
    positions = {(r["source"], r["page"], r["line"]): cid for cid, r in raw.items() if r["line"]}
    for doc in book["sources"]:
        sid = doc["id"]
        materials.append("## " + doc["title"])
        for n, paragraphs in enumerate(doc["pages"], 1):
            unit = f"{key}-{sid}-{n}"
            blank = "" if paragraphs else " · 空白页"
            materials.append(f"**第 {n} 页**{blank} ^page-{unit}")
            for line, text in enumerate(paragraphs, 1):
                cid = positions.get((sid, n, line))
                if cid:
                    dest, alias = (body[cid], "查看正文") if cid in body else ("风险清单", "隔离待核")
                    route = f"[[{dest}#^{stable[cid]}|{alias}]] · [[来源索引#^{proof[cid]}|定位]]"
                else:
                    _expect([sid, n, line] in expected["failures"], "未对账的资料原段")
                    route = f"[[风险清单#^failed-{unit}-{line}|抽取失败]]"
                materials.append(f"**第 {line} 段** {text} {route}")
            for r in m["input"]["rejected"]:
                if r["request"] == unit:
                    materials.append(f"未定位候选 · [[风险清单#^unlocated-{unit}-{r['ordinal']}|查看原因]]")
    _compare(note("按资料阅读"), materials, "按资料阅读")

    # Check the independent semantic anchors in the actual destination, not
    # just in the full source copy. Duplicate citations share the first text.
    for cid, phrases in expected["essential"].items():
        dest = body.get(cid, "风险清单")
        if siblings.get(cid, (None, None))[1] == "duplicate":
            cid = siblings[cid][0]
        text = html.unescape(notes[dest + ".md"])
        block = next((s for s in text.splitlines() if s.endswith(" ^" + stable[cid])), "")
        _expect(all(p in block for p in phrases), f"{cid} 缺少关键内容")
