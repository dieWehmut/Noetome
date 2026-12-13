//! A second pass judges only the proposed explanations against their original
//! evidence. Reuse of wording requires a fresh verdict on the receiving evidence.
//! The original claim, all its evidence and previous decisions remain in the event log.
use super::*;

pub(super) const ACTION: &str = "support";
pub(super) const ALTERNATES: &str = "support_alternatives";
const INSTRUCTION: &str = r#"重新对照英文证据审读拟写入学习笔记的中文解释。每行[编号,物理页,原主张,限定,待审详解,原文证据数组]。不要假定前面的结论正确。原文与详解不相关、对象或方向有误、否定/例外/条件遗漏、擅自推导、术语无据、图表缺失、断行后不能确定，均需隔离。仅在证据明确支持全部事实且解释适合直接阅读时判定通过。逐一给出每行编号，顺序不限，恰好一次。只返回JSON {"ticket":"照抄","checks":[[编号,"通过则填空串，隔离则给6至36字中文具体原因"]]}。不得生成解释或新知识。"#;

#[derive(Clone, Default)]
pub(super) struct Support {
    groups: Vec<Vec<Value>>,
    completed: usize,
    alternatives: BTreeMap<usize, String>,
}

impl Support {
    pub(super) fn action(&self) -> &'static str {
        if self.alternatives.is_empty() {
            ACTION
        } else {
            ALTERNATES
        }
    }

    pub(super) fn can_replay_original(&self) -> bool {
        self.completed == 0 && self.action() == ALTERNATES
    }

    // No new facts or retries. A timed-out request leaves its rows pending.
    // Keep the verified prefix intact, including groups with a previous size.
    pub(super) fn narrow(&mut self) -> bool {
        let Some(next) = self.groups.get(self.completed) else {
            return false;
        };
        let width = (next.len() / 2).min(6);
        if width == 0 {
            return false;
        }
        let pending = self.groups.split_off(self.completed);
        for group in pending {
            self.groups.extend(group.chunks(width).map(<[_]>::to_vec));
        }
        true
    }

    pub(super) fn complete(&self) -> bool {
        !self.groups.is_empty() && self.completed == self.groups.len()
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Reply {
    ticket: String,
    checks: Vec<(usize, String)>,
}

impl State {
    pub(super) fn queue_support(&mut self) -> Result<()> {
        self.build_support(true)
    }

    pub(super) fn build_support(&mut self, allow_alternatives: bool) -> Result<()> {
        if !self.support.groups.is_empty()
            || self.reviewed != self.batches.len()
            || self.coordination.is_some()
        {
            return Ok(());
        }
        if allow_alternatives {
            self.support.alternatives = review::alternatives(self);
        }
        let mut bytes = 0;
        for (&id, claim) in &self.claims {
            let alternative = self.support.alternatives.get(&id);
            if self.risks.contains_key(&id) && alternative.is_none() {
                continue;
            }
            let item = self.item(id);
            let proofs = claim
                .refs
                .iter()
                .map(|&index| &item.evidence[index - 1])
                .filter(|proof| proof.relation == "supports")
                .map(|proof| &proof.quote)
                .collect::<Vec<_>>();
            check(!proofs.is_empty(), "复核缺少支持证据")?;
            let row = json!([
                id,
                item.page,
                item.text,
                item.conditions,
                alternative.unwrap_or(&claim.detail),
                proofs
            ]);
            let size = serde_json::to_vec(&row)?.len() + 1;
            check(size <= 26000, "单项证据超出复核窗口")?;
            if self
                .support
                .groups
                .last()
                .is_none_or(|g| g.len() >= 36 || bytes + size > 26000)
            {
                self.support.groups.push(Vec::new());
                bytes = 0;
            }
            self.support
                .groups
                .last_mut()
                .ok_or("缺少核对组")?
                .push(row);
            bytes += size;
        }
        Ok(())
    }

    pub(super) fn checking_support(&self) -> bool {
        self.support.completed < self.support.groups.len()
    }

    pub(super) fn support_status(&self) -> Value {
        json!({"completed":self.support.completed,"total":self.support.groups.len()})
    }

    pub(super) fn support_request(&self) -> Result<Request> {
        // Bind the policy to the very first request, even if the first
        // alternative belongs to a later batch. Never mix versions mid-run.
        let instruction = if self.support.action() == ALTERNATES {
            format!(
                "{INSTRUCTION}同一原主张可能采用相同的拟议详解，必须分别只按各行自己的原文逐项裁决，禁止互借证据。"
            )
        } else {
            INSTRUCTION.to_owned()
        };
        self.request(
            "coordinate",
            &instruction,
            &self.support.groups[self.support.completed],
            8192,
        )
    }

    pub(super) fn apply_support(&mut self, raw: &str, ticket: &str) -> Result<()> {
        let reply: Reply = serde_json::from_str(raw)?;
        let rows = self
            .support
            .groups
            .get(self.support.completed)
            .ok_or("无待审解释")?;
        check(
            ticket == reply.ticket && rows.len() == reply.checks.len(),
            "解释复核票据或条数不符",
        )?;
        let mut ids: BTreeSet<_> = rows.iter().map(|row| row[0].as_u64()).collect();
        let mut rejected = BTreeMap::new();
        for (id, reason) in reply.checks {
            check(ids.remove(&Some(id as u64)), "解释复核编号不符")?;
            if !reason.is_empty() {
                check(
                    review::chinese(&reason) >= 4 && reason.len() <= 384,
                    "解释复核理由无效",
                )?;
                rejected.insert(id, format!("解释与证据复核未通过：{reason}"));
            }
        }
        // Validate the complete response before changing any projection.
        for row in rows {
            let id = row[0].as_u64().ok_or("缺少解释编号")? as usize;
            if let Some(detail) = self.support.alternatives.get(&id) {
                if let Some(reason) = rejected.get_mut(&id) {
                    *reason = format!("{}；{reason}", self.risks[&id]);
                } else {
                    let claim = self.claims.get_mut(&id).ok_or("缺少原主张")?;
                    claim.detail.clone_from(detail);
                    self.risks.remove(&id);
                }
            }
        }
        self.risks.extend(rejected);
        self.support.completed += 1;
        Ok(())
    }
}
