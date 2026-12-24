import unittest

from scripts.check_study_markdown import scan


class StudyMarkdownTests(unittest.TestCase):
    def test_legacy_source_navigation_and_template_fields_fail(self):
        legacy = """## 讲义.pdf · 物理页 5
[[讲义.pdf#page=5|查看原页]]
- 例子。[查看原文](知识/例子.md#^nt-7) ^nt-7
  - 限定条件：晴天。
  - 数值：20。
  - 测量条件：室内。
"""
        counts = scan(legacy)
        self.assertEqual(counts["source_headings"], 1)
        self.assertEqual(counts["blocks"], 1)
        self.assertEqual(counts["labels"], 3)
        self.assertEqual(counts["pdf_links"], 1)
        self.assertGreater(counts["technical"], 0)
        self.assertGreater(scan("<!-- ^nt-x -->")["technical"], 0)

    def test_chinese_pages_and_filenames_next_to_chinese_text(self):
        self.assertEqual(scan("第九至十一页")["physical_pages"], 1)
        self.assertEqual(scan("图.JPEG和笔记.markdown及资料.html")["technical"], 3)
        self.assertFalse(any(scan("front-end 和 count-based").values()))

    def test_html_tags_are_not_math_comparisons(self):
        self.assertEqual(scan("若 a < b 且 b > c，不能确定 a 与 c 的顺序。")["technical"], 0)
        self.assertEqual(scan('<span hidden>文字</span>')["technical"], 2)

    def test_multiline_html_tags_are_rejected(self):
        self.assertEqual(scan('<img\nsrc="x">')["technical"], 1)
        self.assertEqual(scan('<br\n />')["technical"], 1)

    def test_legitimate_numbers_math_and_knowledge_links_pass(self):
        self.assertFalse(any(scan("## 第 2 章\n2026 年，$10^{-6}$ m。[[长度单位]]").values()))
