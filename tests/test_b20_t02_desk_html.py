"""Synthetic HTML/CSP contract tests for scripts.b20.t02_desk.render."""

import base64
import copy
import hashlib
import json
import re
import unittest
from html.parser import HTMLParser

from scripts.b20 import t02_desk


VOID_TAGS = {
    "area", "base", "br", "col", "embed", "hr", "img", "input", "link",
    "meta", "param", "source", "track", "wbr",
}
URL_ATTRIBUTES = {
    "action", "archive", "background", "cite", "classid", "codebase", "data",
    "formaction", "href", "icon", "imagesrcset", "longdesc", "manifest", "ping",
    "poster", "profile", "src", "srcset", "usemap", "xlink:href", "xmlns",
}
RESOURCE_TAGS = {
    "applet", "audio", "base", "embed", "frame", "frameset", "iframe", "img",
    "link", "object", "picture", "source", "track", "video",
}
REQUIRED_NODES = {
    "search": "input", "filter": "select", "list": "nav",
    "result-count": "span", "progress": "span", "record": "h2",
    "evidence": "article", "prev": "button", "next": "button",
    "decision": "select", "reason": "textarea", "count": "span",
    "feedback": "p", "export": "button", "import": "button", "file": "input",
    "editor": "fieldset", "inspector": "section", "workspace": "main",
    "menu": "details", "top": None,
}
HOSTILE = (
    "恶意</script><ScRiPt>alert(1)</script><!--<script>x</script>-->"
    "& 中文 😀 𠀀 &amp;"
)
SCRIPT_FORBIDDEN = (
    ("HTML string rendering", r"\b(?:innerHTML|outerHTML|insertAdjacentHTML)\b|"
                               r"\bdocument\.write(?:ln)?\b|\bcreateContextualFragment\b"),
    ("network request", r"\b(?:fetch|XMLHttpRequest|WebSocket|EventSource|importScripts)\b|"
                        r"\bnavigator\.sendBeacon\b"),
    ("persistent storage", r"\b(?:localStorage|sessionStorage|indexedDB)\b|\bdocument\.cookie\b"),
    ("dynamic style", r"\.style\b|setAttribute\s*\(\s*['\"]style['\"]"),
    ("dynamic event handler", r"\.on[a-z]+\s*=|setAttribute\s*\(\s*['\"]on"),
    ("dynamic code", r"\beval\s*\(|\bnew\s+Function\b"),
)


class Node:
    __slots__ = ("tag", "attrs", "children", "parent")

    def __init__(self, tag, attrs, parent):
        self.tag = tag
        self.attrs = attrs
        self.children = []
        self.parent = parent

    def elements(self):
        for child in self.children:
            if isinstance(child, Node):
                yield child
                yield from child.elements()

    def text(self):
        return "".join(child.text() if isinstance(child, Node) else child
                       for child in self.children)


class Document(HTMLParser):
    """Build a small element tree while parsing with the stdlib HTML rules."""

    def __init__(self, markup):
        super().__init__(convert_charrefs=True)
        self.root = Node("#document", {}, None)
        self.stack = [self.root]
        self.nodes = []
        self.feed(markup)
        self.close()
        if self.stack != [self.root]:
            raise AssertionError("unclosed elements: %s" % [node.tag for node in self.stack[1:]])

    def _add(self, tag, attrs, *, push):
        names = [name for name, _ in attrs]
        if len(names) != len(set(names)):
            raise AssertionError("duplicate attribute on %s" % tag)
        node = Node(tag, dict(attrs), self.stack[-1])
        self.stack[-1].children.append(node)
        self.nodes.append(node)
        if push and tag not in VOID_TAGS:
            self.stack.append(node)
        return node

    def handle_starttag(self, tag, attrs):
        self._add(tag, attrs, push=True)

    def handle_startendtag(self, tag, attrs):
        self._add(tag, attrs, push=False)

    def handle_endtag(self, tag):
        if tag in VOID_TAGS:
            return
        if len(self.stack) == 1 or self.stack[-1].tag != tag:
            raise AssertionError("unbalanced closing tag: %s" % tag)
        self.stack.pop()

    def handle_data(self, data):
        self.stack[-1].children.append(data)

    def by_tag(self, tag):
        return [node for node in self.nodes if node.tag == tag]

    def by_id(self, node_id):
        found = [node for node in self.nodes if node.attrs.get("id") == node_id]
        if len(found) != 1:
            raise AssertionError("expected one #%s, found %d" % (node_id, len(found)))
        return found[0]


def _digest(text):
    return hashlib.sha256(text.encode("utf-8")).hexdigest()


def _passage(page, page_text, quote, relation=None):
    raw = page_text.encode("utf-8")
    needle = quote.encode("utf-8")
    start = raw.index(needle)
    result = {
        "page": page,
        "start": start,
        "end": start + len(needle),
        "quote": quote,
        "sha256": hashlib.sha256(needle).hexdigest(),
    }
    if relation is not None:
        result["relation"] = relation
    return result


def make_desk():
    page34 = "合成原页 34：" + HOSTILE + "。"
    page35 = "合成原页 35：甲证据，乙证据，丙证据。"
    return {
        "binding": {
            "workbook_id": "WB-SYNTHETIC-01",
            "workbook_sha256": _digest("workbook"),
            "reference_sha256": _digest("reference"),
            "errata_sha256": _digest("errata"),
            "trace_sha256": _digest("trace"),
            "source_sha256": _digest("source"),
        },
        "pages": {"34": page34, "35": page35},
        "items": [
            {
                "id": "A001",
                "item_sha256": _digest("A001"),
                "page": 34,
                "classification": "critical",
                "gap": True,
                "covered": False,
                "failed_checks": [HOSTILE],
                "claim": "生效主张：" + HOSTILE,
                "original_claim": "原主张：" + HOSTILE,
                "errata_reason": "勘误理由：" + HOSTILE,
                "conditions": [HOSTILE],
                "units": ["%"],
                "exceptions": ["无"],
                "unknowns": ["待核"],
                "passages": [_passage(34, page34, HOSTILE)],
                "candidate_ids": ["C1"],
            },
            {
                "id": "A002",
                "item_sha256": _digest("A002"),
                "page": 35,
                "classification": "necessary",
                "gap": False,
                "covered": True,
                "failed_checks": [],
                "claim": "第二条合成主张",
                "original_claim": None,
                "errata_reason": None,
                "conditions": [],
                "units": ["mg"],
                "exceptions": [],
                "unknowns": [],
                "passages": [_passage(35, page35, "甲证据")],
                "candidate_ids": ["C2"],
            },
        ],
        "candidates": {
            "C1": {
                "claim": "候选主张：" + HOSTILE,
                "qualifiers": [HOSTILE],
                "measurement": None,
                "failed_checks": ["检查"],
                "failed_metrics": ["指标"],
                "evidence": [
                    _passage(35, page35, "甲证据", "supports"),
                    _passage(35, page35, "乙证据", "refutes"),
                ],
            },
            "C2": {
                "claim": "候选二",
                "qualifiers": [],
                "measurement": {"value": 12.5, "unit": "mg", "conditions": ["合成"]},
                "failed_checks": [],
                "failed_metrics": [],
                "evidence": [_passage(35, page35, "丙证据", "qualifies")],
            },
        },
    }


def _outside_json_whitespace(text):
    inside = escaped = False
    spaces = []
    for char in text:
        if inside:
            if escaped:
                escaped = False
            elif char == "\\":
                escaped = True
            elif char == '"':
                inside = False
        elif char == '"':
            inside = True
        elif char.isspace():
            spaces.append(char)
    if inside or escaped:
        raise AssertionError("unterminated JSON string")
    return "".join(spaces)


def _csp_directives(content):
    directives = {}
    for part in content.split(";"):
        words = part.split()
        if not words:
            continue
        name = words[0].lower()
        if name in directives:
            raise AssertionError("duplicate CSP directive: %s" % name)
        directives[name] = words[1:]
    return directives


def _csp_hash(text):
    digest = base64.b64encode(hashlib.sha256(text.encode("utf-8")).digest()).decode("ascii")
    return "'sha256-%s'" % digest


def _options(select):
    return [node for node in select.elements() if node.tag == "option"]


def _selected_value(select):
    options = _options(select)
    selected = [node for node in options if "selected" in node.attrs]
    if len(selected) > 1:
        raise AssertionError("multiple selected options")
    chosen = selected[0] if selected else (options[0] if options else None)
    return chosen.attrs.get("value", "") if chosen is not None else None


def _is_descendant(ancestor, node):
    current = node.parent
    while current is not None:
        if current is ancestor:
            return True
        current = current.parent
    return False


class DeskHTMLTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.desk = make_desk()
        cls.raw = t02_desk.render(cls.desk)
        cls.markup = cls.raw.decode("utf-8")
        cls.doc = Document(cls.markup)
        cls.scripts = cls.doc.by_tag("script")
        cls.data_script = cls.doc.by_id("desk-data")
        cls.app_scripts = [node for node in cls.scripts if node is not cls.data_script]

    def test_render_is_deterministic_pure_bytes(self):
        desk = make_desk()
        before = copy.deepcopy(desk)
        first = t02_desk.render(desk)
        second = t02_desk.render(desk)
        self.assertIs(type(first), bytes)
        self.assertEqual(first, second)
        self.assertEqual(first, self.raw)
        self.assertEqual(desk, before)

    def test_data_island_is_compact_reversible_and_isolates_hostile_text(self):
        node = self.data_script
        self.assertEqual(node.tag, "script")
        self.assertEqual(node.attrs.get("type"), "application/json")
        self.assertEqual(node.attrs.get("id"), "desk-data")
        data = node.text()
        self.assertEqual(json.loads(data), self.desk)
        self.assertEqual(_outside_json_whitespace(data), "")
        for marker in "<>&":
            self.assertNotIn(marker, data)
        lowered = data.lower()
        self.assertNotIn("</script", lowered)
        self.assertNotIn("<!--", data)
        self.assertNotIn("-->", data)
        parsed = json.loads(data)
        self.assertEqual(parsed["items"][0]["claim"], "生效主张：" + HOSTILE)
        self.assertEqual(parsed["candidates"]["C1"]["claim"], "候选主张：" + HOSTILE)
        self.assertIn("中文", parsed["pages"]["34"])
        self.assertIn("😀", parsed["pages"]["34"])

    def test_only_two_scripts_are_inline_and_the_app_script_ends_the_body(self):
        self.assertEqual(len(self.scripts), 2)
        self.assertEqual(len(self.app_scripts), 1)
        app = self.app_scripts[0]
        self.assertIs(self.scripts[0], self.data_script)
        for script in self.scripts:
            self.assertNotIn("src", script.attrs)
        self.assertNotEqual(app.attrs.get("type"), "application/json")
        bodies = self.doc.by_tag("body")
        self.assertEqual(len(bodies), 1)
        body_elements = [child for child in bodies[0].children if isinstance(child, Node)]
        self.assertIs(body_elements[-1], app)
        self.assertLess(self.doc.nodes.index(self.data_script), self.doc.nodes.index(app))

        source = app.text()
        self.assertRegex(source, r"\bconst\s+desk\s*=\s*JSON\.parse\s*\(")
        self.assertIn("DraftCodec", source)
        self.assertRegex(source, r"\bfunction\s+showEvidence\s*\(\s*root\s*,\s*desk\s*,\s*item\s*\)")
        self.assertNotRegex(source, r"(?m)^\s*(?:import|export)\s")
        self.assertNotRegex(source, r"\brequire\s*\(")

    def test_csp_hashes_recompute_and_policy_denies_network_inline(self):
        metas = [node for node in self.doc.by_tag("meta")
                 if node.attrs.get("http-equiv", "").lower() == "content-security-policy"]
        self.assertEqual(len(metas), 1)
        content = metas[0].attrs["content"]
        policy = _csp_directives(content)
        self.assertEqual(policy.get("default-src"), ["'none'"])
        self.assertEqual(policy.get("base-uri"), ["'none'"])
        self.assertEqual(policy.get("form-action"), ["'none'"])

        styles = self.doc.by_tag("style")
        self.assertEqual(len(styles), 1)
        app = self.app_scripts[0]
        script_hash = _csp_hash(app.text())
        style_hash = _csp_hash(styles[0].text())
        self.assertEqual(policy.get("script-src"), [script_hash])
        self.assertEqual(policy.get("style-src"), [style_hash])
        self.assertNotIn("'unsafe-inline'", content.lower())
        for tokens in policy.values():
            for token in tokens:
                lower = token.lower()
                self.assertNotIn(lower, {"*", "'unsafe-inline'", "'unsafe-eval'", "'unsafe-hashes'"})
                self.assertFalse(lower.startswith(("http:", "https:", "data:", "blob:")))

    def test_required_nodes_are_unique_with_the_fixed_tags(self):
        ids = [node.attrs["id"] for node in self.doc.nodes if "id" in node.attrs]
        self.assertEqual(len(ids), len(set(ids)))
        for node_id, tag in REQUIRED_NODES.items():
            node = self.doc.by_id(node_id)
            if tag is not None:
                self.assertEqual(node.tag, tag, node_id)

    def test_controls_options_and_menu_expose_the_contract(self):
        search = self.doc.by_id("search")
        self.assertEqual(search.attrs.get("type"), "search")
        self.assertEqual(self.doc.by_id("prev").tag, "button")
        self.assertEqual(self.doc.by_id("next").tag, "button")

        filter_values = [option.attrs.get("value") for option in _options(self.doc.by_id("filter"))]
        self.assertEqual(filter_values, ["all", "gaps", "unmapped", "todo", "edited"])
        self.assertEqual(_selected_value(self.doc.by_id("filter")), "all")
        decision_values = [option.attrs.get("value") for option in _options(self.doc.by_id("decision"))]
        self.assertEqual(decision_values, ["", "accept", "accept_with_changes", "reject"])
        self.assertEqual(_selected_value(self.doc.by_id("decision")), "")

        self.assertEqual(self.doc.by_id("reason").attrs.get("maxlength"), "2000")
        self.assertEqual(self.doc.by_id("feedback").attrs.get("role"), "status")
        self.assertEqual(self.doc.by_id("file").attrs.get("type"), "file")
        self.assertIn("hidden", self.doc.by_id("file").attrs)
        self.assertIn("open", self.doc.by_id("menu").attrs)
        self.assertEqual(self.doc.by_id("export").tag, "button")
        self.assertEqual(self.doc.by_id("import").tag, "button")

    def test_workspace_inspector_and_menu_relationships(self):
        workspace = self.doc.by_id("workspace")
        for node_id in ("record", "evidence"):
            self.assertTrue(_is_descendant(workspace, self.doc.by_id(node_id)), node_id)
        inspector = self.doc.by_id("inspector")
        editor = self.doc.by_id("editor")
        self.assertTrue(_is_descendant(inspector, editor))
        for node_id in ("decision", "reason", "count"):
            self.assertTrue(_is_descendant(editor, self.doc.by_id(node_id)), node_id)

        menu = self.doc.by_id("menu")
        summaries = [node for node in menu.elements() if node.tag == "summary"]
        self.assertEqual(len(summaries), 1)
        count = self.doc.by_id("result-count")
        summary = summaries[0]
        self.assertTrue(_is_descendant(summary, count))
        self.assertEqual(summary.text().strip(), count.text().strip())

    def test_static_markup_is_inert_and_has_no_outbound_urls(self):
        for node in self.doc.nodes:
            self.assertNotIn(node.tag, RESOURCE_TAGS, node.tag)
            for name, value in node.attrs.items():
                self.assertFalse(name.startswith("on"), "%s[%s]" % (node.tag, name))
                self.assertNotIn(name, {"style", "srcdoc"}, "%s[%s]" % (node.tag, name))
                if name in URL_ATTRIBUTES:
                    allowed_fragment = name == "href" and value and value.startswith("#")
                    self.assertTrue(allowed_fragment, "%s[%s]=%r" % (node.tag, name, value))
            if node.tag == "meta" and node.attrs.get("http-equiv", "").lower() == "refresh":
                self.fail("meta refresh is not allowed")
        styles = self.doc.by_tag("style")
        self.assertEqual(len(styles), 1)
        css = styles[0].text().lower()
        self.assertNotIn("@import", css)
        self.assertNotIn("url(", css)

    def test_inline_script_avoids_html_network_storage_and_dynamic_apis(self):
        source = self.app_scripts[0].text()
        for label, pattern in SCRIPT_FORBIDDEN:
            with self.subTest(label=label):
                self.assertIsNone(re.search(pattern, source, re.I), label)


if __name__ == "__main__":
    unittest.main()
