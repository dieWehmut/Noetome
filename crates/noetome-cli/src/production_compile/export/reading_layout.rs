//! The visible filename is a projection. IDs in the indexes remain authoritative.
//! Only a new reading export uses these paths. Existing UUID layouts are immutable.
use super::*;

pub(super) const PREFIX: &str = "# 学习笔记\n\n> AI 草稿 · 语义未核验。";
pub(super) struct ReadingLayout {
    paths: BTreeMap<String, String>,
    source_names: BTreeMap<String, String>,
}

impl ReadingLayout {
    pub(super) fn new(
        concepts: &[Value],
        atoms: &[Value],
        sources: &[model::SourceScope],
    ) -> Result<Self, ProjectError> {
        let mut names = BTreeMap::new();
        for concept in concepts {
            let id = field_nonempty_str(concept, "concept_id")?;
            let title = field_nonempty_str(concept, "canonical_name")?;
            if !canonical_uuid(id) || names.insert(id, title).is_some() {
                return Err(integrity("阅读目录包含无效或重复的概念身份。"));
            }
        }
        // Follow the saved atom order. A shared claim may introduce more than
        // one name. Keep all names, even when their portable filenames coincide.
        let mut paths = BTreeMap::new();
        let mut add = |id: &str| -> Result<(), ProjectError> {
            if !paths.contains_key(id) {
                let title = names
                    .get(id)
                    .ok_or_else(|| integrity("阅读目录引用未知概念。"))?;
                let index = paths.len() + 1;
                paths.insert(id.to_owned(), format!("知识/{index:03}-{}.md", stem(title)));
            }
            Ok(())
        };
        for atom in atoms {
            for raw in field_array(atom, "concept_ids")? {
                add(raw
                    .as_str()
                    .ok_or_else(|| integrity("阅读目录引用缺少概念身份。"))?)?;
            }
        }
        for id in names.keys() {
            add(id)?;
        }
        let mut source_names = BTreeMap::new();
        for source in sources {
            if source.source_id.trim().is_empty()
                || source.display_name.trim().is_empty()
                || source_names
                    .insert(source.source_id.clone(), source.display_name.clone())
                    .is_some()
            {
                return Err(integrity("阅读目录包含无效或重复的来源。"));
            }
        }
        Ok(Self {
            paths,
            source_names,
        })
    }
    pub(super) fn path(&self, id: &str) -> Result<&str, ProjectError> {
        self.paths
            .get(id)
            .map(String::as_str)
            .ok_or_else(|| integrity("概念没有对应的阅读笔记。"))
    }

    pub(super) fn source_name(&self, evidence: &Value) -> Result<String, ProjectError> {
        let id = field_nonempty_str(evidence, "source_id")?;
        let name = self
            .source_names
            .get(id)
            .ok_or_else(|| integrity("引文来源不在本次任务中。"))?;
        Ok(precise_literal(&name.replace(['\r', '\n'], " ")))
    }

    pub(super) fn properties(title: &str) -> Result<String, ProjectError> {
        // A JSON string is a quoted YAML scalar. No model text becomes a key,
        // a Markdown link, or an extra line in the properties section.
        let alias = quoted_alias(title)?;
        Ok(format!("---\naliases: [{alias}]\n---\n\n"))
    }
}

fn stem(title: &str) -> String {
    let mut out = String::new();
    for c in title.chars().take(32) {
        if c.is_alphanumeric() || matches!(c, '+' | '-' | '−' | '⁺' | '⁻' | '±' | '·' | '∶')
        {
            out.push(c);
        } else if !out.is_empty() && !out.ends_with('-') {
            out.push('-');
        }
    }
    if out.is_empty() {
        "概念".to_owned()
    } else {
        out
    }
}

fn quoted_alias(title: &str) -> Result<String, ProjectError> {
    let value = serde_json::to_string(title).map_err(|_| integrity("概念名称无法编码。"))?;
    Ok(value
        .replace('[', "\\u005b")
        .replace(']', "\\u005d")
        .replace('<', "\\u003c")
        .replace('>', "\\u003e")
        .replace('\u{85}', "\\u0085")
        .replace('\u{2028}', "\\u2028")
        .replace('\u{2029}', "\\u2029"))
}

pub(super) fn anchor(id: &str) -> String {
    if canonical_uuid(id) {
        format!("nt-{id}")
    } else {
        format!("nt-x{}", sha256(id.as_bytes()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn names_are_portable_even_for_shared_or_hostile_titles() {
        let a = "00000000-0000-4000-8000-000000000001";
        let b = "00000000-0000-4000-8000-000000000002";
        let title = "../CON:Na⁺? [[链接]]\n---\n键: 值\u{2028}<>#";
        let concepts = [a, b].map(|id| json!({"canonical_name":title, "concept_id":id}));
        let layout = ReadingLayout::new(&concepts, &[json!({"concept_ids":[b,a,b]})], &[]).unwrap();
        assert!(layout.path(b).unwrap().starts_with("知识/001-CON-Na⁺"));
        assert!(layout.path(a).unwrap().starts_with("知识/002-CON-Na⁺"));
        assert!(!layout.path(b).unwrap().contains(".."));
        assert!(!layout.path(b).unwrap().contains('['));
        assert!(layout.path("../x").is_err());
        let encoded = quoted_alias(title).unwrap();
        assert_eq!(encoded.lines().count(), 1);
        assert!(!encoded.contains("[["));
        assert_eq!(serde_json::from_str::<String>(&encoded).unwrap(), title);
        assert!(
            anchor("evil]/../#^")
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '-')
        );
        assert_ne!(anchor(a), anchor(b));
    }
}
