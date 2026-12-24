//! Authored local Chat server, never a live service.
use super::*;
use crate::production_compile::export::study::chapter::{Action, execute};

fn chapter_fixture(url: String) -> (Fixture, String) {
    let mut fixture = Fixture::new(&[
        ("降雨使河流流量增加。", "text_ready"),
        ("流速下降时泥沙沉积。", "text_ready"),
        ("第三张图只有图例。", "text_ready"),
        ("", "blank"),
    ]);
    fixture.config.endpoint = url;
    fixture.config = fixture.config.with_metering();
    fixture.config.request_strategy_version = Some(INDEXED_REQUEST_STRATEGY);
    fixture.config.credential_env = "NOETOME_TEST_CHAPTER_WRITER".into();
    let mut budget = fixture.authority();
    let (store, run) = fixture.run();
    let units = fixture.prepare_all(&store, &run);
    for (n, u) in units.iter().enumerate() {
        let a = json!({"concept":(["河流流量","泥沙沉积","图例"][n]),"kind":"statement","content":u.text,
            "qualifiers":[],"evidence":[{"relation":"supports","first":1,"last":1}]});
        finish_indexed_atoms(&fixture, &store, &run, &mut budget, u, vec![a], true);
    }
    crate::production_compile::finish_run(&store, &run).unwrap();
    (fixture, run)
}

#[test]
fn chapter_profile_limits_fresh_output_and_replays_records() {
    let (f, run) = chapter_fixture("http://127.0.0.1:1/v1/chat/completions".into());
    let root = f._temp.path();
    let profile = root.join("profile.json");
    let scope = json!({"schema_version":1,"run_id":run,"ir_revision":3,"title":"河流与地形","mode":"offline","review_only":[[f.scope.source_id,3]]});
    fs::write(&profile, encoded(&scope).unwrap()).unwrap();
    let info = execute(&f.project, &run, &profile, Action::Preview).unwrap();
    assert_eq!(info["atoms"], 3);
    assert_eq!(info["review_only"], 1);
    let pin = info["pin"].as_str().unwrap().to_owned();
    let dest = root.join("vault");
    let publish = |verify| {
        execute(
            &f.project,
            &run,
            &profile,
            Action::Publish(pin.clone(), root.into(), dest.clone(), verify),
        )
    };
    let report = publish(false).unwrap();
    assert_eq!(report["audit"]["no_atoms"], 1);
    assert_eq!(report["audit"]["unassigned"], 0);
    assert_eq!(report["pending"], 1);
    assert_eq!(report["tokens"], 0);
    assert!(publish(false).is_err());
    publish(true).unwrap();
    let mut linked = scope.clone();
    linked["section_titles"] = json!({"降雨使河流流量增加":"河流受到自然条件影响","流速下降时泥沙沉积":"河流受到自然条件影响"});
    fs::write(&profile, encoded(&linked).unwrap()).unwrap();
    let joined = execute(&f.project, &run, &profile, Action::Preview).unwrap();
    let combined = root.join("combined");
    let merged = execute(
        &f.project,
        &run,
        &profile,
        Action::Publish(
            joined["pin"].as_str().unwrap().to_owned(),
            root.into(),
            combined.clone(),
            false,
        ),
    )
    .unwrap();
    assert_eq!(merged["topics"], 1);
    assert_eq!(merged["audit"]["adopted"], 2);
    let content = fs::read_to_string(combined.join("主题笔记.md")).unwrap();
    assert_eq!(content.matches("## 河流受到自然条件影响").count(), 1);
    assert!(content.contains("降雨") && content.contains("泥沙"));
    execute(
        &f.project,
        &run,
        &profile,
        Action::Publish(
            joined["pin"].as_str().unwrap().to_owned(),
            root.into(),
            combined,
            true,
        ),
    )
    .unwrap();
    let mut stale = scope.clone();
    stale["title"] = json!("新范围");
    fs::write(&profile, encoded(&stale).unwrap()).unwrap();
    assert!(publish(true).is_err());
    fs::write(&profile, encoded(&scope).unwrap()).unwrap();
    fs::write(dest.join("编排对账.md"), "fabricated").unwrap();
    assert!(publish(true).is_err());
    assert!(
        execute(
            &f.project,
            &run,
            &profile,
            Action::Write(pin, root.into(), 1)
        )
        .is_err()
    );
}

#[test]
fn chapter_metered_resume_cannot_send_twice() {
    use std::io::{Read, Write};
    if std::env::var("NOETOME_TEST_CHAPTER_WRITER").as_deref() != Ok("noetome-test-chapter-key") {
        let outcome = std::process::Command::new(std::env::current_exe().unwrap())
            .env("NOETOME_TEST_CHAPTER_WRITER", "noetome-test-chapter-key")
            .args([
                "--exact",
                concat!(module_path!(), "::chapter_metered_resume_cannot_send_twice")
                    .split_once("::")
                    .unwrap()
                    .1,
                "--nocapture",
            ])
            .output()
            .unwrap();
        assert!(
            outcome.status.success()
                && String::from_utf8_lossy(&outcome.stdout).contains("1 passed"),
            "{} {}",
            String::from_utf8_lossy(&outcome.stdout),
            String::from_utf8_lossy(&outcome.stderr)
        );
        return;
    }
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let (f, run) = chapter_fixture(format!(
        "http://{}/v1/chat/completions",
        listener.local_addr().unwrap()
    ));
    let root = f._temp.path();
    let work = root.join("private");
    fs::create_dir(&work).unwrap();
    let profile = root.join("profile.json");
    let cfg = json!({"schema_version":1,"run_id":run,"ir_revision":3,"title":"河流与地形","mode":"assisted","review_only":[[f.scope.source_id,3]]});
    fs::write(&profile, encoded(&cfg).unwrap()).unwrap();
    let info = execute(&f.project, &run, &profile, Action::Preview).unwrap();
    let pin = info["pin"].as_str().unwrap().to_owned();
    let send = || {
        execute(
            &f.project,
            &run,
            &profile,
            Action::Write(pin.clone(), work.clone(), 1),
        )
    };
    let mut budget = BudgetAuthority::open(&f.config.usage_ledger).unwrap();
    let before = budget.status().unwrap();
    fs::write(work.join("PAUSE"), "").unwrap();
    assert!(send().is_err());
    assert_eq!(budget.status().unwrap(), before);
    fs::remove_file(work.join("PAUSE")).unwrap();
    let server = std::thread::spawn(move || {
        let (mut socket, _) = listener.accept().unwrap();
        socket
            .set_read_timeout(Some(Duration::from_secs(5)))
            .unwrap();
        let mut bytes = Vec::new();
        let body = loop {
            let mut buf = [0; 4096];
            let n = socket.read(&mut buf).unwrap();
            assert_ne!(n, 0);
            bytes.extend_from_slice(&buf[..n]);
            if let Some(p) = bytes.windows(4).position(|w| w == b"\r\n\r\n") {
                let header = String::from_utf8_lossy(&bytes[..p]).to_ascii_lowercase();
                let n: usize = header
                    .lines()
                    .find_map(|l| {
                        l.strip_prefix("content-length: ")
                            .and_then(|s| s.parse().ok())
                    })
                    .unwrap();
                if bytes.len() >= p + 4 + n {
                    break String::from_utf8_lossy(&bytes[p + 4..]).into_owned();
                }
            }
        };
        assert!(!body.contains("第三张图"));
        assert!(body.contains("降雨使河流流量增加"));
        let content = json!({"sections":[{"title":"水流影响泥沙沉积","paragraphs":[[
            {"ids":[1],"text":"降雨使河流流量增加。"},{"ids":[2],"text":"流速下降时泥沙沉积。"}
        ]]}],"hold":[]});
        let reply=json!({"id":"fake","model":"noetome-test-store","object":"chat.completion","usage":{"prompt_tokens":10,"completion_tokens":9,"total_tokens":19},
        "choices":[{"index":0,"finish_reason":"stop","message":{"role":"assistant","content":content.to_string()}}]}).to_string();
        write!(socket,"HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",reply.len(),reply).unwrap();
    });
    assert_eq!(send().unwrap()["ready"], 1);
    server.join().unwrap();
    let after = budget.status().unwrap();
    assert_eq!(after.accounted_tokens, before.accounted_tokens + 19);
    assert_eq!(send().unwrap()["ready"], 1);
    let dest = root.join("result");
    let publish = |verify| {
        execute(
            &f.project,
            &run,
            &profile,
            Action::Publish(pin.clone(), work.clone(), dest.clone(), verify),
        )
    };
    assert_eq!(publish(false).unwrap()["audit"]["cross_page_paragraphs"], 1);
    publish(true).unwrap();
    // The server has exited. A new presentation pin must reuse the same
    // recorded batch and settlement, with no opportunity for another send.
    let mut revised = cfg.clone();
    revised["section_titles"] = json!({"水流影响泥沙沉积":"水流速度影响沉积"});
    fs::write(&profile, encoded(&revised).unwrap()).unwrap();
    let next = execute(&f.project, &run, &profile, Action::Preview).unwrap()["pin"]
        .as_str()
        .unwrap()
        .to_owned();
    assert_ne!(next, pin);
    for verify in [false, true] {
        let result = execute(
            &f.project,
            &run,
            &profile,
            Action::Publish(next.clone(), work.clone(), root.join("relabel"), verify),
        )
        .unwrap();
        assert_eq!(result["edited_titles"], 1);
    }
    assert_eq!(budget.status().unwrap(), after);
    fs::write(&profile, encoded(&cfg).unwrap()).unwrap();
    let batch = fs::read_dir(&work).unwrap().next().unwrap().unwrap().path();
    fs::write(batch.join("response.bin"), "{}").unwrap();
    assert!(send().is_err());
    assert!(publish(true).is_err());
    assert_eq!(budget.status().unwrap(), after);
}

// A second independently authored input. Neither its source nor page numbers
// are consulted by the chapter compiler. The fake extraction only echoes text.
#[test]
fn chapter_geography_holdout_uses_all_six_pages_without_subject_rules() {
    let raw = include_str!("../../../../fixtures/study-chapter-v1/geography.json");
    let inputs: Vec<String> = serde_json::from_str(raw).unwrap();
    assert_eq!(inputs.len(), 6);
    let pages = inputs
        .iter()
        .map(|s| s.replace('。', "。\n"))
        .collect::<Vec<_>>();
    let mut f = Fixture::new(
        &pages
            .iter()
            .map(|s| (s.as_str(), "text_ready"))
            .collect::<Vec<_>>(),
    );
    f.config.request_strategy_version = Some(INDEXED_REQUEST_STRATEGY);
    let mut budget = f.authority();
    let (store, run) = f.run();
    let units = f.prepare_all(&store, &run);
    let mut count = 0;
    for unit in &units {
        let page = corpus::page_revision(
            &f.project,
            &unit.source_id,
            unit.page_number,
            &unit.page_sha256,
        )
        .unwrap();
        let anchors = crate::production_compile::indexed_anchors::build(unit, &page).unwrap();
        let mut start = 0;
        let mut atoms = Vec::new();
        for line in unit.text.split_inclusive('\n') {
            let end = start + line.len();
            let first = anchors.iter().position(|a| a.start_byte == start).unwrap() + 1;
            let last = anchors.iter().position(|a| a.end_byte == end).unwrap() + 1;
            atoms.push(
                json!({"concept":format!("语句{}",count+1),"kind":"statement","content":line.trim(),
                "qualifiers":[],"evidence":[{"relation":"supports","first":first,"last":last}]}),
            );
            count += 1;
            start = end;
        }
        finish_indexed_atoms(&f, &store, &run, &mut budget, unit, atoms, true);
    }
    crate::production_compile::finish_run(&store, &run).unwrap();
    let root = f._temp.path();
    let profile = root.join("selection.json");
    let selection = json!({"schema_version":1,"run_id":run,"ir_revision":6,"title":"自然地理","mode":"offline","review_only":[]});
    fs::write(&profile, encoded(&selection).unwrap()).unwrap();
    let preview = execute(&f.project, &run, &profile, Action::Preview).unwrap();
    let pin = preview["pin"].as_str().unwrap();
    let dest = root.join("notes");
    let paid = budget.status().unwrap();
    let report = execute(
        &f.project,
        &run,
        &profile,
        Action::Publish(pin.into(), root.into(), dest.clone(), false),
    )
    .unwrap();
    println!("geography {report}");
    assert_eq!(report["atoms"], 18);
    assert_eq!(report["audit"]["unassigned"], 0);
    assert_eq!(report["merged"], 1);
    assert!(report["audit"]["cross_page_paragraphs"].as_u64().unwrap() > 0);
    assert!(report["topics"].as_u64().unwrap() >= 2);
    let body = fs::read_to_string(dest.join("主题笔记.md")).unwrap();
    assert_eq!(body.matches("河流的搬运能力与流速密切相关。").count(), 1);
    assert!(!body.contains("？") && !body.contains("物理页"));
    execute(
        &f.project,
        &run,
        &profile,
        Action::Publish(pin.into(), root.into(), dest, true),
    )
    .unwrap();
    assert_eq!(budget.status().unwrap(), paid);
}

#[test]
fn chapter_retained_sample_must_recompile_from_the_same_source_before_reuse() {
    let (f, run) = chapter_fixture("http://127.0.0.1:1/v1/chat/completions".into());
    let root = f._temp.path();
    let work = root.join("work");
    fs::create_dir(&work).unwrap();
    let selection = root.join("selection.json");
    let scope =
        json!({"schema_version":1,"run_id":run,"ir_revision":3,"pages":[[f.scope.source_id,1]]});
    fs::write(&selection, encoded(&scope).unwrap()).unwrap();
    let input =
        crate::production_compile::export::study::input(&f.project, &run, &selection).unwrap();
    let id = input["data"]["records"]
        .as_object()
        .unwrap()
        .keys()
        .next()
        .unwrap();
    let sentence = "降雨使河流流量增加。";
    let plan = json!({"schema_version":1,"selection":scope,"input_sha256":input["input_sha256"],"title":"河流","topics":[
        {"title":"降雨增加河流流量","paragraphs":[{"text":sentence,"claims":[{"atom_id":id,"phrase":sentence,"anchors":[["降雨","降雨"]],"conditions":[]}]}]}],"pending":[]});
    let path = work.join("retained-plan.json");
    let bytes = encoded(&plan).unwrap();
    fs::write(&path, &bytes).unwrap();
    let profile = root.join("profile.json");
    let cfg = json!({"schema_version":1,"run_id":run,"ir_revision":3,"title":"河流与地形","mode":"offline",
        "review_only":[[f.scope.source_id,3]],"retained_plan_sha256":sha256(bytes.as_bytes())});
    fs::write(&profile, encoded(&cfg).unwrap()).unwrap();
    let info = execute(&f.project, &run, &profile, Action::Preview).unwrap();
    let pin = info["pin"].as_str().unwrap().to_owned();
    let dest = root.join("retained");
    let publish = |verify| {
        execute(
            &f.project,
            &run,
            &profile,
            Action::Publish(pin.clone(), work.clone(), dest.clone(), verify),
        )
    };
    assert_eq!(publish(false).unwrap()["retained_inputs"], 1);
    publish(true).unwrap();
    let body = fs::read_to_string(dest.join("主题笔记.md")).unwrap();
    assert!(body.contains("## 降雨增加河流流量\n"));
    assert_eq!(body.matches(sentence).count(), 1);
    for name in [
        "主题笔记.md",
        "来源索引.md",
        "待核对.md",
        ".noetome-study.json",
    ] {
        assert!(
            !fs::read_to_string(dest.join(name))
                .unwrap()
                .contains("第三张图只有图例")
        );
    }
    fs::write(path, "{}").unwrap();
    assert!(publish(true).is_err());
}

#[test]
fn desktop_entry_is_version_bound_and_rejects_manual_edits_and_resealed_pdf() {
    use crate::production_compile::ChapterReader;
    let (fixture, run) = chapter_fixture("http://127.0.0.1:1/v1/chat/completions".into());
    let root = fixture._temp.path();
    let work = root.join("work");
    fs::create_dir(&work).unwrap();
    let config = root.join("profile.json");
    let profile = json!({"schema_version":1,"run_id":run,"ir_revision":3,"title":"地理","mode":"offline","review_only":[[fixture.scope.source_id,3]]});
    fs::write(&config, encoded(&profile).unwrap()).unwrap();
    let call = |action| execute(&fixture.project, &run, &config, action);
    let pin = call(Action::Preview).unwrap()["pin"]
        .as_str()
        .unwrap()
        .to_owned();
    let output = root.join("new");
    let entry = root.join("read.json");
    let paid = BudgetAuthority::open(&fixture.config.usage_ledger)
        .unwrap()
        .status()
        .unwrap();
    call(Action::Publish(
        pin.clone(),
        work.clone(),
        output.clone(),
        false,
    ))
    .unwrap();
    let make = || {
        call(Action::Entry(
            pin.clone(),
            work.clone(),
            output.clone(),
            entry.clone(),
            false,
        ))
    };
    make().unwrap();
    assert!(make().is_err());
    let session = ChapterReader::open(&entry).unwrap();
    let book = session.view().unwrap();
    assert!(session.issue_sources(0).is_err()); // body-only
    assert!(session.issue_sources(2).is_err()); // excluded page
    assert!(session.issue_passage(999, 0).is_err());
    assert_eq!(book["pin"], pin);
    assert_eq!(book["can_attach"], true);
    assert_eq!(book["paragraphs"].as_array().unwrap().len(), 2);
    assert_eq!(book["issues"].as_array().unwrap().len(), 2);
    assert!(!book.to_string().contains("第三张图只有图例"));
    let ev = session.sources(0).unwrap();
    assert_eq!(ev[0]["role"], "supports");
    assert_eq!(
        session.passage(0, 0).unwrap()["evidence"],
        ev[0]["evidence"]
    );
    assert!(session.passage(1, 999).is_err() && session.sources(999).is_err());
    let other = root.join("copy");
    session.export(&other, false).unwrap();
    call(Action::Publish(
        pin.clone(),
        work.clone(),
        other.clone(),
        true,
    ))
    .unwrap();
    assert!(!other.join("课件原文.pdf").exists());
    assert!(session.export(&other, false).is_err());
    let with = root.join("with");
    session.export(&with, true).unwrap();
    call(Action::WithOriginal(
        pin.clone(),
        work.clone(),
        with.clone(),
        true,
    ))
    .unwrap();
    assert_eq!(
        fs::read(with.join("主题笔记.md")).unwrap(),
        fs::read(output.join("主题笔记.md")).unwrap()
    );
    let sources = fs::read_to_string(with.join("来源索引.md")).unwrap();
    assert_eq!(sources.matches(".pdf#page=").count(), 4);
    assert!(sources.contains("page=4|第 4 页"));
    let attached = root.join("attached.json");
    call(Action::Entry(
        pin.clone(),
        work.clone(),
        with.clone(),
        attached.clone(),
        true,
    ))
    .unwrap();
    let reopened = ChapterReader::open(&attached).unwrap();
    let detached = root.join("detached");
    reopened.export(&detached, false).unwrap();
    call(Action::Publish(
        pin.clone(),
        work.clone(),
        detached.clone(),
        true,
    ))
    .unwrap();
    assert!(!detached.join("课件原文.pdf").exists());
    fs::write(with.join("课件原文.pdf"), "changed").unwrap();
    assert!(reopened.passage(0, 0).is_err());
    assert!(call(Action::WithOriginal(pin.clone(), work.clone(), with, true)).is_err());
    fs::write(&config, "{}").unwrap();
    assert!(session.passage(0, 0).is_err());
    fs::write(&config, encoded(&profile).unwrap()).unwrap();
    let notes = output.join("主题笔记.md");
    let original = fs::read(&notes).unwrap();
    fs::write(&notes, "有个人批注").unwrap();
    assert!(session.sources(0).is_err());
    assert!(session.recheck().is_err());
    assert!(session.export(&root.join("outside"), false).is_err());
    assert_eq!(fs::read_to_string(&notes).unwrap(), "有个人批注");
    fs::write(&notes, original).unwrap();
    session.recheck().unwrap();
    let mut changed: Value = serde_json::from_slice(&fs::read(&entry).unwrap()).unwrap();
    changed["revision"] = json!(1);
    fs::write(&entry, encoded(&changed).unwrap()).unwrap();
    assert!(session.passage(0, 0).is_err());
    assert!(ChapterReader::open(&entry).is_err());
    assert_eq!(
        paid,
        BudgetAuthority::open(&fixture.config.usage_ledger)
            .unwrap()
            .status()
            .unwrap()
    );
}

#[test]
fn desktop_chapter_partial_range_and_stale_revision_never_attach_original() {
    use crate::production_compile::ChapterReader;
    let mut f = Fixture::new(&[
        ("未选页不应出现。", "text_ready"),
        ("降雨使河流流量增加。", "text_ready"),
    ]);
    f.config.request_strategy_version = Some(INDEXED_REQUEST_STRATEGY);
    f.scope.scope_schema_version = Some(1);
    f.scope.page_ranges = Some(vec![crate::production_compile::PageRange {
        start_page: 2,
        end_page: 2,
    }]);
    let mut budget = f.authority();
    let (store, run) = f.run();
    let u = f.unit(2);
    store
        .save_page(
            &run,
            &f.scope,
            2,
            &f.pages[1].2,
            "text_ready",
            vec![u.clone()],
            vec![],
        )
        .unwrap();
    let atom = json!({"concept":"流量","kind":"statement","content":u.text,"qualifiers":[],"evidence":[{"relation":"supports","first":1,"last":1}]});
    finish_indexed_atoms(&f, &store, &run, &mut budget, &u, vec![atom], true);
    crate::production_compile::finish_run(&store, &run).unwrap();
    assert!(ChapterReader::offline(&f.project, &run, 0).is_err());
    let session = ChapterReader::offline(&f.project, &run, 1).unwrap();
    assert_eq!(session.view().unwrap()["can_attach"], false);
    assert_eq!(session.passage(0, 0).unwrap()["evidence"]["page_number"], 2);
    let dest = f._temp.path().join("partial");
    assert!(session.export(&dest, true).is_err());
    assert!(!dest.exists());
    session.export(&dest, false).unwrap();
    assert!(!dest.join("课件原文.pdf").exists());
    assert!(
        !fs::read_to_string(dest.join("主题笔记.md"))
            .unwrap()
            .contains("未选页")
    );
}
