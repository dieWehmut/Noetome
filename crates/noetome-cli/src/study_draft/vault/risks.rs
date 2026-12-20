//! Page-level destinations for missing coverage. The original ledger order
//! stays intact, including split claims and multiple runs on the same page.
use super::*;

pub(super) struct Detail<'a> {
    pub reason: &'a str,
    pub peers: Vec<(usize, &'static str)>,
}

pub(super) fn detail(state: &State, id: usize) -> Result<Detail<'_>> {
    if !state.holds.contains(&id) {
        let reason = state.risks.get(&id).ok_or("未隔离主张缺正文")?;
        return Ok(Detail {
            reason,
            peers: vec![],
        });
    }
    // Historical projections have one shared label and no peer links.
    if state.chapter.is_none() {
        return Ok(Detail {
            reason: "协调冲突或缺证",
            peers: vec![],
        });
    }
    let (head, members) = state
        .coordination
        .as_ref()
        .and_then(|decision| {
            decision
                .groups
                .iter()
                .find(|(head, members)| *head == id || members.iter().any(|m| m.0 == id))
        })
        .ok_or("隔离项没有协调记录")?;
    let kind = members.first().ok_or("隔离组缺少成员")?.1;
    check(members.iter().all(|m| m.1 == kind), "隔离组有多种处置")?;
    let reason = match kind {
        Kind::Insufficient => "缺证，无法确定适用条件或时期是否相同",
        Kind::Conflict => "同一条件下说法冲突，双方待核",
        _ => return Err("隔离项与协调结果不符".into()),
    };
    let peers = std::iter::once(*head)
        .chain(members.iter().map(|m| m.0))
        .filter(|&k| k != id)
        .map(|k| (k, kind.label()))
        .collect();
    Ok(Detail { reason, peers })
}

#[derive(Default)]
struct Page {
    claims: usize,
    failed: usize,
    rejected: usize,
    text: String,
}

pub(super) struct Index {
    by_page: bool,
    pages: BTreeMap<usize, Page>,
}

impl Index {
    pub(super) fn new(state: &State, by_page: bool) -> Self {
        let mut pages = BTreeMap::new();
        if by_page {
            if let Some(edition) = &state.edition {
                for &n in &edition.missing_pages {
                    pages.insert(n, Page::default());
                }
            }
        } else {
            // The flat format also includes its history heading with no rows.
            pages.insert(0, Page::default());
        }
        Self { by_page, pages }
    }

    fn section(&mut self, page: usize) -> &mut Page {
        self.pages
            .entry(if self.by_page { page } else { 0 })
            .or_default()
    }

    pub(super) fn claim(
        &mut self,
        state: &State,
        key: usize,
        number: usize,
        detail: &Detail<'_>,
    ) -> Result<()> {
        let item = state.item(key);
        let limits = claim_limits(state, key, self.by_page);
        let section = self.section(item.page);
        section.claims += 1;
        write!(
            section.text,
            "**隔离 {key}** {} · {}{} **原因** {} [[来源索引#^a-{number}|原主张]]",
            plain(&item.name),
            plain(&item.text),
            limits,
            plain(detail.reason)
        )?;
        for &(other, label) in &detail.peers {
            write!(
                section.text,
                " · [[风险清单#^{}|对照{label}项 {other}]]",
                state.stable_id(other)
            )?;
        }
        finish_block(&mut section.text, state, key)
    }

    pub(super) fn finish(mut self, state: &State) -> Result<(String, BTreeSet<usize>)> {
        let mut note = draft_page(state, "风险清单");
        writeln!(note, "[[首页]] · {RISK_GUIDE}\n")?;
        let by_page = self.by_page;
        if !by_page {
            writeln!(self.section(0).text, "## 原始失败、缺回执和未入库候选\n")?;
        }
        let failed = state
            .input
            .attempts
            .iter()
            .filter(|item| item["state"] == "failed");
        for (item, failure) in failed
            .map(|v| (v, true))
            .chain(state.input.rejected.iter().map(|v| (v, false)))
        {
            let n = usize::try_from(item["page"].as_u64().ok_or("缺历史页码")?)?;
            let section = self.section(n);
            let label = if failure {
                section.failed += 1;
                "**历史失败** "
            } else {
                section.rejected += 1;
                "**未入库** "
            };
            if by_page || state.chapter.is_some() {
                section.text.push_str(label);
            }
            write!(
                section.text,
                "第 {n} 页 · {} · {} · {}",
                plain(item["atom"]["concept"].as_str().unwrap_or("历史请求")),
                plain(item["reason"].as_str().unwrap_or("未解析")),
                plain(item["request"].as_str().ok_or("缺历史请求")?),
            )?;
            if state.chapter.is_some() {
                let run = item["run"].as_str().ok_or("缺少资料运行")?;
                if let Some(text) = item["atom"]["text"].as_str() {
                    write!(section.text, " · {}", plain(text))?;
                }
                write!(
                    section.text,
                    " · {} ^{}",
                    materials::page_link(state, run, n)?,
                    materials::gap(item)?
                )?;
            }
            section.text.push_str("\n\n");
        }
        let mut risk_pages = BTreeSet::new();
        for (n, section) in self.pages {
            if by_page {
                risk_pages.insert(n);
                writeln!(
                    note,
                    "## 第 {n} 页 ^p-{n}\n\n隔离主张 {} 条 · 历史失败 {} 次 · 未入库候选 {} 条\n",
                    section.claims, section.failed, section.rejected
                )?;
            }
            note.push_str(&section.text);
        }
        Ok((note, risk_pages))
    }
}
