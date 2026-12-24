//! Authored, sealed local inputs only. No service or real PDF is involved.
use super::*;
use crate::production_compile::command;
use crate::production_compile::export::study;

#[test]
fn study_replays_selected_pages_and_refuses_changed_files_or_inputs() {
    let mut f = Fixture::new(&[
        ("Adjacent sentence.\nOutside sample.\n", "text_ready"),
        ("First sentence.\nSecond sentence.\n", "text_ready"),
        ("Next sentence.\nThird sentence.\n", "text_ready"),
        ("", "blank"),
    ]);
    f.use_local_openai();
    f.config.request_strategy_version = Some(INDEXED_REQUEST_STRATEGY);
    let mut budget = f.authority();
    let (store, run) = f.run();
    let units = f.prepare_all(&store, &run);
    assert_eq!(units.len(), 3);
    for (unit, content) in
        units
            .iter()
            .zip(["Adjacent sentence.", "First sentence.", "Next sentence."])
    {
        let mut atoms = vec![
            json!({"concept":"Rule","kind":"statement","content":content,
            "qualifiers":[],"evidence":[{"relation":"supports","first":1,"last":1}]}),
        ];
        if unit.page_number == 2 {
            atoms.push(
                json!({"concept":"Example","kind":"statement","content":"Second sentence.",
                "qualifiers":[],"evidence":[{"relation":"supports","first":2,"last":2}]}),
            );
        }
        finish_indexed_atoms(&f, &store, &run, &mut budget, unit, atoms, true);
    }
    crate::production_compile::finish_run(&store, &run).unwrap();
    let summary = store.summary(&run).unwrap();
    let paid = budget.status().unwrap();
    let root = f._temp.path();
    let scope = root.join("scope.json");
    let plan = root.join("plan.json");
    let dest = root.join("sample");
    let source = &f.scope.source_id;
    let mut selection = json!({"schema_version":1,"run_id":run,"ir_revision":summary.ir_revision,
        "pages":[[source,2],[source,3],[source,4]]});
    let save = |path: &Path, v: &Value| {
        let raw = serde_json::to_vec(v).unwrap();
        fs::write(path, &raw).unwrap();
        sha256(&raw)
    };
    save(&scope, &selection);
    let input = study::input(&f.project, &run, &scope).unwrap();
    assert_eq!(input["data"]["no_atoms"], json!([[source, 4]]));
    let records = input["data"]["records"].as_object().unwrap();
    assert_eq!(records.len(), 3);
    let claim = |phrase: &str| {
        let id = records
            .iter()
            .find(|(_, row)| row["atom"]["content"] == phrase)
            .unwrap()
            .0;
        json!({"atom_id":id,"phrase":phrase,"anchors":[[phrase,phrase]],"conditions":[]})
    };
    let mut definition = json!({"schema_version":1,"selection":selection,"input_sha256":input["input_sha256"],
        "title":"示范","topics":[
            {"title":"跨页规则","paragraphs":[{"text":"First sentence.Next sentence.",
                "claims":[claim("First sentence."),claim("Next sentence.")]}]},
            {"title":"同页另一主题","paragraphs":[{"text":"Second sentence.","claims":[claim("Second sentence.")]}]}
        ],"pending":[]});
    let pin = save(&plan, &definition);
    let call = |verb: &str, path: &Path, digest: &str| {
        let args = vec![
            verb.into(),
            f.project.clone().into_os_string(),
            run.clone().into(),
            plan.clone().into_os_string(),
            digest.into(),
            path.as_os_str().to_owned(),
        ];
        command::execute(command::parse(&args).unwrap())
    };
    call("export-study", &dest, &pin).unwrap();
    call("verify-study", &dest, &pin).unwrap();
    assert!(call("export-study", &dest, &pin).is_err());
    assert!(call("export-study", &f.project.join("invalid"), &pin).is_err());
    let body = fs::read_to_string(dest.join("主题笔记.md")).unwrap();
    assert!(!body.contains("Adjacent") && !body.contains("物理页"));
    assert!(!dest.join("课件原文.pdf").exists());
    let index: Value =
        serde_json::from_slice(&fs::read(dest.join(".noetome-study.json")).unwrap()).unwrap();
    for span in index["coverage"].as_object().unwrap().values() {
        let s = span["start_byte"].as_u64().unwrap() as usize;
        let e = span["end_byte"].as_u64().unwrap() as usize;
        assert_eq!(span["claim"]["phrase"], body[s..e]);
    }
    for name in [
        "主题笔记.md",
        "来源索引.md",
        "待核对.md",
        "章节导读.md",
        ".noetome-study.json",
    ] {
        let path = dest.join(name);
        let original = fs::read(&path).unwrap();
        let mut edit = original.clone();
        edit[0] = b'!';
        fs::write(&path, &edit).unwrap();
        assert!(call("verify-study", &dest, &pin).is_err());
        assert_eq!(fs::read(&path).unwrap(), edit);
        fs::write(&path, original).unwrap();
    }
    let again = root.join("again");
    call("export-study", &again, &pin).unwrap();
    assert_eq!(
        fs::read(again.join(".noetome-study.json")).unwrap(),
        fs::read(dest.join(".noetome-study.json")).unwrap()
    );
    let extra = dest.join("extra.pdf");
    fs::write(&extra, "unexpected").unwrap();
    assert!(call("verify-study", &dest, &pin).is_err());
    let bad = root.join("bad");
    definition["topics"][0]["paragraphs"][0]["claims"][0]["atom_id"] =
        claim("Second sentence.")["atom_id"].clone();
    let changed = save(&plan, &definition);
    for digest in [&pin, &changed] {
        assert!(call("export-study", &bad, digest).is_err());
    }
    assert!(!bad.exists());
    selection["ir_revision"] = json!(0);
    save(&scope, &selection);
    assert!(study::input(&f.project, &run, &scope).is_err());
    assert_eq!(paid, budget.status().unwrap());
    assert_eq!(summary.attempts, store.summary(&run).unwrap().attempts);
}
