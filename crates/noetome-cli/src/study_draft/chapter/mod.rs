//! Original, bundled documents for exercising a prepared chapter offline.
//! No path, transport receipt, project identity or model can be supplied here.
use super::*;
use import::{Candidate, Evidence};

#[cfg(test)]
mod boundary_tests;
mod coordinate;
#[cfg(test)]
mod event_tests;
mod input;
#[cfg(test)]
mod input_tests;
#[cfg(test)]
mod scope_tests;
use input::{Chapter, Row};

pub(super) const VERSION: &str = "authored-1";

fn book(key: &str) -> Result<Chapter> {
    let (raw, pin): (&[u8], _) = match key {
        "atlas" => (
            include_bytes!("../../../../../fixtures/study-chapters-v1/atlas.json"),
            "5d6229ff9dba468b9c39207275271aba43a9e5e0c9d015969ade554eeb956c31",
        ),
        "echo" => (
            include_bytes!("../../../../../fixtures/study-chapters-v1/echo.json"),
            "a0faf088a5454bcfeaad334f245f08d4ae1f62a18b1c17905f414d90abd19e0f",
        ),
        "context" => (
            include_bytes!("../../../../../fixtures/study-chapters-v1/context.json"),
            "c9f155c529659a31274a487589297bcc04e17765b3f49947de9012bcbb5c1b19",
        ),
        _ => return Err("请选择内置离线样例 atlas、echo 或 context".into()),
    };
    check(hash(raw) == pin, "内置样例指纹不符")?;
    let chapter: Chapter = serde_json::from_slice(raw)?;
    chapter.validate()?;
    Ok(chapter)
}

fn measure(row: &Row, limits: &mut Vec<String>) -> Value {
    if let Some(quantity) = &row.quantity {
        if !limits.contains(&quantity.unit) {
            limits.push(quantity.unit.clone());
        }
        json!({"value_status":"known","value":quantity.value,"unit":quantity.unit,"conditions":row.conditions})
    } else {
        Value::Null
    }
}

impl Chapter {
    fn snapshot(&self, key: &str) -> Result<Snapshot> {
        let mut input = Snapshot::default();
        for source in &self.sources {
            let run = format!("{key}-{}", source.id);
            let mut pages = Vec::new();
            for (i, lines) in source.pages.iter().enumerate() {
                let page = i + 1;
                let text = lines.join("\n");
                let sha = hash(text.as_bytes());
                pages.push(
                    json!({"page":page, "sha":sha, "text_sha":sha, "warnings":[], "text":text}),
                );
                let unit = format!("{run}-{page}");
                let mut count = 0;
                for row in self
                    .candidates
                    .iter()
                    .filter(|c| c.source == source.id && c.page == page)
                {
                    count += 1;
                    // A candidate with no locator remains in the raw denominator.
                    // It does not get a made-up span, claim ID or review reply.
                    if row.line == 0 {
                        input.rejected.push(json!({"run":run,"unit":unit,"request":unit,"page":page,
                            "ordinal":count,"atom":{"id":row.id,"concept":row.name,"text":row.text},"reason":"缺少原文定位"}));
                        continue;
                    }
                    let quote = &lines[row.line - 1];
                    let start = lines[..row.line - 1]
                        .iter()
                        .map(|p| p.len() + 1)
                        .sum::<usize>();
                    check(
                        text.get(start..start + quote.len()) == Some(quote.as_str()),
                        "原段定位不符",
                    )?;
                    let mut conditions = row.conditions.clone();
                    conditions.extend(row.exceptions.iter().cloned());
                    if !row.period.is_empty() {
                        conditions.push(row.period.clone());
                    }
                    input.candidates.push(Candidate {
                        run: run.clone(),
                        unit: unit.clone(),
                        request: unit.clone(),
                        ordinal: count,
                        page,
                        page_sha: sha.clone(),
                        atom: row.id.clone(),
                        concept: row.concept.clone(),
                        name: row.name.clone(),
                        text: row.text.clone(),
                        kind: "statement".into(),
                        measure: measure(row, &mut conditions),
                        conditions,
                        evidence: vec![Evidence {
                            id: row.id.clone(),
                            start,
                            end: start + quote.len(),
                            quote: quote.clone(),
                            relation: "supports".into(),
                        }],
                    });
                }
                if count > 0 {
                    input
                        .units
                        .push(json!({"run":run,"page":page,"unit":unit,"status":"confirmed"}));
                    input
                        .attempts
                        .push(json!({"run":run,"page":page,"unit":unit,"request":unit,
                        "state":"confirmed","raw_count":count,"receipt":null,"simulated":true}));
                }
            }
            input
                .sources
                .push(json!({"run":run,"scope":{"display_name":source.title,
                "source_sha256":hash(&serde_json::to_vec(&source.pages)?),
                "kind":VERSION,"example":key,"id":source.id},"pages":pages}));
        }
        for f in &self.failures {
            let run = format!("{key}-{}", f.source);
            let unit = format!("{run}-{}-{}", f.page, f.line);
            input
                .units
                .push(json!({"run":run,"page":f.page,"line":f.line,"unit":unit,"status":"failed"}));
            input.attempts.push(json!({"run":run,"page":f.page,"line":f.line,"unit":unit,"request":unit,
                "state":"failed","reason":f.reason,"raw_count":null,"receipt":null,"simulated":true}));
        }
        let order = self
            .candidates
            .iter()
            .enumerate()
            .map(|(i, r)| (&r.id, i))
            .collect::<BTreeMap<_, _>>();
        input.candidates.sort_by_key(|item| order[&item.atom]);
        input.physical_pages()?;
        Ok(input)
    }
}

pub(super) struct Prepared {
    key: String,
    book: Chapter,
    // Only candidates with a usable locator occupy a review slot.
    located: Vec<usize>,
}

/// The bundled documents are a closed offline exercise, never an alternate
/// way to import projects. Bind *all* fields, including failed units, to the
/// original bytes on every open. A partially cleared marker is not a fallback.
pub(super) fn bind(input: &Snapshot) -> Result<Option<std::sync::Arc<Prepared>>> {
    let marked = input
        .sources
        .iter()
        .any(|s| s["scope"]["kind"] == VERSION || s["scope"].get("example").is_some())
        || input.attempts.iter().any(|a| a.get("simulated").is_some());
    if !marked {
        return Ok(None);
    }
    let key = input
        .sources
        .first()
        .and_then(|s| s["scope"]["example"].as_str())
        .ok_or("缺少离线样例标记")?;
    let book = book(key)?;
    check(
        serde_json::to_vec(input)? == serde_json::to_vec(&book.snapshot(key)?)?,
        "原始材料与样例快照不符",
    )?;
    let located = book
        .candidates
        .iter()
        .enumerate()
        .filter_map(|(i, r)| (r.line > 0).then_some(i))
        .collect();
    Ok(Some(std::sync::Arc::new(Prepared {
        key: key.into(),
        book,
        located,
    })))
}

impl Prepared {
    fn row(&self, id: usize) -> &Row {
        &self.book.candidates[self.located[id - 1]]
    }

    pub(super) fn chapter_title(&self) -> &str {
        &self.book.chapter
    }
    pub(super) fn line(&self, key: usize) -> usize {
        self.row(key).line
    }

    pub(super) fn description(&self) -> Value {
        json!({"kind":VERSION,"key":self.key,"title":self.book.chapter,"model_calls":0,
               "materials":"原创工程样例","review":"逐段原文摘录，按给定的概念身份与主题前提协调"})
    }

    pub(super) fn title(&self, id: usize) -> &str {
        let topic = &self.row(id).topic;
        &self
            .book
            .topics
            .iter()
            .find(|t| &t.id == topic)
            .expect("validated topic")
            .title
    }

    pub(super) fn limits(&self, id: usize) -> String {
        let r = self.row(id);
        let mut labels = Vec::new();
        if !r.conditions.is_empty() {
            labels.push(format!("条件 · {}", r.conditions.join("、")));
        }
        if !r.exceptions.is_empty() {
            labels.push(format!("例外 · {}", r.exceptions.join("、")));
        }
        if !r.period.is_empty() {
            labels.push(format!("时期 · {}", r.period));
        }
        if let Some(q) = &r.quantity {
            labels.push(format!("量值 · {} {}", q.value, q.unit));
        }
        labels.join("；")
    }

    fn plan(&self, state: &State, ticket: &str) -> Result<Value> {
        let mut topics = Vec::new();
        let mut heads = BTreeMap::new();
        for topic in self.book.ordered_topics()? {
            let ids = state
                .roots
                .keys()
                .copied()
                .filter(|id| self.row(*id).topic == topic.id)
                .collect::<Vec<_>>();
            let head = *ids.first().ok_or("主题缺少可阅读内容")?;
            let after = topic
                .after
                .iter()
                .map(|prior| heads.get(prior).copied().ok_or("主题依赖未就绪"))
                .collect::<std::result::Result<Vec<usize>, _>>()?;
            heads.insert(&topic.id, head);
            topics.push((head, ids, after));
        }
        Ok(json!({"ticket":ticket,"topics":topics}))
    }

    pub(super) fn answer(&self, state: &State, req: &Request) -> Result<Vec<u8>> {
        let ticket = &req.ticket;
        let reply = match req.stage {
            "review" => self.review(state, ticket)?,
            "coordinate" => json!({"ticket":ticket,"groups":self.groups(state)}),
            "plan" => self.plan(state, ticket)?,
            _ => return Err("未知的离线样例阶段".into()),
        };
        req.envelope(&reply.to_string())
    }
}

pub(super) fn create(key: &str, work: &Path) -> Result<Value> {
    let input = book(key)?.snapshot(key)?;
    store::create_with(work, &[], input, |stage| {
        loop {
            let state = store::open(stage)?;
            let Some(req) = state.next()? else {
                return state.status();
            };
            let chapter = state.chapter.as_ref().ok_or("样例身份丢失")?;
            store::append(stage, VERSION, &chapter.answer(&state, &req)?)?;
        }
    })
}
