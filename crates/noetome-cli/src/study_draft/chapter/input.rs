use std::collections::{HashMap, HashSet};

use crate::study_draft::{Result, check};

#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Chapter {
    pub(super) version: usize,
    pub(super) chapter: String,
    pub(super) topics: Vec<Topic>,
    pub(super) sources: Vec<Source>,
    pub(super) candidates: Vec<Row>,
    pub(super) failures: Vec<Failure>,
}
#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Topic {
    pub(super) id: String,
    pub(super) title: String,
    pub(super) after: Vec<String>,
}
#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Source {
    pub(super) id: String,
    pub(super) title: String,
    pub(super) pages: Vec<Vec<String>>,
}
#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Row {
    pub(super) id: String,
    pub(super) source: String,
    pub(super) page: usize,
    pub(super) line: usize,
    pub(super) concept: String,
    pub(super) topic: String,
    pub(super) name: String,
    pub(super) relation: String,
    pub(super) object: String,
    pub(super) text: String,
    pub(super) conditions: Vec<String>,
    pub(super) exceptions: Vec<String>,
    pub(super) period: String,
    pub(super) quantity: Option<Quantity>,
}
#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Quantity {
    pub(super) value: String,
    pub(super) unit: String,
}
#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Failure {
    pub(super) source: String,
    pub(super) page: usize,
    pub(super) line: usize,
    pub(super) reason: String,
}

impl Chapter {
    pub(super) fn ordered_topics(&self) -> Result<Vec<&Topic>> {
        let mut done = HashSet::new();
        let mut ordered = Vec::new();
        while done.len() < self.topics.len() {
            let before = done.len();
            for topic in &self.topics {
                if topic.after.iter().all(|key| done.contains(key.as_str()))
                    && done.insert(topic.id.as_str())
                {
                    ordered.push(topic);
                }
            }
            check(done.len() > before, "前置成环")?;
        }
        Ok(ordered)
    }

    pub(super) fn validate(&self) -> Result<()> {
        let valid_id = |id: &str| {
            matches!(id.bytes().next(), Some(b'a'..=b'z'))
                && id.bytes().all(|byte| byte.is_ascii_alphanumeric())
        };
        check(self.version == 1, "版本不符")?;
        check(!self.chapter.trim().is_empty(), "章名为空")?;
        check(self.sources.len() >= 2, "资料不足")?;
        let mut topic_ids = HashSet::new();
        for topic in &self.topics {
            check(valid_id(&topic.id), "主题编号")?;
            check(!topic.title.trim().is_empty(), "主题标题")?;
            check(topic_ids.insert(topic.id.as_str()), "主题重复")?;
        }
        for topic in &self.topics {
            let mut seen = HashSet::new();
            for after in &topic.after {
                check(seen.insert(after.as_str()), "前置重复")?;
                check(topic_ids.contains(after.as_str()), "前置缺失")?;
            }
        }
        let mut source_ids = HashSet::new();
        let mut paragraphs = HashSet::new();
        for source in &self.sources {
            check(valid_id(&source.id), "资料编号")?;
            check(source_ids.insert(source.id.as_str()), "资料重复")?;
            check(!source.title.trim().is_empty(), "资料标题")?;
            for (page, lines) in source.pages.iter().enumerate() {
                let broken = lines
                    .iter()
                    .any(|line| line.trim().is_empty() || line.contains(['\n', '\r']));
                check(!broken, "段落换行")?;
                for line in 1..=lines.len() {
                    paragraphs.insert((source.id.as_str(), page + 1, line));
                }
            }
        }
        self.ordered_topics()?;
        let mut candidate_ids = HashSet::new();
        let mut concepts = HashMap::new();
        let mut bound = HashSet::new();
        for row in &self.candidates {
            check(valid_id(&row.id), "候选编号")?;
            check(candidate_ids.insert(row.id.as_str()), "候选重复")?;
            let topic_ok = topic_ids.contains(row.topic.as_str());
            check(valid_id(&row.concept) && topic_ok, "概念或主题")?;
            if let Some(prior) = concepts.insert(row.concept.as_str(), row.topic.as_str()) {
                check(prior == row.topic.as_str(), "概念跨主题")?;
            }
            let key = (row.source.as_str(), row.page, row.line.max(1));
            let ok = paragraphs.contains(&key) && (row.line == 0 || bound.insert(key));
            check(ok, "候选绑定")?;
        }
        for failure in &self.failures {
            let key = (failure.source.as_str(), failure.page, failure.line);
            let ok = failure.line > 0 && paragraphs.contains(&key) && bound.insert(key);
            check(ok, "失败绑定")?;
        }
        check(bound.len() == paragraphs.len(), "段落未覆盖")?;
        Ok(())
    }
}
