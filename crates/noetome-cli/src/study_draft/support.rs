//! A second pass judges only the proposed explanations against their original
//! evidence. It cannot add knowledge, rewrite a claim or promote a rejected one.
use super::*;

pub(super) const ACTION: &str = "support";
const INSTRUCTION: &str = r#"重新对照英文证据审读拟写入学习笔记的中文解释。每行[编号,物理页,原主张,限定,待审详解,原文证据数组]。不要假定前面的结论正确。原文与详解不相关、对象或方向有误、否定/例外/条件遗漏、擅自推导、术语无据、图表缺失、断行后不能确定，均需隔离。仅在证据明确支持全部事实且解释适合直接阅读时判定通过。逐一给出每行编号，顺序不限，恰好一次。只返回JSON {"ticket":"照抄","checks":[[编号,"通过则填空串，隔离则给6至36字中文具体原因"]]}。不得生成解释或新知识。"#;

#[derive(Clone, Default)]
pub(super) struct Support {
    groups: Vec<Vec<Value>>,
    completed: usize,
}

impl Support {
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
        if !self.support.groups.is_empty()
            || self.reviewed != self.batches.len()
            || self.coordination.is_some()
        {
            return Ok(());
        }
        let mut bytes = 0;
        for (&id, claim) in &self.claims {
            if self.risks.contains_key(&id) {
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
                claim.detail,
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
        self.request(
            "coordinate",
            INSTRUCTION,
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
        self.risks.extend(rejected);
        self.support.completed += 1;
        Ok(())
    }
}
