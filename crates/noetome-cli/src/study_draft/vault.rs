use super::*;
use import::Candidate;
use organize::Kind;
use std::fmt::Write;

mod audit;
mod guide;
mod layout;
mod materials;
mod reader;
mod risks;
use layout::Layout;
#[cfg(test)]
mod tests;

const NOTICE: &str = "学习草稿 · 待人工复核";
const BOUNDARY: &str =
    "科学质量未验。输入可能来自模型或离线记录。导出仅核验本地投影，模型回执请在正式作业中查验。";
const GUIDE: &str = "从第一节开始，按“下一节”顺读。点〔编号〕查看原文与页码。";
const PAGE_GUIDE: &str = "页码按教材物理页排列。点主题读整节，点条目定位到对应段落，点〔编号〕核对原文。同一候选拆出的主张分开计数。";
const SOURCE_GUIDE: &str =
    "按物理页定位，原页 UTF-8 字节范围左闭右开。换行等控制字符显示为空格，逐字原文见对账文件。";
const RISK_GUIDE: &str =
    "以下内容仅供定位，不能作为正文依据。图表、公式、版面及缺字须对照原书核验。";
type Notes = BTreeMap<String, String>;
type Placements = BTreeMap<usize, (usize, usize)>;

fn display(letter: char) -> char {
    match letter {
        '\u{061c}'
        | '\u{200b}'..='\u{200f}'
        | '\u{2028}'..='\u{202e}'
        | '\u{2060}'..='\u{206f}'
        | '\u{feff}' => ' ',
        value if value.is_control() => ' ',
        value => value,
    }
}

fn plain(text: &str) -> String {
    let mut result = String::new();
    for letter in text.chars().map(display) {
        if (letter.is_ascii_punctuation() && !matches!(letter, ',' | ';' | '?'))
            || (result.is_empty() && letter == ' ')
        {
            write!(result, "&#{};", letter as u32).expect("string write");
        } else {
            result.push(letter);
        }
    }
    result
}

fn label(text: &str) -> String {
    let safe = text.chars().map(display).map(|letter| {
        if letter.is_ascii_punctuation() && !matches!(letter, '-' | '(' | ')' | ',') {
            char::from_u32(letter as u32 + 0xfee0).expect("fullwidth punctuation")
        } else {
            letter
        }
    });
    safe.collect::<String>()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

fn name(state: &State, key: usize) -> String {
    let claim = &state.claims[&key];
    [&state.item(key).name, &claim.subject, &claim.object]
        .into_iter()
        .map(|word| label(word))
        .find(|word| !matches!(word.as_str(), "" | "我们" | "有些生物" | "核对"))
        .unwrap_or_else(|| format!("概念 {key}"))
}

fn title(state: &State, key: usize) -> String {
    if state.edition.is_some() {
        return name(state, key);
    }
    let claim = &state.claims[&key];
    format!(
        "{} · {} {}",
        name(state, key),
        label(&claim.relation),
        label(&claim.object)
    )
}

pub(super) fn topic(state: &State, head: usize) -> String {
    let number = state
        .plan
        .as_ref()
        .and_then(|plan| plan.topics.iter().position(|topic| topic.0 == head))
        .map_or(head, |index| index + 1);
    let slug = state
        .edition
        .as_ref()
        .and_then(|ed| ed.titles.get(&head))
        .cloned()
        .or_else(|| state.chapter.as_ref().map(|c| c.title(head).to_owned()))
        .unwrap_or_else(|| name(state, head))
        .chars()
        .filter(|letter| {
            letter.is_ascii_alphanumeric() || ('\u{3400}'..='\u{9fff}').contains(letter)
        })
        .take(14)
        .collect::<String>();
    format!(
        "{number:02}-{}",
        if slug.is_empty() { "主题" } else { &slug }
    )
}

fn page(heading: &str) -> String {
    format!("# {heading}\n\n> **{NOTICE}** {BOUNDARY}\n\n")
}

fn boundary(state: &State) -> &'static str {
    if state.chapter.is_some() {
        materials::SCOPE
    } else {
        BOUNDARY
    }
}

fn draft_page(state: &State, heading: &str) -> String {
    match &state.chapter {
        Some(_) => format!("# {heading}\n\n> **{NOTICE}** {}\n\n", materials::SCOPE),
        None => page(heading),
    }
}

fn lesson_title(state: &State, head: usize) -> String {
    if let Some(c) = &state.chapter {
        return label(c.title(head));
    }
    state
        .edition
        .as_ref()
        .and_then(|ed| ed.titles.get(&head))
        .cloned()
        .unwrap_or_else(|| title(state, head))
}

fn lesson(state: &State, head: usize) -> String {
    format!("[[{}|{}]]", topic(state, head), lesson_title(state, head))
}

fn concept(state: &State, head: usize, key: usize) -> String {
    format!(
        "[[{}#^{}|{}]]",
        topic(state, head),
        state.stable_id(key),
        title(state, key)
    )
}

fn proof_id(item: &Candidate, slot: usize) -> String {
    let proof = &item.evidence[slot - 1];
    let digest = hash(format!("{}:{}:{}:{slot}", item.run, item.atom, proof.id).as_bytes());
    format!("e-{}", &digest[..24])
}

fn citation_number(number: usize, item: &Candidate, slot: usize) -> String {
    if item.evidence.len() == 1 {
        format!("〔{number}〕")
    } else {
        format!("〔{number}·{slot}〕")
    }
}

fn write_citations(note: &mut String, state: &State, key: usize) -> Result<()> {
    let item = state.item(key);
    let number = (key - 1) % state.input.candidates.len() + 1;
    for &slot in &state.claims[&key].refs {
        write!(
            note,
            " [[来源索引#^{}|{}]]",
            proof_id(item, slot),
            citation_number(number, item, slot)
        )?;
    }
    Ok(())
}

fn finish_block(note: &mut String, state: &State, key: usize) -> Result<()> {
    write_citations(note, state, key)?;
    writeln!(note, " ^{}\n", state.stable_id(key))?;
    Ok(())
}

fn known_quantity(item: &Candidate) -> Option<(&str, &str)> {
    let measure = item.measure.as_object()?;
    if measure.len() != 4 || measure.get("value_status")?.as_str()? != "known" {
        return None;
    }
    let value = measure.get("value")?.as_str()?;
    let unit = measure.get("unit")?.as_str()?;
    let conditions = measure.get("conditions")?.as_array()?;
    let visible = |s: &str| s.chars().map(display).any(|ch| !ch.is_whitespace());
    let included = |term: &str| visible(term) && item.conditions.iter().any(|v| v == term);
    if !visible(value) || !included(unit) {
        return None;
    }
    for condition in conditions {
        if !included(condition.as_str()?) {
            return None;
        }
    }
    Some((value, unit))
}

fn qualifiers(item: &Candidate) -> String {
    let mut qualifiers = String::new();
    if !item.conditions.is_empty() {
        qualifiers.push_str(" **限定** ");
        qualifiers.push_str(&plain(&item.conditions.join("；")));
    }
    qualifiers
}

fn limits(item: &Candidate) -> String {
    let mut limits = qualifiers(item);
    if !item.measure.is_null() {
        limits.push_str(" **量值** ");
        limits.push_str(&plain(&item.measure.to_string()));
    }
    limits
}

fn claim_limits(state: &State, key: usize, by_page: bool) -> String {
    if let Some(chapter) = &state.chapter {
        let terms = chapter.limits(key);
        return if terms.is_empty() {
            String::new()
        } else {
            format!(" **限定** {}", plain(&terms))
        };
    }
    let item = state.item(key);
    if by_page && let Some((value, unit)) = known_quantity(item) {
        let mut limits = qualifiers(item);
        limits.push_str(" **待核量值** ");
        limits.push_str(&plain(value));
        limits.push(' ');
        limits.push_str(&plain(unit));
        limits
    } else {
        limits(item)
    }
}

fn page_links(pages: &BTreeSet<usize>) -> String {
    pages
        .iter()
        .map(|n| format!("[[按页阅读#^read-{n}|{n}]]"))
        .collect::<Vec<_>>()
        .join(" · ")
}

fn lessons(
    state: &State,
    plan: &Plan,
    notes: &mut Notes,
    home: &mut String,
    layout: Layout,
) -> Result<Placements> {
    let mut placements = Placements::new();
    let mut details = BTreeSet::new();
    for (index, &(head, ref ids, ref after)) in plan.topics.iter().enumerate() {
        writeln!(home, "{}. {}", index + 1, lesson(state, head))?;
        let mut note = draft_page(state, &lesson_title(state, head));
        write!(note, "[[首页|学习路径]]")?;
        if layout == Layout::Guide {
            let pages = ids
                .iter()
                .flat_map(|&root| {
                    std::iter::once(root).chain(state.roots[&root].iter().map(|m| m.0))
                })
                .map(|key| state.item(key).page)
                .collect();
            write!(note, " · 取材页 {}", page_links(&pages))?;
        }
        note.push_str("\n\n");
        if !after.is_empty() {
            let prerequisites = after
                .iter()
                .map(|&key| lesson(state, key))
                .collect::<Vec<_>>();
            writeln!(note, "先掌握 {}\n", prerequisites.join(" · "))?;
        }
        for &root in ids {
            writeln!(note, "## {}\n", title(state, root))?;
            let members = state.roots[&root]
                .iter()
                .map(|&(key, kind, _)| (key, Some(kind)));
            for (key, kind) in std::iter::once((root, None)).chain(members) {
                check(
                    placements.insert(key, (head, root)).is_none(),
                    "正文重复归属",
                )?;
                if let Some(kind) = kind {
                    if state.parallel(key) {
                        write!(
                            note,
                            "**同段对读** {}{}",
                            plain(&state.item(key).name),
                            limits(state.item(key))
                        )?;
                        if state.reading.contains(&key) {
                            write!(
                                note,
                                " · {} · [[来源索引#^alt-{key}|查看原解释]]",
                                kind.label()
                            )?;
                        }
                        finish_block(&mut note, state, key)?;
                        continue;
                    }
                    write!(
                        note,
                        "**{}** {}",
                        kind.label(),
                        plain(&state.item(key).name)
                    )?;
                    if kind == Kind::Duplicate {
                        finish_block(&mut note, state, key)?;
                        continue;
                    }
                    note.push_str("　");
                }
                let detail = &state.claims[&key].detail;
                let normalized = detail
                    .chars()
                    .filter(|letter| letter.is_alphanumeric())
                    .collect::<String>();
                check(
                    review::chinese(detail) >= 20 && details.insert(normalized),
                    "重复规范详解或正文空洞，需重新协调",
                )?;
                write!(note, "{}{}", plain(detail), claim_limits(state, key, false))?;
                finish_block(&mut note, state, key)?;
            }
        }
        let map = ids
            .iter()
            .map(|&key| concept(state, head, key))
            .collect::<Vec<_>>();
        writeln!(note, "本节回看 {}\n", map.join(" · "))?;
        if index > 0 {
            writeln!(note, "上一节 {}\n", lesson(state, plan.topics[index - 1].0))?;
        }
        if let Some(&(next, _, _)) = plan.topics.get(index + 1) {
            writeln!(note, "下一节 {}\n", lesson(state, next))?;
        }
        notes.insert(format!("{}.md", topic(state, head)), note);
    }
    check(
        details.len() >= state.input.candidates.len().div_ceil(20),
        "正文实质覆盖不足",
    )?;
    Ok(placements)
}

fn sources(state: &State, placements: &Placements) -> Result<String> {
    let mut note = draft_page(state, "来源索引");
    writeln!(note, "[[首页]] · {SOURCE_GUIDE}\n")?;
    for source in &state.input.sources {
        writeln!(
            note,
            "{} · {} · {}\n",
            plain(source["scope"]["display_name"].as_str().ok_or("缺来源名")?),
            plain(
                source["scope"]["source_sha256"]
                    .as_str()
                    .ok_or("缺来源指纹")?
            ),
            plain(source["run"].as_str().ok_or("缺来源运行")?),
        )?;
    }
    for (index, item) in state.input.candidates.iter().enumerate() {
        let number = index + 1;
        writeln!(
            note,
            "## {number} · 第 {} 页 · {}\n",
            item.page,
            plain(&item.name)
        )?;
        writeln!(
            note,
            "**原主张** {}{} · {} ^a-{number}\n",
            plain(&item.text),
            claim_limits(state, number, false),
            plain(&item.run)
        )?;
        let mut links = Vec::new();
        for slot in 0..3 {
            let key = number + slot * state.input.candidates.len();
            if state.parallel(key) {
                write!(
                    note,
                    "**同段另一表述** {}",
                    plain(&state.claims[&key].detail)
                )?;
                if state.reading.contains(&key) {
                    let &(head, _) = placements.get(&key).ok_or("对读成员缺正文段落")?;
                    write!(
                        note,
                        " · [[{}#^{}|返回对读段落]] ^alt-{key}",
                        topic(state, head),
                        state.stable_id(key)
                    )?;
                }
                note.push_str("\n\n");
            }
            if let Some(&(head, root)) = placements.get(&key) {
                links.push(concept(state, head, root));
            } else if state.claims.contains_key(&key) {
                links.push(format!("[[风险清单#^{}|隔离 {key}]]", state.stable_id(key)));
            }
        }
        writeln!(note, "去向 {}\n", links.join(" · "))?;
        for (slot, proof) in item.evidence.iter().enumerate() {
            let reference = citation_number(number, item, slot + 1);
            let (page, relation) = if state.chapter.is_some() {
                let finding = if proof.quote != item.text {
                    "仅定位，原段不支持"
                } else if placements.contains_key(&number) {
                    "原段与摘录一致"
                } else {
                    "原段待核"
                };
                (
                    materials::page_link(state, &item.run, item.page)?,
                    finding.to_owned(),
                )
            } else {
                (format!("第 {} 页", item.page), plain(&proof.relation))
            };
            writeln!(
                note,
                "{reference} {page} · 字节 {} 至 {} · {relation}：{} ^{}\n",
                proof.start,
                proof.end,
                plain(&proof.quote),
                proof_id(item, slot + 1),
            )?;
        }
    }
    Ok(note)
}

fn render(state: &State) -> Result<Notes> {
    render_layout(state, Layout::current(state))
}

fn render_layout(state: &State, layout: Layout) -> Result<Notes> {
    let by_page = layout != Layout::Flat;
    let plan = state.plan.as_ref().ok_or("尚未完整编排")?;
    let mut notes = Notes::new();
    let mut home = draft_page(state, "学习路径");
    if let Some(chapter) = &state.chapter {
        writeln!(
            home,
            "## {}\n\n[[按资料阅读]] · 按资料名和页码查找原段及去向。\n",
            plain(chapter.chapter_title())
        )?;
    }
    writeln!(home, "{GUIDE}\n")?;
    if let Some(ed) = &state.edition {
        writeln!(
            home,
            "> **本地编排** · 云端已复核拟入正文的解释，协调完成 {} / {} 批后因单次用量超限停机。其余协调与学习顺序取自本地提纲，未经人工签署。\n",
            ed.confirmed_packets, ed.total_packets
        )?;
        if !state.reading.is_empty() {
            check(layout == Layout::Guide, "旧版草稿不能追加对读选择")?;
            writeln!(
                home,
                "> **同段对读** · 本次另收起 {} 条解释。点“查看原解释”可对照两种表述。引文重合不代表含义相同。\n",
                state.reading.len()
            )?;
        }
    }
    if let Some(ed) = &state.edition
        && !ed.missing_pages.is_empty()
    {
        let pages = ed
            .missing_pages
            .iter()
            .map(|p| {
                if by_page {
                    format!("[[风险清单#^p-{p}|{p}]]")
                } else {
                    p.to_string()
                }
            })
            .collect::<Vec<_>>()
            .join("、");
        writeln!(
            home,
            "> **阅读缺口** · 物理页 {pages} 尚无正文。请结合原书和[[风险清单]]阅读。\n"
        )?;
    }
    let pages = if layout == Layout::Guide {
        let pages = state.input.physical_pages()?;
        writeln!(home, "[[按页阅读]] · 物理页 {}\n", page_links(&pages))?;
        Some(pages)
    } else {
        None
    };
    let placements = lessons(state, plan, &mut notes, &mut home, layout)?;
    let mut risk = risks::Index::new(state, by_page);
    let mut covered = BTreeSet::new();
    let mut isolated = BTreeSet::new();
    let mut ledger = Vec::new();
    let total = state.input.candidates.len();
    for (&key, claim) in &state.claims {
        let item = state.item(key);
        let number = (key - 1) % total + 1;
        let disposition = if let Some(&(head, root)) = placements.get(&key) {
            covered.insert(number);
            json!({"note":topic(state,head),"canonical":state.stable_id(root)})
        } else {
            let detail = risks::detail(state, key)?;
            isolated.insert(number);
            risk.claim(state, key, number, &detail)?;
            json!({"risk":detail.reason})
        };
        ledger.push(json!({"claim":key,"stable_id":state.stable_id(key),"atom":item.atom,"review":claim,"result":disposition}));
    }
    let partial = covered.intersection(&isolated).count();
    check(
        !covered.is_empty() && covered.len() * 10 >= total,
        "正文实质覆盖不足",
    )?;
    let mut account = draft_page(state, "导入与核对对账");
    writeln!(account, "[[首页]] · [[风险清单]]\n")?;
    if state.chapter.is_some() {
        writeln!(
            account,
            "尝试记录均为模拟，未产生服务回执或模型费用。失败段未取得候选，另列于风险清单。\n"
        )?;
    }
    for run in state.input.counts().as_array().ok_or("缺少对账")? {
        writeln!(
            account,
            "{} · {} 页，{} 单元：成功 {}，失败 {}。{} 次尝试，缺回执 {}，不可解析或缺失 {}。可解析候选 {}，入库 {}，未入库 {}，证据 {}。\n",
            plain(run["run"].as_str().ok_or("缺来源运行")?),
            run["pages"],
            run["units"],
            run["confirmed"],
            run["failed"],
            run["attempts"],
            run["missing_receipts"],
            run["unparsed"],
            run["parsed_candidates"],
            run["stored"],
            run["not_stored"],
            run["evidence"]
        )?;
    }
    let summary = format!(
        "正文涉及 {} / {total} 个已存候选，其中 {partial} 个仅部分收录。共 {} 条主张，隔离 {} 条。",
        covered.len(),
        state.claims.len(),
        state.claims.len() - placements.len()
    );
    writeln!(account, "{summary}\n")?;
    writeln!(
        home,
        "\n{summary}\n\n[[来源索引]] · [[风险清单]] · [[对账]]\n"
    )?;
    notes.insert("首页.md".into(), home);
    let (risks, risk_pages) = risk.finish(state)?;
    notes.insert("风险清单.md".into(), risks);
    if let Some(pages) = pages {
        notes.insert(
            "按页阅读.md".into(),
            guide::render(state, plan, &pages, &risk_pages)?,
        );
    }
    if state.chapter.is_some() {
        notes.insert(
            "按资料阅读.md".into(),
            materials::render(state, &placements)?,
        );
    }
    notes.insert("来源索引.md".into(), sources(state, &placements)?);
    notes.insert("对账.md".into(), account);
    let hashes = notes
        .iter()
        .map(|(name, body)| (name, hash(body.as_bytes())))
        .collect::<BTreeMap<_, _>>();
    let mut manifest = json!({"notice":NOTICE,"scope":boundary(state),"status":state.status()?,"files":hashes,"input":state.input,"claims":ledger,
        "covered":covered.len(),"partial":partial,"coordination":state.coordination,"plan":plan});
    if let Some(ed) = &state.edition {
        manifest["local_outline"] = json!(ed);
        if !state.reading.is_empty() {
            manifest["reading"] = json!({"version":1,"digest":ed.digest,"parallel":state.reading});
        }
        layout.stamp(&mut manifest);
    }
    notes.insert("对账.json".into(), manifest.to_string());
    Ok(notes)
}

pub(super) fn verify(state: &State, output: &Path) -> Result<Value> {
    verified(state, output, |_, _, report| Ok(report))
}

pub(super) fn read(state: &State, output: &Path) -> Result<Value> {
    verified(state, output, reader::document)
}

// The reader must see the same projection (including legacy layouts) and
// bytes as the audit. Never reopen files to infer claims from Markdown.
fn verified(
    state: &State,
    output: &Path,
    consume: impl FnOnce(&State, &Notes, Value) -> Result<Value>,
) -> Result<Value> {
    let root = files::directory(output)?;
    let mut expected = render(state)?;
    // Older layouts omit markers, one file hash and possibly blank page
    // numbers. The current manifest bounds all reads before format selection.
    let legacy;
    let mut projection = state;
    let manifest = String::from_utf8(files::read(
        &root.join("对账.json"),
        expected["对账.json"].len(),
    )?)?;
    if state.edition.is_some() && manifest != expected["对账.json"] {
        let old: Value = serde_json::from_str(&manifest)?;
        let layout = Layout::read(state, &old)?;
        check(layout != Layout::Guide, "对账清单已改变")?;
        drop(old);
        drop(expected);
        legacy = Layout::legacy_view(state)?;
        projection = &legacy;
        expected = render_layout(projection, layout)?;
    }
    check(manifest == expected["对账.json"], "对账清单已改变")?;
    let mut manifest = Some(manifest);
    let mut actual = Notes::new();
    for entry in fs::read_dir(&root)? {
        let entry = entry?;
        let name = entry.file_name().into_string().map_err(|_| "文件名无效")?;
        let reference = expected.get(&name).ok_or("多余导出项")?;
        let body = if name == "对账.json" {
            manifest.take().ok_or("重复对账清单")?
        } else {
            String::from_utf8(files::read(&entry.path(), reference.len())?)?
        };
        actual.insert(name, body);
    }
    check(actual.len() == expected.len(), "导出缺文件")?;
    let report = audit::check_notes(projection, &actual)?;
    check(actual == expected, "正文、证据或清单已改变")?;
    consume(projection, &actual, report)
}

pub(super) fn export(state: &State, work: &Path, output: &Path) -> Result<Value> {
    let notes = render(state)?;
    files::publish(output, &[files::directory(work)?], |stage| {
        for (name, body) in notes {
            files::write(&stage.join(name), body.as_bytes())?;
        }
        verify(state, stage)
    })
}
