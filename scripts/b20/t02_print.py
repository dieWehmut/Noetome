#!/usr/bin/env python3
"""Render offline printable blind-review sheets for B20-T02.

Pure function: no I/O, no network, no script, no persistence. Only the
whitelisted fields of each unit reach the page; every other value, including
the whole ``review`` object, is never read or stringified.
"""

import base64
import hashlib
import html

__all__ = ['render_sheets']

CSS = """
@page { size: A4 portrait; margin: 14mm 16mm; }
body { margin: 0; color: #192c36; background: #edf2f2; font: 16px/1.65 "Segoe UI", "Microsoft YaHei", sans-serif;
  overflow-wrap: anywhere; }
.rules, .unit { box-sizing: border-box; max-width: 860px; margin: 24px auto; background: #fff;
  padding: clamp(16px, 5vw, 44px); border-top: 4px solid #23645e; }
h1, h2, h3 { margin: 0 0 .5em; line-height: 1.4; break-after: avoid; }
h1 { font-size: 1.55em; }
h2 { font-size: 1.2em; }
h3, .label, .status { color: #1f615c; font-size: .9em; }
h2 span, .label { font: .86em Consolas, monospace; }
h2 span { display: block; margin-top: .5em; color: #52636b; }
p { margin: 0 0 .45em; }
ul { margin: 0 0 .5em; padding-left: 1.4em; }
.source, .quote, .claim, .qualifiers li { white-space: pre-wrap; unicode-bidi: plaintext; }
.source, .quote { padding: .7em 1em; border-left: 3px solid #6f9d96; background: #f3f8f7; }
.source { font-family: Cambria, "Microsoft YaHei", serif; font-size: 1.08em; }
.claim, .unit-sign-title { font-weight: 600; }
.locator { display: block; float: right; color: #52636b; font: 14px/1.4 "Microsoft YaHei", sans-serif; }
@media (max-width: 560px) { .locator { float: none; } }
.row, .empty, .unit-sign { margin-top: 1.2em; padding-top: 1em; border-top: 1px solid #96abad;
  break-inside: avoid; }
.box { display: inline-block; width: .95em; height: .95em; margin: 0 .35em 0 .75em;
  border: 1px solid currentColor; vertical-align: -.1em; }
.blank { display: inline-block; width: min(25vw, 33mm); border-bottom: 1px solid currentColor; }
.comment { min-height: 14mm; margin-bottom: .8em; border-bottom: 1px solid #96abad; }
.unit-sign { border-top: 2px solid #23645e; }
@media print {
  body { color: #111; font-size: 10.5pt; line-height: 1.4; background: white; }
  p, ul { margin-bottom: .2em; }
  .label, .locator { font-size: 9pt; }
  .unit-sign { break-before: avoid; }
  .qualifiers, .qualifiers li { display: inline; padding: 0; }
  .qualifiers li + li::before { content: " / "; }
  .quotes { margin-top: .2em; }
  .rules, .unit { margin: 0; padding: 0; border: 0; }
  .unit { break-before: page; page-break-before: always; }
  .row, .empty, .unit-sign { margin-top: 3mm; padding-top: 2mm; border-color: #444; }
  .source, .quote { padding: 1mm 3mm; border-color: #444; }
  .comment { border-color: #666; }
  .blank { width: 33mm; }
  .rules { font-size: 12pt; line-height: 1.85; }
}
"""

_CONTROL_REFS = {code: '&#%d;' % code for code in (*range(0x00, 0x0a), *range(0x0b, 0x20), 0x7f)}

_VERDICT = (
    '<p class="verdict">证据判断<span class="box"></span>支持 '
    '<span class="box"></span>部分支持 <span class="box"></span>不支持</p>\n'
    '<p class="status">状态：待签</p>\n'
    '<p class="comment">意见：</p>\n'
    '<p class="sign">签名：<span class="blank"></span> 日期：<span class="blank"></span></p>\n'
)

_RULES = (
    '<header class="rules">\n'
    '<h1>待签盲审页</h1>\n'
    '<ul>\n'
    '<li>每条均为待签项。请在打印副本上手填，页面本身保持空白。</li>\n'
    '<li>判断须以本页所给原文为准。先独立列出不能遗漏的事实，再看下方条目。</li>\n'
    '<li>按随机标签逐条核对引文，检查条件、单位、符号、例外和推理步骤。</li>\n'
    '<li>勾选支持、部分支持或不支持。若只有部分依据，请写明缺少哪一部分。'
    '无法判断时留空并说明原因。</li>\n'
    '<li>逐单元核对遗漏，即使没有条目也要检查。请在意见栏写出遗漏内容及原文位置。</li>\n'
    '<li>每条主张和每个单元都要分别签名并注明日期。空白项继续待签。</li>\n'
    '</ul>\n'
    '</header>\n'
)


def _require(mapping, key, container):
    if key not in mapping:
        raise ValueError('%s is required in %s' % (key, container))
    return mapping[key]


def _text(value, field):
    if not isinstance(value, str):
        raise TypeError('%s must be a string' % field)
    return value


def _list(value, field):
    if not isinstance(value, list):
        raise TypeError('%s must be a list' % field)
    return [_text(item, field[:-1]) for item in value]


def _escape(text):
    return html.escape(text, quote=True).translate(_CONTROL_REFS)


def _shown(text):
    return '（空）' if text == '' else _escape(text)


def _render_row(row, locator):
    if not isinstance(row, dict):
        raise TypeError('each row must be a mapping')
    label = _text(_require(row, 'label', 'row'), 'label')
    claim = _text(_require(row, 'claim', 'row'), 'claim')
    qualifiers = _list(_require(row, 'qualifiers', 'row'), 'qualifiers')
    quotes = _list(_require(row, 'quotes', 'row'), 'quotes')
    parts = [
        '<div class="row">\n',
        '<p class="label">%s随机标签：%s</p>\n' % (locator, _shown(label)),
        '<p class="claim">主张：%s</p>\n' % _shown(claim),
    ]
    if qualifiers:
        parts.append('<p class="qualifiers">限定：</p>\n<ul class="qualifiers">\n')
        parts.extend('<li>%s</li>\n' % _shown(item) for item in qualifiers)
        parts.append('</ul>\n')
    else:
        parts.append('<p class="qualifiers">限定：无</p>\n')
    if quotes:
        parts.append('<p class="quotes">引文：</p>\n')
        parts.extend('<p class="quote">%s</p>\n' % _shown(quote) for quote in quotes)
    else:
        parts.append('<p class="quotes">（无引文）</p>\n')
    parts.append(_VERDICT)
    parts.append('</div>\n')
    return ''.join(parts)


def _render_unit(index, unit):
    if not isinstance(unit, dict):
        raise TypeError('each unit must be a mapping')
    unit_id = _text(_require(unit, 'unit_id', 'unit'), 'unit_id')
    page = _require(unit, 'page', 'unit')
    if isinstance(page, bool) or not isinstance(page, int):
        raise TypeError('page must be an integer')
    text = _text(_require(unit, 'text', 'unit'), 'text')
    rows = _require(unit, 'rows', 'unit')
    if not isinstance(rows, list):
        raise TypeError('rows must be a list')
    parts = [
        '<section class="unit">\n',
        '<h2>序号：%d · 物理页：%d<span>unit_id：%s</span></h2>\n' % (index, page, _escape(unit_id)),
        '<h3>所给原文</h3>\n',
        '<p class="source">%s</p>\n' % _escape(text),
    ]
    locator = '<span class="locator">单元 %02d · 第 %d 页</span>' % (index, page)
    parts.extend(_render_row(row, locator) for row in rows)
    parts.append('<div class="unit-sign">\n<p class="unit-sign-title">%s本单元签署</p>\n' % locator)
    if not rows:
        parts.append('<div class="empty">\n<p class="empty-note">本单元没有条目，请核对遗漏。</p>\n')
    parts.append(
        '<p class="verdict">原文核对<span class="box"></span>有遗漏 '
        '<span class="box"></span>未发现遗漏 <span class="box"></span>待核</p>\n'
        '<p class="comment">意见：</p>\n'
    )
    if not rows:
        parts.append('</div>\n')
    parts.append('<p class="sign">签名：<span class="blank"></span> 日期：<span class="blank"></span></p>\n</div>\n')
    parts.append('</section>\n')
    return ''.join(parts)


def render_sheets(sheets):
    """Return a static printable HTML page for the given units, in input order."""
    if not isinstance(sheets, list):
        raise TypeError('sheets must be a list of units')
    digest = base64.b64encode(hashlib.sha256(CSS.encode('utf-8')).digest()).decode('ascii')
    policy = (
        "default-src 'none'; style-src 'sha256-%s'; base-uri 'none'; form-action 'none'" % digest
    )
    head = (
        '<!DOCTYPE html>\n'
        '<html lang="zh-CN">\n'
        '<head>\n'
        '<meta charset="utf-8">\n'
        '<meta name="viewport" content="width=device-width, initial-scale=1">\n'
        '<meta http-equiv="Content-Security-Policy" content="%s">\n'
        '<title>待签盲审页</title>\n'
        '<style>%s</style>\n'
        '</head>\n'
        '<body>\n'
    ) % (policy, CSS)
    body = [_RULES]
    body.extend(_render_unit(index, unit) for index, unit in enumerate(sheets, 1))
    return head + ''.join(body) + '</body>\n</html>\n'
