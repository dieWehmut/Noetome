use super::*;

mod dispositions;
mod documents;
mod guide;

struct Reader<'a> {
    rest: &'a str,
}

impl<'a> Reader<'a> {
    fn open(state: &State, notes: &'a Notes, file: &str, heading: &str) -> Result<Self> {
        let mut reader = Self {
            rest: notes.get(&format!("{file}.md")).ok_or("缺少笔记")?,
        };
        reader.take("# ")?;
        reader.take(heading)?;
        reader.take(&format!("\n\n> **{NOTICE}** {}\n\n", boundary(state)))?;
        Ok(reader)
    }

    fn take(&mut self, expected: &str) -> Result<()> {
        self.rest = self
            .rest
            .strip_prefix(expected)
            .ok_or("笔记结构、标题或顺序不符")?;
        Ok(())
    }

    fn field(&mut self, text: &str) -> Result<()> {
        for letter in text.chars().map(display) {
            let actual = if let Some(entity) = self.rest.strip_prefix("&#") {
                let (decimal, tail) = entity.split_once(';').ok_or("字符实体未闭合")?;
                self.rest = tail;
                char::from_u32(decimal.parse()?).ok_or("无效字符实体")?
            } else {
                let mut chars = self.rest.chars();
                let value = chars.next().ok_or("明文截断")?;
                check(
                    !value.is_ascii_punctuation() || matches!(value, ',' | ';' | '?'),
                    "明文含未转义标记",
                )?;
                self.rest = chars.as_str();
                value
            };
            check(actual == letter, "原文、限定或详解错位")?;
        }
        Ok(())
    }

    fn number(&mut self) -> Result<usize> {
        let length = self.rest.bytes().take_while(u8::is_ascii_digit).count();
        let (digits, tail) = self.rest.split_at(length);
        self.rest = tail;
        Ok(digits.parse()?)
    }

    fn link(&mut self, file: &str, block: Option<&str>, alias: Option<&str>) -> Result<()> {
        self.take("[[")?;
        let (link, tail) = self.rest.split_once("]]").ok_or("链接未闭合")?;
        let (target, text) = link
            .split_once('|')
            .map_or((link, None), |(target, text)| (target, Some(text)));
        let (path, anchor) = target
            .split_once("#^")
            .map_or((target, None), |(path, id)| (path, Some(id)));
        check(
            !link.contains(['[', ']', '\n', '\r'])
                && text.is_none_or(|label| !label.is_empty() && !label.contains(['|', '#', '^']))
                && (path, anchor, text) == (file, block, alias),
            "链接目标、块或题名不符",
        )?;
        self.rest = tail;
        Ok(())
    }

    fn block(&mut self, expected: &str) -> Result<()> {
        self.take(" ^")?;
        let (id, tail) = self.rest.split_once("\n\n").ok_or("块未独立成段")?;
        check(
            id == expected
                && id
                    .bytes()
                    .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-'),
            "块标识不符",
        )?;
        self.rest = tail;
        Ok(())
    }

    fn qualifiers(&mut self, item: &Candidate) -> Result<()> {
        for (index, condition) in item.conditions.iter().enumerate() {
            self.take(if index == 0 { " **限定** " } else { "；" })?;
            self.field(condition)?;
        }
        Ok(())
    }

    fn limits(&mut self, item: &Candidate) -> Result<()> {
        self.qualifiers(item)?;
        if !item.measure.is_null() {
            self.take(" **量值** ")?;
            self.field(&item.measure.to_string())?;
        }
        Ok(())
    }

    fn claim_limits(&mut self, state: &State, key: usize, by_page: bool) -> Result<()> {
        if let Some(c) = &state.chapter {
            let terms = c.limits(key);
            if !terms.is_empty() {
                self.take(" **限定** ")?;
                self.field(&terms)?;
            }
            return Ok(());
        }
        let item = state.item(key);
        if by_page && let Some((value, unit)) = known_quantity(item) {
            self.qualifiers(item)?;
            self.take(" **待核量值** ")?;
            self.field(value)?;
            self.take(" ")?;
            self.field(unit)
        } else {
            self.limits(item)
        }
    }

    fn page_links(&mut self, pages: &BTreeSet<usize>) -> Result<()> {
        for (index, n) in pages.iter().enumerate() {
            if index != 0 {
                self.take(" · ")?;
            }
            self.link("按页阅读", Some(&format!("read-{n}")), Some(&n.to_string()))?;
        }
        Ok(())
    }

    fn references(&mut self, state: &State, key: usize) -> Result<()> {
        let item = state.item(key);
        let number = (key - 1) % state.input.candidates.len() + 1;
        for &slot in &state.claims[&key].refs {
            self.take(" ")?;
            let reference = citation_number(number, item, slot);
            self.link("来源索引", Some(&proof_id(item, slot)), Some(&reference))?;
        }
        Ok(())
    }

    fn citations(&mut self, state: &State, key: usize) -> Result<()> {
        self.references(state, key)?;
        self.block(&state.stable_id(key))
    }

    fn lesson(&mut self, state: &State, head: usize) -> Result<()> {
        self.link(&topic(state, head), None, Some(&lesson_title(state, head)))
    }

    fn concept(&mut self, state: &State, head: usize, root: usize) -> Result<()> {
        self.link(
            &topic(state, head),
            Some(&state.stable_id(root)),
            Some(&title(state, root)),
        )
    }

    fn finish(self) -> Result<()> {
        check(self.rest.is_empty(), "存在额外正文、链接或块")
    }
}

fn read_lessons(
    state: &State,
    notes: &Notes,
    plan: &Plan,
    home: &mut Reader,
    layout: Layout,
) -> Result<(Placements, guide::Index)> {
    let mut index_by_page = guide::Index::default();
    let mut seen = BTreeSet::new();
    let mut found = Placements::new();
    for (index, (head, ids, after)) in plan.topics.iter().enumerate() {
        check(home.number()? == index + 1, "学习路径序号不符")?;
        home.take(". ")?;
        home.lesson(state, *head)?;
        home.take("\n")?;
        let mut note = Reader::open(
            state,
            notes,
            &topic(state, *head),
            &lesson_title(state, *head),
        )?;
        note.link("首页", None, Some("学习路径"))?;
        // Capture the breadcrumb now and check it against the actual blocks below.
        let (breadcrumb, body) = note.rest.split_once("\n\n").ok_or("主题导航未独立成段")?;
        note.rest = body;
        let mut pages = BTreeSet::new();
        for (position, key) in after.iter().enumerate() {
            check(seen.contains(key), "前置未在先")?;
            note.take(if position == 0 { "先掌握 " } else { " · " })?;
            note.lesson(state, *key)?;
        }
        if !after.is_empty() {
            note.take("\n\n")?;
        }
        check(seen.insert(*head) && ids.contains(head), "代表主题错位")?;
        for &root in ids {
            note.take("## ")?;
            note.take(&title(state, root))?;
            note.take("\n\n")?;
            let members = state.roots.get(&root).ok_or("非规范说明")?;
            for position in 0..=members.len() {
                let key = if position == 0 {
                    root
                } else {
                    members[position - 1].0
                };
                check(
                    !state.holds.contains(&key)
                        && !state.risks.contains_key(&key)
                        && found.insert(key, (*head, root)).is_none(),
                    "正文重复或混入隔离主张",
                )?;
                let item = state.item(key);
                if layout == Layout::Guide {
                    pages.insert(item.page);
                    let role = (position > 0).then(|| members[position - 1].1);
                    index_by_page.record(item.page, *head, key, role);
                }
                if position > 0 {
                    if state.parallel(key) {
                        note.take("**同段对读** ")?;
                        note.field(&item.name)?;
                        note.limits(item)?;
                        if state.reading.contains(&key) {
                            note.take(" · ")?;
                            note.take(members[position - 1].1.label())?;
                            note.take(" · ")?;
                            note.link("来源索引", Some(&format!("alt-{key}")), Some("查看原解释"))?;
                        }
                        note.citations(state, key)?;
                        continue;
                    }
                    let kind = members[position - 1].1;
                    note.take(&format!("**{}** ", kind.label()))?;
                    note.field(&item.name)?;
                    if kind == Kind::Duplicate {
                        note.citations(state, key)?;
                        continue;
                    }
                    note.take("　")?;
                } else {
                    check(
                        !note.rest.starts_with([' ', '\t', '-', '>', '#', '`']),
                        "正文块行首不安全",
                    )?;
                }
                note.field(&state.claims[&key].detail)?;
                note.claim_limits(state, key, false)?;
                note.citations(state, key)?;
            }
        }
        let mut links = Reader { rest: breadcrumb };
        if layout == Layout::Guide {
            links.take(" · 取材页 ")?;
            links.page_links(&pages)?;
        }
        links.finish()?;
        for (position, &root) in ids.iter().enumerate() {
            note.take(if position == 0 {
                "本节回看 "
            } else {
                " · "
            })?;
            note.concept(state, *head, root)?;
        }
        note.take("\n\n")?;
        if index > 0 {
            note.take("上一节 ")?;
            note.lesson(state, plan.topics[index - 1].0)?;
            note.take("\n\n")?;
        }
        if let Some(next) = plan.topics.get(index + 1) {
            note.take("下一节 ")?;
            note.lesson(state, next.0)?;
            note.take("\n\n")?;
        }
        note.finish()?;
    }
    Ok((found, index_by_page))
}

fn read_sources(state: &State, notes: &Notes, found: &Placements) -> Result<usize> {
    let mut index = Reader::open(state, notes, "来源索引", "来源索引")?;
    index.link("首页", None, None)?;
    index.take(&format!(" · {SOURCE_GUIDE}\n\n"))?;
    for source in &state.input.sources {
        index.field(source["scope"]["display_name"].as_str().ok_or("缺来源名")?)?;
        index.take(" · ")?;
        index.field(
            source["scope"]["source_sha256"]
                .as_str()
                .ok_or("缺来源指纹")?,
        )?;
        index.take(" · ")?;
        index.field(source["run"].as_str().ok_or("缺运行")?)?;
        index.take("\n\n")?;
    }
    let mut count = 0;
    let total = state.input.candidates.len();
    for number in 1..=total {
        let item = state.item(number);
        index.take("## ")?;
        check(index.number()? == number, "候选编号错位")?;
        index.take(" · 第 ")?;
        check(index.number()? == item.page, "候选串页")?;
        index.take(" 页 · ")?;
        index.field(&item.name)?;
        index.take("\n\n**原主张** ")?;
        index.field(&item.text)?;
        index.claim_limits(state, number, false)?;
        index.take(" · ")?;
        index.field(&item.run)?;
        index.block(&format!("a-{number}"))?;
        for slot in 0..3 {
            let key = number + slot * total;
            if state.parallel(key) {
                index.take("**同段另一表述** ")?;
                index.field(&state.claims[&key].detail)?;
                if state.reading.contains(&key) {
                    let &(head, _) = found.get(&key).ok_or("对读成员缺正文段落")?;
                    index.take(" · ")?;
                    index.link(
                        &topic(state, head),
                        Some(&state.stable_id(key)),
                        Some("返回对读段落"),
                    )?;
                    index.block(&format!("alt-{key}"))?;
                } else {
                    index.take("\n\n")?;
                }
            }
        }
        check(state.claims.contains_key(&number), "候选没有去向")?;
        for key in (number..=total * 3)
            .step_by(total)
            .filter(|key| state.claims.contains_key(key))
        {
            index.take(if key == number { "去向 " } else { " · " })?;
            if let Some(&(head, root)) = found.get(&key) {
                index.concept(state, head, root)?;
            } else {
                index.link(
                    "风险清单",
                    Some(&state.stable_id(key)),
                    Some(&format!("隔离 {key}")),
                )?;
            }
        }
        index.take("\n\n")?;
        for (offset, proof) in item.evidence.iter().enumerate() {
            index.take(&citation_number(number, item, offset + 1))?;
            index.take(" ")?;
            let page = if state.chapter.is_some() {
                index.document_page(state, &item.run, item.page)?;
                item.page
            } else {
                index.take("第 ")?;
                let page = index.number()?;
                index.take(" 页")?;
                page
            };
            index.take(" · 字节 ")?;
            let start = index.number()?;
            index.take(" 至 ")?;
            let end = index.number()?;
            check(
                (page, start, end) == (item.page, proof.start, proof.end)
                    && end.checked_sub(start) == Some(proof.quote.len())
                    && end > start,
                "证据串页或跨度不符",
            )?;
            index.take(" · ")?;
            if state.chapter.is_some() {
                let finding = if state.claims[&number].verdict == review::Verdict::Unrelated {
                    "仅定位，原段不支持"
                } else if found.contains_key(&number) {
                    "原段与摘录一致"
                } else {
                    "原段待核"
                };
                index.take(finding)?;
            } else {
                index.field(&proof.relation)?;
            }
            index.take("：")?;
            index.field(&proof.quote)?;
            index.block(&proof_id(item, offset + 1))?;
            count += 1;
        }
    }
    index.finish()?;
    Ok(count)
}

fn read_account(state: &State, notes: &Notes, summary: &str) -> Result<()> {
    let mut account = Reader::open(state, notes, "对账", "导入与核对对账")?;
    account.link("首页", None, None)?;
    account.take(" · ")?;
    account.link("风险清单", None, None)?;
    account.take("\n\n")?;
    if state.chapter.is_some() {
        account.take(
            "尝试记录均为模拟，未产生服务回执或模型费用。失败段未取得候选，另列于风险清单。\n\n",
        )?;
    }
    for run in state.input.counts().as_array().ok_or("缺少对账")? {
        account.field(run["run"].as_str().ok_or("缺来源运行")?)?;
        for (prefix, field) in [
            (" · ", "pages"),
            (" 页，", "units"),
            (" 单元：成功 ", "confirmed"),
            ("，失败 ", "failed"),
            ("。", "attempts"),
            (" 次尝试，缺回执 ", "missing_receipts"),
            ("，不可解析或缺失 ", "unparsed"),
            ("。可解析候选 ", "parsed_candidates"),
            ("，入库 ", "stored"),
            ("，未入库 ", "not_stored"),
            ("，证据 ", "evidence"),
        ] {
            account.take(prefix)?;
            account.take(&run[field].to_string())?;
        }
        account.take("。\n\n")?;
    }
    account.take(summary)?;
    account.finish()
}

pub(super) fn check_notes(state: &State, notes: &Notes) -> Result<Value> {
    let plan = state.plan.as_ref().ok_or("缺少编排")?;
    let manifest: Value = serde_json::from_str(notes.get("对账.json").ok_or("缺对账清单")?)?;
    let layout = Layout::read(state, &manifest)?;
    let by_page = layout != Layout::Flat;
    let guided = layout == Layout::Guide;
    check(
        notes.len()
            == plan.topics.len() + 5 + usize::from(guided) + usize::from(state.chapter.is_some())
            && manifest["files"]
                .as_object()
                .is_some_and(|files| files.len() + 1 == notes.len()),
        "笔记数量不符",
    )?;
    let mut home = Reader::open(state, notes, "首页", "学习路径")?;
    if let Some(c) = &state.chapter {
        home.take("## ")?;
        home.field(c.chapter_title())?;
        home.take("\n\n")?;
        home.link("按资料阅读", None, None)?;
        home.take(" · 按资料名和页码查找原段及去向。\n\n")?;
    }
    home.take(&format!("{GUIDE}\n\n"))?;
    if let Some(ed) = &state.edition {
        home.take(&format!("> **本地编排** · 云端已复核拟入正文的解释，协调完成 {} / {} 批后因单次用量超限停机。其余协调与学习顺序取自本地提纲，未经人工签署。\n\n",ed.confirmed_packets,ed.total_packets))?;
    }
    if !state.reading.is_empty() {
        home.take("> **同段对读** · 本次另收起 ")?;
        check(home.number()? == state.reading.len(), "对读选择计数不符")?;
        home.take(" 条解释。点“查看原解释”可对照两种表述。引文重合不代表含义相同。\n\n")?;
    }
    let pages = if guided {
        state.input.physical_pages()?
    } else if state.edition.is_some() {
        Layout::unit_pages(state)?
    } else {
        BTreeSet::new()
    };
    if let Some(ed) = &state.edition
        && !ed.missing_pages.is_empty()
    {
        home.take("> **阅读缺口** · 物理页 ")?;
        for (i, &page) in ed.missing_pages.iter().enumerate() {
            if i > 0 {
                home.take("、")?;
            }
            if by_page {
                home.link(
                    "风险清单",
                    Some(&format!("p-{page}")),
                    Some(&page.to_string()),
                )?;
            } else {
                check(home.number()? == page, "阅读缺口页号不符")?;
            }
        }
        home.take(" 尚无正文。请结合原书和[[风险清单]]阅读。\n\n")?;
    }
    if guided {
        home.link("按页阅读", None, None)?;
        home.take(" · 物理页 ")?;
        home.page_links(&pages)?;
        home.take("\n\n")?;
    }
    let (found, index_by_page) = read_lessons(state, notes, plan, &mut home, layout)?;
    if let Some(ed) = &state.edition {
        let covered: BTreeSet<_> = found.keys().map(|&key| state.item(key).page).collect();
        check(
            pages.difference(&covered).eq(ed.missing_pages.iter()),
            "缺页对账不符",
        )?;
    }
    let evidence = read_sources(state, notes, &found)?;
    let risk_pages = dispositions::check_all(state, notes, &found, &manifest, by_page)?;
    if guided {
        index_by_page.verify(state, notes, &pages, &risk_pages)?;
    }
    let page_blocks = risk_pages.len()
        + if guided { pages.len() } else { 0 }
        + documents::check_materials(state, notes, &found)?;
    let total = state.input.candidates.len();
    let mut covered = 0;
    let mut partial = 0;
    for number in 1..=total {
        let keys = [number, number + total, number + 2 * total];
        if keys.iter().any(|key| found.contains_key(key)) {
            covered += 1;
            if keys
                .iter()
                .any(|key| state.risks.contains_key(key) || state.holds.contains(key))
            {
                partial += 1;
            }
        }
    }
    let isolated = state.risks.len() + state.holds.len();
    let claims = found.len() + isolated;
    check(
        claims == state.claims.len()
            && manifest["covered"] == covered
            && manifest["partial"] == partial
            && manifest["notice"] == NOTICE
            && manifest["scope"] == boundary(state)
            && manifest["input"] == serde_json::to_value(&state.input)?
            && manifest["plan"] == serde_json::to_value(plan)?
            && manifest["coordination"] == serde_json::to_value(&state.coordination)?
            && manifest["local_outline"] == json!(state.edition)
            && manifest["status"] == state.status()?,
        "投影对账不符",
    )?;
    let summary = format!(
        "正文涉及 {covered} / {total} 个已存候选，其中 {partial} 个仅部分收录。共 {claims} 条主张，隔离 {isolated} 条。\n\n"
    );
    read_account(state, notes, &summary)?;
    home.take("\n")?;
    home.take(&summary)?;
    home.take("[[来源索引]] · [[风险清单]] · [[对账]]\n\n")?;
    home.finish()?;
    let mut blocks = BTreeSet::new();
    let mut links = 0;
    for (file, body) in notes.iter().filter(|(name, _)| name.ends_with(".md")) {
        links += body.matches("[[").count();
        for id in body
            .lines()
            .filter_map(|line| line.rsplit_once(" ^").map(|pair| pair.1))
        {
            check(blocks.insert(id), "重复块标识")?;
        }
        check(
            manifest["files"][file] == hash(body.as_bytes()),
            "笔记摘要不符",
        )?;
    }
    check(
        blocks.len() == claims + evidence + total + page_blocks + state.reading.len(),
        "块分母不符",
    )?;
    Ok(
        json!({"human_review":"pending","mode":"offline_unverified","notice":NOTICE,"scope":boundary(state),
        "files":notes.len(),"links":links,"concepts":state.roots.len(),"evidence":evidence,"revision":state.revision,
        "covered":covered,"total":total,"partial":partial,"isolated":isolated}),
    )
}
