//! 学习稿的显式双链、块编号与 ATX 标题词法扫描。
//!
//! 本模块只做有界词法识别：目标到路径、断链与重复标题的语义判断留给父模块。
//! 普通 Markdown 不在这里扩展；只有显式双链、行尾块编号与 ATX 标题会被记录。

use std::collections::HashMap;

use super::{CANDIDATE_INVALID, Refusal};

const MAX_TOKEN_BYTES: usize = 1024;
const MAX_COUNT: usize = 32768;

#[derive(Debug)]
pub(super) struct Parsed<'a> {
    pub(super) targets: std::collections::BTreeSet<&'a str>,
    pub(super) blocks: std::collections::BTreeMap<&'a str, usize>,
    pub(super) headings: std::collections::BTreeMap<String, usize>,
}

pub(super) fn parse(text: &str) -> Result<Parsed<'_>, Refusal> {
    let mut parsed = Parsed {
        targets: std::collections::BTreeSet::new(),
        blocks: std::collections::BTreeMap::new(),
        headings: std::collections::BTreeMap::new(),
    };
    let mut link_count = 0usize;
    let mut block_count = 0usize;
    let mut heading_count = 0usize;
    let mut fence: Option<Fence> = None;

    for line in text.lines() {
        if let Some(open) = fence {
            if fence_closes(line, open) {
                fence = None;
            }
            continue;
        }
        if let Some(open) = fence_open(line) {
            fence = Some(open);
            continue;
        }
        if indentation(line).0 >= 4 {
            continue;
        }

        let (content, block) = split_block_id(line);
        if let Some(id) = block {
            block_count += 1;
            if block_count > MAX_COUNT {
                return Err(invalid("块编号超过每笔记 32768 次上限"));
            }
            if id.len() > MAX_TOKEN_BYTES {
                return Err(invalid("块编号超过 1024 字节上限"));
            }
            *parsed.blocks.entry(id).or_insert(0) += 1;
        }

        if crate::audit_model::heading_level(line) > 0 {
            heading_count += 1;
            if heading_count > MAX_COUNT {
                return Err(invalid("ATX 标题超过每笔记 32768 次上限"));
            }
            let title = crate::audit_model::heading_title(content);
            *parsed.headings.entry(title).or_insert(0) += 1;
        }

        scan_links(line, &mut parsed, &mut link_count)?;
    }
    Ok(parsed)
}

#[derive(Clone, Copy)]
struct Fence {
    marker: u8,
    length: usize,
}

fn indentation(line: &str) -> (usize, usize) {
    let bytes = line.as_bytes();
    let mut index = 0usize;
    let mut columns = 0usize;
    while index < bytes.len() {
        match bytes[index] {
            b' ' => {
                columns += 1;
                index += 1;
            }
            b'\t' => {
                columns = (columns / 4 + 1) * 4;
                index += 1;
            }
            _ => break,
        }
    }
    (columns, index)
}

fn fence_open(line: &str) -> Option<Fence> {
    let (columns, offset) = indentation(line);
    if columns > 3 {
        return None;
    }
    let rest = &line[offset..];
    let bytes = rest.as_bytes();
    let marker = *bytes.first()?;
    if marker != b'`' && marker != b'~' {
        return None;
    }
    let length = bytes.iter().take_while(|byte| **byte == marker).count();
    if length < 3 {
        return None;
    }
    if marker == b'`' && rest[length..].as_bytes().contains(&b'`') {
        return None;
    }
    Some(Fence { marker, length })
}

fn fence_closes(line: &str, fence: Fence) -> bool {
    let (columns, offset) = indentation(line);
    if columns > 3 {
        return false;
    }
    let rest = &line[offset..];
    let bytes = rest.as_bytes();
    let length = bytes
        .iter()
        .take_while(|byte| **byte == fence.marker)
        .count();
    if length < fence.length {
        return false;
    }
    rest[length..]
        .bytes()
        .all(|byte| byte == b' ' || byte == b'\t')
}

fn split_block_id(line: &str) -> (&str, Option<&str>) {
    let trimmed = line.trim_end();
    let bytes = trimmed.as_bytes();
    let mut start = bytes.len();
    while start > 0 && is_block_id_byte(bytes[start - 1]) {
        start -= 1;
    }
    if start == bytes.len() || start == 0 {
        return (line, None);
    }
    let caret = start - 1;
    if bytes[caret] != b'^' {
        return (line, None);
    }
    let prefix = &trimmed[..caret];
    if prefix.trim().is_empty() || !prefix.chars().next_back().is_some_and(char::is_whitespace) {
        return (line, None);
    }
    (prefix.trim_end(), Some(&trimmed[start..]))
}

fn is_block_id_byte(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || byte == b'-'
}

fn scan_links<'a>(
    line: &'a str,
    parsed: &mut Parsed<'a>,
    link_count: &mut usize,
) -> Result<(), Refusal> {
    let bytes = line.as_bytes();
    if !line.contains("[[") {
        return Ok(());
    }
    let runs = backtick_runs(line)?;
    let mut next_same = vec![None; runs.len()];
    let mut last = HashMap::new();
    for index in (0..runs.len()).rev() {
        next_same[index] = last.insert(runs[index].1, index);
    }

    let mut cursor = 0usize;
    let mut run_index = 0usize;
    while cursor < bytes.len() {
        while run_index < runs.len() && runs[run_index].0 < cursor {
            run_index += 1;
        }
        if run_index < runs.len() && runs[run_index].0 == cursor {
            let length = runs[run_index].1;
            if let Some(close) = next_same[run_index] {
                cursor = runs[close].0 + runs[close].1;
                run_index = close + 1;
            } else {
                cursor += length;
                run_index += 1;
            }
            continue;
        }
        match bytes[cursor] {
            b'\\' => {
                let start = cursor;
                while cursor < bytes.len() && bytes[cursor] == b'\\' {
                    cursor += 1;
                }
                if (cursor - start) % 2 == 1
                    && cursor < bytes.len()
                    && matches!(bytes[cursor], b'[' | b']' | b'!' | b'`')
                {
                    cursor += 1;
                }
            }
            b'!' if cursor + 2 < bytes.len()
                && bytes[cursor + 1] == b'['
                && bytes[cursor + 2] == b'[' =>
            {
                cursor = parse_link(line, cursor + 1, parsed, link_count)?;
            }
            b'[' if cursor + 1 < bytes.len() && bytes[cursor + 1] == b'[' => {
                cursor = parse_link(line, cursor, parsed, link_count)?;
            }
            _ => cursor += 1,
        }
    }
    Ok(())
}

fn backtick_runs(line: &str) -> Result<Vec<(usize, usize)>, Refusal> {
    let bytes = line.as_bytes();
    let mut runs = Vec::new();
    let mut cursor = 0usize;
    while cursor < bytes.len() {
        if bytes[cursor] == b'`' {
            let start = cursor;
            while cursor < bytes.len() && bytes[cursor] == b'`' {
                cursor += 1;
            }
            if runs.len() >= MAX_COUNT {
                return Err(invalid("单行代码分隔符过多"));
            }
            runs.push((start, cursor - start));
        } else {
            cursor += 1;
        }
    }
    Ok(runs)
}

fn parse_link<'a>(
    line: &'a str,
    open: usize,
    parsed: &mut Parsed<'a>,
    link_count: &mut usize,
) -> Result<usize, Refusal> {
    let bytes = line.as_bytes();
    let start = open + 2;
    let mut cursor = start;
    let close = loop {
        if cursor + 1 >= bytes.len() {
            return Err(invalid("双链缺少闭合 ]]"));
        }
        match bytes[cursor] {
            b'\\' => cursor += 2,
            b'[' if bytes[cursor + 1] == b'[' => {
                return Err(invalid("不支持嵌套双链"));
            }
            b']' if bytes[cursor + 1] == b']' => break cursor,
            _ => cursor += 1,
        }
    };
    let target = target_of(&line[start..close]).trim();
    if target.is_empty() {
        return Err(invalid("双链目标为空"));
    }
    if target.len() > MAX_TOKEN_BYTES {
        return Err(invalid("双链目标超过 1024 字节上限"));
    }
    *link_count += 1;
    if *link_count > MAX_COUNT {
        return Err(invalid("双链超过每笔记 32768 次上限"));
    }
    parsed.targets.insert(target);
    Ok(close + 2)
}

pub(super) fn target_of(inner: &str) -> &str {
    let bytes = inner.as_bytes();
    let Some(pipe) = bytes.iter().position(|byte| *byte == b'|') else {
        return inner;
    };
    let mut backslashes = 0usize;
    let mut cursor = pipe;
    while cursor > 0 && bytes[cursor - 1] == b'\\' {
        backslashes += 1;
        cursor -= 1;
    }
    let end = if backslashes % 2 == 1 { pipe - 1 } else { pipe };
    &inner[..end]
}

fn invalid(message: &str) -> Refusal {
    Refusal::new(CANDIDATE_INVALID, message)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_explicit_links_blocks_and_headings() {
        let text = concat!(
            "# 第一章\n\n",
            "## 页码 ^read-34\n\n",
            "正文 [[笔记]] [[ 笔记#^id | 别名]] [[#^id]] ![[图.png|200]] [[表\\|别名]]\n\n",
            "段落 ^p-1\n",
            "重复 ^p-1\n",
        );
        let parsed = parse(text).unwrap();
        assert_eq!(parsed.targets.len(), 5);
        assert!(parsed.targets.contains("笔记"));
        assert!(parsed.targets.contains("笔记#^id"));
        assert!(parsed.targets.contains("#^id"));
        assert!(parsed.targets.contains("图.png"));
        assert!(parsed.targets.contains("表"));
        assert_eq!(parsed.blocks.get("read-34").copied(), Some(1));
        assert_eq!(parsed.blocks.get("p-1").copied(), Some(2));
        assert_eq!(parsed.headings.get("第一章").copied(), Some(1));
        assert_eq!(parsed.headings.get("页码").copied(), Some(1));
    }

    #[test]
    fn skips_code_and_escaped_brackets_but_keeps_real_targets() {
        let text = concat!(
            "`[[假一]]` 和 ``[[假二]]``\n",
            "\\[[假三]] \\\\[[真一]]\n",
            "`未配对 [[真二]]\n",
            "```\n[[假四]] ^fake-1\n```\n",
            "~~~text\n[[假五]] ^fake-2\n~~~\n",
            "    [[假六]] ^fake-3\n",
            "正文 ^real-block\n",
        );
        let parsed = parse(text).unwrap();
        assert_eq!(parsed.targets.len(), 2);
        assert!(parsed.targets.contains("真一"));
        assert!(parsed.targets.contains("真二"));
        assert_eq!(parsed.blocks.get("real-block").copied(), Some(1));
        assert_eq!(parsed.blocks.len(), 1);
    }

    #[test]
    fn block_ids_need_a_boundary_and_the_line_end() {
        let parsed = parse("^alone\nfoo^attached\ntext ^id tail\nfoo ^ok\n").unwrap();
        assert_eq!(parsed.blocks.len(), 1);
        assert!(!parsed.blocks.contains_key("alone"));
        assert_eq!(parsed.blocks.get("ok").copied(), Some(1));
    }

    #[test]
    fn handles_crlf_trailing_space_and_heading_block_ids() {
        let parsed = parse("# 标题 ^h-1  \r\n\r\n正文 ^b-1\t\r\n\r\n## 小节\r\n").unwrap();
        assert_eq!(parsed.blocks.get("h-1").copied(), Some(1));
        assert_eq!(parsed.blocks.get("b-1").copied(), Some(1));
        assert_eq!(parsed.headings.get("标题").copied(), Some(1));
        assert_eq!(parsed.headings.get("小节").copied(), Some(1));
        assert!(!parsed.headings.contains_key("标题 ^h-1"));
    }

    #[test]
    fn refuses_malformed_nested_empty_and_oversized() {
        for text in ["[[未闭合", "[[a [[b]]]]", "[[]]", "[[   ]]", "[[a\nb]]"] {
            let refusal = parse(text).unwrap_err();
            assert_eq!(refusal.code, CANDIDATE_INVALID, "{text:?}");
        }
        let long = "a".repeat(1025);
        assert_eq!(
            parse(&format!("[[{long}]]")).unwrap_err().code,
            CANDIDATE_INVALID
        );
        assert_eq!(
            parse(&format!("正文 ^{long}")).unwrap_err().code,
            CANDIDATE_INVALID
        );
    }

    #[test]
    fn refuses_when_occurrence_limits_are_exceeded() {
        assert_eq!(
            parse(&"[[x]]\n".repeat(32769)).unwrap_err().code,
            CANDIDATE_INVALID
        );
        assert_eq!(
            parse(&"正文 ^b\n".repeat(32769)).unwrap_err().code,
            CANDIDATE_INVALID
        );
        assert_eq!(
            parse(&"# 标题\n".repeat(32769)).unwrap_err().code,
            CANDIDATE_INVALID
        );
    }
}
