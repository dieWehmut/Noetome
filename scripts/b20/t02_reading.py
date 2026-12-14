"""Render an offline page reader for a checked historical snapshot."""

from collections import defaultdict
import html
from pathlib import Path

from .extract_t01_fixtures import require
from .t02_coverage import LAYERS, citation_counts


CHECKS = {
    "claim": "主张", "conditions": "条件", "units": "单位", "symbols": "符号",
    "details": "细节", "support": "证据支持", "localization": "定位", "note_presence": "笔记正文",
}


def _esc(value):
    return html.escape(str(value), quote=True).replace("\r", "&#13;")


def _part_html(page_bytes, part):
    start, stop = part["start_byte"], part["end_byte"]
    body = _esc(page_bytes[start:stop].decode("utf-8"))
    flags = " ".join(name for name in LAYERS if part[name])
    attr = f' class="{flags}"' if flags else ""
    return f"<span{attr}>{body}</span>"


def _passage_html(span, pages):
    page = span["page"]
    parts = "".join(_part_html(pages[page], part) for part in span["parts"])
    return (
        f'<p class="meta"><a href="#page-{page}">回看第 {page} 页</a>　'
        f'原页字节 [{span["start_byte"]}, {span["end_byte"]})</p>'
        f'<div class="passage">{parts}</div>'
    )


def _masthead(pages, items, gaps):
    links = "".join(f'<a href="#page-{p}">{p}</a>' for p in sorted(pages))
    priority = "".join(f'<a href="#{_esc(rid)}">{_esc(rid)}</a>' for rid in gaps)
    return f"""<header class="masthead" id="toc">
<p class="eyebrow">NOETOME　 /　 原文与证据</p>
<h1>章节回读</h1>
<p class="metrics"><span>原文 {len(pages)} 页</span><span>待核参考 {len(items)} 条</span><span>必要缺口 {len(gaps)} 条</span></p>
<nav class="nav" aria-label="按物理页阅读"><h2>按物理页阅读</h2>{links}</nav>
<nav class="priority" aria-label="必要缺口"><h2>先看必要缺口</h2>
<p class="meta">这些参考在历史评测中未通过。点编号查看完整引文和对应原页。</p>{priority}</nav>
<div class="legend">
<span class="supported">关联候选的支持引文</span>　<span class="failed">失败请求涉及的原文</span>　
<span class="sampled">冻结样本里的原文</span>
</div>
<p class="meta">标记可以重叠。已接受的单元只表示历史请求已入库。颜色和字节数只描述原文位置，不能判定语义正确。
人工复核未签署。此页含参考映射，请与盲审材料隔离。</p></header>"""


def _page_html(page, page_bytes, ref_ids, gaps, next_page):
    links = []
    for rid in ref_ids:
        marker = " · 必要缺口" if rid in gaps else ""
        links.append(f'<a href="#{_esc(rid)}">{_esc(rid)}{marker}</a>')
    refs = "　".join(links) or "本页没有参考引文"
    next_link = f'<a href="#page-{next_page}">下一页 →</a>' if next_page is not None else ""
    text = _esc(page_bytes.decode("utf-8"))
    return f"""<section class="page" id="page-{page}">
<div class="top"><h2>第 {page} 页</h2><a class="back" href="#toc">返回目录 ↑</a></div>
<p class="meta">本页参考　{refs}</p>
<div class="page-text" lang="en">{text}</div>
<div class="top"><a class="back" href="#toc">返回目录 ↑</a>{next_link}</div>
</section>"""


def _reference_html(item, row, spans, pages, gaps):
    rid = item["id"]
    label = "关键" if item["classification"] == "critical" else "必要"
    status = "必要缺口" if rid in gaps else "历史已覆盖" if row["covered"] else "历史未覆盖"
    totals = citation_counts(spans)
    parts = [
        f'<article class="reference" id="{_esc(rid)}">',
        '<div class="top">',
        f'<span class="eyebrow">{_esc(rid)}　/　{label}参考　·　{status}</span>',
        '<a class="back" href="#toc">返回目录 ↑</a></div>',
        f'<h3>{_esc(item["effective_claim"])}</h3>',
    ]
    for name, key in (("条件", "conditions"), ("单位", "units"), ("例外", "exceptions"), ("未知", "unknowns")):
        if item[key]:
            parts.append(f'<p><strong>{name}　</strong>{"、".join(map(_esc, item[key]))}</p>')
    if row["failed_checks"]:
        failed = "、".join(_esc(CHECKS.get(key, key)) for key in row["failed_checks"])
        parts.append(f'<p class="status">历史评测提示复核　{failed}</p>')
    parts.append(
        f'<p class="metrics"><span>引文共 {totals["bytes"]} 字节</span>'
        f'<span>已接受单元 {totals["accepted"]}</span><span>失败单元 {totals["failed"]}</span>'
        f'<span>冻结样本 {totals["sampled"]}</span><span>关联支持引文 {totals["supported"]}</span></p>'
    )
    parts.extend(_passage_html(s, pages) for s in spans)
    ids = row["candidate_ids"]
    if ids:
        parts.append(f'<details class="meta"><summary>关联候选编号（{len(ids)}）</summary>'
                     f'<p>{"<br>".join(map(_esc, ids))}</p></details>')
    else:
        parts.append('<p class="meta">历史评测未建立候选关联，仍需结合原页判断有无遗漏。</p>')
    parts.append('</article>')
    return "\n".join(parts)


def render(pages, items, trace, spans) -> bytes:
    """One complete text per source page and one excerpt per original citation."""
    css = Path(__file__).with_name("t02_reader.css").read_text(encoding="utf-8")
    gaps = trace["historical_ai"]["necessary_gaps"]
    ids = [item["id"] for item in items]
    require(all(type(p) is int and p > 0 for p in pages), "invalid page")
    reserved = {"toc", *(f"page-{p}" for p in pages)}
    require(len(set(ids)) == len(ids) and all(ids) and not reserved.intersection(ids)
            and set(gaps) <= set(ids), "invalid reader links")
    refs_by_page = defaultdict(list)
    for rid in ids:
        for number in dict.fromkeys(s["page"] for s in spans[rid]):
            refs_by_page[number].append(rid)
    sections = [
        '<!doctype html><html lang="zh-CN"><head><meta charset="utf-8">',
        '<meta name="viewport" content="width=device-width,initial-scale=1">',
        """<meta http-equiv="Content-Security-Policy" content="default-src 'none'; """
        """style-src 'unsafe-inline'; base-uri 'none'; form-action 'none'">""",
        f'<title>章节回读 · 待核</title><style>{css}</style></head><body><main>',
        _masthead(pages, items, gaps),
    ]
    numbers = sorted(pages)
    sections.extend(_page_html(p, pages[p], refs_by_page[p], gaps, after)
                    for p, after in zip(numbers, numbers[1:] + [None]))
    sections.append('<h2>AI 参考与完整引文</h2>')
    for item in items:
        rid = item["id"]
        sections.append(_reference_html(item, trace["references"][rid], spans[rid], pages, gaps))
    sections.append('</main></body></html>')
    return "\n".join(sections).encode("utf-8")
