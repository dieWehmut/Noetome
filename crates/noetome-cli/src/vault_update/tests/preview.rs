//! 预览只读、分离、三份原文与失败时的边界。
use super::preplan::{NOTE, OTHER, annotate, json};
use super::*;
use serde_json::Value;

fn read_page(path: &Path) -> (String, Value) {
    let html = fs::read_to_string(path).unwrap();
    let start = r#"<script id="review-data" type="application/json">"#;
    let raw = html
        .split_once(start)
        .unwrap()
        .1
        .split_once("</script>")
        .unwrap()
        .0;
    assert!(!raw.contains(['<', '>', '&']));
    let data = serde_json::from_str(raw).unwrap();
    (html, data)
}

#[test]
fn preview_is_inert_exact_and_read_only() {
    let (base, root) = fresh("review-inert");
    let note = root.join(VAULT).join(NOTE);
    let generated = fs::read(&note).unwrap();
    let suffix = "\n<!-- </script><script>throw 'unsafe markup'</script> --> & \"\u{2028}甲乙\r\n__NONCE__ /*__STYLE__*/ __REVIEW_DATA__\n";
    let mut current = generated.clone();
    current.extend_from_slice(suffix.as_bytes());
    fs::write(&note, &current).unwrap();
    let other = root.join(VAULT).join(OTHER);
    fs::write(&other, "只读依赖的私有正文").unwrap();
    let input = fixture().join("candidates/edit-body");
    let candidate = fs::read(input.join(NOTE)).unwrap();
    let path = plans(&base).join("p.json");
    plan(&root, &input, &path).unwrap();
    let before = snapshot(&root);
    let html = base.join("对照.html");
    review(&root, &path, &html).unwrap();
    assert_eq!(snapshot(&root), before);
    let (page, data) = read_page(&html);
    assert!(!page.contains("只读依赖的私有正文"));
    assert!(!page.contains(&base.to_string_lossy().to_string()));
    assert!(!page.contains(&input.to_string_lossy().to_string()));
    assert!(page.contains("default-src 'none'"));
    assert!(!page.contains("unsafe-inline"));
    assert!(!page.contains("innerHTML"));
    assert_eq!(page.matches("<script").count(), 2);
    assert_eq!(page.matches("</script>").count(), 2);
    assert_eq!(data["policy"], "managed-vault-review-v1");
    assert_eq!(data["plan_sha256"], json(&path)["plan_id"]);
    assert_eq!(data["manual_count"], 1);
    assert_eq!(data["affected_count"], 2);
    assert_eq!(data["dependencies"], serde_json::json!([OTHER]));
    let item = &data["files"][0];
    assert_eq!(item["path"], NOTE);
    assert_eq!(item["manual"], true);
    assert_eq!(item["generation"], 0);
    for (key, bytes) in [
        ("generated", &generated),
        ("current", &current),
        ("candidate", &candidate),
    ] {
        assert_eq!(item[key]["text"].as_str().unwrap().as_bytes(), bytes);
        assert_eq!(item[key]["bytes"], bytes.len());
        assert_eq!(item[key]["sha256"], sha256(bytes));
    }
    assert_eq!(item["edits"].as_array().unwrap().len(), 1);
    assert!(!item["changes"].as_array().unwrap().is_empty());
}

#[test]
fn preview_rejects_existing_internal_forged_or_stale_outputs() {
    let (base, root) = fresh("review-boundaries");
    let input = base.join("source");
    copy_tree(&fixture().join("candidates/edit-body"), &input);
    let path = plans(&base).join("p.json");
    plan(&root, &input, &path).unwrap();
    let taken = base.join("taken.html");
    fs::write(&taken, "原件").unwrap();
    let before = snapshot(&base);
    for output in [
        taken,
        root.join("h.html"),
        root.join("vault/p.html"),
        input.join("h.html"),
        base.join("h.js"),
    ] {
        review(&root, &path, &output).expect_err("output not independent");
    }
    assert_eq!(snapshot(&base), before);
    let forged = base.join("forged");
    let mut view: PlanView = strict(&fs::read(&path).unwrap()).unwrap();
    view.summary.push('!');
    fs::write(&forged, canonical(&view).unwrap()).unwrap();
    let out = base.join("blocked.html");
    review(&root, &forged, &out).unwrap_err();
    let source = input.join(NOTE);
    let candidate = fs::read(&source).unwrap();
    fs::write(&source, "已修改").unwrap();
    review(&root, &path, &out).unwrap_err();
    fs::write(&source, candidate).unwrap();
    annotate(&root, OTHER);
    assert_eq!(
        review(&root, &path, &out).unwrap_err().code(),
        "approval-stale"
    );
    assert!(!out.exists());
}

#[test]
fn invalid_utf8_in_a_note_is_rejected_before_preview() {
    let (base, root) = fresh("review-utf8");
    fs::write(root.join(VAULT).join(NOTE), b"\xff\0\xfe").unwrap();
    let before = snapshot(&root);
    let path = plans(&base).join("p.json");
    let problem = plan(&root, &fixture().join("candidates/edit-body"), &path).unwrap_err();
    assert_eq!(problem.code(), "candidate-invalid");
    assert!(problem.to_string().contains("UTF-8"));
    assert_eq!(snapshot(&root), before);
    assert!(!path.exists());
}

#[test]
fn preview_distinguishes_missing_empty_and_non_text_bytes() {
    for (i, body) in [None, Some(&b""[..]), Some(&b"\0bin"[..])]
        .into_iter()
        .enumerate()
    {
        let (base, root) = fresh("review-bytes");
        let note = root.join(VAULT).join(NOTE);
        if let Some(bytes) = body {
            fs::write(note, bytes).unwrap();
        } else {
            fs::remove_file(note).unwrap();
        }
        let path = plans(&base).join("p.json");
        plan(&root, &fixture().join("candidates/edit-body"), &path).unwrap();
        let out = base.join("h.html");
        review(&root, &path, &out).unwrap();
        let (_, data) = read_page(&out);
        let item = &data["files"][0];
        assert_eq!(item["current"]["text"].is_null(), i != 1);
        assert_eq!(item["current"]["sha256"].is_null(), i == 0);
        assert_eq!(item["changes"].is_null(), i == 2);
    }
    let (base, root) = fresh("review-attachment");
    let path = plans(&base).join("p.json");
    plan(
        &root,
        &fixture().join("candidates/replace-attachment"),
        &path,
    )
    .unwrap();
    let out = base.join("h.html");
    review(&root, &path, &out).unwrap();
    let (_, data) = read_page(&out);
    let item = &data["files"][0];
    assert!(item["candidate"]["text"].is_null());
    assert_ne!(item["candidate"]["sha256"], item["current"]["sha256"]);
    assert!(item["edits"].is_null());
    assert!(item["changes"].is_null());
}

#[test]
fn preview_reads_the_last_publication_and_refuses_damage() {
    let (base, root) = fresh("review-previous");
    let approval = publish_full(&base, &root, "edit-body");
    let id = release_id(&publish(&root, &approval).unwrap());
    let rb = plans(&base).join("rb.json");
    rollback(&root, &rb).unwrap();
    let reverse = base.join("reverse.html");
    review(&root, &rb, &reverse).unwrap();
    let (_, data) = read_page(&reverse);
    assert_eq!(data["kind"], "rollback");
    assert_eq!(data["manual_count"], 0);
    assert_eq!(data["files"][0]["generation"], 1);
    let original = fs::read(root.join(VAULT).join(NOTE)).unwrap();
    annotate(&root, NOTE);
    let path = plans(&base).join("p.json");
    plan(&root, &fixture().join("candidates/rename-linked"), &path).unwrap();
    let page = base.join("versions.html");
    review(&root, &path, &page).unwrap();
    let (_, data) = read_page(&page);
    let file = data["files"]
        .as_array()
        .unwrap()
        .iter()
        .find(|x| x["path"] == NOTE)
        .unwrap();
    assert_eq!(
        file["generated"]["text"].as_str().unwrap().as_bytes(),
        original
    );
    assert_eq!(file["generation"], 1);
    fs::write(
        root.join("releases")
            .join(id)
            .join(RELEASE_CANDIDATE)
            .join(NOTE),
        "已损坏",
    )
    .unwrap();
    let before = snapshot(&root);
    let out = base.join("refused.html");
    review(&root, &path, &out).unwrap_err();
    let choice = decisions::choices(&json(&path));
    decisions::reviewed(&base, &root, &path, &choice).expect_err("原稿已损坏");
    assert!(!out.exists());
    assert_eq!(before, snapshot(&root));
}

#[test]
fn excess_line_count_reports_a_limit_without_truncating_or_writing() {
    let (base, root) = fresh("review-limit");
    annotate(&root, NOTE);
    let input = base.join("source");
    copy_tree(&fixture().join("candidates/edit-body"), &input);
    let mut bytes = fs::read(input.join(NOTE)).unwrap();
    bytes.extend_from_slice(&vec![b'\n'; 100_001]);
    fs::write(input.join(NOTE), bytes).unwrap();
    let path = plans(&base).join("p");
    plan(&root, &input, &path).unwrap();
    let before = snapshot(&root);
    let out = base.join("oversize.html");
    assert_eq!(
        review(&root, &path, &out).unwrap_err().code(),
        "manual-review-limit"
    );
    assert_eq!(snapshot(&root), before);
    assert!(!out.exists());
}

#[test]
fn preview_rejects_plan_inside_vault_and_keeps_outside_original_usable() {
    let (base, root, plan, _) = super::decisions::two();
    let inside = root.join(VAULT).join("copied-plan.json");
    fs::copy(&plan, &inside).unwrap();
    let before = snapshot(&root);
    let blocked = base.join("blocked.html");
    assert_eq!(
        review(&root, &inside, &blocked).unwrap_err().code(),
        "VAULT_ARGUMENT"
    );
    assert!(!blocked.exists());
    assert_eq!(snapshot(&root), before);

    let preview = base.join("preview.html");
    review(&root, &plan, &preview).unwrap();
    assert!(preview.exists());
    assert_eq!(read_page(&preview).1["manual_count"], 2);
    assert_eq!(snapshot(&root), before);
}
