use std::collections::{BTreeMap, BTreeSet};

use super::{
    CANDIDATE_INVALID, MAX_PLAN_BYTES, Refusal, ResolvedLink, link_targets, resolve_link, wiki,
};

struct Ctx<'a> {
    entries: BTreeMap<&'a str, &'a [u8]>,
    names: BTreeMap<String, Vec<&'a str>>,
    parsed: BTreeMap<&'a str, wiki::Parsed<'a>>,
}

/// 收集终态托管笔记的普通 Markdown 与 wiki 链接，按 `ResolvedLink` 排序去重。
pub(crate) fn collect_links<'a>(
    files: impl IntoIterator<Item = (&'a str, &'a [u8])>,
    notes: &BTreeSet<String>,
) -> Result<Vec<ResolvedLink>, Refusal> {
    let entries: BTreeMap<&'a str, &'a [u8]> = files.into_iter().collect();
    let mut names: BTreeMap<String, Vec<&'a str>> = BTreeMap::new();
    for &path in entries.keys() {
        names
            .entry(path.rsplit('/').next().unwrap_or(path).to_lowercase())
            .or_default()
            .push(path);
    }
    let mut parsed: BTreeMap<&'a str, wiki::Parsed<'a>> = BTreeMap::new();
    let mut out = Vec::new();
    let mut bytes = 0usize;
    let limit = usize::try_from(MAX_PLAN_BYTES).unwrap_or(usize::MAX);
    for note in notes {
        let Some((&from, &body)) = entries.get_key_value(note.as_str()) else {
            continue;
        };
        let text = std::str::from_utf8(body).map_err(|_| invalid_utf8(from))?;
        let wikis = wiki::parse(text)?;
        for raw in link_targets(text)? {
            let Some(resolves_to) = resolve_link(from, &raw) else {
                continue;
            };
            let present = entries.contains_key(resolves_to.as_str());
            let link = ResolvedLink {
                from: from.to_owned(),
                raw,
                resolves_to,
                present,
            };
            push(&mut out, &mut bytes, limit, link)?;
        }
        parsed.insert(from, wikis);
    }
    let ctx = Ctx {
        entries,
        names,
        parsed,
    };
    for (&from, wikis) in &ctx.parsed {
        for target in &wikis.targets {
            let link = resolve_wiki(from, target, &ctx);
            push(&mut out, &mut bytes, limit, link)?;
        }
    }
    out.sort();
    out.dedup();
    Ok(out)
}

fn invalid_utf8(from: &str) -> Refusal {
    Refusal::new(CANDIDATE_INVALID, format!("笔记不是UTF-8：{from}。"))
}

fn push(
    out: &mut Vec<ResolvedLink>,
    bytes: &mut usize,
    limit: usize,
    link: ResolvedLink,
) -> Result<(), Refusal> {
    let size = 64 + link.from.len() + link.raw.len() + link.resolves_to.len();
    if out.len() >= limit || size > limit - *bytes {
        return Err(Refusal::new(CANDIDATE_INVALID, "链接记录超出上限。"));
    }
    *bytes += size;
    out.push(link);
    Ok(())
}

fn resolve_wiki(from: &str, target: &str, ctx: &Ctx<'_>) -> ResolvedLink {
    let (path, anchor) = target
        .split_once('#')
        .map_or((target, None), |(path, anchor)| (path, Some(anchor)));
    let (resolves_to, exists) = resolve_target(from, path, anchor.is_some(), ctx);
    let present = exists && anchor_ok(anchor, ctx.parsed.get(resolves_to.as_str()));
    ResolvedLink {
        from: from.to_owned(),
        raw: format!("[[{target}]]"),
        resolves_to,
        present,
    }
}

fn anchor_ok(anchor: Option<&str>, parsed: Option<&wiki::Parsed<'_>>) -> bool {
    match anchor {
        None => true,
        Some(anchor) if anchor.is_empty() || anchor.contains('#') => false,
        Some(anchor) => match anchor.strip_prefix('^') {
            Some(id) => !id.is_empty() && parsed.is_some_and(|p| p.blocks.get(id) == Some(&1)),
            None => parsed.is_some_and(|p| p.headings.get(anchor) == Some(&1)),
        },
    }
}

fn resolve_target(from: &str, path: &str, anchored: bool, ctx: &Ctx<'_>) -> (String, bool) {
    if path.contains('\\')
        || path.starts_with('/')
        || path.ends_with('/')
        || path.contains("//")
        || matches!(path, "." | "..")
    {
        return (path.to_owned(), false);
    }
    if path.is_empty() {
        return (from.to_owned(), anchored);
    }
    if !path.contains('/') {
        return lookup_name(path, ctx);
    }
    let Some(base) = normalize(from, path) else {
        return (path.to_owned(), false);
    };
    let mut found = candidates(&base)
        .into_iter()
        .filter(|candidate| ctx.entries.contains_key(candidate.as_str()));
    match (found.next(), found.next()) {
        (Some(only), None) => (only, true),
        _ => (candidates(&base)[0].clone(), false),
    }
}

fn normalize<'a>(from: &'a str, path: &'a str) -> Option<String> {
    let mut parts: Vec<&str> =
        if path == "." || path == ".." || path.starts_with("./") || path.starts_with("../") {
            let mut parts: Vec<&str> = from.split('/').collect();
            parts.pop();
            parts
        } else {
            Vec::new()
        };
    for segment in path.split('/') {
        match segment {
            "" | "." => {}
            ".." => parts.pop().map(|_| ())?,
            other => parts.push(other),
        }
    }
    (!parts.is_empty()).then(|| parts.join("/"))
}

fn lookup_name(name: &str, ctx: &Ctx<'_>) -> (String, bool) {
    let choices = candidates(name);
    let mut found = choices
        .iter()
        .filter_map(|c| ctx.names.get(&c.to_lowercase()))
        .flatten();
    if let Some(path) = found.next()
        && found.next().is_none()
    {
        let exact = path.rsplit('/').next().unwrap_or(path);
        if choices.iter().any(|name| name == exact) {
            return ((*path).to_owned(), true);
        }
    }
    (choices[0].clone(), false)
}

fn candidates(base: &str) -> Vec<String> {
    if base.ends_with(".md") || base.ends_with(".png") {
        vec![base.to_owned()]
    } else {
        vec![format!("{base}.md"), base.to_owned()]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run<'a>(items: &[(&'a str, &'a str)], paths: &[&str]) -> Vec<ResolvedLink> {
        let files = items.iter().map(|(path, body)| (*path, body.as_bytes()));
        let notes: BTreeSet<String> = paths.iter().map(|path| (*path).to_owned()).collect();
        collect_links(files, &notes).unwrap()
    }

    fn check(links: &[ResolvedLink], from: &str, raw: &str, to: &str, present: bool) {
        let link = links.iter().find(|link| link.raw == raw).unwrap();
        assert!(
            link.from == from && link.resolves_to == to && link.present == present,
            "{raw}"
        );
    }

    #[test]
    fn resolves_old_wiki_anchor_and_ambiguity_links() {
        let links = run(
            &[
                (
                    "笔记/甲.md",
                    "# 甲\n\n## 自标题\n\n段落 ^self\n\n[旧](乙.md)\n[缺](缺.md)\n[[乙]]\n[[笔记/乙#^b1]]\n[[笔记/乙#^dup]]\n[[笔记/乙#重复]]\n[[笔记/乙#^missing]]\n[[笔记/乙#]]\n[[图.png]]\n[[#自标题]]\n[[#^self]]\n[[缺失#^x]]\n[[/绝对]]\n[[a\\b]]\n[[../../越界]]\n[[乙]]\n",
                ),
                (
                    "笔记/乙.md",
                    "# 乙\n\n正文 ^b1\n重复一 ^dup\n重复二 ^dup\n\n## 重复\n\n## 重复\n\n## 唯一\n",
                ),
                ("附件/图.png", ""),
                ("a/同名.md", "[[同名]] [[a/同名]] [[./同名]] [[note]]"),
                ("b/同名.md", "# B\n"),
                ("Note.md", "# Note\n"),
            ],
            &[
                "笔记/甲.md",
                "笔记/乙.md",
                "a/同名.md",
                "b/同名.md",
                "Note.md",
                "不存在.md",
            ],
        );
        assert_eq!(links.len(), 19);
        assert!(links.windows(2).all(|pair| pair[0] < pair[1]));
        for (from, raw, to, present) in [
            ("笔记/甲.md", "乙.md", "笔记/乙.md", true),
            ("笔记/甲.md", "缺.md", "笔记/缺.md", false),
            ("笔记/甲.md", "[[乙]]", "笔记/乙.md", true),
            ("笔记/甲.md", "[[笔记/乙#^b1]]", "笔记/乙.md", true),
            ("笔记/甲.md", "[[笔记/乙#^dup]]", "笔记/乙.md", false),
            ("笔记/甲.md", "[[笔记/乙#重复]]", "笔记/乙.md", false),
            ("笔记/甲.md", "[[笔记/乙#^missing]]", "笔记/乙.md", false),
            ("笔记/甲.md", "[[笔记/乙#]]", "笔记/乙.md", false),
            ("笔记/甲.md", "[[图.png]]", "附件/图.png", true),
            ("笔记/甲.md", "[[#自标题]]", "笔记/甲.md", true),
            ("笔记/甲.md", "[[#^self]]", "笔记/甲.md", true),
            ("笔记/甲.md", "[[缺失#^x]]", "缺失.md", false),
            ("笔记/甲.md", "[[/绝对]]", "/绝对", false),
            ("笔记/甲.md", "[[a\\b]]", "a\\b", false),
            ("笔记/甲.md", "[[../../越界]]", "../../越界", false),
            ("a/同名.md", "[[同名]]", "同名.md", false),
            ("a/同名.md", "[[a/同名]]", "a/同名.md", true),
            ("a/同名.md", "[[./同名]]", "a/同名.md", true),
            ("a/同名.md", "[[note]]", "note.md", false),
        ] {
            check(&links, from, raw, to, present);
        }
        assert!(links.iter().all(|link| !link.resolves_to.contains('#')));
        let (mut tiny, mut bytes) = (Vec::new(), 0);
        let err = push(&mut tiny, &mut bytes, 1, links[0].clone()).unwrap_err();
        assert_eq!(err.code, CANDIDATE_INVALID);
    }

    #[test]
    fn relative_parent_and_case_collisions_are_distinct() {
        let links = run(
            &[
                (
                    "组/入口.md",
                    "[[../注解#^a]] [[../另组/索引]] [[索引]] [[#^a]]",
                ),
                ("注解.md", "说明 ^a"),
                ("另组/索引.md", "正文"),
                ("第三组/索引.md", "其他"),
                ("第三组/索引B.md", "[[索引B]]"),
                ("另组/索引b.md", "正文"),
            ],
            &[
                "组/入口.md",
                "注解.md",
                "另组/索引.md",
                "第三组/索引.md",
                "第三组/索引B.md",
                "另组/索引b.md",
            ],
        );
        check(&links, "组/入口.md", "[[../注解#^a]]", "注解.md", true);
        check(
            &links,
            "组/入口.md",
            "[[../另组/索引]]",
            "另组/索引.md",
            true,
        );
        for target in ["[[索引]]", "[[索引B]]", "[[#^a]]"] {
            assert!(links.iter().any(|l| l.raw == target && !l.present));
        }
    }

    #[test]
    fn refuses_non_utf8_notes_and_ignores_resources() {
        let bad: [(&str, &[u8]); 2] = [("坏.md", &[0xff]), ("图.png", &[0x89, 0x50])];
        let notes = BTreeSet::from(["坏.md".to_owned()]);
        let err = collect_links(bad.iter().copied(), &notes).unwrap_err();
        assert_eq!(err.code, CANDIDATE_INVALID);
        assert!(
            collect_links(bad.iter().copied(), &BTreeSet::new())
                .unwrap()
                .is_empty()
        );
    }
}
