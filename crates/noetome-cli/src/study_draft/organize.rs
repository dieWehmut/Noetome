use super::*;

pub(super) const COORDINATE: &str = r#"协调已核对知识的身份。[主张ID,对象,关系,宾语,原概念,物理页,限定摘要,等价类编号]。最后一列为原主张全文、类型、量值及全部条件完全相同的单主张编号。只有两个相同非零编号才可判duplicate。只答JSON {"ticket":"照抄","groups":[[主ID,[[成员ID,类型,中文依据]]]]}。仅列有充分证据的同一对象组，引用双方ID并给出具体依据，不能仅凭标题或相似度。各ID全局最多一次，不列即独立。类型duplicate完全重复、complement互补、condition条件差异、history历史变化、conflict矛盾、insufficient缺证；后两项整组隔离。重复必须主张及限定等价。区分同名异义，保留互补细节和历史语境。不改写知识。"#;
pub(super) const PLAN: &str = r#"组织中文学习路径。[规范ID,对象,关系,宾语摘要,物理页,组内主张数]。只答JSON {"ticket":"照抄","topics":[[标题代表ID,[按先后排列的规范ID],[前置主题代表ID]]]}。每个规范ID恰好进入一个主题，代表ID须属于本主题，前置只能来自更早主题，后续主题至少一项前置。按关系、前提及内容密度分组，基础在先，互补相邻；尽量每主题5至16个对象，最多28个，除全书仅一个对象外每主题至少2个。只用所给整数，不改写知识。"#;

#[derive(Debug, Serialize, Deserialize, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub(super) enum Kind {
    Duplicate,
    Complement,
    Condition,
    History,
    Conflict,
    Insufficient,
}

impl Kind {
    pub fn label(self) -> &'static str {
        match self {
            Self::Duplicate => "重复来源",
            Self::Complement => "互补",
            Self::Condition => "条件差异",
            Self::History => "历史变化",
            Self::Conflict => "冲突",
            Self::Insufficient => "缺证",
        }
    }
}

pub(super) type Member = (usize, Kind, String);

#[derive(Deserialize, Serialize, Clone)]
#[serde(deny_unknown_fields)]
pub(super) struct Coordination {
    pub ticket: String,
    pub groups: Vec<(usize, Vec<Member>)>,
}

#[derive(Deserialize, Serialize, Clone)]
#[serde(deny_unknown_fields)]
pub(super) struct Plan {
    pub ticket: String,
    pub topics: Vec<(usize, Vec<usize>, Vec<usize>)>,
}

fn short(value: &str, limit: usize) -> String {
    value.chars().take(limit).collect()
}

impl State {
    pub fn item(&self, key: usize) -> &import::Candidate {
        &self.input.candidates[(key - 1) % self.input.candidates.len()]
    }

    pub fn stable_id(&self, key: usize) -> String {
        let item = self.item(key);
        let slot = (key - 1) / self.input.candidates.len();
        let digest = hash(format!("{}:{}:{}:{slot}", item.run, item.atom, item.concept).as_bytes());
        format!("c-{}", &digest[..24])
    }

    // Equality is checked on full input, never on shortened coordination rows.
    // Split statements have no shared equivalence class.
    fn whole_facts(&self) -> BTreeMap<usize, usize> {
        let n = self.input.candidates.len();
        let mut classes = BTreeMap::new();
        let mut result = BTreeMap::new();
        for &key in self.claims.keys() {
            if key > n || self.risks.contains_key(&key) || self.claims.contains_key(&(key + n)) {
                continue;
            }
            let item = self.item(key);
            let fact = (
                &item.text,
                &item.kind,
                &item.conditions,
                item.measure.to_string(),
            );
            result.insert(key, *classes.entry(fact).or_insert(key));
        }
        result
    }

    pub fn index(&self, planning: bool) -> Vec<Value> {
        let facts = if planning {
            BTreeMap::new()
        } else {
            self.whole_facts()
        };
        self.claims
            .iter()
            .filter(|(key, _)| {
                if planning {
                    self.roots.contains_key(key)
                } else {
                    !self.risks.contains_key(key)
                }
            })
            .map(|(&key, claim)| {
                let item = self.item(key);
                if planning {
                    json!([
                        key,
                        short(&claim.subject, 14),
                        short(&claim.relation, 8),
                        short(&claim.object, 12),
                        item.page,
                        self.roots[&key].len() + 1
                    ])
                } else {
                    json!([
                        key,
                        short(&claim.subject, 18),
                        short(&claim.relation, 12),
                        short(&claim.object, 20),
                        short(&item.name, 18),
                        item.page,
                        short(&item.conditions.join(";"), 24),
                        facts.get(&key).copied().unwrap_or_default()
                    ])
                }
            })
            .collect()
    }

    pub fn coordinate(&mut self, decision: Coordination, ticket: &str) -> Result<()> {
        check(decision.ticket == ticket, "协调票据不符")?;
        let mut roots: BTreeMap<_, Vec<Member>> = self
            .claims
            .keys()
            .filter(|key| !self.risks.contains_key(key))
            .map(|&key| (key, Vec::new()))
            .collect();
        let mut used = BTreeSet::new();
        self.holds.clear();
        let facts = self.whole_facts();
        for (root, members) in &decision.groups {
            check(
                roots.contains_key(root) && used.insert(*root) && !members.is_empty(),
                "归并根重复、越界或为空",
            )?;
            let mut hold = false;
            for (key, kind, reason) in members {
                check(
                    used.insert(*key)
                        && roots.remove(key).is_some()
                        && review::chinese(reason) >= 4
                        && reason.len() <= 384,
                    "归并成员重复、越界或缺依据",
                )?;
                if *kind == Kind::Duplicate {
                    let primary = &self.claims[root];
                    let member = &self.claims[key];
                    // A positive second pass is not sufficient to equate two
                    // different predicates. Require the same endpoints and
                    // the same reviewed wording or the complete source claim.
                    let whole = self.item(*root).text.trim().trim_end_matches(['。', '.']);
                    let shared = primary.detail == member.detail
                        || (!whole.is_empty()
                            && primary.detail.contains(whole)
                            && member.detail.contains(whole));
                    check(
                        facts.contains_key(root)
                            && facts.get(root) == facts.get(key)
                            && primary.subject == member.subject
                            && primary.object == member.object
                            && (primary.relation == member.relation
                                || (self.support.complete() && shared)),
                        "完整原主张或限定不同、已拆分或尚未复核，不能判为重复",
                    )?;
                }
                hold |= matches!(kind, Kind::Conflict | Kind::Insufficient);
            }
            if hold {
                roots.remove(root);
                self.holds.insert(*root);
                self.holds.extend(members.iter().map(|member| member.0));
            } else {
                roots.insert(*root, members.clone());
            }
        }
        self.roots = roots;
        self.coordination = Some(decision);
        self.plan = None;
        Ok(())
    }

    pub fn organize(&mut self, plan: Plan, ticket: &str) -> Result<()> {
        check(
            plan.ticket == ticket && !plan.topics.is_empty(),
            "编排票据不符或空主题",
        )?;
        let mut seen = BTreeSet::new();
        let mut heads = BTreeSet::new();
        for (head, ids, after) in &plan.topics {
            check(
                ids.contains(head)
                    && (self.roots.len() == 1 || ids.len() >= 2)
                    && ids.len() <= 28
                    && (heads.is_empty() || !after.is_empty())
                    && after.len() <= 6
                    && after.iter().collect::<BTreeSet<_>>().len() == after.len()
                    && after.iter().all(|key| heads.contains(key)),
                "主题密度、代表或前提不符",
            )?;
            for key in ids {
                check(
                    self.roots.contains_key(key) && seen.insert(*key),
                    "主题含重复或越界主张",
                )?;
            }
            heads.insert(*head);
        }
        check(seen.len() == self.roots.len(), "主题未覆盖全部规范知识")?;
        self.plan = Some(plan);
        Ok(())
    }
}
