use super::*;
use serde::{Deserialize, Serialize};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Plan {
    schema_version: u32,
    pub(super) selection: source::Selection,
    input_sha256: String,
    title: String,
    topics: Vec<Topic>,
    pending: Vec<Pending>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Topic {
    title: String,
    paragraphs: Vec<Paragraph>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Paragraph {
    text: String,
    claims: Vec<Claim>,
}
#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Claim {
    atom_id: String,
    phrase: String,
    // Literal checkpoints in the quote and the final prose are paired by the editor.
    anchors: Vec<[String; 2]>,
    conditions: Vec<[String; 2]>,
    merge_into: Option<String>,
    explanation: Option<String>,
    caveat: Option<String>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Pending {
    atom_id: String,
    reason: String,
}

pub(super) fn plain(s: &str) -> ResultOf<()> {
    let lower = s.to_lowercase();
    let invisible = |c: char| {
        c.is_control()
            || matches!(c,
        '\u{200b}'..='\u{200f}'|'\u{2028}'..='\u{202e}'|'\u{2060}'..='\u{206f}'|'\u{feff}'|'\u{e0000}'..='\u{e007f}')
    };
    let page = s.split('第').skip(1).any(|t| {
        let rest = t.trim_start_matches(|c: char| {
            c.is_numeric() || "一二三四五六七八九十百千两零〇、至–- ".contains(c)
        });
        rest.len() < t.len() && rest.starts_with('页')
    });
    let reserved = [
        "%%",
        "物理页",
        "查看原文",
        "查看原页",
        "限定条件",
        "测量条件",
        "数值：",
        "数值:",
        "://",
        "mailto:",
    ];
    // Check the full ASCII suffix. A hyphenated word such as "front-end"
    // is valid prose; block references are already excluded by the caret.
    let filename = lower.split('.').skip(1).any(|suffix| {
        matches!(
            suffix.split(|c: char| !c.is_ascii_alphanumeric()).next(),
            Some(
                "pdf"
                    | "md"
                    | "markdown"
                    | "json"
                    | "ppt"
                    | "pptx"
                    | "doc"
                    | "docx"
                    | "png"
                    | "jpg"
                    | "jpeg"
                    | "txt"
                    | "htm"
                    | "html"
                    | "svg"
                    | "webp"
                    | "epub"
                    | "xlsx"
                    | "csv"
            )
        )
    });
    let list = s.trim_start_matches(|c: char| c.is_ascii_digit());
    if s.trim() != s
        || s.is_empty()
        || s.len() > 8192
        || page
        || filename
        || s.chars().any(invisible)
        || s.contains(
            &[
                '#', '[', ']', '<', '>', '^', '|', '*', '_', '~', '\u{60}', '\\', '$', '&',
            ][..],
        )
        || ["- ", "+ ", "---", "==="].iter().any(|p| s.starts_with(p))
        || list.len() < s.len() && (list.starts_with(". ") || list.starts_with(") "))
        || reserved.iter().any(|x| lower.contains(x))
        || s.as_bytes()
            .windows(36)
            .any(|w| uuid::Uuid::try_parse_ascii(w).is_ok())
        || s.as_bytes()
            .windows(32)
            .any(|w| w.iter().all(u8::is_ascii_hexdigit))
    {
        return Err(integrity(
            "正文只接受单行知识文字，不含文件、页号、链接、隐藏内容或字段标签。",
        ));
    }
    Ok(())
}

fn compact(text: &str) -> String {
    text.chars().filter(|c| !c.is_whitespace()).collect()
}

fn cite(data: &Value, id: &str, source: &mut String, held: bool) -> ResultOf<String> {
    let atom = &data["records"][id]["atom"];
    if atom["atom_id"] != id {
        return Err(integrity("计划中的输入身份不属于选页。"));
    }
    let mut quotes = String::new();
    let mut previous_end = None;
    for link in field_array(atom, "evidence_links")? {
        let role = match field_str(link, "relation")? {
            "supports" => "支持",
            "qualifies" => "限定",
            "refutes" if held => "反证",
            _ => return Err(integrity("存在反证或未识别的关系，须隔离待核。")),
        };
        let ev = &data["evidence"][field_str(link, "evidence_id")?];
        let name = data["sources"][field_str(ev, "source_id")?]
            .as_str()
            .ok_or_else(|| integrity("来源描述缺失。"))?;
        let quote = field_nonempty_str(ev, "quote")?;
        if role == "支持" {
            if previous_end != Some(field_u64(ev, "start_byte")?) {
                quotes.push('\0');
            }
            quotes.push_str(&compact(quote));
            previous_end = Some(field_u64(ev, "end_byte")?);
        }
        writeln!(
            source,
            "- {role} · {} · 物理页 {} · 字节 {}–{}　「{}」",
            precise_literal(name),
            field_u32(ev, "page_number")?,
            field_u64(ev, "start_byte")?,
            field_u64(ev, "end_byte")?,
            precise_literal(&quote.split_whitespace().collect::<Vec<_>>().join(" "))
        )
        .unwrap();
        check_note_size(source)?;
    }
    Ok(quotes)
}

pub(super) fn bind(claim: &Claim, atom: &Value, quotes: &str, text: &str) -> ResultOf<usize> {
    let phrase = &claim.phrase;
    let pos = text
        .find(phrase)
        .filter(|_| !phrase.trim().is_empty() && text.rfind(phrase) == text.find(phrase))
        .ok_or_else(|| integrity("主张无法在段内唯一定位。"))?;
    if claim.anchors.is_empty()
        || claim.anchors.iter().any(|[from, to]| {
            from.trim().is_empty()
                || from.chars().any(char::is_control)
                || to.trim().is_empty()
                || !quotes.contains(&compact(from))
                || !phrase.contains(to)
        })
    {
        return Err(integrity("主张缺少原文核对词，或正文改动了应保留的表达。"));
    }
    let src = field_array(atom, "qualifiers")?;
    if src.len() != claim.conditions.len()
        || src
            .iter()
            .zip(&claim.conditions)
            .any(|(q, [from, to])| q != from || to.trim().is_empty() || !phrase.contains(to))
    {
        return Err(integrity("需要逐一核对限定与其正文表达。"));
    }
    let m = &atom["measurement"];
    if !m.is_null() {
        if m["value_status"] == "known" {
            let value = field_nonempty_str(m, "value")?;
            let unit = chapter::display_powers(field_nonempty_str(m, "unit")?);
            if !phrase.match_indices(value).any(|(pos, _)| {
                let prefix = &phrase[..pos];
                let tail = &phrase[pos + value.len()..];
                !prefix.ends_with(|c: char| c.is_ascii_digit() || ".-−".contains(c))
                    && tail
                        .trim_start()
                        .strip_prefix(unit.as_str())
                        .is_some_and(|rest| !rest.starts_with(|c: char| c.is_ascii_alphanumeric()))
            }) {
                return Err(integrity("量值或单位不一致。"));
            }
        } else if m["value_status"] != "not_applicable" {
            return Err(integrity("不明量值须隔离待核。"));
        }
        if field_array(m, "conditions")?
            .iter()
            .any(|c| !src.contains(c))
        {
            return Err(integrity("测量条件未逐一映射。"));
        }
    }
    Ok(pos)
}

pub(super) fn compile(plan: &Plan, input: &Value, digest: &str) -> ResultOf<(Files, Value)> {
    if plan.schema_version != 1
        || input["input_sha256"] != plan.input_sha256
        || plan.topics.is_empty()
    {
        return Err(integrity("学习计划版本或选页指纹已改变。"));
    }
    let data = &input["data"];
    let records = data["records"]
        .as_object()
        .ok_or_else(|| integrity("缺少样章输入。"))?;
    plain(&plan.title)?;
    let mut body = format!("# {}\n\n", plan.title);
    let mut guide = format!(
        "# {}\n\n> AI 学习草稿，待核对。本样章使用手工编排的离线计划。\n\n",
        plan.title
    );
    let mut sources = String::from(
        "# 来源索引\n\n按小节或段落文字查找。字节范围指保存页文本的 UTF-8 区间，含起点、不含终点。支持、限定和反证沿用候选标记，未做科学审定。\n\n",
    );
    let mut pending = String::from("# 待核对\n\n");
    let mut titles = BTreeSet::new();
    let mut coverage = BTreeMap::new();
    let mut paragraphs = Vec::new();
    let mut merges = 0;
    for (i, topic) in plan.topics.iter().enumerate() {
        plain(&topic.title)?;
        if topic.title == plan.title
            || !titles.insert(topic.title.to_lowercase())
            || topic.paragraphs.is_empty()
            || topic.title.len() > 180
        {
            return Err(integrity("小节标题须简短且唯一，正文不能为空。"));
        }
        writeln!(
            guide,
            "{}. [[主题笔记#{}|{}]]",
            i + 1,
            topic.title,
            topic.title
        )
        .unwrap();
        writeln!(body, "## {}\n", topic.title).unwrap();
        writeln!(sources, "## {}\n", topic.title).unwrap();
        for paragraph in &topic.paragraphs {
            let text = &paragraph.text;
            plain(text)?;
            let start = body.len();
            writeln!(body, "{text}\n").unwrap();
            writeln!(sources, "### {text}\n").unwrap();
            let mut spans = Vec::new();
            let mut covered = vec![false; text.len()];
            for claim in &paragraph.claims {
                let id = &claim.atom_id;
                if coverage.contains_key(id) {
                    return Err(integrity("同一输入被多次分配。"));
                }
                let merged = claim.merge_into.is_some();
                if let Some(target) = &claim.merge_into {
                    if !paragraph.claims.iter().any(|other| {
                        other.atom_id == *target
                            && other.merge_into.is_none()
                            && other.phrase.contains(&claim.phrase)
                    }) {
                        return Err(integrity("合并项必须定位到同段内规范主张的文字。"));
                    }
                    merges += 1;
                    sources.push_str("合并至同段的规范解释，保留独立出处。\n\n");
                }
                let quotes = cite(data, id, &mut sources, false)?;
                let pos = bind(claim, &records[id]["atom"], &quotes, text)?;
                let end = pos + claim.phrase.len();
                covered[pos..end].fill(true);
                let mut span = json!({"claim":claim,"start_byte":start+pos,"end_byte":start+end,
                    "paragraph":paragraphs.len(),"destination":if merged {"merged"} else {"body"}});
                if let Some(note) = &claim.explanation {
                    plain(note)?;
                    writeln!(sources, "\n编写说明　{note}").unwrap();
                }
                if let Some(note) = &claim.caveat {
                    plain(note)?;
                    writeln!(pending, "## {}\n\n{note}\n", topic.title).unwrap();
                    span["caveat_path"] = json!(PENDING);
                    writeln!(sources, "\n待核对　{note}").unwrap();
                }
                sources.push('\n');
                coverage.insert(id, span);
                spans.push(id);
            }
            if covered.contains(&false) {
                return Err(integrity("存在没有映射到输入的段落文字。"));
            }
            paragraphs.push(
                json!({"topic":i,"heading":topic.title,"path":BODY,"atom_ids":spans,
                "start_byte":start,"end_byte":start+text.len(),"sha256":sha256(text.as_bytes())}),
            );
            check_note_size(&body)?;
        }
    }
    for hold in &plan.pending {
        plain(&hold.reason)?;
        let id = &hold.atom_id;
        if coverage
            .insert(
                id,
                json!({"destination":"pending","path":PENDING,"reason":hold.reason}),
            )
            .is_some()
        {
            return Err(integrity("待核项与正文重复分配。"));
        }
        writeln!(pending, "## 暂未采用\n\n{}\n", hold.reason).unwrap();
        cite(data, id, &mut pending, true)?;
        pending.push('\n');
    }
    if coverage.len() != records.len() {
        return Err(integrity("并非所有选中输入都已交代去向。"));
    }
    for page in field_array(data, "no_atoms")? {
        let id = page[0]
            .as_str()
            .ok_or_else(|| integrity("缺少来源身份。"))?;
        writeln!(
            pending,
            "- {} · 物理页 {} 尚未形成要点，请回看原图。",
            precise_literal(field_str(&data["sources"], id)?),
            page[1]
        )
        .unwrap();
    }
    if !field_array(data, "rejected")?.is_empty() {
        writeln!(
            pending,
            "\n另有 {} 条被拒候选，详见独立索引。",
            field_array(data, "rejected")?.len()
        )
        .unwrap();
    }
    for page in field_array(data, "pages")? {
        if page["status"] == "needs_review" || page["status"] == "failed" {
            let name = field_str(&data["sources"], field_str(page, "source_id")?)?;
            writeln!(
                pending,
                "\n- {} · 物理页 {} 仍有未核内容，请对照原件检查图示和文字。",
                precise_literal(name),
                field_u32(page, "page_number")?
            )
            .unwrap();
        }
    }
    if pending == "# 待核对\n\n" {
        pending.push_str("没有另列的疑点，正文仍待核对。\n");
    }
    sources.push_str("\n## 原件定位\n\n本样章未附原件。按文件名和下列 SHA-256 找到同一版本，再按物理页查阅。\n\n");
    let mut listed = BTreeSet::new();
    for page in field_array(data, "pages")? {
        let id = field_str(page, "source_id")?;
        if listed.insert(id) {
            writeln!(
                sources,
                "- {}　{}",
                precise_literal(field_str(&data["sources"], id)?),
                field_str(page, "source_sha256")?
            )
            .unwrap();
        }
    }
    guide.push_str("\n## 按需查阅\n\n[[来源索引]] · [[待核对]]\n");
    let mut files = Files::new();
    for (name, text) in [
        (GUIDE, guide),
        (BODY, body),
        (SOURCES, sources),
        (PENDING, pending),
    ] {
        check_note_size(&text)?;
        files.insert(name, text.into_bytes());
    }
    let hashes: BTreeMap<_, _> = files.iter().map(|(path, v)| (*path, sha256(v))).collect();
    let report = json!({"schema_version":1,"mode":"offline_editorial_plan","plan_sha256":digest,
        "input_sha256":plan.input_sha256,"files":hashes,"atoms":records.len(),"merged":merges,
        "pending":plan.pending.len(),"paragraphs":paragraphs.len(),"evidence":data["evidence"].as_object().map(|o|o.len())});
    let index = json!({"report":report,"input":data,"coverage":coverage,"paragraphs":paragraphs});
    files.insert(
        INDEX,
        serde_json::to_vec_pretty(&index).map_err(|_| integrity("索引无法编码。"))?,
    );
    Ok((files, report))
}

#[cfg(test)]
#[path = "render_tests.rs"]
mod tests;
