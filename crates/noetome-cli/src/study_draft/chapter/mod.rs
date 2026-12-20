//! Original, bundled documents for exercising a prepared chapter offline.
//! No path, transport receipt, project identity or model can be supplied here.
use super::*;
use import::{Candidate, Evidence};

mod input;
use input::{Chapter, Row};

const VERSION: &str = "authored-1";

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
        _ => return Err("请选择内置离线样例 atlas 或 echo".into()),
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

fn rows<'a>(input: &'a Chapter, state: &State) -> BTreeMap<usize, &'a Row> {
    let source: BTreeMap<_, _> = input.candidates.iter().map(|r| (&r.id, r)).collect();
    state
        .input
        .candidates
        .iter()
        .enumerate()
        .map(|(i, c)| (i + 1, source[&c.atom]))
        .collect()
}

fn proposals(chapter: &Chapter, state: &State, req: &Request) -> Result<Value> {
    let rows = rows(chapter, state);
    let ticket = &req.ticket;
    match req.stage {
        "review" => {
            let mut items = Vec::new();
            for (&id, row) in &rows {
                if !state.batches[state.reviewed].includes(id) {
                    continue;
                }
                let proof = &state.item(id).evidence[0];
                // Simulate a fallible reviewer. It approves even the unrelated
                // statement and the numeric rows, and always quotes the cited paragraph.
                items.push(json!([
                    id,
                    [[
                        "ok",
                        row.name,
                        row.relation,
                        row.object,
                        row.text,
                        [1],
                        proof.quote,
                        ""
                    ]]
                ]));
            }
            Ok(json!({"ticket":ticket,"items":items}))
        }
        "coordinate" => {
            // Take only the complete-claim equality hint already sent to the
            // coordinator. Leave all unclassified relations absent.
            let mut groups = BTreeMap::<usize, Vec<Value>>::new();
            for item in state.index(false) {
                let id = item[0].as_u64().unwrap() as usize;
                let prior = item[7].as_u64().unwrap() as usize;
                if prior != 0 && prior != id && rows[&id].concept == rows[&prior].concept {
                    groups.entry(prior).or_default().push(json!([
                        id,
                        "duplicate",
                        "相同对象的完整表述和限定一致"
                    ]));
                }
            }
            Ok(json!({"ticket":ticket,"groups":groups.into_iter().collect::<Vec<_>>() }))
        }
        "plan" => {
            let mut topics = Vec::new();
            let mut heads = BTreeMap::new();
            for topic in &chapter.topics {
                let ids = state
                    .roots
                    .keys()
                    .copied()
                    .filter(|k| rows[k].topic == topic.id)
                    .collect::<Vec<_>>();
                let head = *ids.first().ok_or("空主题")?;
                let after = topic
                    .after
                    .iter()
                    .map(|prior| heads.get(prior).copied().ok_or("主题依赖未就绪"))
                    .collect::<std::result::Result<Vec<usize>, _>>()?;
                heads.insert(&topic.id, head);
                topics.push(json!([head, ids, after]));
            }
            Ok(json!({"ticket":ticket,"topics":topics}))
        }
        _ => Err("未知阶段".into()),
    }
}

#[test]
#[ignore = "B20-R05: create new roots under an isolated B20_INITIAL_ROOT"]
fn first_pass() {
    let root = PathBuf::from(std::env::var_os("B20_INITIAL_ROOT").unwrap());
    fs::create_dir(&root).unwrap();
    let mut results = Vec::new();
    for key in ["atlas", "echo"] {
        let work = root.join(key);
        let vault = root.join(format!("{key}-vault"));
        let run = || -> Result<()> {
            let chapter = book(key)?;
            store::create(&work, &[], chapter.snapshot(key)?)?;
            while let Some(req) = next(&work)? {
                let state = store::open(&work)?;
                let reply = proposals(&chapter, &state, &req)?;
                apply(&work, &req.envelope(&reply.to_string())?)?;
            }
            fs::write(
                root.join(format!("{key}-ids.json")),
                serde_json::to_vec(&identities(&work)?)?,
            )?;
            fs::write(
                root.join(format!("{key}-state.json")),
                serde_json::to_vec(&status(&work)?)?,
            )?;
            export(&work, &vault)?;
            verify(&work, &vault)?;
            Ok(())
        };
        let result = run()
            .map(|_| "ok".to_owned())
            .unwrap_or_else(|e| e.to_string());
        results.push((key, result));
    }
    fs::write(
        root.join("first.json"),
        serde_json::to_vec(&results).unwrap(),
    )
    .unwrap();
    println!("{results:?}");
    assert!(results.iter().all(|(_, r)| r == "ok"));
}
