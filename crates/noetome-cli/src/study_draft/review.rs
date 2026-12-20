use super::*;
use import::Candidate;
mod parallel_text;
mod recovery;
#[cfg(test)]
mod visual_tests;
pub(super) use parallel_text::alternatives;

pub(super) const INSTRUCTION: &str = r#"独立核对。输入[编号,物理页,概念,原主张,限定,量值,证据数组]，证据为[关系,英文原文]。逐条穷尽拆分1至3个主张，只据所列原文核实对象、关系、条件、单位、电荷、否定、例外及必要英文；定位合法不等于支持，错列、漏字、无关或靠图猜测均不可通过。只答JSON {"ticket":"照抄","items":[[编号,[[裁决,对象,关系,宾语,中文详解,[证据序号],逐字短引,疑点]]]]}。各编号恰一次。裁决ok/number/formula/conflict/visual/weak/unrelated；仅完全支持且无风险用ok。ok时对象取概念或主张中连续2至18字，宾语取主张或原文连续2至20字；详解含对象、宾语和原主张英文缩写，30至80字，保留限制，不添加原文外知识；证据从1起，覆盖每条，短引逐字取自所引supports，至少8字符。非ok可用空串和空数组但必须写疑点。无疑点用空串。"#;

#[derive(Debug, Deserialize, Serialize, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub(super) enum Verdict {
    Ok,
    Number,
    Formula,
    Conflict,
    Visual,
    Weak,
    Unrelated,
}

#[derive(Deserialize, Serialize, Clone)]
#[serde(from = "(Verdict,String,String,String,String,Vec<usize>,String,String)")]
pub(super) struct Claim {
    pub verdict: Verdict,
    pub subject: String,
    pub relation: String,
    pub object: String,
    pub detail: String,
    pub refs: Vec<usize>,
    pub excerpt: String,
    pub doubt: String,
}

type WireClaim = (
    Verdict,
    String,
    String,
    String,
    String,
    Vec<usize>,
    String,
    String,
);

impl From<WireClaim> for Claim {
    fn from((verdict, subject, relation, object, detail, refs, excerpt, doubt): WireClaim) -> Self {
        Self {
            verdict,
            subject,
            relation,
            object,
            detail,
            refs,
            excerpt,
            doubt,
        }
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Review {
    ticket: String,
    items: Vec<(usize, Vec<Claim>)>,
}

#[derive(Clone)]
pub(super) struct Batch {
    pub start: usize,
    pub rows: Vec<Value>,
    pub supplement: bool,
}

impl Batch {
    pub(super) fn includes(&self, id: usize) -> bool {
        id != 0
            && self
                .rows
                .iter()
                .any(|row| row[0].as_u64() == Some(id as u64))
    }

    pub(super) fn needs_lines(&self) -> bool {
        self.supplement
            || self.rows.iter().any(|row| {
                row[6].as_array().is_some_and(|proofs| {
                    proofs.len() != 1
                        || proofs[0][1]
                            .as_str()
                            .is_some_and(|q| q.contains('\n') || q.len() > 320)
                })
            })
    }
}

pub(super) const SUPPLEMENT: &str = "supplement";

pub(super) const REVISIT: &str = "revisit";

impl State {
    pub(super) fn apply_action(&self) -> &'static str {
        if self.checking_support() {
            self.support.action()
        } else if self.sections.is_some() {
            sections::ACTION
        } else if self
            .batches
            .get(self.reviewed)
            .is_some_and(|batch| batch.supplement)
        {
            SUPPLEMENT
        } else if self.reviewed == 1 && self.batches.get(1).is_some_and(|batch| batch.start == 0) {
            REVISIT
        } else {
            "apply"
        }
    }

    // Recompute the same disjoint groups from the committed base reviews.
    // Never derive a new queue from the results of a previous supplement.
    pub(super) fn queue_supplements(&mut self) -> Result<()> {
        if self.reviewed != self.batches.len()
            || self.coordination.is_some()
            || self.batches.iter().any(|batch| batch.supplement)
        {
            return Ok(());
        }
        let mut extra: Vec<Batch> = Vec::new();
        let mut bytes = 0;
        for row in batches(&self.input)?
            .into_iter()
            .flat_map(|batch| batch.rows)
        {
            let id = row[0].as_u64().ok_or("候选编号无效")? as usize;
            if !recovery::eligible(self, id) {
                continue;
            }
            let size = row.to_string().len() + 1;
            if extra
                .last()
                .is_none_or(|batch| batch.rows.len() >= 18 || bytes + size > 11_500)
            {
                if extra.len() == 8 {
                    break;
                }
                extra.push(Batch {
                    start: id - 1,
                    rows: Vec::new(),
                    supplement: true,
                });
                bytes = 0;
            }
            extra.last_mut().ok_or("缺少补核批次")?.rows.push(row);
            bytes += size;
        }
        self.batches.extend(extra);
        Ok(())
    }

    pub(super) fn queue_revisit(&mut self) -> bool {
        if self.revision != 1 || self.reviewed != 1 || !self.claims.values().any(Claim::commentary)
        {
            return false;
        }
        if self.apply_action() != REVISIT {
            self.batches.insert(1, self.batches[0].clone());
        }
        true
    }
}

pub(super) fn batches(input: &Snapshot) -> Result<Vec<Batch>> {
    let mut result = Vec::new();
    let mut rows = Vec::new();
    let mut size = 0;
    let mut start = 0;
    for (index, item) in input.candidates.iter().enumerate() {
        let evidence = item
            .evidence
            .iter()
            .map(|proof| json!([proof.relation, proof.quote]))
            .collect::<Vec<_>>();
        let row = json!([
            index + 1,
            item.page,
            item.name,
            item.text,
            item.conditions,
            item.measure,
            evidence
        ]);
        let bytes = row.to_string().len() + 1;
        check(bytes <= 11500, "单一候选超过核对窗口")?;
        if rows.len() == 21 || size + bytes > 11500 || item.page >= input.candidates[start].page + 3
        {
            result.push(Batch {
                start,
                rows,
                supplement: false,
            });
            rows = Vec::new();
            size = 0;
            start = index;
        }
        size += bytes;
        rows.push(row);
    }
    if !rows.is_empty() {
        result.push(Batch {
            start,
            rows,
            supplement: false,
        });
    }
    Ok(result)
}

pub(super) fn chinese(value: &str) -> usize {
    value
        .chars()
        .filter(|letter| ('\u{3400}'..='\u{9fff}').contains(letter))
        .count()
}

fn science_risk(value: &str) -> Option<&'static str> {
    science_risk_in(value, false)
}

// Only a pinned verbatim paragraph can describe comparing generic maps.
// A standalone 图中, a specific figure or a second unresolved reference
// still requires the original visual. Keep historical model reviews strict.
fn generic_maps(prefix: &str) -> bool {
    let Some(before) = prefix.strip_suffix("幅地") else {
        return false;
    };
    let mut chars = before.chars().rev();
    matches!(chars.next(), Some('两' | '多' | '几' | '每' | '各')) && chars.next() == Some('在')
}

fn science_risk_in(value: &str, verbatim: bool) -> Option<&'static str> {
    if value.chars().any(|letter| letter.is_numeric())
        || value.contains(['%', '％', '‰', '°', 'Å', '℃', 'μ', '±', '≈', '倍'])
        || [
            "百分之",
            "分之一",
            "摄氏度",
            "毫摩尔",
            "千焦",
            "千卡",
            "纳米",
            "埃米",
            "毫升",
            "毫克",
            "微米",
        ]
        .iter()
        .any(|term| value.contains(term))
    {
        return Some("数值或单位");
    }
    let unit = value
        .split(|letter: char| !letter.is_ascii_alphabetic())
        .any(|word| {
            matches!(
                word,
                "mol" | "mmol" | "kJ" | "mM" | "M" | "nm" | "ion" | "ions" | "proton" | "protons"
            )
        });
    if unit
        || value.contains([
            '+', '＋', '⁺', '⁻', '−', '₊', '₋', '=', '＝', '→', '⇌', '^', 'Δ', '∑', '×', '÷', '<',
            '>', '≤', '≥', '$', '∂',
        ])
        || [
            "离子", "电荷", "质子", "负电", "正电", "方程", "公式", "pH", "H-", "Na-", "Cl-",
            "charge", "equation",
        ]
        .iter()
        .any(|term| value.contains(term))
    {
        return Some("公式、单位或电荷");
    }
    if [
        "如图", "图示", "见图", "如表", "上图", "下图", "Figure ", "Table ",
    ]
    .iter()
    .any(|term| value.contains(term))
        || value
            .match_indices("图中")
            .any(|(i, _)| !verbatim || !generic_maps(&value[..i]))
        || (verbatim
            && [
                "此图",
                "附图",
                "配图",
                "图内",
                "参见",
                "所示",
                "标出的",
                "左图",
                "右图",
                "箭头",
            ]
            .iter()
            .any(|term| value.contains(term)))
    {
        return Some("依赖视觉");
    }
    None
}

fn common_pair(original: &str, detail: &str) -> bool {
    original.chars().collect::<Vec<_>>().windows(2).any(|pair| {
        pair.iter().all(|letter| letter.is_alphanumeric())
            && detail.contains(&pair.iter().collect::<String>())
    })
}

fn english(value: &str) -> impl Iterator<Item = &str> {
    value
        .split(|letter: char| !letter.is_ascii_alphabetic())
        .filter(|word| !word.is_empty())
}

impl Claim {
    fn wording(&self) -> [&str; 4] {
        [&self.subject, &self.relation, &self.object, &self.detail]
    }

    fn commentary(&self) -> bool {
        self.verdict == Verdict::Ok
            && self.wording().iter().any(|field| {
                let text = field.split_whitespace().collect::<String>();
                [
                    "对象为",
                    "对象是",
                    "对象：",
                    "对象:",
                    "主语",
                    "宾语",
                    "原主张",
                    "该主张",
                    "本主张",
                    "原文",
                    "短引",
                    "证据序号",
                    "证据支持",
                    "证据不足",
                    "与证据一致",
                    "核对结果",
                    "核对无误",
                    "核对通过",
                    "审核",
                    "审查结论",
                    "无疑点",
                ]
                .iter()
                .any(|marker| text.contains(marker))
            })
    }

    pub(super) fn assess(&self, item: &Candidate) -> Result<Option<String>> {
        self.assess_in(item, false)
    }

    fn assess_in(&self, item: &Candidate, verbatim: bool) -> Result<Option<String>> {
        check(
            self.subject.len() <= 128
                && self.object.len() <= 160
                && self.relation.len() <= 96
                && self.detail.len() <= 800
                && self.doubt.len() <= 512
                && self.excerpt.len() <= 384,
            "主张字段超限",
        )?;
        let mut seen = BTreeSet::new();
        let mut cited = false;
        for index in &self.refs {
            check(
                *index >= 1 && *index <= item.evidence.len() && seen.insert(index),
                "证据越界或重复",
            )?;
            let evidence = &item.evidence[index - 1];
            if evidence.quote.contains(&self.excerpt) && evidence.relation == "supports" {
                cited = true;
            }
        }
        if self.verdict != Verdict::Ok {
            check(!self.doubt.trim().is_empty(), "隔离缺少理由")?;
            if !self.excerpt.is_empty() {
                check(
                    self.refs
                        .iter()
                        .any(|index| item.evidence[index - 1].quote.contains(&self.excerpt)),
                    "隔离短引不符",
                )?;
            }
            if verbatim {
                return Ok(Some(self.doubt.clone()));
            }
            return Ok(Some(format!(
                "{}：{}",
                serde_json::to_value(self.verdict)?,
                self.doubt
            )));
        }
        check(
            cited
                && self.excerpt.trim().chars().count() >= 8
                && !self.subject.trim().is_empty()
                && !self.object.trim().is_empty()
                && !self.relation.trim().is_empty()
                && !self.detail.trim().is_empty(),
            "通过项缺少主张或逐字支持证据",
        )?;
        if self.commentary() {
            return Ok(Some("详解含核对说明".into()));
        }
        let mut supports = self
            .refs
            .iter()
            .map(|index| &item.evidence[index - 1])
            .filter(|proof| proof.relation == "supports");
        let terms: BTreeSet<_> = supports
            .clone()
            .flat_map(|proof| english(&proof.quote))
            .collect();
        if self.wording().into_iter().flat_map(english).any(|word| {
            !terms.contains(word) && !english(&item.text).any(|original| original == word)
        }) {
            return Ok(Some("新增无据英文或缩写".into()));
        }
        let related = self.subject.trim().chars().count() >= 2
            && (item.name.contains(&self.subject) || item.text.contains(&self.subject))
            && self.object.trim().chars().count() >= 2
            && (item.text.contains(&self.object)
                || supports.any(|proof| proof.quote.contains(&self.object)))
            && self
                .excerpt
                .chars()
                .filter(|letter| letter.is_alphanumeric())
                .count()
                >= 4
            && self.detail.contains(&self.subject)
            && common_pair(&item.text, &self.detail);
        let dropped = english(&item.text).any(|word| {
            word.len() >= 2
                && word.bytes().all(|byte| byte.is_ascii_uppercase())
                && (!terms.contains(word) || !english(&self.detail).any(|term| term == word))
        });
        if !related
            || dropped
            || !self.detail.contains(&self.object)
            || chinese(&self.detail) < 20
            || self.detail.chars().collect::<BTreeSet<_>>().len() < 12
            || !self.doubt.trim().is_empty()
            || item
                .evidence
                .iter()
                .any(|proof| proof.relation == "refutes")
        {
            return Ok(Some("语义锚点不足、详解过短、有疑点或反证".into()));
        }
        if !item.measure.is_null() {
            return Ok(Some("量值与条件待核".into()));
        }
        for value in [
            &item.name,
            &item.text,
            &self.detail,
            &self.subject,
            &self.object,
            &self.relation,
        ]
        .into_iter()
        .chain(item.conditions.iter())
        .chain(item.evidence.iter().map(|proof| &proof.quote))
        {
            if let Some(risk) = science_risk_in(value, verbatim) {
                return Ok(Some(risk.into()));
            }
        }
        for qualifier in [
            "仅",
            "只有",
            "除非",
            "不一定",
            "通常",
            "可能",
            "在此条件下",
            "例外",
            "并非",
            "不含",
            "不能",
            "不适用",
            "不是",
            "没有",
            "不会",
            "无法",
            "而非",
            "如果",
            "除了",
            "必须",
            "有时",
            "但",
        ] {
            if item.text.contains(qualifier) && !self.detail.contains(qualifier) {
                return Ok(Some(format!("限定待核：{qualifier}")));
            }
        }
        Ok(None)
    }
}

impl Review {
    pub(super) fn isolate_invalid(state: &State, reply: &mut Value) -> Result<usize> {
        let batch = state.batches.get(state.reviewed).ok_or("没有待核对批次")?;
        let items = reply["items"].as_array_mut().ok_or("核对列表无效")?;
        check(items.len() == batch.rows.len(), "核对列表不完整")?;
        let mut isolated = 0;
        let mut seen = BTreeSet::new();
        for pair in items.iter_mut() {
            let (id, raw): (usize, Value) = serde_json::from_value(pair.clone())?;
            check(batch.includes(id) && seen.insert(id), "核对编号不符")?;
            let valid = serde_json::from_value::<Vec<Claim>>(raw).is_ok_and(|claims| {
                let mut unique = BTreeSet::new();
                (1..=3).contains(&claims.len())
                    && claims.iter().all(|claim| {
                        claim.assess(&state.input.candidates[id - 1]).is_ok()
                            && serde_json::to_vec(claim).is_ok_and(|bytes| unique.insert(bytes))
                    })
            });
            if !valid {
                pair[1] = json!([[
                    "weak",
                    "",
                    "",
                    "",
                    "",
                    [],
                    "",
                    "模型主张结构或逐字证据不合格，隔离待审"
                ]]);
                isolated += 1;
            }
        }
        check(isolated < items.len(), "整批无有效核对项")?;
        Ok(isolated)
    }

    pub fn apply(self, state: &mut State, ticket: &str) -> Result<()> {
        let batch = &state.batches[state.reviewed];
        check(
            self.ticket == ticket && self.items.len() == batch.rows.len(),
            "核对票据或候选数不符",
        )?;
        let mut seen = BTreeSet::new();
        for (id, claims) in self.items {
            check(
                batch.includes(id) && seen.insert(id) && (1..=3).contains(&claims.len()),
                "候选遗漏、越界、重复或空主张",
            )?;
            if batch.supplement {
                check(recovery::eligible(state, id), "不可替换已通过或高风险主张")?;
                state.risks.remove(&id);
                state.claims.remove(&id);
            }
            let item = &state.input.candidates[id - 1];
            let mut reasons = BTreeSet::new();
            let mut cited = BTreeSet::new();
            let mut unique = BTreeSet::new();
            for claim in &claims {
                check(unique.insert(serde_json::to_vec(claim)?), "重复主张")?;
                if let Some(reason) = claim.assess_in(item, state.chapter.is_some())? {
                    reasons.insert(reason);
                }
                cited.extend(claim.refs.iter().copied());
            }
            if cited.len() != item.evidence.len() {
                reasons.insert("未核对全部原证据".into());
            }
            for (slot, claim) in claims.into_iter().enumerate() {
                let key = id + slot * state.input.candidates.len();
                if !reasons.is_empty() {
                    state
                        .risks
                        .insert(key, reasons.iter().cloned().collect::<Vec<_>>().join("；"));
                }
                state.claims.insert(key, claim);
            }
        }
        state.reviewed += 1;
        Ok(())
    }
}
