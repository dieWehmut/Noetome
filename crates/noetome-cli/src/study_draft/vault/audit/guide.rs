//! Verify the guide against the actual sequence of paragraphs read back
//! from the topic files. Do not rebuild a second guide from the outline.
use super::*;

#[derive(Default)]
pub(super) struct Index(BTreeMap<usize, Vec<Paragraph>>);

struct Paragraph {
    head: usize,
    key: usize,
    kind: Option<Kind>,
}

impl Index {
    pub(super) fn record(&mut self, page: usize, head: usize, key: usize, kind: Option<Kind>) {
        self.0
            .entry(page)
            .or_default()
            .push(Paragraph { head, key, kind });
    }

    pub(super) fn verify(
        self,
        state: &State,
        notes: &Notes,
        pages: &BTreeSet<usize>,
        risk_pages: &BTreeSet<usize>,
    ) -> Result<()> {
        check(
            self.0.keys().all(|n| pages.contains(n)) && risk_pages.is_subset(pages),
            "按页阅读缺少正文页或风险页",
        )?;
        let mut reader = Reader::open(state, notes, "按页阅读", "按页阅读")?;
        reader.link("首页", None, Some("学习路径"))?;
        reader.take(" · ")?;
        reader.link("来源索引", None, None)?;
        reader.take(" · ")?;
        reader.link("风险清单", None, None)?;
        reader.take("\n\n")?;
        reader.take(PAGE_GUIDE)?;
        reader.take("\n\n")?;
        for &page in pages {
            reader.take("## 第 ")?;
            check(reader.number()? == page, "按页页码顺序不符")?;
            reader.take(" 页")?;
            reader.block(&format!("read-{page}"))?;
            let paragraphs = self.0.get(&page).map(Vec::as_slice).unwrap_or(&[]);
            let count = paragraphs.len();
            if count == 0 {
                reader.take("**暂无正文**")?;
            } else {
                reader.take("正文主张 ")?;
                check(reader.number()? == count, "逐页正文数不符")?;
                reader.take(" 条")?;
            }
            if risk_pages.contains(&page) {
                reader.take(" · ")?;
                reader.link("风险清单", Some(&format!("p-{page}")), Some("查看本页风险"))?;
            }
            reader.take("\n\n")?;
            let mut current = None;
            for &Paragraph { head, key, kind } in paragraphs {
                if current != Some(head) {
                    if current.is_some() {
                        reader.take("\n")?;
                    }
                    reader.take("**")?;
                    reader.lesson(state, head)?;
                    reader.take("**\n\n")?;
                    current = Some(head);
                }
                reader.take("- ")?;
                if let Some(role) = kind {
                    if state.parallel(key) {
                        reader.take("同段对读")?;
                        if state.reading.contains(&key) {
                            reader.take("（")?;
                            reader.take(role.label())?;
                            reader.take("）")?;
                        }
                    } else {
                        reader.take(role.label())?;
                    }
                    reader.take(" · ")?;
                }
                reader.concept(state, head, key)?;
                reader.references(state, key)?;
                reader.take("\n")?;
            }
            if current.is_some() {
                reader.take("\n")?;
            }
        }
        reader.finish()
    }
}
