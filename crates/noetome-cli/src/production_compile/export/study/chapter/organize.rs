use super::*;

#[derive(Deserialize, Serialize, Default)]
#[serde(deny_unknown_fields)]
struct Response {
    sections: Vec<Section>,
    hold: Vec<usize>,
}
#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Section {
    title: String,
    paragraphs: Vec<Vec<Sentence>>,
}
#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Sentence {
    ids: Vec<usize>,
    text: String,
}

fn terms(s: &str) -> BTreeSet<String> {
    s.chars()
        .collect::<Vec<_>>()
        .windows(2)
        .filter(|w| w.iter().all(|c| c.is_alphabetic()))
        .map(|w| w.iter().collect())
        .collect()
}

// Local mode is extractive. A batch bounds comparison cost but never
// determines an article or an individual paragraph by itself.
fn offline(data: &Value, g: &Group) -> ResultOf<Response> {
    let mut clusters = Vec::<(BTreeSet<String>, Vec<Sentence>)>::new();
    for (n, id) in g.ids.iter().enumerate() {
        let a = &data["records"][id]["atom"];
        let content = field_str(a, "content")?;
        let mut words = terms(content);
        for cid in field_array(a, "concept_ids")? {
            words.extend(terms(field_str(
                &data["concepts"][cid.as_str().unwrap_or("")],
                "canonical_name",
            )?));
        }
        let matched = clusters
            .iter()
            .enumerate()
            .filter(|(_, (_, c))| c.len() < 12)
            .map(|(i, (tokens, _))| (words.intersection(tokens).count(), i))
            .max()
            .filter(|(n, _)| *n >= 2);
        let sentence = Sentence {
            ids: vec![n + 1],
            text: content.to_owned(),
        };
        if let Some((_, i)) = matched {
            clusters[i].0.extend(words);
            clusters[i].1.push(sentence);
        } else {
            clusters.push((words, vec![sentence]));
        }
    }
    let mut result = Response::default();
    for (_, sentences) in clusters {
        let title = sentences
            .iter()
            .flat_map(|s| s.text.split(['。', '；', '：', '，']))
            .map(str::trim)
            .filter(|s| audit::heading(s) && s.chars().count() >= 6)
            .find(|s| {
                [
                    "是",
                    "有",
                    "以",
                    "为",
                    "能",
                    "称",
                    "属",
                    "可",
                    "在",
                    "取决于",
                    "不同",
                    "使",
                    "影响",
                    "随",
                    "变化",
                    "增加",
                    "减少",
                    "上升",
                    "下降",
                    "形成",
                    "需要",
                    "分布",
                    "包含",
                    "包括",
                    "相同",
                    "来自",
                    "通过",
                ]
                .iter()
                .any(|v| s.contains(v))
            })
            .map(str::to_owned);
        if let Some(title) = title {
            let mut paragraphs = Vec::new();
            let mut paragraph = Vec::new();
            let mut size = 0;
            for s in sentences {
                size += s.text.chars().count();
                paragraph.push(s);
                if size >= 100 {
                    paragraphs.push(std::mem::take(&mut paragraph));
                    size = 0;
                }
            }
            if !paragraph.is_empty() {
                paragraphs.push(paragraph);
            }
            result.sections.push(Section { title, paragraphs });
        } else {
            result
                .hold
                .extend(sentences.iter().flat_map(|s| s.ids.iter().copied()));
        }
    }
    Ok(result)
}

fn dangling(text: &str) -> bool {
    [
        "他曾",
        "他没",
        "他在",
        "他还",
        "他们",
        "她在",
        "她还",
        "上述",
        "该文",
        "原文",
        "本页",
        "此图",
        "这一统计",
        "这一数字",
        "这一结果",
        "这种说法",
        "相关研究内容还",
        "该图",
        "如图",
        "其中包括",
    ]
    .iter()
    .any(|s| text.starts_with(s))
}

fn clause_key(s: &str) -> String {
    // Chinese commas can move during rewriting. Do not normalize a sign,
    // decimal point, case-sensitive unit or a word boundary in Latin prose.
    s.trim().replace('，', "")
}

// This gate can defer a possible repetition but cannot conflate its sources.
// Changed conditions and additional material remain independently traceable.
pub(super) fn repeated(
    text: &str,
    written: &BTreeSet<String>,
    recent: &std::collections::VecDeque<String>,
) -> bool {
    let clauses: Vec<_> = text
        .split(['。', '；', '！'])
        .map(clause_key)
        .filter(|c| !c.is_empty())
        .collect();
    if clauses.is_empty() {
        return false;
    }
    if clauses.iter().all(|s| written.contains(s)) {
        return true;
    }
    clauses.len() > 1
        && clauses
            .iter()
            .any(|s| s.chars().count() >= 8 && written.contains(s))
        && clauses.iter().all(|s| {
            if written.contains(s) {
                return true;
            }
            let a = terms(s);
            a.len() >= 8
                && recent.iter().rev().take(8).any(|p| {
                    if audit::quantities(s) != audit::quantities(p)
                        || ["不", "未", "仅", "可能", "除非"]
                            .iter()
                            .any(|w| s.contains(w) != p.contains(w))
                    {
                        return false;
                    }
                    let b = terms(p);
                    a.intersection(&b).count() * 5 >= 4 * a.len().max(b.len())
                })
        })
}

fn resolve(g: &Group, index: usize) -> ResultOf<&str> {
    index
        .checked_sub(1)
        .and_then(|n| g.ids.get(n))
        .map(String::as_str)
        .ok_or_else(|| integrity("模型引用了批次外的事实。"))
}

fn sentence_claims(ch: &Chapter, g: &Group, s: &Sentence) -> ResultOf<Vec<Value>> {
    render::plain(&s.text)?;
    if s.ids.is_empty() || s.ids.len() > 12 || s.text.len() > 2048 || s.text.contains(['?', '？'])
    {
        return Err(integrity("句子缺少明确主张。"));
    }
    let data = &ch.input["data"];
    let mut combined = String::new();
    for i in &s.ids {
        combined.push_str(field_str(
            &data["records"][resolve(g, *i)?]["atom"],
            "content",
        )?);
        combined.push(' ');
    }
    let mut claims = Vec::new();
    for i in &s.ids {
        let id = resolve(g, *i)?;
        claims.push(audit::claim(data, id, &s.text, &combined)?);
        for alias in ch.aliases.get(id).into_iter().flatten() {
            let mut item = audit::claim(data, alias, &s.text, &combined)?;
            item["merge_into"] = json!(id);
            claims.push(item);
        }
    }
    Ok(claims)
}

pub(super) fn compile(
    ch: &Chapter,
    answers: &[author::Answer],
    retained: Option<retain::Retained>,
) -> ResultOf<(Files, Value)> {
    let data = &ch.input["data"];
    let mut held = ch.held.clone();
    let conflicts = audit::contradictions(data)?;
    if retained
        .as_ref()
        .is_some_and(|r| !r.ids.is_disjoint(&conflicts))
    {
        return Err(integrity("保留段落与待核量值冲突。"));
    }
    let mut written = BTreeSet::new();
    let mut recent = std::collections::VecDeque::new();
    let mut changed = BTreeSet::new();
    let mut topics = Vec::<Value>::new();
    let mut positions = BTreeMap::<String, usize>::new();
    let mut failures = 0;
    let mut section_hashes = Vec::new();
    for (i, g) in ch.groups.iter().enumerate() {
        let proposal = match ch.profile.mode {
            Mode::Offline => offline(data, g)?,
            Mode::Assisted => serde_json::from_value(
                answers
                    .get(i)
                    .ok_or_else(|| integrity("章节回执不完整。"))?
                    .value
                    .clone(),
            )
            .map_err(|_| integrity(format!("第 {} 批写作结构无效，原响应已保留。", i + 1)))?,
        };
        section_hashes.push(digest(&proposal)?);
        let mut seen = BTreeSet::new();
        for j in &proposal.hold {
            let id = resolve(g, *j)?;
            if !seen.insert(*j) {
                return Err(integrity("重复分配待核项。"));
            }
            held.insert(id.into(), "未形成有充分上下文的正文，保留候选核对。".into());
        }
        for section in proposal.sections {
            let title = match ch.profile.section_titles.get(&section.title) {
                Some(local) => {
                    changed.insert(section.title);
                    local.clone()
                }
                None => section.title,
            };
            let heading = audit::heading(&title) && title != ch.profile.title;
            let mut paragraphs = Vec::new();
            for mut para in section.paragraphs {
                let mut text = String::new();
                let mut claims = Vec::new();
                let mut accepted = Vec::new();
                for sentence in &mut para {
                    sentence.text = audit::display_powers(&sentence.text);
                    for index in &sentence.ids {
                        resolve(g, *index)?;
                        if !seen.insert(*index) {
                            return Err(integrity("同一候选在批次中有多个主要去向。"));
                        }
                    }
                    if sentence.ids.is_empty() {
                        return Err(integrity("写作句子没有输入映射。"));
                    }
                    if let Some(kept) = &retained {
                        let ids = sentence
                            .ids
                            .iter()
                            .map(|i| resolve(g, *i))
                            .collect::<ResultOf<Vec<_>>>()?;
                        if ids.iter().any(|id| kept.ids.contains(*id)) {
                            for id in ids.iter().filter(|id| !kept.ids.contains(**id)) {
                                held.insert(
                                    (*id).to_owned(),
                                    "交叉改写涉及保留段落，留待核对。".into(),
                                );
                            }
                            continue;
                        }
                    }
                    if sentence
                        .ids
                        .iter()
                        .any(|n| conflicts.contains(&g.ids[*n - 1]))
                    {
                        for j in &sentence.ids {
                            held.insert(
                                resolve(g, *j)?.into(),
                                "同一条件下量值不一致，保留各方依据。".into(),
                            );
                        }
                        continue;
                    }
                    let valid = if heading {
                        sentence_claims(ch, g, sentence)
                    } else {
                        Err(integrity("标题不符合简短陈述句约束。"))
                    };
                    match valid {
                        Ok(items) => {
                            if (text.is_empty() && dangling(&sentence.text))
                                || sentence.text.starts_with("原文")
                            {
                                failures += 1;
                                for j in &sentence.ids {
                                    held.insert(
                                        resolve(g, *j)?.into(),
                                        "缺少所指对象或仅为版面描述。".into(),
                                    );
                                }
                                continue;
                            }
                            if repeated(&sentence.text, &written, &recent) {
                                for j in &sentence.ids {
                                    held.insert(
                                        resolve(g, *j)?.into(),
                                        "表述可能重复，依据或适用范围仍需核对。".into(),
                                    );
                                }
                                continue;
                            }
                            for part in sentence
                                .text
                                .split(['。', '；', '！'])
                                .map(str::trim)
                                .filter(|s| !s.is_empty())
                            {
                                let key = clause_key(part);
                                if written.insert(key.clone()) {
                                    recent.push_back(key);
                                    if recent.len() > 8 {
                                        recent.pop_front();
                                    }
                                }
                            }
                            text.push_str(&sentence.text);
                            claims.extend(items);
                            accepted.extend_from_slice(&sentence.ids);
                        }
                        Err(_) => {
                            failures += 1;
                            for j in &sentence.ids {
                                held.insert(
                                    resolve(g, *j)?.into(),
                                    "标题、引文、限定或量值未通过独立检查。".into(),
                                );
                            }
                        }
                    }
                }
                if text.is_empty() {
                    continue;
                }
                if render::plain(&text).is_err()
                    || claims
                        .iter()
                        .any(|c| text.matches(c["phrase"].as_str().unwrap_or("")).count() != 1)
                {
                    for j in accepted {
                        held.insert(resolve(g, j)?.into(), "段内定位不唯一，请回查原文。".into());
                    }
                    failures += 1;
                    continue;
                }
                paragraphs.push(json!({"text":text,"claims":claims}));
            }
            if paragraphs.is_empty() {
                continue;
            }
            // An explicit many-to-one title map appends to ONE canonical section.
            let pos = *positions.entry(title.to_lowercase()).or_insert_with(|| {
                topics.push(json!({"title":title,"paragraphs":[]}));
                topics.len() - 1
            });
            topics[pos]["paragraphs"]
                .as_array_mut()
                .unwrap()
                .extend(paragraphs);
        }
        for (j, id) in g.ids.iter().enumerate() {
            if !seen.contains(&(j + 1)) {
                held.insert(id.clone(), "写作时未分配，保留待补。".into());
                failures += 1;
            }
        }
    }
    if changed.len() != ch.profile.section_titles.len() {
        return Err(integrity("本地标题指定了不存在的小节。"));
    }
    for (id, aliases) in &ch.aliases {
        if let Some(reason) = held.get(id).cloned() {
            for alias in aliases {
                held.insert(alias.clone(), reason.clone());
            }
        }
    }
    let retained_count = retained.as_ref().map_or(0, |r| r.ids.len());
    if let Some(kept) = retained {
        retain::apply(ch, kept, &mut topics, &mut held)?;
    }
    if topics.is_empty() {
        return Err(integrity("没有主题通过来源及正文核对。"));
    }
    let pending = field_array(data, "order")?
        .iter()
        .filter_map(|id| {
            held.get(id.as_str()?)
                .map(|r| json!({"atom_id":id,"reason":r}))
        })
        .collect::<Vec<_>>();
    let draft = json!({"schema_version":1,"selection":data["selection"],"input_sha256":ch.input["input_sha256"],
        "title":ch.profile.title,"topics":topics,"pending":pending});
    let plan =
        serde_json::from_value(draft.clone()).map_err(|_| integrity("自动编排格式错误。"))?;
    let (mut files, mut report) = render::compile(&plan, &ch.input, &digest(&draft)?)?;
    let audit = audit::reconcile(&ch.input, &files)?;
    let mode = if ch.profile.mode == Mode::Offline {
        "离线摘编"
    } else {
        "按主题改写"
    };
    let mut guide = String::from_utf8(files.remove(GUIDE).unwrap())
        .map_err(|_| integrity("导读编码损坏。"))?
        .replace(
            "本样章使用手工编排的离线计划。",
            &format!("本章由程序自动编排，采用{mode}。"),
        );
    if retained_count != 0 {
        writeln!(
            guide,
            "\n其中 {retained_count} 条输入沿用同版本的手工样章，替代相应的自动段落。"
        )
        .unwrap();
    }
    if !changed.is_empty() {
        writeln!(guide, "\n{} 个小标题按本地编排调整。", changed.len()).unwrap();
    }
    guide.push_str("\n[[编排对账]]\n");
    files.insert(GUIDE, guide.into_bytes());
    let counts = format!(
        "# 编排对账\n\n{} 个主题，共 {} 段。输入 {} 条，正文采用 {} 条，合并 {} 条，待核 {} 条，未分配 0 条。\n\n跨页段落 {} 个，关联 {} 处引文。另有 {} 页没有独立候选，详见[[待核对]]。\n\n| 项目 | 正文及合并 | 待核 |\n| --- | ---: | ---: |\n| 限定 | {} | {} |\n| 已知量值 | {} | {} |\n\n定位和用词检查不代表科学审定。请在[[来源索引]]按段落核对，原始去向和理由保存在独立索引中。\n",
        topics.len(),
        report["paragraphs"],
        report["atoms"],
        audit["adopted"],
        audit["merged"],
        audit["pending"],
        audit["cross_page_paragraphs"],
        audit["evidence"],
        audit["no_atoms"],
        audit["qualifiers_body_pending"][0],
        audit["qualifiers_body_pending"][1],
        audit["known_body_pending"][0],
        audit["known_body_pending"][1]
    );
    files.insert("编排对账.md", counts.into_bytes());
    report["mode"] = json!(ch.profile.mode);
    report["schema_version"] = json!(2);
    report["pin"] = json!(ch.pin);
    report["retained_inputs"] = json!(retained_count);
    report["edited_titles"] = json!(changed.len());
    report["topics"] = json!(topics.len());
    report["check_failures"] = json!(failures);
    report["audit"] = audit;
    let tokens = answers
        .iter()
        .try_fold(0u64, |total, a| total.checked_add(a.tokens))
        .ok_or_else(|| integrity("章节用量溢出。"))?;
    report["tokens"] = json!(tokens);
    let mut index = strict_json(&files[INDEX], "章节索引")?;
    files.insert(PENDING, notes::pending(ch, &mut index)?);
    let sources = String::from_utf8(files.remove(SOURCES).unwrap())
        .map_err(|_| integrity("来源索引编码损坏。"))?
        .replace("本样章未附原件。", "本章未附原件。");
    files.insert(SOURCES, sources.into_bytes());
    for name in [GUIDE, SOURCES, PENDING, "编排对账.md"] {
        report["files"][name] = json!(sha256(&files[name]));
    }
    index["report"] = report.clone();
    index["profile"] = json!(ch.profile);
    index["batches"]=json!(ch.groups.iter().enumerate().map(|(i,g)|json!({"key":g.key,"ids":g.ids,
        "response_plan_sha256":section_hashes[i],"receipt_sha256":answers.get(i).map(|a|&a.receipt)})).collect::<Vec<_>>());
    files.insert(INDEX, encode(&index)?);
    Ok((files, report))
}
