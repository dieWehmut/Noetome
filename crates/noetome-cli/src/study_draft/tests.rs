use super::*;
use import::{Candidate, Evidence};

mod publication;
mod reading;

struct Fixture {
    root: PathBuf,
    work: PathBuf,
    output: PathBuf,
}

impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.root);
    }
}

const FAKE: &[(&str, &str, &str)] = &[
    (
        "生物化学",
        "生物化学研究生命过程的化学基础。",
        "Biochemistry studies the chemistry of life processes.",
    ),
    (
        "生物化学定义",
        "生物化学研究生命过程的化学基础。",
        "Biochemistry is the chemistry of living processes.",
    ),
    (
        "疏水效应",
        "疏水效应使非极性基团聚集。",
        "Nonpolar groups cluster in water through the hydrophobic effect.",
    ),
    (
        "疏水效应",
        "疏水效应使部分水分子释放。",
        "Clustering frees water molecules from hydrophobic surfaces.",
    ),
    (
        "氢离子",
        "氢离子 H⁺ 的浓度是 1 mM。",
        "The concentration of H+ is 1 mM.",
    ),
    (
        "无关断言",
        "太阳辐射使岩石熔化。",
        "Nonpolar groups cluster in water. <script>",
    ),
    (
        "蛋白质",
        "蛋白质可以由氨基酸构成。",
        "Proteins can be made of amino acids. [[unexpected]]",
    ),
    (
        "氨基酸",
        "氨基酸是蛋白质的组成单元。",
        "Amino acids are building blocks of proteins.",
    ),
];

fn fake_input() -> Snapshot {
    let mut input = Snapshot::default();
    for (index, &(name, text, quote)) in FAKE.iter().enumerate() {
        let atom = format!("fake-{index}");
        input.candidates.push(Candidate {
            run: if index == 1 {
                "fake-overlap"
            } else {
                "fake-main"
            }
            .into(),
            page: 34,
            page_sha: hash(b"fake"),
            unit: atom.clone(),
            request: atom.clone(),
            ordinal: 1,
            atom: atom.clone(),
            concept: atom.clone(),
            name: name.into(),
            text: text.into(),
            kind: "statement".into(),
            conditions: if index == 2 {
                vec!["在水中".into()]
            } else {
                vec![]
            },
            measure: Value::Null,
            evidence: vec![Evidence {
                id: atom,
                start: 10,
                end: 10 + quote.len(),
                quote: quote.into(),
                relation: "supports".into(),
            }],
        });
    }
    input
}

impl Fixture {
    fn new() -> Self {
        let root =
            std::env::temp_dir().join(format!("noetome-fake-draft-{}", uuid::Uuid::new_v4()));
        fs::create_dir(&root).unwrap();
        let work = root.join("work");
        store::create(&work, &[], fake_input()).unwrap();
        Self {
            work,
            output: root.join("output"),
            root,
        }
    }
    fn request(&self) -> Request {
        next(&self.work).unwrap().unwrap()
    }
    fn response(&self, mut reply: Value) -> Value {
        let request = self.request();
        reply["ticket"] = json!(request.ticket);
        json!({"job":request.job,"digest":request.digest,"reply":reply})
    }
    fn send(&self, envelope: Value) -> Result<Value> {
        apply(&self.work, &serde_json::to_vec(&envelope)?)
    }
    fn review(&self) -> Value {
        let mut items = Vec::new();
        let objects = [
            "生命过程",
            "生命过程",
            "非极性基团",
            "水分子",
            "浓度",
            "岩石",
            "氨基酸",
            "蛋白质",
        ];
        for (index, &(name, text, quote)) in FAKE.iter().enumerate() {
            let subject = if index == 1 { "生物化学" } else { name };
            let detail = format!("{text}这是离线模拟详解，专用于核查结构和引用。");
            let row = if index == 5 {
                json!([
                    "unrelated",
                    "",
                    "",
                    "",
                    "",
                    [1],
                    quote,
                    "定位合法但原文与太阳辐射无关"
                ])
            } else {
                json!([
                    "ok",
                    subject,
                    "涉及",
                    objects[index],
                    detail,
                    [1],
                    quote,
                    ""
                ])
            };
            items.push(json!([index + 1, [row]]));
        }
        self.response(json!({"items":items}))
    }
    fn coordinate(&self) -> Value {
        self.response(json!({"groups":[[1,[[2,"duplicate","两条定义均指生命过程的化学基础"]]],[3,[[4,"complement","聚集和水分子释放是同一过程不同方面"]]]]}))
    }
    fn plan(&self) -> Value {
        self.response(json!({"topics":[[1,[1,8],[]],[3,[3,7],[1]]]}))
    }
    fn ready(&self) {
        let report = self.send(self.review()).unwrap();
        assert_eq!(report["isolated"], 2);
        let report = self.send(self.coordinate()).unwrap();
        assert_eq!(report["concepts"], 4);
        self.send(self.plan()).unwrap();
        assert!(next(&self.work).unwrap().is_none());
    }
}

#[test]
fn cli_registers_offline_draft() {
    let command = crate::parse(&["draft".into(), "--help".into()]).unwrap();
    let crate::CliCommand::Draft(args) = command else {
        panic!("missing command")
    };
    assert!(execute(&args).unwrap().contains("draft init"));
}

#[test]
fn fake_end_to_end_reopens_merges_distinct_origins_and_keeps_complements() {
    let fixture = Fixture::new();
    assert!(export(&fixture.work, &fixture.output).is_err());
    let request = fixture.request();
    assert_eq!(request.stage, "review");
    assert_eq!(request.digest, fixture.request().digest);
    assert_eq!(request.timeout_seconds, 60);
    assert!(request.body["max_tokens"].as_u64().unwrap() <= 8192);
    fixture.ready();
    let result = export(&fixture.work, &fixture.output).unwrap();
    assert_eq!(result["concepts"], 4);
    assert_eq!(result["evidence"], 8);
    assert_eq!(result, verify(&fixture.work, &fixture.output).unwrap());
    assert!(export(&fixture.work, &fixture.output).is_err());
    let state = store::open(&fixture.work).unwrap();
    assert_ne!(state.stable_id(3), state.stable_id(4));
    let contents = [1, 3]
        .map(|head| {
            fs::read_to_string(
                fixture
                    .output
                    .join(format!("{}.md", vault::topic(&state, head))),
            )
            .unwrap()
        })
        .join("\n");
    assert_eq!(contents.matches("生物化学研究生命过程").count(), 1);
    assert!(contents.contains("生物化学定义") && contents.contains("重复来源"));
    assert!(
        contents.contains("非极性基团聚集")
            && contents.contains("水分子释放")
            && contents.contains("在水中")
    );
    assert!(!contents.contains("氢离子") && !contents.contains("太阳辐射"));
    let sources = fs::read_to_string(fixture.output.join("来源索引.md")).unwrap();
    assert!(!sources.contains("[[unexpected]]") && !sources.contains("<script>"));
    let risk = fs::read_to_string(fixture.output.join("风险清单.md")).unwrap();
    assert!(risk.contains("氢离子") && risk.contains("太阳辐射"));
}

#[test]
fn fake_rejects_empty_forged_replayed_and_cross_job_answers_atomically() {
    let fixture = Fixture::new();
    let valid = fixture.review();
    let before = status(&fixture.work).unwrap();
    for (path, value) in [
        ("/job", json!("other")),
        ("/digest", json!("other")),
        ("/reply/ticket", json!("other")),
        ("/reply/items", json!([])),
        ("/reply/items/0/0", json!(2)),
        ("/reply/items/0/0", json!(999)),
        ("/reply/items/0/1", json!([])),
        ("/reply/items/0/1/0/5", json!([1, 1])),
        ("/reply/items/0/1/0/5", json!([9])),
        ("/reply/items/0/1/0/6", json!("unrelated forged excerpt")),
        ("/reply/items/0/1/0/4", json!("")),
    ] {
        let mut bad = valid.clone();
        *bad.pointer_mut(path).unwrap() = value;
        assert!(fixture.send(bad).is_err(), "{path}");
    }
    let duplicate = valid
        .to_string()
        .replacen("\"ticket\":", "\"ticket\":\"bad\",\"ticket\":", 1);
    assert!(apply(&fixture.work, duplicate.as_bytes()).is_err());
    assert!(apply(&fixture.work, &vec![0; MAX_REPLY + 1]).is_err());
    assert_eq!(before, status(&fixture.work).unwrap());
    fixture.send(valid.clone()).unwrap();
    assert!(fixture.send(valid).is_err());
}

#[test]
fn fake_review_blocks_charge_number_formula_and_unsupported_rewrite() {
    let fixture = Fixture::new();
    let mut reply = fixture.review();
    let rows = &mut reply["reply"]["items"];
    rows[0][1][0][4] = json!("生物化学研究生命过程，模拟错误输出电荷 H⁺ 的情况并保留限定。");
    rows[1][1][0][4] = json!("生物化学研究生命过程，模拟错误公式 A=B 的情况并保留限定。");
    rows[2][1][0][4] = json!("疏水效应使非极性基团聚集，浓度为五十倍并达到三十度。");
    rows[3][1][0][4] = json!("太阳辐射使岩石熔化，岩石在高温下可能变成熔融状态。");
    rows[4][1][0][4] = json!("氢离子具有浓度属性，这是删除原有限定和量值后的错误主张。");
    fixture.send(reply).unwrap();
    let state = store::open(&fixture.work).unwrap();
    assert_eq!(
        state.risks.keys().copied().collect::<Vec<_>>(),
        vec![1, 2, 3, 4, 5, 6]
    );
}

#[test]
fn fake_wrong_groups_or_missing_and_cyclic_plans_cannot_publish() {
    let fixture = Fixture::new();
    fixture.send(fixture.review()).unwrap();
    for groups in [
        json!([[1, [[5, "complement", "不能引入风险记录"]]]]),
        json!([[1, [[2, "duplicate", ""]]]]),
        json!([
            [1, [[2, "duplicate", "相同生命过程"]]],
            [2, [[3, "history", "重复归入组内"]]]
        ]),
        json!([[3, [[4, "duplicate", "限定不同不应合并"]]]]),
    ] {
        assert!(
            fixture
                .send(fixture.response(json!({"groups":groups})))
                .is_err()
        );
    }
    fixture.send(fixture.coordinate()).unwrap();
    for topics in [
        json!([]),
        json!([[1, [1, 3], []]]),
        json!([[1, [1, 3], []], [3, [3, 7, 8], [1]]]),
        json!([[1, [1, 8], [3]], [3, [3, 7], [1]]]),
    ] {
        assert!(
            fixture
                .send(fixture.response(json!({"topics":topics})))
                .is_err()
        );
    }
    assert!(export(&fixture.work, &fixture.output).is_err());
}

#[test]
fn fake_export_rejects_changed_evidence_wrong_link_or_manifest() {
    let fixture = Fixture::new();
    fixture.ready();
    export(&fixture.work, &fixture.output).unwrap();
    let state = store::open(&fixture.work).unwrap();
    let file = format!("{}.md", vault::topic(&state, 1));
    for name in [&file, "对账.json", "来源索引.md", "风险清单.md"] {
        let path = fixture.output.join(name);
        let original = fs::read_to_string(&path).unwrap();
        let changed = if name == file {
            original.replacen("来源索引#^", "风险清单#^", 1)
        } else {
            original.replacen('氢', "假", 1)
        };
        assert_ne!(original, changed);
        fs::write(&path, changed).unwrap();
        assert!(verify(&fixture.work, &fixture.output).is_err());
        fs::write(path, original).unwrap();
    }
    fs::write(fixture.output.join("extra.md"), "extra").unwrap();
    assert!(verify(&fixture.work, &fixture.output).is_err());
}

#[test]
fn fake_projection_rejects_input_and_event_tampering() {
    let fixture = Fixture::new();
    fixture.send(fixture.review()).unwrap();
    let db = Connection::open(fixture.work.join("draft.sqlite")).unwrap();
    db.execute("UPDATE events SET head='forged'", []).unwrap();
    assert!(status(&fixture.work).is_err());
    db.execute("UPDATE events SET head=(SELECT head FROM projection)", [])
        .unwrap();
    assert!(status(&fixture.work).is_ok());
    db.execute("UPDATE projection SET input=zeroblob(8)", [])
        .unwrap();
    assert!(next(&fixture.work).is_err());
}

#[test]
fn fake_correction_split_and_undo_retain_ids_and_invalidate_old_plan() {
    let fixture = Fixture::new();
    fixture.ready();
    export(&fixture.work, &fixture.output).unwrap();
    let before = identities(&fixture.work).unwrap();
    let replacement = json!({"job":before["job"],"digest":before["head"],"reply":{"ticket":"manual","groups":[[1,[[2,"duplicate","均定义生命过程的化学基础"]]]]}});
    let bytes = serde_json::to_vec(&replacement).unwrap();
    let report = correct(&fixture.work, &bytes).unwrap();
    assert_eq!(report["stage"], "plan");
    assert_eq!(report["concepts"], 5);
    assert!(correct(&fixture.work, &bytes).is_err());
    assert!(verify(&fixture.work, &fixture.output).is_err());
    assert!(undo(&fixture.work, before["head"].as_str().unwrap()).is_err());
    undo(&fixture.work, report["head"].as_str().unwrap()).unwrap();
    let after = identities(&fixture.work).unwrap();
    assert_eq!(before["items"], after["items"]);
    assert_eq!(before["current"], after["current"]);
    assert_ne!(before["head"], after["head"]);
    fixture.send(fixture.plan()).unwrap();
    assert!(verify(&fixture.work, &fixture.output).is_err());
}

#[test]
fn fake_conflict_holds_both_and_split_claims_have_distinct_ids() {
    let fixture = Fixture::new();
    let mut response = fixture.review();
    let mut split = response["reply"]["items"][6][1][0].clone();
    split[4] = json!("蛋白质可以由氨基酸构成，本条仅用于多主张拆分标识检查。");
    response["reply"]["items"][6][1]
        .as_array_mut()
        .unwrap()
        .push(split);
    fixture.send(response).unwrap();
    fixture
        .send(
            fixture.response(json!({"groups":[[3,[[4,"conflict","模拟同一对象相互矛盾的表述"]]]]})),
        )
        .unwrap();
    let state = store::open(&fixture.work).unwrap();
    assert_eq!(state.holds, BTreeSet::from([3, 4]));
    assert!(state.roots.contains_key(&15));
    assert_ne!(state.stable_id(7), state.stable_id(15));
    assert!(!state.roots.contains_key(&3));
}

#[test]
fn fake_all_rejected_has_no_publishable_content() {
    let fixture = Fixture::new();
    let mut response = fixture.review();
    for row in response["reply"]["items"].as_array_mut().unwrap() {
        row[1] = json!([["weak", "", "", "", "", [], "", "没有充分证据"]]);
    }
    fixture.send(response).unwrap();
    assert!(next(&fixture.work).is_err());
    assert!(export(&fixture.work, &fixture.output).is_err());
    assert!(!fixture.output.exists());
}

#[test]
fn fake_batches_are_bounded_by_page_size_and_count() {
    let mut snapshot = fake_input();
    let item = snapshot.candidates[0].clone();
    snapshot.candidates = vec![item.clone(); 22];
    assert_eq!(review::batches(&snapshot).unwrap().len(), 2);
    snapshot.candidates.truncate(2);
    snapshot.candidates[1].page += 3;
    assert_eq!(review::batches(&snapshot).unwrap().len(), 2);
    snapshot.candidates[1].page = item.page;
    for candidate in &mut snapshot.candidates {
        candidate.text = "句".repeat(2000);
    }
    assert_eq!(review::batches(&snapshot).unwrap().len(), 2);
    snapshot.candidates[0].text = "句".repeat(5000);
    assert!(review::batches(&snapshot).is_err());
}

#[test]
fn fake_same_process_reply_preserves_raw_keys_and_is_bound_to_exact_batch() {
    let fixture = Fixture::new();
    let request = fixture.request();
    let review = fixture.review()["reply"].to_string();
    let duplicate = review.replacen("\"items\":", "\"items\":[],\"items\":", 1);
    assert!(apply(&fixture.work, &request.envelope(&duplicate).unwrap()).is_err());
    assert!(request.envelope("unfinished").is_err());
    let bytes = request.envelope(&review).unwrap();
    apply(&fixture.work, &bytes).unwrap();
    assert!(apply(&fixture.work, &bytes).is_err());
    assert_eq!(fixture.request().stage, "coordinate");
}

#[cfg(unix)]
#[test]
fn fake_rejects_symlinks_protected_dirs_and_unpinned_libraries() {
    let fixture = Fixture::new();
    fixture.ready();
    let alias = fixture.root.join("alias");
    std::os::unix::fs::symlink(&fixture.root, &alias).unwrap();
    assert!(export(&fixture.work, &alias.join("vault")).is_err());
    assert!(export(&fixture.work, &fixture.work.join("nested")).is_err());
    let database = fixture.work.join("draft.sqlite");
    assert!(files::immutable(&database, "wrong").is_err());
    let bytes = fs::read(&database).unwrap();
    let db = files::immutable(&database, &hash(&bytes)).unwrap();
    assert!(db.execute("DELETE FROM projection", []).is_err());
    assert_eq!(fs::read(database).unwrap(), bytes);
    assert!(!fixture.work.join("draft.sqlite-wal").exists());
    assert!(!fixture.work.join("draft.sqlite-shm").exists());
}

pub(super) fn ready_state_for_vault_tests() -> State {
    let fixture = Fixture::new();
    fixture.ready();
    store::open(&fixture.work).unwrap()
}
