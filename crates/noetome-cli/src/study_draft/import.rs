use super::*;
use rusqlite::params;

mod page_scope;
mod passages;

struct Pin {
    run: &'static str,
    compile: &'static str,
    corpus: &'static str,
    last: usize,
}

const BOOK: &str = "129405d0b3e7ade5f7da01a91b99dc738e3b1a9e1ed21bdee08265044c43c37b";
const PINS: [Pin; 2] = [
    Pin {
        run: "210dde0b-2f51-4012-8ed5-d2ed64325b9b",
        compile: "369671a02c8ba264ed3b36b6c785f1b907742f9e1b6108349b3f7474575cf442",
        corpus: "fd2bd980eac83e1561064a2b279ea43a14f52f39582c3d3788a9720a856dbaf2",
        last: 56,
    },
    Pin {
        run: "aeedb009-610b-41fc-b73c-7fbf6e133965",
        compile: "a774decf20ed5bb8679910680820fffd3d2aec5b7a629b4b3e7515e123626cf6",
        corpus: "9f05870dd5e72975685e8e1b238fe3898d593c36aa3a4a0feba73d2107e6d264",
        last: 38,
    },
];

#[derive(Serialize, Deserialize, Default, Clone)]
pub(super) struct Snapshot {
    pub sources: Vec<Value>,
    pub units: Vec<Value>,
    pub attempts: Vec<Value>,
    pub rejected: Vec<Value>,
    pub candidates: Vec<Candidate>,
    // Rebuilt from the pinned page revisions, never read from saved JSON.
    #[serde(skip)]
    pub shared: BTreeSet<(usize, String)>,
    // Only the read-only import of the two pinned runs supplies page context.
    // This never changes a stored projection, provider input, or Vault file.
    #[serde(skip)]
    pub originals: BTreeMap<(String, usize), std::sync::Arc<str>>,
}

#[derive(Serialize, Deserialize, Clone)]
pub(super) struct Candidate {
    pub run: String,
    pub page: usize,
    pub page_sha: String,
    pub unit: String,
    pub request: String,
    pub ordinal: usize,
    pub atom: String,
    pub concept: String,
    pub name: String,
    pub text: String,
    pub kind: String,
    pub conditions: Vec<String>,
    pub measure: Value,
    pub evidence: Vec<Evidence>,
}

#[derive(Serialize, Deserialize, Clone)]
pub(super) struct Evidence {
    pub id: String,
    pub start: usize,
    pub end: usize,
    pub quote: String,
    pub relation: String,
}

pub(super) fn normalized_quote(text: &str) -> String {
    text.chars().filter(|ch| !ch.is_whitespace()).collect()
}

fn text(value: &Value) -> Result<&str> {
    value.as_str().ok_or_else(|| "历史记录缺少文本".into())
}

fn number(value: &Value) -> Result<usize> {
    Ok(usize::try_from(value.as_u64().ok_or("缺少整数")?)?)
}

fn array(value: &Value) -> Result<&[Value]> {
    value
        .as_array()
        .map(Vec::as_slice)
        .ok_or_else(|| "历史记录缺少数组".into())
}

fn sealed(raw: String, sha: String) -> Result<Value> {
    check(hash(raw.as_bytes()) == sha, "历史 JSON 指纹不符")?;
    Ok(serde_json::from_str(&raw)?)
}

struct Reader {
    db: Connection,
    corpus: Connection,
    run: &'static str,
    attempts: PathBuf,
}

impl Snapshot {
    pub(super) fn approved(main: &Path, overlap: &Path) -> Result<Self> {
        let inputs = [
            (main.to_owned(), PINS[0].run),
            (overlap.to_owned(), PINS[1].run),
        ];
        let data = Self::load(&inputs)?;
        let counts = data.counts();
        check(
            counts[0]["stored"] == 413
                && counts[0]["parsed_candidates"] == 418
                && counts[0]["evidence"] == 678
                && counts[0]["failed"] == 25
                && counts[1]["stored"] == 41
                && counts[1]["parsed_candidates"] == 46
                && counts[1]["missing_receipts"] == 1,
            "本轮双运行候选分母不符",
        )?;
        Ok(data)
    }

    pub fn load(inputs: &[(PathBuf, &str)]) -> Result<Self> {
        check(
            (1..=2).contains(&inputs.len()),
            "需要主运行，可附加同书重叠运行",
        )?;
        let mut data = Self::default();
        let mut pages = passages::Pages::default();
        for ((root, run), pin) in inputs.iter().zip(PINS) {
            check(*run == pin.run, "运行不在授权范围")?;
            let compile = files::directory(&root.join(".noetome-compile"))?;
            let corpus = files::directory(&root.join(".noetome-corpus"))?;
            let _compile_guard = crate::project::read_guard(&compile.join("compile.sqlite"))?;
            let _corpus_guard = crate::project::read_guard(&corpus.join("corpus.sqlite"))?;
            let reader = Reader {
                db: files::immutable(&compile.join("compile.sqlite"), pin.compile)?,
                corpus: files::immutable(&corpus.join("corpus.sqlite"), pin.corpus)?,
                run: pin.run,
                attempts: files::directory(&compile.join("runs").join(run).join("attempts"))?,
            };
            reader.import(&pin, &mut data, &mut pages)?;
        }
        pages.finish(&mut data);
        data.candidates.sort_by_key(|item| item.page);
        Ok(data)
    }

    pub fn counts(&self) -> Value {
        let mut counts = Vec::new();
        for source in &self.sources {
            let run = &source["run"];
            let units = self
                .units
                .iter()
                .filter(|item| item["run"] == *run)
                .collect::<Vec<_>>();
            let failed = units
                .iter()
                .filter(|item| item["status"] == "failed")
                .count();
            let attempts = self
                .attempts
                .iter()
                .filter(|item| item["run"] == *run)
                .collect::<Vec<_>>();
            let candidates = self
                .candidates
                .iter()
                .filter(|item| *run == item.run)
                .collect::<Vec<_>>();
            let rejected = self
                .rejected
                .iter()
                .filter(|item| item["run"] == *run)
                .count();
            counts.push(json!({"run":run, "pages":source["pages"].as_array().map(Vec::len), "units":units.len(),
                "confirmed":units.len()-failed, "failed":failed, "attempts":attempts.len(),
                "missing_receipts":attempts.iter().filter(|item| item["receipt"].is_null()).count(),
                "unparsed":attempts.iter().filter(|item| item["raw_count"].is_null()).count(),
                "parsed_candidates":candidates.len()+rejected, "not_stored":rejected, "stored":candidates.len(),
                "evidence":candidates.iter().map(|item|item.evidence.len()).sum::<usize>()}));
        }
        json!(counts)
    }
}

impl Reader {
    fn candidate(
        &self,
        unit: &Value,
        request: &str,
        stored: usize,
        raw: &Value,
        spans: Vec<(usize, usize)>,
        ordinal: usize,
    ) -> Result<Candidate> {
        let run = self.run;
        let id = text(&unit["unit_id"])?;
        let mut statement = self.db.prepare("SELECT a.atom_id,a.json,a.sha256,a.measurement_json,a.measurement_sha256,c.concept_id,c.json,c.sha256,c.name
            FROM atoms a JOIN batches b USING(run_id,request_id) JOIN atom_concepts l USING(run_id,atom_id)
            JOIN concepts c ON c.run_id=a.run_id AND c.request_id=a.request_id AND c.concept_id=l.concept_id
            WHERE a.run_id=? AND a.request_id=? AND b.unit_id=? AND a.local_id=? AND c.local_id=?")?;
        let mut rows = statement.query(params![
            run,
            request,
            id,
            format!("compact-atom-{stored}"),
            format!("compact-concept-{stored}")
        ])?;
        let row = rows.next()?.ok_or("缺少候选批次或概念")?;
        let atom: String = row.get(0)?;
        let record = sealed(row.get(1)?, row.get(2)?)?;
        let measure = sealed(row.get(3)?, row.get(4)?)?;
        let concept: String = row.get(5)?;
        let identity = sealed(row.get(6)?, row.get(7)?)?;
        let name: String = row.get(8)?;
        let mut conditions: Vec<String> = serde_json::from_value(raw["qualifiers"].clone())?;
        if !measure.is_null() {
            for value in std::iter::once(&measure["unit"]).chain(array(&measure["conditions"])?) {
                if let Some(term) = value.as_str().filter(|term| {
                    !term.is_empty() && !conditions.iter().any(|existing| existing == term)
                }) {
                    conditions.push(term.to_owned());
                }
            }
        }
        check(
            record["atom_id"] == atom
                && record["concept_ids"] == json!([concept])
                && identity["concept_id"] == concept
                && identity["canonical_name"] == name
                && raw["concept"] == name
                && raw["kind"] == record["kind"]
                && raw["content"] == record["content"]
                && json!(conditions) == record["qualifiers"]
                && raw["measurement"] == measure,
            "候选、限定或概念与响应不符",
        )?;
        let links = array(&record["evidence_links"])?;
        check(spans.len() == links.len(), "证据条数不符")?;
        let mut evidence = Vec::new();
        for (index, (start, end)) in spans.into_iter().enumerate() {
            let link = &links[index];
            let key = text(&link["evidence_id"])?;
            let (json,sha) = self.db.query_row("SELECT json,sha256 FROM evidence WHERE run_id=? AND request_id=? AND evidence_id=?",params![run,request,key], |row| Ok((row.get(0)?,row.get(1)?)))?;
            let proof = sealed(json, sha)?;
            let base = number(&unit["start_byte"])?;
            let quote = text(&unit["text"])?
                .get(start - base..end - base)
                .ok_or("原文边界无效")?;
            check(
                [
                    "unit_id",
                    "source_id",
                    "source_sha256",
                    "page_number",
                    "page_sha256",
                ]
                .iter()
                .all(|field| proof[*field] == unit[*field])
                    && proof["request_id"] == request
                    && proof["evidence_id"] == key
                    && proof["start_byte"] == start
                    && proof["end_byte"] == end
                    && proof["quote"] == quote
                    && proof["excerpt_sha256"] == hash(quote.as_bytes())
                    && link["relation"] == raw["evidence"][index]["relation"],
                "证据关系、原文跨度或指纹不符",
            )?;
            evidence.push(Evidence {
                id: key.into(),
                start,
                end,
                quote: quote.into(),
                relation: text(&link["relation"])?.into(),
            });
        }
        Ok(Candidate {
            run: run.into(),
            page: number(&unit["page_number"])?,
            page_sha: text(&unit["page_sha256"])?.into(),
            unit: id.into(),
            request: request.into(),
            ordinal,
            atom,
            concept,
            name,
            text: text(&record["content"])?.into(),
            kind: text(&record["kind"])?.into(),
            conditions,
            measure,
            evidence,
        })
    }

    fn import(
        &self,
        pin: &Pin,
        data: &mut Snapshot,
        witnesses: &mut passages::Pages,
    ) -> Result<()> {
        let run = self.run;
        let (source, raw, sha): (String,String,String) = self.db.query_row(
            "SELECT source_id,scope_json,scope_sha256 FROM sources JOIN runs USING(run_id) WHERE run_id=? AND stage='finished' AND ordinal=0", [run],
            |row| Ok((row.get(0)?,row.get(1)?,row.get(2)?)))?;
        let scope = sealed(raw, sha)?;
        let (book, length, pages): (String, i64, i64) = self.corpus.query_row(
            "SELECT content_sha256,byte_length,page_count FROM sources WHERE source_id=?",
            [&source],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
        )?;
        check(
            scope["source_id"] == source
                && book == BOOK
                && scope["source_sha256"] == book
                && scope["byte_length"] == length
                && scope["physical_pages"] == pages
                && scope["page_ranges"] == json!([{"start_page":34,"end_page":pin.last}]),
            "来源或物理范围不符",
        )?;
        let mut page_index = Vec::new();
        for page in 34..=pin.last {
            let (sha, raw): (String,String) = self.db.query_row("SELECT page_sha256,units_json FROM pages WHERE run_id=? AND source_id=? AND page_number=?",params![run,source,page as i64], |row| Ok((row.get(0)?,row.get(1)?)))?;
            let original = sealed(self.corpus.query_row("SELECT page_json FROM page_revisions WHERE source_id=? AND page_number=? AND page_sha256=?",params![source,page as i64,sha], |row| row.get(0))?,sha.clone())?;
            check(
                original["source_id"] == source && original["page_number"] == page,
                "原页身份不符",
            )?;
            let content = text(&original["text"])?;
            check(
                data.originals
                    .insert((run.to_owned(), page), content.into())
                    .is_none(),
                "来源页重复",
            )?;
            let units: Vec<Value> = serde_json::from_str(&raw)?;
            let mut offset = 0;
            for (ordinal, unit) in units.iter().enumerate() {
                let (id,raw,unit_sha,status):(String,String,String,String) = self.db.query_row(
                    "SELECT unit_id,unit_json,unit_sha256,status FROM units WHERE run_id=? AND source_id=? AND page_number=? AND ordinal=?", params![run,source,page as i64,ordinal as i64],
                    |row| Ok((row.get(0)?,row.get(1)?,row.get(2)?,row.get(3)?)))?;
                let start = number(&unit["start_byte"])?;
                let end = number(&unit["end_byte"])?;
                check(
                    sealed(raw, unit_sha.clone())? == *unit
                        && unit["unit_id"] == id
                        && unit["source_id"] == source
                        && unit["source_sha256"] == book
                        && unit["page_number"] == page
                        && unit["page_sha256"] == sha
                        && start == offset
                        && end > start
                        && content.get(start..end) == Some(text(&unit["text"])?),
                    "原页单元绑定或 UTF-8 字节不符",
                )?;
                offset = end;
                self.attempts(unit, &status, data)?;
                data.units.push(json!({"run":run,"id":id,"sha":unit_sha,"page":page,"start":start,"end":end,"status":status}));
            }
            check(offset == content.len(), "原页单元未闭合")?;
            if page <= PINS[1].last {
                witnesses.add(run, page, content)?;
            }
            page_index.push(json!({"page":page,"sha":sha,"text_sha":hash(content.as_bytes()),"warnings":original["issues"]}));
        }
        let candidates = data
            .candidates
            .iter()
            .filter(|item| item.run == run)
            .collect::<Vec<_>>();
        for (table, expected) in [
            ("pages", page_index.len()),
            (
                "units",
                data.units.iter().filter(|item| item["run"] == run).count(),
            ),
            (
                "attempts",
                data.attempts
                    .iter()
                    .filter(|item| item["run"] == run)
                    .count(),
            ),
            (
                "batches",
                data.attempts
                    .iter()
                    .filter(|item| item["run"] == run && item["state"] == "accepted")
                    .count(),
            ),
            ("atoms", candidates.len()),
            ("concepts", candidates.len()),
            ("atom_concepts", candidates.len()),
            (
                "evidence",
                candidates.iter().map(|item| item.evidence.len()).sum(),
            ),
        ] {
            let count: i64 = self.db.query_row(
                &format!("SELECT count(*) FROM {table} WHERE run_id=?"),
                [run],
                |row| row.get(0),
            )?;
            check(count == expected as i64, "历史分母对账不符")?;
        }
        data.sources.push(json!({"run":run,"compile":pin.compile,"corpus":pin.corpus,"scope":scope,"pages":page_index}));
        Ok(())
    }

    fn attempts(&self, unit: &Value, status: &str, data: &mut Snapshot) -> Result<()> {
        let run = self.run;
        let id = text(&unit["unit_id"])?;
        let mut statement = self.db.prepare("SELECT request_id,attempt_no,state,request_sha256,receipt_sha256,response_sha256 FROM attempts WHERE run_id=? AND unit_id=? ORDER BY attempt_no")?;
        let mut rows = statement.query(params![run, id])?;
        let mut accepted = 0;
        let mut attempts = 0;
        while let Some(row) = rows.next()? {
            attempts += 1;
            let request: String = row.get(0)?;
            let attempt: i64 = row.get(1)?;
            let state: String = row.get(2)?;
            let body_sha: String = row.get(3)?;
            let receipt_sha: Option<String> = row.get(4)?;
            let response_sha: Option<String> = row.get(5)?;
            check(
                uuid::Uuid::parse_str(&request)?.to_string() == request
                    && matches!(state.as_str(), "accepted" | "failed")
                    && accepted == 0,
                "历史尝试状态或请求身份不符",
            )?;
            let root = files::directory(&self.attempts.join(&request))?;
            let body = sealed(
                String::from_utf8(files::read(&root.join("request-body.json"), 256 << 10)?)?,
                body_sha.clone(),
            )?;
            let message = array(&body["messages"])?.last().ok_or("缺请求内容")?;
            let input: Value = serde_json::from_str(text(&message["content"])?)?;
            check(
                message["role"] == "user" && input["request_id"] == request,
                "请求身份不符",
            )?;
            let lines = array(&input["source_lines"])?;
            let mut bounds = vec![number(&unit["start_byte"])?];
            let mut joined = String::new();
            for (index, line) in lines.iter().enumerate() {
                check(
                    line[0] == index + 1 && !text(&line[1])?.is_empty(),
                    "索引行无效",
                )?;
                joined.push_str(text(&line[1])?);
                bounds.push(bounds[0] + joined.len());
            }
            check(unit["text"] == joined, "请求不是原单元")?;
            let mut reason = String::new();
            if state == "failed" {
                reason = self.db.query_row(
                    "SELECT code FROM issues WHERE run_id=? AND scope=? ORDER BY code LIMIT 1",
                    params![run, format!("unit:{id}")],
                    |row| row.get(0),
                )?;
            }
            let mut count = None;
            if let (Some(receipt_pin), Some(response_pin)) = (&receipt_sha, &response_sha) {
                let receipt = sealed(
                    String::from_utf8(files::read(&root.join("receipt.json"), 65536)?)?,
                    receipt_pin.clone(),
                )?;
                let bytes = files::read(&root.join("response.bin"), 1 << 20)?;
                check(
                    hash(&bytes) == *response_pin
                        && receipt["request_id"] == request
                        && receipt["request_sha256"] == body_sha
                        && receipt["response_sha256"] == *response_pin
                        && receipt["response_bytes"] == bytes.len(),
                    "原响应回执不符",
                )?;
                let response = serde_json::from_slice::<Value>(&bytes).unwrap_or(Value::Null);
                let choice = &response["choices"][0];
                let decoded = choice["message"]["content"]
                    .as_str()
                    .and_then(|raw| serde_json::from_str::<Value>(raw).ok());
                if state == "accepted" {
                    check(
                        receipt["status"] == 200
                            && receipt["complete"] == true
                            && receipt["failure_code"].is_null()
                            && choice["finish_reason"] == "stop"
                            && decoded.is_some(),
                        "入库响应不完整",
                    )?;
                    accepted += 1;
                }
                if let Some(decoded) = decoded {
                    check(decoded["request_id"] == request, "响应请求身份错配")?;
                    let atoms = array(&decoded["atoms"])?;
                    count = Some(atoms.len());
                    let mut stored = 0;
                    for (index, atom) in atoms.iter().enumerate() {
                        let ordinal = index + 1;
                        let spans = spans(atom, &bounds, &joined);
                        if state == "failed" || spans.is_err() {
                            let why = if state == "failed" {
                                reason.clone()
                            } else {
                                format!("COMPILE_EVIDENCE_SPAN: {}", spans.unwrap_err())
                            };
                            data.rejected.push(json!({"run":run,"unit":id,"page":unit["page_number"],"request":request,"ordinal":ordinal,"atom":atom,"reason":why}));
                            continue;
                        }
                        stored += 1;
                        let candidate =
                            self.candidate(unit, &request, stored, atom, spans?, ordinal)?;
                        data.candidates.push(candidate);
                    }
                }
            } else {
                check(
                    state == "failed"
                        && receipt_sha.is_none()
                        && response_sha.is_none()
                        && !root.join("receipt.json").try_exists()?
                        && !root.join("response.bin").try_exists()?,
                    "缺失回执状态不符",
                )?;
                reason.push_str(":missing_receipt");
            }
            data.attempts.push(json!({"run":run,"unit":id,"page":unit["page_number"],"request":request,"attempt":attempt,"state":state,"body":body_sha,"receipt":receipt_sha,"response":response_sha,"raw_count":count,"reason":reason}));
        }
        check(
            attempts > 0 && matches!((accepted, status), (1, "confirmed") | (0, "failed")),
            "单元处置不符",
        )
    }
}

fn spans(atom: &Value, bounds: &[usize], joined: &str) -> Result<Vec<(usize, usize)>> {
    let mut spans = Vec::new();
    for proof in array(&atom["evidence"])? {
        let first = number(&proof["first"])?;
        let last = number(&proof["last"])?;
        check(
            first > 0
                && last >= first
                && last < bounds.len()
                && last - first < 4
                && !(first == 1 && last > 1 && last + 1 == bounds.len()),
            "锚点越界或过长",
        )?;
        let start = bounds[first - 1];
        let end = bounds[last];
        check(
            end - start <= 384 && !joined[start - bounds[0]..end - bounds[0]].trim().is_empty(),
            "原文跨度过长或空白",
        )?;
        spans.push((start, end));
    }
    check(!spans.is_empty(), "缺少证据")?;
    Ok(spans)
}
