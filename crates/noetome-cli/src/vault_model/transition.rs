//! 计划和回滚使用同一套链接判据。路径与目标分开比较，避免拼接标识发生碰撞。
use super::{
    Author, DeclaredLink, IMPACT_LINK, Impact, LINK_WOULD_BREAK, Operation, Refusal, ResolvedLink,
    links::collect_links,
};
use std::collections::{BTreeMap, BTreeSet};

type Files = BTreeMap<String, Vec<u8>>;
type Landing = BTreeMap<String, Option<Vec<u8>>>;

pub(crate) struct LinkChange {
    pub(crate) links: Vec<ResolvedLink>,
    pub(crate) impacts: Vec<Impact>,
    pub(crate) dependencies: BTreeSet<String>,
}

pub(crate) fn projected_links(
    author: &Author,
    landing: &Landing,
    operations: &[Operation],
) -> Result<Vec<ResolvedLink>, Refusal> {
    let mut notes = author.notes_set();
    for op in operations {
        if let Operation::Rename { from, to } = op
            && notes.remove(from)
        {
            notes.insert(to.clone());
        }
    }
    collect_links(
        landing
            .iter()
            .filter_map(|(path, body)| Some((path.as_str(), body.as_deref()?))),
        &notes,
    )
}

fn wiki_anchor(raw: &str) -> Option<&str> {
    // 旧 Markdown 链接在收集时已去掉片段，声明即使带 # 也必须保留文件级保护。
    // 只有明确的双链或嵌入可以与实际记录中的锚点做精确比较。
    let raw = raw.trim();
    let target = raw
        .strip_prefix('!')
        .unwrap_or(raw)
        .strip_prefix("[[")?
        .strip_suffix("]]")?;
    super::wiki::target_of(target)
        .split_once('#')
        .map(|(_, id)| id.trim())
}

fn lost_declaration(
    before: &[ResolvedLink],
    after: &[ResolvedLink],
    declared: &DeclaredLink,
    renamed: &BTreeMap<&str, &str>,
) -> bool {
    let required_anchor = wiki_anchor(&declared.raw);
    let matches = |items: &[ResolvedLink], from: &str, to: &str| {
        let start = items.partition_point(|link| link.from.as_str() < from);
        items[start..]
            .iter()
            .take_while(|link| link.from == from)
            .any(|link| {
                link.present
                    && link.resolves_to == to
                    && required_anchor.is_none_or(|id| wiki_anchor(&link.raw) == Some(id))
            })
    };
    let from = declared.from.as_str();
    let to = declared.resolves_to.as_str();
    matches(before, from, to)
        && !matches(
            after,
            renamed.get(from).copied().unwrap_or(from),
            renamed.get(to).copied().unwrap_or(to),
        )
}

pub(crate) fn compare_links(
    author: &Author,
    current: &Files,
    landing: &Landing,
    operations: &[Operation],
) -> Result<LinkChange, Refusal> {
    let before = collect_links(
        current.iter().map(|(p, b)| (p.as_str(), b.as_slice())),
        &author.notes_set(),
    )?;
    let after = projected_links(author, landing, operations)?;
    let renamed: BTreeMap<_, _> = operations
        .iter()
        .filter_map(|op| match op {
            Operation::Rename { from, to } => Some((from.as_str(), to.as_str())),
            _ => None,
        })
        .collect();
    // 缺失链接必须和原现场的来源、写法、目标、状态全部相同。旧断链不能替新断链抵数。
    if let Some(link) = after
        .iter()
        .find(|l| !l.present && before.binary_search(l).is_err())
    {
        return Err(Refusal::new(
            LINK_WOULD_BREAK,
            format!("候选中的引用没有唯一目标：{} → {}。", link.from, link.raw),
        ));
    }
    for declared in &author.links {
        if lost_declaration(&before, &after, declared, &renamed) {
            return Err(Refusal::new(
                LINK_WOULD_BREAK,
                format!(
                    "候选未保留已声明的引用：{} → {}。",
                    declared.from, declared.raw
                ),
            ));
        }
    }
    for op in operations {
        if let Operation::Link { path, target } = op
            && !after
                .iter()
                .any(|l| l.present && l.from == *path && l.resolves_to == *target)
        {
            return Err(Refusal::new(
                LINK_WOULD_BREAK,
                format!("未找到所列的新增链接：{path} → {target}。"),
            ));
        }
    }
    let old: BTreeSet<_> = before.iter().collect();
    let new: BTreeSet<_> = after.iter().collect();
    let mut changes = BTreeMap::<&str, Vec<String>>::new();
    for (action, previous, next) in [("移除", &old, &new), ("新增", &new, &old)] {
        for link in previous.difference(next) {
            let details = changes.entry(&link.from).or_default();
            if link.raw.starts_with("[[") {
                let status = if link.present {
                    ""
                } else {
                    "（原未解析）"
                };
                details.push(format!(
                    "{action} {} → {}{status}",
                    link.raw, link.resolves_to
                ));
            }
        }
    }
    let impacts = changes
        .into_iter()
        .map(|(path, details)| {
            let detail = if details.is_empty() {
                "链接集合变化".to_owned()
            } else {
                details.join("，")
            };
            Impact::new(IMPACT_LINK, path, detail)
        })
        .collect();

    // 对改写集合只扩一跳，同时覆盖增加、保留和移除的引用。只绑定托管内的有效路径，
    // 禁止把来自正文的任意原始路径传给文件系统。
    let touched: BTreeSet<_> = landing
        .iter()
        .filter(|(path, bytes)| bytes.as_ref() != current.get(*path))
        .map(|(path, _)| path)
        .collect();
    let mut dependencies = BTreeSet::new();
    for link in before.iter().chain(&after).filter(|l| l.present) {
        if touched.contains(&link.from) || touched.contains(&link.resolves_to) {
            dependencies.insert(link.from.clone());
            dependencies.insert(link.resolves_to.clone());
        }
    }
    Ok(LinkChange {
        links: after,
        impacts,
        dependencies,
    })
}
