import copy
import hashlib
import json
import unittest

from scripts.b20.chapter_evidence import check_evidence


def sha(value):
    return hashlib.sha256(value.encode('utf-8')).hexdigest()


def make_source(source_id, title, lines):
    pages = [lines, []]
    text = '\n'.join(lines)
    page_sha = sha(text)
    return {
        'run': 'demo-' + source_id,
        'scope': {
            'id': source_id, 'display_name': title, 'example': 'demo', 'kind': 'authored-1',
            'source_sha256': sha(json.dumps(pages, ensure_ascii=False, separators=(',', ':'))),
        },
        'pages': [
            {'page': 1, 'text': text, 'sha': page_sha, 'text_sha': page_sha, 'warnings': []},
            {'page': 2, 'text': '', 'sha': sha(''), 'text_sha': sha(''), 'warnings': []},
        ],
    }


def make_data():
    return {
        'sources': [make_source('x', '例', ['甲', '乙']), make_source('y', '副', ['甲', '丙'])],
        'candidates': [{
            'run': 'demo-x', 'page': 1, 'page_sha': sha('甲\n乙'), 'atom': 'r',
            'request': 'demo-x-1', 'unit': 'demo-x-1', 'kind': 'statement',
            'concept': 'c1', 'name': '名称', 'text': '乙', 'ordinal': 1,
            'conditions': [], 'measure': None,
            'evidence': [{'id': 'r', 'start': 4, 'end': 7, 'quote': '乙', 'relation': 'supports'}],
        }],
        'rejected': [],
    }


class ChapterEvidenceTest(unittest.TestCase):
    def test_valid_and_reject_mutations(self):
        book = {
            'sources': [
                {'id': 'x', 'title': '例', 'pages': [['甲', '乙'], []]},
                {'id': 'y', 'title': '副', 'pages': [['甲', '丙'], []]},
            ],
            'candidates': [{
                'id': 'r', 'source': 'x', 'page': 1, 'line': 2, 'name': '名称',
                'concept': 'c1', 'text': '乙', 'conditions': [], 'exceptions': [],
                'period': '', 'quantity': None,
            }],
            'failures': [],
        }
        data = make_data()
        check_evidence(book, 'demo', copy.deepcopy(data))
        unsupported, located = copy.deepcopy(book), copy.deepcopy(data)
        unsupported['candidates'][0]['text'] = located['candidates'][0]['text'] = '另一种说法'
        check_evidence(unsupported, 'demo', located)
        mutations = [
            ('text', lambda d: d['candidates'][0].update(text='甲')),
            ('page_text', lambda d: d['sources'][0]['pages'][0].update(text='甲\n丙')),
            ('source', lambda d: d['candidates'][0].update(run='demo-y')),
            ('source_order', lambda d: d['sources'].reverse()),
            ('source_sha', lambda d: d['sources'][0]['scope'].update(source_sha256=sha(''))),
            ('quote', lambda d: d['candidates'][0]['evidence'][0].update(quote='丙')),
            ('offset', lambda d: d['candidates'][0]['evidence'][0].update(end=6)),
            ('empty_page', lambda d: d['sources'][0]['pages'].pop()),
            ('evidence', lambda d: d['candidates'][0].update(evidence=[])),
        ]
        for name, mutate in mutations:
            with self.subTest(name=name):
                bad = copy.deepcopy(data)
                mutate(bad)
                with self.assertRaises(ValueError):
                    check_evidence(book, 'demo', bad)


if __name__ == '__main__':
    unittest.main()
