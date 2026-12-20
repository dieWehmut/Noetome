//! The source page key includes the run. Page 1 of two different documents
//! cannot share a target, even if their bytes happen to be identical.
use super::*;

pub(super) const SCOPE: &str =
    "原创工程样例，未调用模型。概念身份和主题前提由作者提供，正文为逐段摘录。科学质量未验。";

pub(super) fn conflicts(state: &State, id: usize) -> Result<Vec<usize>> {
    if state.chapter.is_none() || !state.holds.contains(&id) {
        return Ok(Vec::new());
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
        .ok_or("缺少冲突的另一方")?;
    Ok(std::iter::once(*head)
        .chain(members.iter().map(|m| m.0))
        .filter(|&k| k != id)
        .collect())
}

pub(super) fn gap(item: &Value) -> Result<String> {
    let run = item["run"].as_str().ok_or("缺少资料运行")?;
    let page = item["page"].as_u64().ok_or("缺少资料页码")?;
    if let Some(line) = item["line"].as_u64() {
        Ok(format!("failed-{run}-{page}-{line}"))
    } else {
        let ordinal = item["ordinal"].as_u64().ok_or("未定位候选缺序号")?;
        Ok(format!("unlocated-{run}-{page}-{ordinal}"))
    }
}

pub(super) fn page_link(state: &State, run: &str, page: usize) -> Result<String> {
    let name = state
        .input
        .sources
        .iter()
        .find(|s| s["run"] == run)
        .and_then(|s| s["scope"]["display_name"].as_str())
        .ok_or("缺少资料标题")?;
    Ok(format!(
        "[[按资料阅读#^page-{run}-{page}|{} · 第 {page} 页]]",
        label(name)
    ))
}

pub(super) fn render(state: &State, placements: &Placements) -> Result<String> {
    let mut note = draft_page(state, "按资料阅读");
    writeln!(note, "[[首页]] · [[来源索引]] · [[风险清单]]\n")?;
    writeln!(
        note,
        "以下是两份样例的原段。按资料和物理页排列。点击段后的链接，查看摘录去向或隔离原因。\n"
    )?;
    for source in &state.input.sources {
        let run = source["run"].as_str().ok_or("缺少资料运行")?;
        let name = source["scope"]["display_name"]
            .as_str()
            .ok_or("缺少资料名")?;
        let pages = source["pages"].as_array().ok_or("缺少资料页")?;
        writeln!(note, "## {}\n", plain(name))?;
        for (index, page) in pages.iter().enumerate() {
            let number = index + 1;
            let text = page["text"].as_str().ok_or("缺少原页文本")?;
            let blank = if text.is_empty() { " · 空白页" } else { "" };
            writeln!(note, "**第 {number} 页**{blank} ^page-{run}-{number}\n")?;
            let mut start = 0;
            for (offset, paragraph) in text.lines().enumerate() {
                let line = offset + 1;
                write!(note, "**第 {line} 段** {} ", plain(paragraph))?;
                if let Some(failure) = state.input.attempts.iter().find(|a| {
                    a["state"] == "failed"
                        && a["run"] == run
                        && a["page"] == number
                        && a["line"] == line
                }) {
                    writeln!(note, "[[风险清单#^{}|抽取失败]]\n", gap(failure)?)?;
                } else {
                    let (id, item) = state
                        .input
                        .candidates
                        .iter()
                        .enumerate()
                        .find(|(_, c)| {
                            c.run == run && c.page == number && c.evidence[0].start == start
                        })
                        .ok_or("原段缺少去向")?;
                    let key = id + 1;
                    let block = state.stable_id(key);
                    let (file, action) = match placements.get(&key) {
                        Some(&(head, _)) => (topic(state, head), "查看正文"),
                        None => ("风险清单".into(), "隔离待核"),
                    };
                    writeln!(
                        note,
                        "[[{file}#^{block}|{action}]] · [[来源索引#^{}|定位]]\n",
                        proof_id(item, 1)
                    )?;
                }
                start += paragraph.len() + 1;
            }
            for row in state
                .input
                .rejected
                .iter()
                .filter(|r| r["run"] == run && r["page"] == number)
            {
                writeln!(note, "未定位候选 · [[风险清单#^{}|查看原因]]\n", gap(row)?)?;
            }
        }
    }
    Ok(note)
}
