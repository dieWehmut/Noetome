//! Bounded chapter-wide coordination and ordered topic packets. Shared words
//! affect which rows are shown together, never whether they are merged.
use super::*;

pub(super) const ACTION: &str = "section";
const WIDTH: usize = 14;
type Group = (usize, Vec<Member>);
type Topic = (usize, Vec<usize>, Vec<usize>);

#[derive(Clone)]
pub(super) struct Sections {
    packets: Vec<Vec<Value>>,
    cursor: usize,
    groups: Vec<Group>,
    topics: Vec<Topic>,
}

impl Sections {
    pub(super) fn checkpoint(&self) -> (Vec<Group>, usize, usize) {
        (self.groups.clone(), self.cursor, self.packets.len())
    }
    fn current(&self) -> &[Value] {
        &self.packets[self.cursor]
    }

    pub(super) fn context(&self, state: &State) -> Vec<Value> {
        self.topics
            .iter()
            .rev()
            .take(6)
            .map(|(head, _, _)| {
                let claim = &state.claims[head];
                json!([head, claim.subject, claim.relation, claim.object])
            })
            .collect()
    }
    fn request(&self, state: &State) -> Result<Request> {
        if state.coordination.is_none() {
            return state.request("coordinate", organize::COORDINATE, self.current(), 8192);
        }
        let prior: Vec<_> = self.topics.iter().rev().take(6).map(|t| t.0).collect();
        let continuation = if prior.is_empty() {
            "本批为学习路径起点，第一主题前置为空。".into()
        } else {
            format!(
                "prior列出之前的代表及对象、关系、宾语。此前已完成的主题代表ID，从近至远为{prior:?}。本批首个主题必须从这些代表中选择至少一个前置。此前主题不能重新收录。"
            )
        };
        let instruction = format!("{}{}只编排本批各行的首列ID。", organize::PLAN, continuation);
        state.request("plan", &instruction, self.current(), 8192)
    }
}

fn row_id(row: &Value) -> usize {
    row[0].as_u64().expect("internal claim index") as usize
}

impl State {
    pub(super) fn section_status(&self) -> Value {
        self.sections.as_ref().map_or(
            Value::Null,
            |parts| json!({"completed":parts.cursor,"total":parts.packets.len()}),
        )
    }

    pub(super) fn section_request(&self) -> Result<Request> {
        self.sections
            .as_ref()
            .ok_or("没有待处理的章节分组")?
            .request(self)
    }

    pub(super) fn begin_sections(&mut self) -> bool {
        if self.sections.is_some() || !self.support.complete() || self.plan.is_some() {
            return false;
        }
        let planning = self.coordination.is_some();
        let mut rows = self.index(planning);
        if rows.len() <= WIDTH {
            return false;
        }
        let total = self.input.candidates.len();
        rows.sort_by_key(|row| {
            let id = row_id(row);
            (self.item(id).page, (id - 1) % total, id)
        });
        let mut packets: Vec<Vec<Value>> = Vec::new();
        let mut packet = Vec::new();
        while !rows.is_empty() {
            let mut group = vec![rows.remove(0)];
            if !planning {
                // Close the component transitively. The full source text equality
                // class is indivisible, including distant occurrences in overlaps.
                let mut terms = BTreeSet::new();
                let mut facts = BTreeSet::new();
                let mut cursor = 0;
                while cursor < group.len() {
                    let id = row_id(&group[cursor]);
                    terms.insert(self.item(id).name.as_str());
                    terms.insert(self.claims[&id].subject.as_str());
                    if let Some(fact) = group[cursor][7].as_u64().filter(|n| *n != 0) {
                        facts.insert(fact);
                    }
                    let mut stop = rows.len();
                    while stop > 0 {
                        stop -= 1;
                        let key = row_id(&rows[stop]);
                        if terms.contains(self.item(key).name.as_str())
                            || terms.contains(self.claims[&key].subject.as_str())
                            || rows[stop][7].as_u64().is_some_and(|n| facts.contains(&n))
                        {
                            group.push(rows.remove(stop));
                        }
                    }
                    cursor += 1;
                }
                group.sort_by_key(row_id);
            }
            if !packet.is_empty() && packet.len() + group.len() > WIDTH {
                packets.push(std::mem::take(&mut packet));
            }
            packet.extend(group);
        }
        if planning
            && packet.len() == 1
            && let Some(previous) = packets.last_mut()
        {
            packet.insert(0, previous.pop().expect("full preceding topic packet"));
        }
        packets.push(packet);
        self.sections = Some(Sections {
            packets,
            cursor: 0,
            groups: vec![],
            topics: vec![],
        });
        true
    }

    // Derive a smaller pending suffix only after a failed transfer. Equality
    // and shared concept titles must survive packet boundaries. Split near the
    // middle, preferring boundaries that also keep a common subject together.
    fn split(&self, rows: &[Value], planning: bool) -> Option<usize> {
        let minimum = if planning { 2 } else { 1 };
        let n = rows.len();
        if n < minimum * 2 {
            return None;
        }
        (minimum..=n - minimum)
            .filter_map(|at| {
                let mut separates_subject = false;
                if !planning {
                    for left in &rows[..at] {
                        let a = row_id(left);
                        for right in &rows[at..] {
                            let b = row_id(right);
                            if (left[7] != 0 && left[7] == right[7])
                                || self.item(a).name == self.item(b).name
                            {
                                return None;
                            }
                            separates_subject |= self.claims[&a].subject == self.claims[&b].subject;
                        }
                    }
                }
                Some((separates_subject, n.abs_diff(2 * at), at))
            })
            .min()
            .map(|(_, _, at)| at)
    }

    pub(super) fn narrow_sections(&mut self) -> bool {
        let Some(mut parts) = self.sections.take() else {
            return false;
        };
        let planning = self.coordination.is_some();
        let first = parts.current().len();
        let Some(cut) = self.split(parts.current(), planning) else {
            self.sections = Some(parts);
            return false;
        };
        let pending = parts.packets.split_off(parts.cursor);
        let mut pending = pending.into_iter();
        let mut packet = pending.next().expect("active packet");
        let tail = packet.split_off(cut);
        parts.packets.extend([packet, tail]);
        let width = if first > 7 {
            7
        } else {
            first.div_ceil(2).max(3)
        };
        for packet in pending {
            let mut stack = vec![packet];
            while let Some(mut rows) = stack.pop() {
                if rows.len() > width
                    && let Some(at) = self.split(&rows, planning)
                {
                    stack.push(rows.split_off(at));
                    stack.push(rows);
                } else {
                    parts.packets.push(rows);
                }
            }
        }
        self.sections = Some(parts);
        true
    }

    pub(super) fn accept_section(&mut self, raw: &str, ticket: &str) -> Result<()> {
        let mut parts = self.sections.take().ok_or("分批状态缺失")?;
        let allowed: BTreeSet<_> = parts.current().iter().map(row_id).collect();
        let last = parts.cursor + 1 == parts.packets.len();
        if self.coordination.is_none() {
            let decision: Coordination = serde_json::from_str(raw)?;
            check(decision.ticket == ticket, "分组票据错误")?;
            check(
                decision.groups.iter().all(|(root, members)| {
                    allowed.contains(root) && members.iter().all(|m| allowed.contains(&m.0))
                }),
                "归并引用了其他批次",
            )?;
            parts.groups.extend(decision.groups);
            let mut candidate = self.clone();
            candidate.coordinate(
                Coordination {
                    ticket: ticket.into(),
                    groups: parts.groups.clone(),
                },
                ticket,
            )?;
            // Prevent committing a packet that can never pass export. A
            // repeated explanation needs an explicit duplicate decision.
            let processed: BTreeSet<_> = parts.packets[..=parts.cursor]
                .iter()
                .flatten()
                .map(row_id)
                .collect();
            let mut texts = BTreeSet::new();
            for (&root, members) in &candidate.roots {
                if !processed.contains(&root) {
                    continue;
                }
                for id in std::iter::once(root).chain(
                    members
                        .iter()
                        .filter(|m| m.1 != organize::Kind::Duplicate)
                        .map(|m| m.0),
                ) {
                    let text: String = self.claims[&id]
                        .detail
                        .chars()
                        .filter(|c| c.is_alphanumeric())
                        .collect();
                    check(texts.insert(text), "重复详解尚未协调")?;
                }
            }
            if last {
                check(!candidate.roots.is_empty(), "协调后没有正文")?;
                *self = candidate;
                return Ok(());
            }
        } else {
            let plan: Plan = serde_json::from_str(raw)?;
            check(plan.ticket == ticket, "编排票据错误")?;
            let selected: BTreeSet<_> = plan
                .topics
                .iter()
                .flat_map(|t| t.1.iter().copied())
                .collect();
            check(selected == allowed, "本批主题有遗漏或越界")?;
            let mut visible: BTreeSet<_> = parts.topics.iter().rev().take(6).map(|t| t.0).collect();
            for (head, _, after) in &plan.topics {
                check(
                    after.iter().all(|id| visible.contains(id)),
                    "前置引用了不可见主题",
                )?;
                visible.insert(*head);
            }
            parts.topics.extend(plan.topics);
            let combined = Plan {
                ticket: ticket.into(),
                topics: parts.topics.clone(),
            };
            if last {
                return self.organize(combined, ticket);
            }
            let prefix: BTreeSet<_> = parts.packets[..=parts.cursor]
                .iter()
                .flatten()
                .map(row_id)
                .collect();
            let mut candidate = self.clone();
            candidate.roots.retain(|id, _| prefix.contains(id));
            candidate.organize(combined, ticket)?;
        }
        parts.cursor += 1;
        self.sections = Some(parts);
        Ok(())
    }
}
