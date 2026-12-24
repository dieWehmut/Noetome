//! Literal verification is deliberately independent of the generator.
use super::*;

pub(super) fn heading(s: &str) -> bool {
    let text = s.trim_end_matches(['。', '!', '！', '.']);
    // P followed by digits is ambiguous (for example p53 or P2).
    // Require an explicit section/page indicator after the prefix.
    let locator = s.strip_prefix(['P', 'p']).is_some_and(|rest| {
        let suffix = rest.trim_start_matches(|c: char| c.is_ascii_digit());
        let label = suffix.trim_start_matches([' ', '.', '：', ':', '、', '-']);
        suffix.len() != rest.len()
            && (label.starts_with('页')
                || label.starts_with('第') && label.contains(['节', '章', '页']))
    });
    !locator
        && render::plain(s).is_ok()
        && (3..=24).contains(&s.chars().count())
        && !text.ends_with([
            '吗', '呢', '么', '吧', '是', '为', '有', '的', '及', '或', '与', '指', '在', '和',
            '：', '，',
        ])
        && ![
            "包括",
            "即为",
            "例如",
            "如下",
            "下列",
            "取决于",
            "可分为",
            "表现为",
            "分别为",
            "说明了",
            "指出",
            "根据",
            "将重点解决",
            "主要有",
            "可以分为",
        ]
        .iter()
        .any(|v| text.ends_with(v))
        && ![
            "？",
            "?",
            "为何",
            "为什么",
            "怎样",
            "是否",
            "该不该",
            "能不能",
            "要不要",
            "可不可以",
            "是不是",
            "何以",
            "有几种",
            "分几种",
            "哪一年",
            "哪一个",
            "哪儿",
            "哪里",
            "哪一类",
            "如何",
            "怎么",
            "什么",
            "何时",
            "何处",
            "能否",
            "有没有",
            "哪种",
            "哪些",
            "多少",
            "谁",
            "有多大",
            "有多小",
            "可否",
        ]
        .iter()
        .any(|word| text.contains(word))
}

// Only numeric exponents immediately following a base are normalized.
// Do not remove arbitrary carets: they may be Obsidian block identifiers.
pub(in crate::production_compile::export::study) fn display_powers(s: &str) -> String {
    const UP: [char; 10] = ['⁰', '¹', '²', '³', '⁴', '⁵', '⁶', '⁷', '⁸', '⁹'];
    let mut result = String::with_capacity(s.len());
    let mut chars = s.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '^'
            && result.ends_with(|v: char| v.is_ascii_alphanumeric() || matches!(v, ')' | 'μ' | 'µ'))
        {
            let mut probe = chars.clone();
            let brace = probe.next_if_eq(&'{').is_some();
            let sign = probe.next_if(|c| matches!(c, '-' | '−' | '－' | '+'));
            let mut exponent = String::new();
            while let Some(digit) = probe.next_if(char::is_ascii_digit) {
                exponent.push(UP[(digit as u8 - b'0') as usize]);
            }
            if !exponent.is_empty() && (!brace || probe.next_if_eq(&'}').is_some()) {
                if let Some(sign) = sign {
                    result.push(if sign == '+' { '⁺' } else { '⁻' });
                }
                result.push_str(&exponent);
                chars = probe;
                continue;
            }
        }
        result.push(c);
    }
    result
}

fn canonical_symbol(c: char) -> char {
    match c {
        '−' | '⁻' => '-',
        '⁰' => '0',
        '¹' => '1',
        '²' => '2',
        '³' => '3',
        '⁴' => '4',
        '⁵' => '5',
        '⁶' => '6',
        '⁷' => '7',
        '⁸' => '8',
        '⁹' => '9',
        'µ' => 'μ',
        _ => c,
    }
}

fn normalize(s: &str) -> String {
    s.chars()
        .filter(|c| {
            !c.is_whitespace()
                && !matches!(
                    c,
                    ',' | '，'
                        | '('
                        | ')'
                        | '（'
                        | '）'
                        | '。'
                        | '：'
                        | ':'
                        | '、'
                        | '；'
                        | ';'
                        | '^'
                )
        })
        .map(canonical_symbol)
        .collect::<String>()
        .replace("um", "μm")
}
fn numbers(s: &str) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    let mut buf = String::new();
    let normalized = display_powers(s).replace('−', "-").replace('⁻', "-");
    let mut chars = normalized.chars().peekable();
    while let Some(c) = chars.next() {
        if c.is_numeric() && (c.is_ascii() || "⁰¹²³⁴⁵⁶⁷⁸⁹".contains(c)) {
            buf.push(c);
        } else if c == '.' && !buf.is_empty() && chars.peek().is_some_and(char::is_ascii_digit) {
            buf.push(c);
        } else if c == ',' && !buf.is_empty() && chars.peek().is_some_and(char::is_ascii_digit) {
            continue;
        } else {
            if !buf.is_empty() && buf != "-" {
                out.insert(normalize(&buf));
            }
            buf.clear();
            if c == '-' {
                buf.push(c);
            }
        }
    }
    if !buf.is_empty() && buf != "-" {
        out.insert(normalize(&buf));
    }
    out
}
// Keep the sign attached to a number and the unit attached to its own
// number. Checking the sets of numbers and units separately misses swaps.
pub(super) fn quantities(text: &str) -> Vec<String> {
    let compact = display_powers(text)
        .replace('µ', "μ")
        .replace("um", "μm")
        .replace(['−', '－'], "-")
        .replace('，', " ")
        .replace('、', " ");
    let chars: Vec<char> = compact.chars().collect();
    let mut out = Vec::new();
    let digit = |c: char| c.is_ascii_digit();
    let mut i = 0;
    while i < chars.len() {
        // Standalone unit definitions can carry an exponent without a
        // leading measurement. Preserve the base as well as the exponent.
        let standalone = !digit(chars[i]);
        if standalone && !chars[i].is_ascii_alphabetic() && chars[i] != 'μ' {
            i += 1;
            continue;
        }
        let mut token = String::new();
        if !standalone && i > 0 && matches!(chars[i - 1], '-' | '+') {
            token.push(chars[i - 1]);
        }
        while i < chars.len() {
            let c = chars[i];
            if digit(c) || c == '.' && chars.get(i + 1).is_some_and(|c| digit(*c)) {
                token.push(c);
            } else if c != ',' || !chars.get(i + 1).is_some_and(|c| digit(*c)) {
                break;
            }
            i += 1;
        }
        while chars.get(i).is_some_and(|c| "⁻⁺⁰¹²³⁴⁵⁶⁷⁸⁹".contains(*c)) {
            token.push(chars[i]);
            i += 1;
        }
        let mut next = i;
        while chars.get(next).is_some_and(|c| c.is_whitespace()) {
            next += 1;
        }
        // Compound units retain denominator, case, products and exponents.
        // Do not consume adjacent explanatory words as units.
        let mut denominator = false;
        let mut in_unit = false;
        while let Some(&c) = chars.get(next) {
            let unit = c.is_ascii_alphabetic() || "μ%％℃°‰万亿千倍²³⁻⁺⁰¹⁴⁵⁶⁷⁸⁹".contains(c);
            let joiner = in_unit && "/·⋅".contains(c);
            if joiner {
                denominator = true;
            }
            if !(unit
                || joiner
                || denominator && (c.is_ascii_digit() || "(年月日时分秒天)".contains(c)))
            {
                break;
            }
            token.push(c);
            in_unit = true;
            next += 1;
        }
        i = next; // A denominator or unit exponent belongs to the same reading.
        if !standalone || token.chars().any(|c| "⁰¹²³⁴⁵⁶⁷⁸⁹".contains(c)) {
            out.push(token.replace('％', "%"));
        }
    }
    out
}

// Keep every disputed occurrence. Only a matching measurement frame
// with different values is a conflict. Titles are never identity keys.
pub(super) fn contradictions(data: &Value) -> ResultOf<BTreeSet<String>> {
    let mut groups = BTreeMap::<String, (String, Vec<String>, bool)>::new();
    for key in field_array(data, "order")? {
        let id = key.as_str().ok_or_else(|| integrity("输入身份缺失。"))?;
        let a = &data["records"][id]["atom"];
        let m = &a["measurement"];
        if m["value_status"] != "known" {
            continue;
        }
        let value = field_nonempty_str(m, "value")?;
        let unit = field_nonempty_str(m, "unit")?;
        let text = normalize(field_nonempty_str(a, "content")?);
        let marker = normalize(&format!("{value}{unit}"));
        if marker.is_empty() || text.matches(&marker).count() != 1 {
            continue;
        }
        let signature = digest(&(
            text.replace(&marker, "{value}"),
            unit,
            &a["qualifiers"],
            &m["conditions"],
        ))?;
        let group = groups
            .entry(signature)
            .or_insert_with(|| (value.into(), vec![], false));
        group.1.push(id.into());
        group.2 |= group.0 != value;
    }
    Ok(groups
        .into_values()
        .filter(|g| g.2)
        .flat_map(|g| g.1)
        .collect())
}

pub(super) fn compatible(content: &str, text: &str) -> bool {
    let before = normalize(content);
    let after = normalize(text);
    if before.is_empty() || after.is_empty() {
        return false;
    }
    if before.contains(&after) || after.contains(&before) {
        return true;
    }
    let grams = |s: &str| {
        s.chars()
            .collect::<Vec<_>>()
            .windows(2)
            .filter(|w| w.iter().all(|x| x.is_alphanumeric()))
            .map(|w| (w[0], w[1]))
            .collect::<BTreeSet<_>>()
    };
    let a = grams(&before);
    let b = grams(&after);
    !a.is_empty() && !b.is_empty() && a.intersection(&b).count() * 3 >= a.len().min(b.len())
}

fn overlap(source: &str, target: &str) -> Option<String> {
    let chars: Vec<char> = target.chars().collect();
    for width in (2..=10.min(chars.len())).rev() {
        for slice in chars.windows(width) {
            if !slice.iter().all(|x| x.is_alphanumeric())
                || !slice.iter().any(|x| x.is_alphabetic())
            {
                continue;
            }
            let term: String = slice.iter().collect();
            if source.contains(&term) {
                return Some(term);
            }
        }
    }
    None
}

pub(super) fn claim(data: &Value, id: &str, text: &str, combined: &str) -> ResultOf<Value> {
    let atom = &data["records"][id]["atom"];
    let content = field_nonempty_str(atom, "content")?;
    let mut anchors = Vec::new();
    let mut supports = String::new();
    let mut prior = None;
    for link in field_array(atom, "evidence_links")? {
        if link["relation"] == "refutes" {
            return Err(integrity("存在反证。"));
        }
        if link["relation"] != "supports" {
            continue;
        }
        let ev = &data["evidence"][field_str(link, "evidence_id")?];
        if prior != Some(field_u64(ev, "start_byte")?) {
            supports.push('\0');
        }
        supports.extend(
            field_str(ev, "quote")?
                .chars()
                .filter(|c| !c.is_whitespace()),
        );
        prior = Some(field_u64(ev, "end_byte")?);
    }
    let term = overlap(&supports, text).ok_or_else(|| integrity("正文缺少对应原文关键词。"))?;
    anchors.push([term.clone(), term]);
    let normalized = normalize(text);
    let mut conditions = Vec::new();
    for q in field_array(atom, "qualifiers")? {
        let raw = q.as_str().ok_or_else(|| integrity("限定格式不符。"))?;
        if text.contains(raw) {
            conditions.push([raw, raw]);
        } else if !normalize(raw).is_empty() && normalized.contains(&normalize(raw)) {
            conditions.push([raw, text]);
        } else {
            return Err(integrity("限定内容未能逐项确认。"));
        }
    }
    if !compatible(content, text) || quantities(text) != quantities(combined) {
        return Err(integrity(
            "改写缺少足够的对应文字，或数值、单位与顺序发生变化。",
        ));
    }
    let found = numbers(text);
    if !numbers(content).is_subset(&found)
        || !found.is_subset(&numbers(combined))
        || !numbers(content).is_subset(&numbers(&supports))
    {
        return Err(integrity("数字或数量级与原文不齐。"));
    }
    for word in [
        "不",
        "未",
        "无",
        "并非",
        "仅",
        "只有",
        "可能",
        "约",
        "至少",
        "至多",
        "除外",
        "例外",
        "通常",
        "据称",
        "尚",
        "不能",
        "并不",
        "除非",
        "不一定",
        "必须",
        "取决于",
    ] {
        if content.contains(word) && !text.contains(word) {
            return Err(integrity("否定、适用范围或不确定性改变。"));
        }
    }
    for word in [
        "导致",
        "因此",
        "必然",
        "证明",
        "一定",
        "绝对",
        "所有",
        "均可",
        "不会",
        "不可能",
        "不是",
        "没有",
        "从不",
        "一定会",
        "禁止",
        "并非",
    ] {
        if text.contains(word) && !combined.contains(word) {
            return Err(integrity("因果或确定程度增强。"));
        }
    }
    let claim = json!({"atom_id":id,"phrase":text,"anchors":anchors,"conditions":conditions});
    let typed =
        serde_json::from_value(claim.clone()).map_err(|_| integrity("文字映射无法读取。"))?;
    render::bind(&typed, atom, &supports, text)?;
    Ok(claim)
}

pub(super) fn reconcile(input: &Value, files: &Files) -> ResultOf<Value> {
    let index = strict_json(&files[INDEX], "章节索引")?;
    let data = &input["data"];
    let coverage = index["coverage"]
        .as_object()
        .ok_or_else(|| integrity("缺少主要去向。"))?;
    let body = std::str::from_utf8(&files[BODY]).map_err(|_| integrity("正文不是 UTF-8。"))?;
    let mut mapped = BTreeSet::new();
    let mut pages = BTreeSet::new();
    let mut cross = 0;
    let mut totals = [0u64; 3];
    let mut qualifiers = [0usize; 2];
    let mut values = [0usize; 2];
    let mut evidence = BTreeSet::new();
    for p in field_array(&index, "paragraphs")? {
        let (begin, end) = (field_u64(p, "start_byte")?, field_u64(p, "end_byte")?);
        let line = page_text_slice(body, begin, end, "段落")?;
        if sha256(line.as_bytes()) != p["sha256"] {
            return Err(integrity("段落摘要错误。"));
        }
        pages.clear();
        for id in field_array(p, "atom_ids")? {
            let id = id.as_str().ok_or_else(|| integrity("段落索引缺失。"))?;
            let span = &index["coverage"][id];
            let (s, e) = (field_u64(span, "start_byte")?, field_u64(span, "end_byte")?);
            if s < begin
                || e > end
                || page_text_slice(body, s, e, "主张")? != span["claim"]["phrase"]
                || !mapped.insert(id)
            {
                return Err(integrity("正文事实反向定位有误。"));
            }
            let d = &data["records"][id]["decision"];
            pages.insert((field_str(d, "source_id")?, field_u32(d, "page_number")?));
        }
        cross += usize::from(pages.len() > 1);
    }
    let order = field_array(data, "order")?;
    if order.len() != coverage.len() {
        return Err(integrity("整理分母不一致。"));
    }
    for id in order {
        let key = id.as_str().ok_or_else(|| integrity("输入缺失。"))?;
        let atom = &data["records"][key]["atom"];
        let dest = &index["coverage"][key];
        let pos = match dest["destination"].as_str() {
            Some("body") => 0,
            Some("merged") => 1,
            Some("pending") => 2,
            _ => return Err(integrity("输入无去向。")),
        };
        if mapped.contains(key) != (pos != 2) {
            return Err(integrity("隔离区和正文有重叠或缺口。"));
        }
        totals[pos] += 1;
        let bucket = usize::from(pos == 2);
        qualifiers[bucket] += field_array(atom, "qualifiers")?.len();
        values[bucket] += usize::from(atom["measurement"]["value_status"] == "known");
        for link in field_array(atom, "evidence_links")? {
            if link["relation"] == "refutes" && pos != 2 {
                return Err(integrity("反证进入正文。"));
            }
            evidence.insert(field_str(link, "evidence_id")?);
        }
    }
    if evidence.len() != data["evidence"].as_object().map_or(0, |obj| obj.len()) {
        return Err(integrity("引文未完全覆盖。"));
    }
    Ok(
        json!({"adopted":totals[0],"merged":totals[1],"pending":totals[2],"cross_page_paragraphs":cross,
        "qualifiers_body_pending":qualifiers,"known_body_pending":values,"evidence":evidence.len(),
        "no_atoms":field_array(data,"no_atoms")?.len(),"unassigned":0}),
    )
}
