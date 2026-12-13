use super::*;
use organize::Kind;
use std::fmt::Write;

const BANNER: &str = "> **待人工复核 · 离线输入，未验证真实模型或科学正确性。**\n\n";
type Notes = BTreeMap<String, String>;

fn plain(text: &str) -> String {
    let mut result = String::new();
    for letter in text.chars() {
        match letter {
            '\n' | '\r' | '\t' => result.push(' '),
            '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}' | '\u{2028}' | '\u{2029}' => {
                result.push(' ')
            }
            value if value.is_control() => result.push(' '),
            value
                if value.is_ascii_punctuation()
                    && !matches!(value, ',' | ';' | '?' | '(' | ')' | '-') =>
            {
                write!(result, "&#{};", value as u32).expect("string write");
            }
            value => result.push(value),
        }
    }
    result
}

fn proof_id(id: &str) -> String {
    format!("e-{}", &hash(id.as_bytes())[..24])
}

pub(super) fn topic(state: &State, head: usize) -> String {
    let title = state.claims[&head]
        .subject
        .chars()
        .filter(|letter| letter.is_alphanumeric())
        .take(14)
        .collect::<String>();
    format!("主题-{title}-{}", state.stable_id(head))
}

fn link(state: &State, head: usize, key: usize) -> String {
    format!(
        "[[{}#^{}|{}]]",
        topic(state, head),
        state.stable_id(key),
        plain(&state.claims[&key].subject)
    )
}

fn citations(state: &State, key: usize) -> String {
    let item = state.item(key);
    item.evidence
        .iter()
        .enumerate()
        .map(|(index, proof)| {
            format!(
                "[[来源索引#^{}|第{}页·{}]]",
                proof_id(&proof.id),
                item.page,
                index + 1
            )
        })
        .collect::<Vec<_>>()
        .join("、")
}

fn explain(state: &State, key: usize) -> String {
    let claim = &state.claims[&key];
    let item = state.item(key);
    let limits = if item.conditions.is_empty() {
        String::new()
    } else {
        format!(" **限定**：{}。", plain(&item.conditions.join("；")))
    };
    format!(
        "{}{} {}",
        plain(&claim.detail),
        limits,
        citations(state, key)
    )
}

fn render(state: &State) -> Result<Notes> {
    let plan = state.plan.as_ref().ok_or("尚未完整编排")?;
    let mut notes = Notes::new();
    let mut home = format!(
        "# 学习路径\n\n{BANNER}按下列次序学习。每个主题从核心对象出发，列出前提、互补解释和可回查的物理页。\n\n"
    );
    let mut sources = format!(
        "# 来源索引\n\n{BANNER}[[首页]] · 原页 UTF-8 字节范围为左闭右开；换行在阅读视图中折为空格，逐字原文见对账文件。\n\n"
    );
    for source in &state.input.sources {
        writeln!(
            sources,
            "- {} · {} · {}",
            plain(source["scope"]["display_name"].as_str().ok_or("缺来源名")?),
            source["scope"]["source_sha256"],
            source["run"]
        )?;
    }
    let mut risk = format!(
        "# 风险清单\n\n{BANNER}[[首页]] · 仅定位，不作正文依据。图表、公式、版面及缺字须对照原书核验。\n\n"
    );
    let mut placements = BTreeMap::new();
    let mut details = BTreeSet::new();
    for (index, (head, ids, after)) in plan.topics.iter().enumerate() {
        let title = plain(&state.claims[head].subject);
        let map = ids
            .iter()
            .map(|key| link(state, *head, *key))
            .collect::<Vec<_>>()
            .join("、");
        writeln!(
            home,
            "{}. {} · {} 个核心对象\n",
            index + 1,
            link(state, *head, *head),
            ids.len()
        )?;
        let mut note = format!("# {title}\n\n{BANNER}[[首页|学习路径]] · [[风险清单]]\n\n");
        if !after.is_empty() {
            let prerequisites = after
                .iter()
                .map(|key| link(state, *key, *key))
                .collect::<Vec<_>>()
                .join("、");
            writeln!(note, "先掌握：{prerequisites}\n")?;
        }
        writeln!(note, "本节：{map}\n")?;
        for &root in ids {
            let members = &state.roots[&root];
            let subject = &state.claims[&root].subject;
            writeln!(note, "## {}\n", plain(subject))?;
            let aliases = std::iter::once(root)
                .chain(members.iter().map(|member| member.0))
                .map(|key| &state.item(key).name)
                .filter(|name| *name != subject)
                .collect::<BTreeSet<_>>();
            if !aliases.is_empty() {
                writeln!(
                    note,
                    "原概念名：{}\n",
                    aliases
                        .into_iter()
                        .map(|name| plain(name))
                        .collect::<Vec<_>>()
                        .join("、")
                )?;
            }
            writeln!(
                note,
                "{} ^{}\n",
                explain(state, root),
                state.stable_id(root)
            )?;
            placements.insert(root, (*head, root));
            for &(key, kind, _) in members {
                placements.insert(key, (*head, root));
                let content = if kind == Kind::Duplicate {
                    citations(state, key)
                } else {
                    explain(state, key)
                };
                writeln!(note, "**{}**：{}\n", kind.label(), content)?;
            }
            for key in std::iter::once(root).chain(
                members
                    .iter()
                    .filter(|member| member.1 != Kind::Duplicate)
                    .map(|member| member.0),
            ) {
                let detail = &state.claims[&key].detail;
                let normalized = detail
                    .chars()
                    .filter(|letter| letter.is_alphanumeric())
                    .collect::<String>();
                check(
                    review::chinese(detail) >= 20 && details.insert(normalized),
                    "重复规范详解或正文空洞，需重新协调",
                )?;
            }
        }
        if let Some((next, _, _)) = plan.topics.get(index + 1) {
            writeln!(note, "下一节：{}", link(state, *next, *next))?;
        }
        notes.insert(format!("{}.md", topic(state, *head)), note);
    }
    let mut covered = BTreeSet::new();
    let mut ledger = Vec::new();
    for (&key, claim) in &state.claims {
        let item = state.item(key);
        let disposition = if let Some(&(head, root)) = placements.get(&key) {
            covered.insert(&item.atom);
            json!({"note":topic(state,head),"canonical":state.stable_id(root)})
        } else {
            let reason = if state.holds.contains(&key) {
                "协调冲突或缺证"
            } else {
                state.risks.get(&key).ok_or("遗漏核对结果")?
            };
            writeln!(
                risk,
                "- **{}** · {}：{} {}",
                plain(reason),
                plain(&item.name),
                plain(&item.text),
                citations(state, key)
            )?;
            json!({"risk":reason})
        };
        ledger.push(json!({"claim":key,"stable_id":state.stable_id(key),"atom":item.atom,"review":claim,"result":disposition}));
    }
    check(
        !covered.is_empty()
            && covered.len() * 10 >= state.input.candidates.len()
            && details.len() >= state.input.candidates.len().div_ceil(20),
        "正文实质覆盖不足",
    )?;
    for (index, item) in state.input.candidates.iter().enumerate() {
        let mut links = BTreeSet::new();
        for slot in 0..3 {
            let key = index + 1 + slot * state.input.candidates.len();
            if let Some(&(head, root)) = placements.get(&key) {
                links.insert(link(state, head, root));
            }
        }
        if links.is_empty() {
            links.insert("[[风险清单]]".into());
        }
        writeln!(
            sources,
            "\n### 第 {} 页 · {}\n\n{}\n\n原主张（未签署）：{}\n",
            item.page,
            plain(&item.name),
            links.into_iter().collect::<Vec<_>>().join("、"),
            plain(&item.text)
        )?;
        for proof in &item.evidence {
            writeln!(
                sources,
                "第 {} 页 · 字节 {} 至 {} · {}：{} ^{}\n",
                item.page,
                proof.start,
                proof.end,
                plain(&proof.relation),
                plain(&proof.quote),
                proof_id(&proof.id)
            )?;
        }
    }
    writeln!(risk, "\n## 原始失败、缺回执和未入库候选\n")?;
    for item in state
        .input
        .attempts
        .iter()
        .filter(|item| item["state"] == "failed")
        .chain(state.input.rejected.iter())
    {
        let name = item["atom"]["concept"].as_str().unwrap_or("历史请求");
        writeln!(
            risk,
            "- 第 {} 页 · {} · {} · {}",
            item["page"],
            plain(name),
            plain(item["reason"].as_str().unwrap_or("未解析")),
            item["request"]
        )?;
    }
    let mut account = format!("# 导入与核对对账\n\n{BANNER}[[首页]] · [[风险清单]]\n\n");
    for run in state.input.counts().as_array().ok_or("缺少对账")? {
        writeln!(
            account,
            "- {} 页，{} 单元：成功 {}，失败 {}。{} 次尝试，缺回执 {}，不可解析或缺失 {}。可解析候选 {}，入库 {}，未入库 {}，证据 {}。",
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
    writeln!(
        home,
        "\n正文覆盖 {} / {} 个已存候选，{} 条主张隔离。\n\n[[来源索引]] · [[风险清单]] · [[对账]]",
        covered.len(),
        state.input.candidates.len(),
        state.claims.len() - placements.len()
    )?;
    notes.insert("首页.md".into(), home);
    notes.insert("风险清单.md".into(), risk);
    notes.insert("来源索引.md".into(), sources);
    notes.insert("对账.md".into(), account);
    let hashes = notes
        .iter()
        .map(|(name, body)| (name, hash(body.as_bytes())))
        .collect::<BTreeMap<_, _>>();
    let manifest = json!({"status":state.status()?,"files":hashes,"input":state.input,"claims":ledger,"covered":covered.len(),"coordination":state.coordination,"plan":plan});
    notes.insert("对账.json".into(), manifest.to_string());
    Ok(notes)
}

fn audit(state: &State, notes: &Notes) -> Result<Value> {
    let mut blocks = BTreeMap::new();
    let mut links = Vec::new();
    for (name, body) in notes.iter().filter(|(name, _)| name.ends_with(".md")) {
        check(body.contains(BANNER), "缺少待审声明")?;
        for line in body.lines() {
            if let Some((content, key)) = line.rsplit_once(" ^") {
                check(
                    !content.is_empty() && blocks.insert(key, (name, content)).is_none(),
                    "空块或重复标识",
                )?;
            }
            for part in line.split("[[").skip(1) {
                let (link, _) = part.split_once("]]").ok_or("链接未闭合")?;
                links.push(link.split('|').next().ok_or("空链接")?);
            }
        }
    }
    for link in &links {
        let (target, block) = link
            .split_once("#^")
            .map_or((*link, None), |(name, key)| (name, Some(key)));
        let path = format!("{target}.md");
        check(
            notes.contains_key(&path)
                && block
                    .is_none_or(|key| blocks.get(key).is_some_and(|(owner, _)| **owner == path)),
            "链接未命中预期文件或块",
        )?;
    }
    let mut count = 0;
    for item in &state.input.candidates {
        for proof in &item.evidence {
            let (name, line) = blocks.get(proof_id(&proof.id).as_str()).ok_or("无来源块")?;
            check(
                *name == "来源索引.md"
                    && line.contains(&plain(&proof.quote))
                    && proof.end.checked_sub(proof.start) == Some(proof.quote.len()),
                "证据原文不符",
            )?;
            count += 1;
        }
    }
    check(
        blocks.len() == state.roots.len() + count,
        "规范说明或证据块分母不符",
    )?;
    for (head, ids, _) in &state.plan.as_ref().ok_or("缺少编排")?.topics {
        let path = format!("{}.md", topic(state, *head));
        let body = notes.get(&path).ok_or("缺主题正文")?;
        for &key in ids {
            let (owner, line) = blocks
                .get(state.stable_id(key).as_str())
                .ok_or("缺规范说明")?;
            check(
                **owner == path
                    && line.contains(&plain(&state.claims[&key].detail))
                    && line.contains(&citations(state, key)),
                "规范说明或证据目标错位",
            )?;
            for &(member, kind, _) in &state.roots[&key] {
                check(
                    body.contains(&citations(state, member))
                        && (kind == Kind::Duplicate
                            || body.contains(&plain(&state.claims[&member].detail))),
                    "遗漏多来源或互补说明",
                )?;
            }
        }
    }
    Ok(
        json!({"human_review":"pending","mode":"offline_unverified","files":notes.len(),"links":links.len(),"concepts":state.roots.len(),"evidence":count,"revision":state.revision}),
    )
}

pub(super) fn verify(state: &State, output: &Path) -> Result<Value> {
    let root = files::directory(output)?;
    let expected = render(state)?;
    let mut actual = Notes::new();
    for entry in fs::read_dir(&root)? {
        let entry = entry?;
        let name = entry.file_name().into_string().map_err(|_| "文件名无效")?;
        let reference = expected.get(&name).ok_or("多余导出项")?;
        let body = String::from_utf8(files::read(&entry.path(), reference.len())?)?;
        check(body == *reference, "正文、证据或清单已改变")?;
        actual.insert(name, body);
    }
    check(actual.len() == expected.len(), "导出缺文件")?;
    audit(state, &actual)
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
