import hashlib
import json
import os
import tempfile
import unittest
from pathlib import Path

from scripts.b20.verify_chapter import load_example, read, unique


class ExampleFileConstraintTests(unittest.TestCase):
    def setUp(self):
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.root = Path(temp.name)

    def test_read_accepts_valid_utf8_and_matching_sha(self):
        path = self.root / "valid.txt"
        text = "合法 UTF-8 合成内容"
        data = text.encode("utf-8")
        path.write_bytes(data)
        self.assertEqual(read(path), text)
        self.assertEqual(read(path, hashlib.sha256(data).hexdigest()), text)

    def test_read_rejects_bad_sha_and_invalid_utf8(self):
        path = self.root / "sample.txt"
        data = "合成内容".encode("utf-8")
        path.write_bytes(data)
        with self.assertRaisesRegex(ValueError, "摘要不符"):
            read(path, hashlib.sha256(data + b"x").hexdigest())
        path.write_bytes(b"\xff")
        with self.assertRaises(UnicodeDecodeError):
            read(path)

    def test_load_example_rejects_empty_and_invalid_names(self):
        for key in ("", "../atlas", "unknown"):
            with self.subTest(key=key), self.assertRaisesRegex(ValueError, "未知样例"):
                load_example(key)

    def test_read_rejects_oversize_directory_and_hardlink(self):
        oversize = self.root / "oversize.bin"
        oversize.write_bytes(b"x" * ((1 << 20) + 1))
        source = self.root / "source.txt"
        source.write_bytes(b"ok")
        os.link(source, self.root / "alias.txt")
        for path in (oversize, self.root, source):
            with self.subTest(path=path.name), self.assertRaisesRegex(ValueError, "文件类型、链接或大小不符"):
                read(path)

    def test_json_duplicate_keys_cannot_bypass_unique(self):
        for text in ('{"a": 1, "a": 2}', '{"outer": {"a": 1, "a": 2}}'):
            with self.subTest(text=text), self.assertRaisesRegex(ValueError, "JSON 字段重复"):
                json.loads(text, object_pairs_hook=unique)


if __name__ == "__main__":
    unittest.main()
