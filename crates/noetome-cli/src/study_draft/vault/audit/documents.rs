//! Audit source navigation by the original (run, page, paragraph) coordinates,
//! independently of the byte-offset lookup used in the renderer.
use super::*;

impl Reader<'_> {
    pub(super) fn document_page(&mut self, state: &State, run: &str, page: usize) -> Result<()> {
        let source = state
            .input
            .sources
            .iter()
            .find(|s| s["run"] == run)
            .ok_or("资料链接的运行缺失")?;
        let name = source["scope"]["display_name"]
            .as_str()
            .ok_or("资料链接的标题缺失")?;
        self.link(
            "按资料阅读",
            Some(&format!("page-{run}-{page}")),
            Some(&format!("{} · 第 {page} 页", label(name))),
        )
    }
}

pub(super) fn check_materials(state: &State, notes: &Notes, found: &Placements) -> Result<usize> {
    let Some(chapter) = &state.chapter else {
        return Ok(0);
    };
    let mut reader = Reader::open(state, notes, "按资料阅读", "按资料阅读")?;
    reader.link("首页", None, None)?;
    reader.take(" · ")?;
    reader.link("来源索引", None, None)?;
    reader.take(" · ")?;
    reader.link("风险清单", None, None)?;
    reader.take("\n\n以下是两份样例的原段。按资料和物理页排列。点击段后的链接，查看摘录去向或隔离原因。\n\n")?;
    let mut located = BTreeMap::new();
    for (index, item) in state.input.candidates.iter().enumerate() {
        let key = index + 1;
        check(
            located
                .insert((item.run.as_str(), item.page, chapter.line(key)), key)
                .is_none(),
            "多条摘录占用同一原段",
        )?;
    }
    let mut blocks = 0;
    let mut missing = 0;
    for source in &state.input.sources {
        let run = source["run"].as_str().ok_or("缺资料运行")?;
        reader.take("## ")?;
        reader.field(source["scope"]["display_name"].as_str().ok_or("缺资料名")?)?;
        reader.take("\n\n")?;
        for page in source["pages"].as_array().ok_or("缺资料页")? {
            let number = usize::try_from(page["page"].as_u64().ok_or("缺原页编号")?)?;
            let text = page["text"].as_str().ok_or("无原页文本")?;
            reader.take("**第 ")?;
            check(reader.number()? == number, "资料页号不符")?;
            reader.take(" 页**")?;
            if text.is_empty() {
                reader.take(" · 空白页")?;
            }
            reader.block(&format!("page-{run}-{number}"))?;
            blocks += 1;
            for (index, paragraph) in text.lines().enumerate() {
                let line = index + 1;
                reader.take("**第 ")?;
                check(reader.number()? == line, "原段顺序不符")?;
                reader.take(" 段** ")?;
                reader.field(paragraph)?;
                reader.take(" ")?;
                if let Some(key) = located.remove(&(run, number, line)) {
                    let block = state.stable_id(key);
                    if let Some(&(head, _)) = found.get(&key) {
                        reader.link(&topic(state, head), Some(&block), Some("查看正文"))?;
                    } else {
                        reader.link("风险清单", Some(&block), Some("隔离待核"))?;
                    }
                    reader.take(" · ")?;
                    let item = state.item(key);
                    check(item.evidence[0].quote == paragraph, "原段与证据不符")?;
                    reader.link("来源索引", Some(&proof_id(item, 1)), Some("定位"))?;
                } else {
                    reader.link(
                        "风险清单",
                        Some(&format!("failed-{run}-{number}-{line}")),
                        Some("抽取失败"),
                    )?;
                    missing += 1;
                }
                reader.take("\n\n")?;
            }
            for rejected in state
                .input
                .rejected
                .iter()
                .filter(|r| r["run"] == run && r["page"] == number)
            {
                reader.take("未定位候选 · ")?;
                let ordinal = rejected["ordinal"].as_u64().ok_or("缺未入库序号")?;
                reader.link(
                    "风险清单",
                    Some(&format!("unlocated-{run}-{number}-{ordinal}")),
                    Some("查看原因"),
                )?;
                reader.take("\n\n")?;
                blocks += 1;
            }
        }
    }
    check(
        located.is_empty()
            && missing
                == state
                    .input
                    .units
                    .iter()
                    .filter(|u| u["status"] == "failed")
                    .count(),
        "资料阅读的摘录或失败分母不符",
    )?;
    reader.finish()?;
    Ok(blocks + missing)
}
