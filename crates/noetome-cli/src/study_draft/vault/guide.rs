//! Physical-page reading guide for locally organized drafts. It links each
//! physical page to the exact body claim keys whose own page it is.
use super::*;

struct Section {
    head: usize,
    rows: Vec<(usize, Option<Kind>)>,
}

pub(super) fn render(
    state: &State,
    plan: &Plan,
    pages: &BTreeSet<usize>,
    risk_pages: &BTreeSet<usize>,
) -> Result<String> {
    check(risk_pages.is_subset(pages), "按页阅读缺少风险页")?;
    let mut by_page = BTreeMap::<usize, Vec<Section>>::new();
    let mut seen = BTreeSet::new();
    for (head, ids, _) in &plan.topics {
        let mut topic_pages = BTreeMap::<usize, Section>::new();
        for &root in ids {
            let members = state.roots.get(&root).ok_or("缺少规范说明")?;
            let rest = members.iter().map(|&(key, kind, _)| (key, Some(kind)));
            for (key, kind) in std::iter::once((root, None)).chain(rest) {
                check(seen.insert(key), "按页正文重复归属")?;
                check(
                    !state.holds.contains(&key) && !state.risks.contains_key(&key),
                    "按页正文混入隔离主张",
                )?;
                let page = state.item(key).page;
                check(pages.contains(&page), "按页阅读缺少正文页")?;
                let section = topic_pages.entry(page).or_insert_with(|| Section {
                    head: *head,
                    rows: Vec::new(),
                });
                section.rows.push((key, kind));
            }
        }
        for (page, section) in topic_pages {
            by_page.entry(page).or_default().push(section);
        }
    }
    let mut note = page("按页阅读");
    write!(
        note,
        "[[首页|学习路径]] · [[来源索引]] · [[风险清单]]\n\n{PAGE_GUIDE}\n\n"
    )?;
    for &n in pages {
        writeln!(note, "## 第 {n} 页 ^read-{n}\n")?;
        let topics = by_page.get(&n).map(Vec::as_slice).unwrap_or(&[]);
        let count: usize = topics.iter().map(|section| section.rows.len()).sum();
        if count == 0 {
            note.push_str("**暂无正文**");
        } else {
            write!(note, "正文主张 {count} 条")?;
        }
        if risk_pages.contains(&n) {
            write!(note, " · [[风险清单#^p-{n}|查看本页风险]]")?;
        }
        note.push_str("\n\n");
        for Section { head, rows } in topics {
            writeln!(note, "**{}**\n", lesson(state, *head))?;
            for (key, role) in rows {
                note.push_str("- ");
                if let Some(role) = role {
                    if state.reading.contains(key) {
                        write!(note, "同段对读（{}） · ", role.label())?;
                    } else if state.parallel(*key) {
                        note.push_str("同段对读 · ");
                    } else {
                        write!(note, "{} · ", role.label())?;
                    }
                }
                note.push_str(&concept(state, *head, *key));
                write_citations(&mut note, state, *key)?;
                note.push('\n');
            }
            note.push('\n');
        }
    }
    Ok(note)
}
