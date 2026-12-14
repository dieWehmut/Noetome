"""B20-T02 printable blind-review sheet tests; every value here is synthetic."""

import base64
import copy
import hashlib
import html
import re
import unittest
from html.parser import HTMLParser
from unittest import mock

from scripts.b20 import t02_print


ALLOWED_TAGS = {
    'html', 'head', 'meta', 'title', 'style', 'body', 'header', 'h1', 'ul', 'li',
    'section', 'h2', 'h3', 'p', 'pre', 'div', 'span',
}
VOID_TAGS = {'meta'}
TAG = re.compile(r'<[^>]*>')
TAG_NAME = re.compile(r'</?\s*([a-z0-9]+)')
EVENT = re.compile(r'\son[a-z]+\s*=')
URL_ATTR = re.compile(r'[\s/](?:src|href|action|method|formaction|style|data|poster|background)\s*=')
RAW_CONTROL = re.compile('[\x00-\x09\x0b-\x1f\x7f]')


class Exploding:
    """A value whose text conversion must never be reached by the renderer."""

    def __str__(self):
        raise AssertionError('renderer must not stringify unknown values')

    __repr__ = __str__


BLOCK_CLASSES = {'source', 'quote'}


class Collector(HTMLParser):
    """Parse a rendered sheet the way a browser would and collect elements and text."""

    def __init__(self):
        super().__init__(convert_charrefs=True)
        self.elements = []
        self.text = []
        self.blocks = {}
        self.stack = []
        self.open_block = None

    def handle_starttag(self, tag, attrs):
        if tag == 'p' and dict(attrs).get('class') in BLOCK_CLASSES:
            self.open_block = dict(attrs)['class']
            self.blocks.setdefault(self.open_block, []).append([])
        self.elements.append(tag)
        if tag not in VOID_TAGS:
            self.stack.append(tag)

    def handle_endtag(self, tag):
        if tag == 'p' and self.open_block is not None:
            self.open_block = None
        if not self.stack or self.stack.pop() != tag:
            raise AssertionError('unbalanced element: %s' % tag)

    def handle_data(self, data):
        self.text.append(data)
        if self.open_block is not None:
            self.blocks[self.open_block][-1].append(data)


def make_row(label, claim, qualifiers=(), quotes=()):
    return {
        'label': label,
        'claim': claim,
        'qualifiers': list(qualifiers),
        'quotes': list(quotes),
        'review': {'verdict': 'SENTINEL-REVIEW-VERDICT', 'signed': True},
    }


def make_sheet(unit_id, page, text, rows):
    return {'unit_id': unit_id, 'page': page, 'text': text, 'rows': rows}


SHEETS = [
    make_sheet('U-01', 34, '合成原文第一行。\n合成原文第二行。', [
        make_row('L-01', '合成主张一', ['限定甲', '限定乙'], ['引文一。', '引文二。']),
        make_row('L-02', '合成主张二', [], []),
    ]),
    make_sheet('U-02', 35, '另一单元的合成原文。', []),
    make_sheet('U-03', 36, '第三单元的合成原文。', [make_row('L-03', '合成主张三', ['限定丙'], ['引文三。'])]),
]


def unit_blocks(out):
    return re.findall(r'<section class="unit">.*?</section>', out, re.S)


def row_blocks(out):
    return re.findall(r'<div class="row">.*?</div>', out, re.S)


def empty_blocks(out):
    return re.findall(r'<div class="empty">.*?</div>', out, re.S)


class SheetTestCase(unittest.TestCase):
    def assertStatic(self, out):
        self.assertTrue(out.startswith('<!DOCTYPE html>\n<html lang="zh-CN">\n'), out[:60])
        self.assertTrue(out.endswith('</body>\n</html>\n'), out[-60:])
        self.assertEqual(out.count('<style>'), 1)
        self.assertEqual(out.count('</style>'), 1)
        lowered = out.lower()
        self.assertNotIn('<script', lowered)
        self.assertNotIn('javascript:', lowered)
        self.assertNotIn('://', out)
        self.assertNotIn('url(', lowered)
        self.assertNotIn('@import', lowered)
        for tag in TAG.findall(out):
            name = TAG_NAME.match(tag.lower())
            if name is None:
                self.assertTrue(tag.lower().startswith('<!doctype'), tag)
                continue
            self.assertIn(name.group(1), ALLOWED_TAGS, tag)
            self.assertIsNone(EVENT.search(tag.lower()), tag)
            self.assertIsNone(URL_ATTR.search(tag.lower()), tag)

    def parse(self, out):
        parser = Collector()
        parser.feed(out)
        parser.close()
        self.assertEqual(parser.stack, [])
        self.assertLessEqual(set(parser.elements), ALLOWED_TAGS)
        return parser


class StaticDocumentTests(SheetTestCase):
    def test_document_is_static_offline_and_form_free(self):
        out = t02_print.render_sheets(SHEETS)
        self.assertStatic(out)
        self.assertIn('<meta charset="utf-8">', out)
        self.assertEqual(self.parse(out).elements.count('style'), 1)

    def test_csp_pins_exactly_the_inline_style(self):
        out = t02_print.render_sheets(SHEETS)
        policy = re.search(r'<meta http-equiv="Content-Security-Policy" content="([^"]*)">', out).group(1)
        style = re.search(r'<style>(.*?)</style>', out, re.S).group(1)
        digest = base64.b64encode(hashlib.sha256(style.encode('utf-8')).digest()).decode('ascii')
        self.assertIn("default-src 'none'", policy)
        self.assertIn("style-src 'sha256-%s'" % digest, policy)
        for weak in ('unsafe-inline', 'unsafe-eval', 'data:', '*', 'http'):
            self.assertNotIn(weak, policy)

    def test_print_css_keeps_long_words_and_page_breaks_readable(self):
        style = re.search(r'<style>(.*?)</style>', t02_print.render_sheets(SHEETS), re.S).group(1)
        for rule in ('@page', 'break-before: page', 'white-space: pre-wrap', 'overflow-wrap: anywhere'):
            self.assertIn(rule, style)
        self.assertTrue(style.isascii())

    def test_page_states_the_review_rules_without_claiming_a_pass(self):
        out = t02_print.render_sheets(SHEETS)
        for rule in ('判断须以本页所给原文为准', '每条均为待签项', '打印副本', '手填', '页面本身保持空白', '随机标签'):
            self.assertIn(rule, out)
        for claim in ('已通过', '全部通过', '验收通过', '通过率', '合格', '已签', '签署完成'):
            self.assertNotIn(claim, out)
        for hidden in ('run', 'RUN', '版本', '工作簿', '失败码', '侧别', '答案', '前后'):
            self.assertNotIn(hidden, out)


class EscapingTests(SheetTestCase):
    def test_markup_payloads_are_escaped(self):
        payload = ('<script>alert("x")</script> " onmouseover="alert(1)" \' & '
                   '</pre><style>body{display:none}</style> <img src=x onerror=alert(1)>')
        out = t02_print.render_sheets([make_sheet(payload, 1, payload, [make_row(payload, payload, [payload], [payload])])])
        self.assertStatic(out)
        self.assertNotIn('<script', out)
        self.assertNotIn('onerror=', ''.join(TAG.findall(out)))
        self.assertIn(html.escape(payload, quote=True), out)
        self.assertIn(payload, ''.join(self.parse(out).text))

    def test_control_characters_are_escaped(self):
        text = '甲\r\n乙\x00丙\x0c丁\t戊\x7f己'
        out = t02_print.render_sheets([make_sheet('U-01', 1, text, [make_row('L-01', '合成主张', [], [text])])])
        self.assertEqual(set(RAW_CONTROL.findall(out)), set())
        for reference in ('&#13;\n', '&#0;', '&#12;', '&#9;', '&#127;'):
            self.assertIn(reference, out)

    def test_source_and_quotes_keep_their_line_breaks(self):
        text = '\n首行\n\n第二行  保留空格\n'
        out = t02_print.render_sheets([make_sheet('U-01', 1, text, [make_row('L-01', '合成主张', [], ['引文首段\n引文次段'])])])
        source = re.search(r'<p class="source">(.*?)</p>', out, re.S).group(1)
        self.assertEqual(source, html.escape(text, quote=True))
        quote = re.search(r'<p class="quote">(.*?)</p>', out, re.S).group(1)
        self.assertEqual(quote, html.escape('引文首段\n引文次段', quote=True))
        parser = self.parse(out)
        self.assertEqual(parser.blocks['source'], [[text]])
        self.assertEqual(parser.blocks['quote'], [['引文首段\n引文次段']])
        self.assertEqual(''.join(parser.text).count(text), 1)

    def test_given_text_round_trips_through_a_real_parser(self):
        text = '甲\r\n乙\t丙\x0c丁\n戊'
        parser = self.parse(t02_print.render_sheets([make_sheet('U-01', 1, text, [make_row('L-01', '合成主张', [], [text])])]))
        self.assertEqual(''.join(parser.text).count(text), 2)


class WhitelistTests(SheetTestCase):
    def test_only_whitelisted_fields_reach_the_page(self):
        rows = []
        for index, review in enumerate([
            {'verdict': 'SENTINEL-VERDICT-A', 'answer': 'SENTINEL-ANSWER', 'signed_at': 'SENTINEL-SIGNED', 'score': Exploding()},
            {'verdict': 'SENTINEL-VERDICT-B', 'note': 'SENTINEL-NOTE'},
        ]):
            item = make_row('L-%02d' % index, '合成主张', ['限定'], ['引文'])
            item.update({
                'side': 'SENTINEL-SIDE', 'entry_id': 'SENTINEL-ENTRY', 'run': 'SENTINEL-RUN',
                'version': 'SENTINEL-VERSION', 'before': 'SENTINEL-BEFORE', 'after': 'SENTINEL-AFTER',
                'failure_code': 'SENTINEL-FAILURE', 'workbook': 'SENTINEL-WORKBOOK',
                'source_id': 'SENTINEL-SOURCE', 'unit_review': Exploding(),
            })
            item['review'] = review
            rows.append(item)
        sheet = make_sheet('U-01', 7, '合成原文', rows)
        sheet.update({'run': 'SENTINEL-RUN', 'version': 'SENTINEL-VERSION', 'workbook': 'SENTINEL-WORKBOOK', 'side': 'SENTINEL-SIDE'})
        out = t02_print.render_sheets([sheet])
        self.assertNotIn('SENTINEL', out)
        stripped = {'unit_id': sheet['unit_id'], 'page': sheet['page'], 'text': sheet['text'], 'rows': [
            {'label': item['label'], 'claim': item['claim'], 'qualifiers': item['qualifiers'], 'quotes': item['quotes']}
            for item in rows
        ]}
        self.assertEqual(t02_print.render_sheets([stripped]), out)

    def test_row_shows_only_label_claim_qualifiers_and_quotes(self):
        block = row_blocks(t02_print.render_sheets(SHEETS))[0]
        for shown in ('随机标签：L-01', '合成主张一', '限定甲', '限定乙', '引文一。', '引文二。'):
            self.assertIn(shown, block)
        self.assertNotIn('L-02', block)
        self.assertNotIn('SENTINEL', block)


class OrderTests(SheetTestCase):
    def test_units_keep_input_order_with_sequence_page_and_unit_id(self):
        out = t02_print.render_sheets(SHEETS)
        blocks = unit_blocks(out)
        self.assertEqual(len(blocks), 3)
        for block, (unit_id, page) in zip(blocks, [('U-01', '34'), ('U-02', '35'), ('U-03', '36')]):
            self.assertIn('unit_id：%s' % unit_id, block)
            self.assertIn('物理页：%s' % page, block)
        self.assertEqual(re.findall(r'序号：(\d+)', out), ['1', '2', '3'])
        self.assertEqual([out.index('U-01'), out.index('U-02'), out.index('U-03')], sorted(out.index(uid) for uid in ('U-01', 'U-02', 'U-03')))
        for uid in ('U-01', 'U-02', 'U-03'):
            self.assertEqual(sum(uid in block for block in blocks), 1)

    def test_rows_and_quotes_keep_input_order(self):
        out = t02_print.render_sheets(SHEETS)
        first = unit_blocks(out)[0]
        self.assertEqual([block for block in row_blocks(first)], row_blocks(out)[:2])
        positions = [first.index(needle) for needle in ('L-01', '合成主张一', '引文一。', '引文二。', 'L-02', '合成主张二')]
        self.assertEqual(positions, sorted(positions))

    def test_reordered_input_reorders_output(self):
        out = t02_print.render_sheets(list(reversed(SHEETS)))
        self.assertEqual(re.findall(r'序号：(\d+)', out), ['1', '2', '3'])
        self.assertLess(out.index('U-03'), out.index('U-02'))
        self.assertLess(out.index('U-02'), out.index('U-01'))


class BlankFormTests(SheetTestCase):
    def test_every_row_has_three_blank_boxes_comment_and_signature(self):
        out = t02_print.render_sheets(SHEETS)
        rows = row_blocks(out)
        self.assertEqual(len(rows), 3)
        for block in rows:
            self.assertEqual(block.count('<span class="box"></span>'), 3)
            marks = re.findall(r'<span class="box"></span>([^<]*)', block)
            self.assertEqual([mark.strip() for mark in marks], ['支持', '部分支持', '不支持'])
            self.assertIn('状态：待签', block)
            self.assertIn('<p class="comment">意见：</p>', block)
            self.assertEqual(block.count('<span class="blank"></span>'), 2)
            self.assertIn('签名：', block)
            self.assertIn('日期：', block)

    def test_empty_candidates_require_an_omission_check_and_unit_signature(self):
        out = t02_print.render_sheets(SHEETS)
        blocks = empty_blocks(out)
        self.assertEqual(len(blocks), 1)
        block = blocks[0]
        self.assertIn('核对遗漏', block)
        self.assertEqual([mark.strip() for mark in re.findall(r'<span class="box"></span>([^<]*)', block)],
                         ['有遗漏', '未发现遗漏', '待核'])
        self.assertIn('<p class="comment">意见：</p>', block)
        unit = unit_blocks(out)[1]
        self.assertIn('本单元签署', unit)
        self.assertEqual(unit.count('本单元签署'), 1)
        self.assertEqual(row_blocks(unit), [])

    def test_every_unit_keeps_its_own_signature_block(self):
        out = t02_print.render_sheets(SHEETS)
        for index, block in enumerate(unit_blocks(out), 1):
            self.assertIn('<div class="unit-sign">', block)
            form = block.split('<div class="unit-sign">', 1)[1]
            for piece in [*row_blocks(block), form]:
                self.assertIn('单元 %02d · 第 %d 页' % (index, SHEETS[index-1]['page']), piece)
            self.assertEqual([mark.strip() for mark in re.findall(r'<span class="box"></span>([^<]*)', form)],
                             ['有遗漏', '未发现遗漏', '待核'])
            self.assertIn('<p class="comment">意见：</p>', form)
            self.assertEqual(form.count('<span class="blank"></span>'), 2)
            self.assertIn('本单元签署', block)
            self.assertIn('签名：', block)
            self.assertIn('日期：', block)

    def test_row_without_qualifiers_or_quotes_states_the_absence(self):
        block = row_blocks(t02_print.render_sheets(SHEETS))[1]
        self.assertIn('限定：无', block)
        self.assertIn('（无引文）', block)
        self.assertEqual(re.findall(r'<p class="quote">', block), [])
        self.assertEqual(block.count('<span class="box"></span>'), 3)

    def test_empty_sheets_render_a_valid_document_without_units(self):
        out = t02_print.render_sheets([])
        self.assertStatic(out)
        self.assertEqual(unit_blocks(out), [])
        self.assertEqual(row_blocks(out), [])
        self.assertIn('判断须以本页所给原文为准', out)
        self.parse(out)

    def test_empty_strings_are_shown_as_empty_not_as_a_verdict(self):
        out = t02_print.render_sheets([make_sheet('  ', 1, '', [make_row('', '', [''], [''])])])
        self.assertIn('unit_id：  ', out)
        self.assertIn('随机标签：（空）', out)
        self.assertIn('主张：（空）', out)
        self.assertIn('<li>（空）</li>', out)
        self.assertIn('<p class="source"></p>', out)


class ContractTests(SheetTestCase):
    def test_wrong_types_are_rejected_without_stringifying(self):
        def mutate(change):
            sheets = copy.deepcopy(SHEETS)
            change(sheets)
            return sheets

        cases = [
            ('unit not dict', mutate(lambda s: s.append('x')), TypeError),
            ('unit_id', mutate(lambda s: s[0].update(unit_id=7)), TypeError),
            ('page str', mutate(lambda s: s[0].update(page='34')), TypeError),
            ('page bool', mutate(lambda s: s[0].update(page=True)), TypeError),
            ('text', mutate(lambda s: s[0].update(text=None)), TypeError),
            ('rows', mutate(lambda s: s[0].update(rows={})), TypeError),
            ('row not dict', mutate(lambda s: s[0]['rows'].append(None)), TypeError),
            ('label bytes', mutate(lambda s: s[0]['rows'][0].update(label=b'L')), TypeError),
            ('claim object', mutate(lambda s: s[0]['rows'][0].update(claim=Exploding())), TypeError),
            ('qualifiers str', mutate(lambda s: s[0]['rows'][0].update(qualifiers='限定')), TypeError),
            ('qualifier object', mutate(lambda s: s[0]['rows'][0].update(qualifiers=[Exploding()])), TypeError),
            ('quotes tuple', mutate(lambda s: s[0]['rows'][0].update(quotes=('引文',))), TypeError),
            ('quote object', mutate(lambda s: s[0]['rows'][0].update(quotes=[Exploding()])), TypeError),
        ]
        for name, sheets, error in cases:
            with self.subTest(name):
                with self.assertRaises(error):
                    t02_print.render_sheets(sheets)
        for value in (tuple(SHEETS), SHEETS[0], None):
            with self.subTest(value=type(value).__name__):
                with self.assertRaises(TypeError):
                    t02_print.render_sheets(value)

    def test_missing_fields_are_rejected(self):
        for key in ('unit_id', 'page', 'text', 'rows'):
            with self.subTest(key):
                sheets = copy.deepcopy(SHEETS)
                del sheets[0][key]
                with self.assertRaisesRegex(ValueError, key):
                    t02_print.render_sheets(sheets)
        for key in ('label', 'claim', 'qualifiers', 'quotes'):
            with self.subTest(key):
                sheets = copy.deepcopy(SHEETS)
                del sheets[0]['rows'][0][key]
                with self.assertRaisesRegex(ValueError, key):
                    t02_print.render_sheets(sheets)


class PurityTests(SheetTestCase):
    def test_render_does_no_io_is_repeatable_and_keeps_the_input(self):
        before = copy.deepcopy(SHEETS)
        guard = AssertionError('renderer must not touch files or the network')
        with mock.patch('builtins.open', side_effect=guard), \
                mock.patch('io.open', side_effect=guard), \
                mock.patch('socket.socket', side_effect=guard), \
                mock.patch('socket.create_connection', side_effect=guard):
            first = t02_print.render_sheets(SHEETS)
            second = t02_print.render_sheets(SHEETS)
        self.assertEqual(first, second)
        self.assertEqual(SHEETS, before)
        self.assertNotIn('SENTINEL', first)


if __name__ == '__main__':
    unittest.main()
