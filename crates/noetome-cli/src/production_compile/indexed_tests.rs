//! Authored in-memory and frozen real-page v6 fixtures; no model, network,
//! budget, PDF or scientific proof.
use super::*;
use crate::domain::{AtomKind, EvidenceRelation, ValueStatus, Verification};
use crate::extraction_api_wire::ApiCandidates;
use crate::project::ProjectError;
use uuid::Uuid;

const REQUEST: &str = "authored-indexed-request";
const MODEL: &str = "noetome-test-indexed-evidence";
const PROJECT: &str = "authored-indexed-project";
const RUN: &str = "authored-indexed-run";
const SOURCE: &str = "authored-indexed-source";

fn config(version: Option<u32>) -> CompileConfig {
    CompileConfig {
        schema_version: 1,
        endpoint: "http://127.0.0.1:1/v1/chat/completions".into(),
        model: MODEL.into(),
        credential_env: "NOETOME_TEST_INDEXED_KEY".into(),
        credential_mode: None,
        reasoning_effort: None,
        transport_mode: "local_http_test".into(),
        usage_ledger: "authored-indexed-unused.usage.json".into(),
        max_chunk_bytes: 2048,
        max_output_tokens: 1024,
        request_timeout_ms: 1000,
        request_strategy_version: version,
    }
}

fn fixture(prefix: &str, text: &str, suffix: &str, regions: Value) -> (Unit, Value) {
    let page = json!({
        "schema_version":1,"source_id":SOURCE,"page_number":7,
        "status":"text_ready","text":format!("{prefix}{text}{suffix}"),
        "width_pt":612.0,"height_pt":792.0,"geometry":{},
        "regions":regions,"issues":[]
    });
    let unit = Unit {
        unit_id: "authored-indexed-unit".into(),
        source_id: SOURCE.into(),
        source_sha256: sha256(b"Authored indexed original; not a PDF."),
        page_number: 7,
        page_sha256: sha256(&serde_json::to_vec(&page).unwrap()),
        bbox: [0.0, 0.0, 612.0, 792.0],
        source_status: "text_ready".into(),
        start_byte: prefix.len(),
        end_byte: prefix.len() + text.len(),
        text: text.into(),
        issue_codes: vec![],
    };
    (unit, page)
}

fn prepare_page(unit: &Unit, page: &Value, version: u32) -> provider::Prepared {
    provider::prepare_with_source_page(
        PROJECT,
        RUN,
        REQUEST,
        unit,
        &config(Some(version)),
        &[],
        page,
    )
    .unwrap()
}

fn prepare_text(text: &str) -> provider::Prepared {
    let (unit, page) = fixture("", text, "", json!([]));
    prepare_page(&unit, &page, INDEXED_REQUEST_STRATEGY)
}

fn input(prepared: &provider::Prepared) -> Value {
    let body: Value = serde_json::from_slice(&prepared.body).unwrap();
    serde_json::from_str(body["messages"][1]["content"].as_str().unwrap()).unwrap()
}

fn lines(prepared: &provider::Prepared) -> Vec<Value> {
    input(prepared)["source_lines"].as_array().unwrap().clone()
}

fn atom(first: usize, last: usize) -> Value {
    json!({
        "concept":"自造概念","kind":"statement","content":"自造、尚未科学核验的解释。",
        "qualifiers":[],"evidence":[{"relation":"supports","first":first,"last":last}],
        "measurement":null
    })
}

fn payload(first: usize, last: usize) -> Value {
    json!({"request_id":REQUEST,"atoms":[atom(first,last)]})
}

fn envelope(content: &str) -> Value {
    json!({
        "object":"chat.completion","id":"authored-indexed-response","model":MODEL,
        "choices":[{"index":0,"finish_reason":"stop","message":{
            "role":"assistant","content":content}}],
        "usage":{"prompt_tokens":30,"completion_tokens":20,"total_tokens":50}
    })
}

fn decode_text(
    prepared: &provider::Prepared,
    content: &str,
) -> Result<ApiCandidates, ProjectError> {
    provider::decode(
        &serde_json::to_vec(&envelope(content)).unwrap(),
        prepared,
        REQUEST,
    )
}

fn decode(prepared: &provider::Prepared, value: Value) -> Result<ApiCandidates, ProjectError> {
    decode_text(prepared, &value.to_string())
}

fn reject(prepared: &provider::Prepared, value: Value, code: &str) {
    assert_eq!(decode(prepared, value).unwrap_err().code(), code);
}

#[test]
fn indexed_v6_is_explicit_and_missing_historical_strategy_stays_v1() {
    assert_eq!(INDEXED_REQUEST_STRATEGY, 6);
    assert_eq!(ANCHOR_REQUEST_STRATEGY, 3);
    for version in [None, Some(1), Some(2), Some(3), Some(4), Some(5), Some(6)] {
        let bytes = serde_json::to_vec(&config(version)).unwrap();
        let restored: CompileConfig = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(restored.request_strategy_version, version);
        assert_eq!(restored.strategy_version().unwrap(), version.unwrap_or(1));
        assert_eq!(serde_json::to_vec(&restored).unwrap(), bytes);
        assert_eq!(
            serde_json::from_slice::<Value>(&bytes)
                .unwrap()
                .get("request_strategy_version")
                .is_some(),
            version.is_some()
        );
    }
    for version in [0, 7, 99, u32::MAX] {
        assert_eq!(
            config(Some(version)).strategy_version().unwrap_err().code(),
            "COMPILE_REQUEST_STRATEGY"
        );
    }
}

#[test]
fn indexed_page_entry_preserves_all_frozen_prepare_request_bytes_and_bindings() {
    let (unit, page) = fixture(
        "页首🙂。",
        "Legacy authored text.\n末句。",
        "页尾。",
        json!([]),
    );
    for version in [None, Some(1), Some(2), Some(3), Some(4), Some(5)] {
        let config = config(version);
        let old = provider::prepare(PROJECT, RUN, REQUEST, &unit, &config, &[]).unwrap();
        let new =
            provider::prepare_with_source_page(PROJECT, RUN, REQUEST, &unit, &config, &[], &page)
                .unwrap();
        assert_eq!(old.body, new.body);
        assert_eq!(old.binding, new.binding);
        assert_eq!(old.strategy_version, new.strategy_version);
        assert_eq!(
            serde_json::to_value(&old.units).unwrap(),
            serde_json::to_value(&new.units).unwrap()
        );
    }
    let result = provider::prepare(PROJECT, RUN, REQUEST, &unit, &config(Some(6)), &[]);
    assert_eq!(result.err().unwrap().code(), "COMPILE_EVIDENCE");
}

#[test]
fn indexed_request_contains_only_numbered_verbatim_text_and_optional_saved_bbox() {
    let text = "自造主张🙂 only at 37 °C.";
    let bbox = [21.0, 30.0, 240.0, 45.0];
    let (unit, page) = fixture(
        "",
        text,
        "",
        json!([
            {"ordinal":0,"kind":"image","text":"not source text",
             "bbox":[1.0,2.0,3.0,4.0],"assets":[]},
            {"ordinal":1,"kind":"text","text":text,"bbox":bbox,"assets":[]}
        ]),
    );
    let context = [ConceptContext {
        concept: crate::domain::Concept {
            concept_id: "indexed-excluded-context".into(),
            revision: 9,
            canonical_name: "context must not become a raw source backup".into(),
            aliases: vec![],
            needs_full_explanation: true,
        },
        sample_atoms: vec![],
    }];
    let prepared = provider::prepare_with_source_page(
        PROJECT,
        RUN,
        REQUEST,
        &unit,
        &config(Some(6)),
        &context,
        &page,
    )
    .unwrap();
    assert_eq!(prepared.strategy_version, 6);
    assert_eq!(
        input(&prepared),
        json!({"request_id":REQUEST,"source_lines":[[1,text,bbox]]})
    );
    let body: Value = serde_json::from_slice(&prepared.body).unwrap();
    assert_eq!(body["messages"].as_array().unwrap().len(), 2);
    assert_eq!(body["messages"][0]["role"], "system");
    assert_eq!(body["messages"][1]["role"], "user");
    assert_eq!(body["response_format"], json!({"type":"json_object"}));
    assert_eq!(body["stream"], false);
    assert!(!body.to_string().contains("indexed-excluded-context"));
    assert_eq!(prepared.units[0].text, text);
    assert_eq!(prepared.units[0].start_byte, 0);
    assert_eq!(prepared.units[0].end_byte, text.len());
}

#[test]
fn indexed_ocr_block_labels_align_and_parent_scope_geometry_is_omitted() {
    let title = "标题";
    let body = "正文第一行";
    let tail = "第二行段落";
    let text = format!("{title}\n{body}\n{tail}");
    let title_bbox = [10.0, 20.0, 200.0, 40.0];
    let body_bbox = [10.0, 45.0, 300.0, 65.0];
    let (unit, page) = fixture(
        "",
        &text,
        "",
        json!([
            {"ordinal":0,"kind":"title","text":title,"bbox":title_bbox},
            {"ordinal":1,"kind":"text","text":body,"bbox":body_bbox},
            {"ordinal":2,"kind":"list","text":tail,"bbox":[10.0,70.0,300.0,90.0],"bbox_scope":"parent_block"}
        ]),
    );
    let prepared = prepare_page(&unit, &page, 6);
    assert_eq!(
        lines(&prepared),
        vec![
            json!([1, format!("{title}\n"), title_bbox]),
            json!([2, format!("{body}\n"), body_bbox]),
            json!([3, tail]),
        ]
    );
}

#[test]
fn indexed_empty_region_text_does_not_break_surrounding_geometry() {
    let title = "标题";
    let body = "正文";
    let tail = "尾行";
    let text = format!("{title}\n{body}\n{tail}");
    let title_bbox = [10.0, 20.0, 200.0, 40.0];
    let body_bbox = [10.0, 45.0, 300.0, 65.0];
    let tail_bbox = [10.0, 70.0, 300.0, 90.0];
    let (unit, page) = fixture(
        "",
        &text,
        "",
        json!([
            {"ordinal":0,"kind":"title","text":title,"bbox":title_bbox},
            {"ordinal":1,"kind":"image","text":"","bbox":[1.0,1.0,2.0,2.0]},
            {"ordinal":2,"kind":"text","text":body,"bbox":body_bbox},
            {"ordinal":3,"kind":"list","text":tail,"bbox":tail_bbox}
        ]),
    );
    let prepared = prepare_page(&unit, &page, 6);
    assert_eq!(
        lines(&prepared),
        vec![
            json!([1, format!("{title}\n"), title_bbox]),
            json!([2, format!("{body}\n"), body_bbox]),
            json!([3, tail, tail_bbox]),
        ]
    );
}

#[test]
fn indexed_non_string_page_source_id_fails_instead_of_being_ignored() {
    let text = "固定正文。";
    let (mut unit, mut page) = fixture(
        "",
        text,
        "",
        json!([{"ordinal":0,"kind":"text","text":text,"bbox":[1.0,2.0,3.0,4.0]}]),
    );
    page["source_id"] = json!(42);
    unit.page_sha256 = sha256(&serde_json::to_vec(&page).unwrap());
    let result = provider::prepare_with_source_page(
        PROJECT,
        RUN,
        REQUEST,
        &unit,
        &config(Some(6)),
        &[],
        &page,
    );
    assert_eq!(result.err().unwrap().code(), "COMPILE_EVIDENCE");
}

#[test]
fn indexed_legacy_page_without_source_id_keeps_its_saved_geometry() {
    let text = "遗留页正文。";
    let bbox = [10.0, 20.0, 80.0, 40.0];
    let (mut unit, mut page) = fixture(
        "",
        text,
        "",
        json!([{"ordinal":0,"kind":"text","text":text,"bbox":bbox}]),
    );
    page.as_object_mut().unwrap().remove("source_id");
    unit.page_sha256 = sha256(&serde_json::to_vec(&page).unwrap());
    let prepared = prepare_page(&unit, &page, 6);
    assert_eq!(lines(&prepared), vec![json!([1, text, bbox])]);
}

#[test]
fn indexed_page_with_a_conflicting_source_id_still_fails() {
    let text = "固定正文。";
    let (mut unit, mut page) = fixture(
        "",
        text,
        "",
        json!([{"ordinal":0,"kind":"text","text":text,"bbox":[1.0,2.0,3.0,4.0]}]),
    );
    page["source_id"] = json!("another-source");
    unit.page_sha256 = sha256(&serde_json::to_vec(&page).unwrap());
    let result = provider::prepare_with_source_page(
        PROJECT,
        RUN,
        REQUEST,
        &unit,
        &config(Some(6)),
        &[],
        &page,
    );
    assert_eq!(result.err().unwrap().code(), "COMPILE_EVIDENCE");
}

#[test]
fn indexed_repeated_saved_regions_use_absolute_order_and_inexact_geometry_is_omitted() {
    let text = "重复🙂";
    let prefix = format!("{text}\n");
    let second_bbox = [100.0, 20.0, 180.0, 40.0];
    let (mut unit, mut page) = fixture(
        &prefix,
        text,
        "",
        json!([
            {"ordinal":0,"kind":"text","text":text,"bbox":[10.0,20.0,80.0,40.0]},
            {"ordinal":1,"kind":"text","text":text,"bbox":second_bbox}
        ]),
    );
    let prepared = prepare_page(&unit, &page, 6);
    assert_eq!(lines(&prepared), vec![json!([1, text, second_bbox])]);
    let decoded = decode(&prepared, payload(1, 1)).unwrap();
    assert_eq!(decoded.evidence[0].excerpt_start_byte, prefix.len());
    assert_eq!(
        decoded.evidence[0].excerpt_end_byte,
        prefix.len() + text.len()
    );
    page["regions"][0]["text"] = json!("different saved region text");
    unit.page_sha256 = sha256(&serde_json::to_vec(&page).unwrap());
    assert_eq!(
        lines(&prepare_page(&unit, &page, 6)),
        vec![json!([1, text])]
    );

    let (mut unit, mut page) = fixture(
        "",
        text,
        "",
        json!([{"ordinal":0,"kind":"text","text":text,"bbox":second_bbox}]),
    );
    for invalid_bbox in [
        Value::Null,
        json!([1, 2, 3]),
        json!([1, 2, 3, 4, 5]),
        json!(["x", 2, 3, 4]),
        json!([4, 2, 1, 9]),
        json!([1, 9, 4, 2]),
    ] {
        page["regions"][0]["bbox"] = invalid_bbox;
        unit.page_sha256 = sha256(&serde_json::to_vec(&page).unwrap());
        assert_eq!(
            lines(&prepare_page(&unit, &page, 6)),
            vec![json!([1, text])]
        );
    }
}

#[test]
fn indexed_line_stream_preserves_lf_whitespace_symbols_and_utf8_without_backup() {
    let text = format!("  原样🙂\r\n{}\n\n结尾\t ", "🙂中é−2 m·s⁻¹".repeat(32));
    let prepared = prepare_text(&text);
    let input = input(&prepared);
    assert_eq!(input.as_object().unwrap().len(), 2);
    assert_eq!(input["request_id"], REQUEST);
    assert!(input.get("source").is_none());
    let rows = lines(&prepared);
    assert!(rows.len() > 4);
    let mut offset = 0;
    let mut recovered = String::new();
    for (index, row) in rows.iter().enumerate() {
        let row = row.as_array().unwrap();
        assert_eq!(row.len(), 2);
        assert_eq!(row[0], json!(index + 1));
        let part = row[1].as_str().unwrap();
        assert!(!part.is_empty());
        assert!(part.len() <= 128);
        assert_eq!(text.get(offset..offset + part.len()), Some(part));
        offset += part.len();
        assert!(text.is_char_boundary(offset));
        recovered.push_str(part);
    }
    assert_eq!(offset, text.len());
    assert_eq!(recovered, text);
}

#[test]
fn indexed_numbered_duplicate_text_selects_the_explicit_occurrence_without_searching() {
    let prefix = "页首Ω🙂。\n";
    let text = "重复🙂\n重复🙂\n无关尾句。";
    let (unit, page) = fixture(prefix, text, "\n页尾。", json!([]));
    let prepared = prepare_page(&unit, &page, 6);
    assert_eq!(lines(&prepared)[0][1], lines(&prepared)[1][1]);
    let decoded = decode(&prepared, payload(2, 2)).unwrap();
    let quote = "重复🙂\n";
    let start = prefix.len() + quote.len();
    assert_eq!(decoded.evidence[0].quote, quote);
    assert_eq!(decoded.evidence[0].excerpt_start_byte, start);
    assert_eq!(decoded.evidence[0].excerpt_end_byte, start + quote.len());
    assert_eq!(decoded.evidence[0].excerpt_sha256, sha256(quote.as_bytes()));
    assert_eq!(
        &page["text"].as_str().unwrap()[start..start + quote.len()],
        quote
    );
}

#[test]
fn indexed_inclusive_multiline_ranges_keep_all_three_relations_and_absolute_utf8_bytes() {
    let prefix = "不属于单元的页首🙂。\n";
    let text = "证据甲🙂：12 m·s⁻¹。\n仅当 37 °C。\n原文明示反证。\n无关尾句。";
    let (unit, page) = fixture(prefix, text, "\n页尾。", json!([]));
    let prepared = prepare_page(&unit, &page, 6);
    let mut claim = atom(1, 2);
    claim["kind"] = json!("comparison_value");
    claim["content"] = json!("自造主张在 37 °C 下为 12 m·s⁻¹；原文同时给出限定和反证。 ");
    claim["evidence"] = json!([
        {"relation":"supports","first":1,"last":1},
        {"relation":"qualifies","first":2,"last":2},
        {"relation":"refutes","first":3,"last":3}
    ]);
    claim["measurement"] =
        json!({"value_status":"known","value":"12","unit":"m·s⁻¹","conditions":["37 °C"]});
    let decoded = decode(&prepared, json!({"request_id":REQUEST,"atoms":[claim]})).unwrap();
    assert_eq!(decoded.binding, prepared.binding);
    assert_eq!(decoded.atoms.len(), 1);
    assert_eq!(decoded.evidence.len(), 3);
    assert_eq!(decoded.atoms[0].atom.evidence_links.len(), 3);
    assert_eq!(decoded.atoms[0].atom.kind, AtomKind::ComparisonValue);
    assert_eq!(decoded.atoms[0].atom.verification, Verification::Unverified);
    assert_eq!(decoded.atoms[0].atom.value_status, ValueStatus::Known);
    assert!(!decoded.atoms[0].atom.required);
    assert_eq!(decoded.atoms[0].atom.qualifiers, ["m·s⁻¹", "37 °C"]);
    let expected = [
        ("证据甲🙂：12 m·s⁻¹。\n", EvidenceRelation::Supports),
        ("仅当 37 °C。\n", EvidenceRelation::Qualifies),
        ("原文明示反证。\n", EvidenceRelation::Refutes),
    ];
    let mut start = prefix.len();
    for ((evidence, link), (quote, relation)) in decoded
        .evidence
        .iter()
        .zip(&decoded.atoms[0].atom.evidence_links)
        .zip(expected)
    {
        assert_eq!(evidence.quote, quote);
        assert_eq!(evidence.excerpt_start_byte, start);
        assert_eq!(evidence.excerpt_end_byte, start + quote.len());
        assert_eq!(evidence.excerpt_sha256, sha256(quote.as_bytes()));
        assert_eq!(evidence.unit_id, unit.unit_id);
        assert_eq!(link.relation, relation);
        assert_eq!(link.evidence_id, evidence.evidence_id);
        assert_eq!(
            &page["text"].as_str().unwrap()[start..start + quote.len()],
            quote
        );
        start += quote.len();
    }
    let ranged = decode(&prepared, payload(1, 2)).unwrap();
    assert_eq!(
        ranged.evidence[0].quote,
        "证据甲🙂：12 m·s⁻¹。\n仅当 37 °C。\n"
    );
    assert_eq!(ranged.evidence[0].excerpt_start_byte, prefix.len());
    assert_eq!(
        ranged.evidence[0].excerpt_end_byte,
        prefix.len() + ranged.evidence[0].quote.len()
    );
}

#[test]
fn indexed_range_limits_include_both_endpoints_and_reject_whole_multianchor_units() {
    let prepared = prepare_text("a\nb\nc\nd\ne\ntail");
    assert_eq!(
        decode(&prepared, payload(1, 4)).unwrap().evidence[0].quote,
        "a\nb\nc\nd\n"
    );
    reject(&prepared, payload(1, 5), "COMPILE_EVIDENCE");
    for (first, last) in [
        (0, 1),
        (1, 0),
        (3, 2),
        (7, 7),
        (1, 7),
        (u32::MAX as usize, u32::MAX as usize),
    ] {
        reject(&prepared, payload(first, last), "COMPILE_EVIDENCE");
    }
    let whole = prepare_text("第一行。\n第二行。");
    reject(&whole, payload(1, 2), "COMPILE_EVIDENCE");
    assert_eq!(
        decode(&prepare_text("完整单锚主张。"), payload(1, 1))
            .unwrap()
            .evidence[0]
            .quote,
        "完整单锚主张。"
    );
    let blank = prepare_text(" \t\n有效尾句。");
    reject(&blank, payload(1, 1), "COMPILE_EVIDENCE");
}

#[test]
fn indexed_range_byte_cap_is_384_bytes_not_characters_or_per_anchor() {
    let line = format!("{}\n", "中".repeat(42));
    assert_eq!(line.len(), 127);
    let text = format!("{line}{line}{line}{line}tail");
    let prepared = prepare_text(&text);
    assert_eq!(lines(&prepared).len(), 5);
    let accepted = decode(&prepared, payload(1, 3)).unwrap();
    assert_eq!(accepted.evidence[0].quote.len(), 381);
    reject(&prepared, payload(1, 4), "COMPILE_EVIDENCE");
    let exact = format!(
        "{}\n{}\n{}\ntail",
        "a".repeat(127),
        "b".repeat(127),
        "c".repeat(127)
    );
    let accepted = decode(&prepare_text(&exact), payload(1, 3)).unwrap();
    assert_eq!(accepted.evidence[0].quote.len(), 384);
}

#[test]
fn indexed_anchor_ranges_reject_gaps_overlaps_and_changed_lengths_without_relocation() {
    let (unit, page) = fixture("页首🙂。", "第一段。\n第二段。\n无关尾句。", "", json!([]));
    let anchors = indexed_anchors::build(&unit, &page).unwrap();
    assert_eq!(anchors.len(), 3);
    let mut gap = anchors.clone();
    gap[1].start_byte += 1;
    gap[1].end_byte += 1;
    let mut overlap = anchors.clone();
    overlap[1].start_byte -= 1;
    overlap[1].end_byte -= 1;
    let mut changed = anchors;
    changed[1].text.push('x');
    for invalid in [gap, overlap, changed] {
        assert_eq!(
            indexed_anchors::span(&invalid, 1, 2).unwrap_err().code(),
            "COMPILE_EVIDENCE"
        );
    }
}

#[test]
fn indexed_page_and_unit_mismatches_fail_before_preparing_a_request() {
    let (unit, page) = fixture("页首。", "固定🙂正文。", "页尾。", json!([]));
    for (field, value) in [
        ("source_id", json!("wrong-source")),
        ("page_number", json!(8)),
        ("text", json!("another saved page")),
    ] {
        let mut invalid = page.clone();
        invalid[field] = value;
        let result = provider::prepare_with_source_page(
            PROJECT,
            RUN,
            REQUEST,
            &unit,
            &config(Some(6)),
            &[],
            &invalid,
        );
        assert_eq!(result.err().unwrap().code(), "COMPILE_EVIDENCE");
    }
    for field in ["page_number", "text"] {
        let mut invalid = page.clone();
        invalid.as_object_mut().unwrap().remove(field);
        let result = provider::prepare_with_source_page(
            PROJECT,
            RUN,
            REQUEST,
            &unit,
            &config(Some(6)),
            &[],
            &invalid,
        );
        assert_eq!(result.err().unwrap().code(), "COMPILE_EVIDENCE");
    }
    let mut shifted = unit.clone();
    shifted.start_byte += 1;
    shifted.end_byte += 1;
    let mut shortened = unit.clone();
    shortened.end_byte -= 1;
    let mut changed = unit.clone();
    changed.text = "固定🙂改写。".into();
    for invalid in [shifted, shortened, changed] {
        let result = provider::prepare_with_source_page(
            PROJECT,
            RUN,
            REQUEST,
            &invalid,
            &config(Some(6)),
            &[],
            &page,
        );
        assert_eq!(result.err().unwrap().code(), "COMPILE_EVIDENCE");
    }
}

#[test]
fn indexed_required_fields_extra_quotes_ids_and_invalid_numeric_types_are_strict() {
    let prepared = prepare_text("有效主张。\n独立尾句。");
    let valid = payload(1, 1);
    for field in ["request_id", "atoms"] {
        let mut invalid = valid.clone();
        invalid.as_object_mut().unwrap().remove(field);
        reject(&prepared, invalid, "COMPILE_COMPACT");
    }
    for field in ["concept", "kind", "content", "qualifiers", "evidence"] {
        let mut invalid = valid.clone();
        invalid["atoms"][0].as_object_mut().unwrap().remove(field);
        reject(&prepared, invalid, "COMPILE_COMPACT");
    }
    for field in ["relation", "first", "last"] {
        let mut invalid = valid.clone();
        invalid["atoms"][0]["evidence"][0]
            .as_object_mut()
            .unwrap()
            .remove(field);
        reject(&prepared, invalid, "COMPILE_COMPACT");
    }
    for field in [
        "quote",
        "evidence_id",
        "unit_id",
        "excerpt_start_byte",
        "excerpt_end_byte",
        "excerpt_sha256",
    ] {
        let mut invalid = valid.clone();
        invalid["atoms"][0]["evidence"][0][field] = json!("forged");
        reject(&prepared, invalid, "COMPILE_COMPACT");
    }
    for field in [
        "atom_id",
        "concept_id",
        "verification",
        "required",
        "revision",
    ] {
        let mut invalid = valid.clone();
        invalid["atoms"][0][field] = json!("forged");
        reject(&prepared, invalid, "COMPILE_COMPACT");
    }
    for field in [
        "binding",
        "source",
        "source_lines",
        "concepts",
        "schema_version",
    ] {
        let mut invalid = valid.clone();
        invalid[field] = json!("forged");
        reject(&prepared, invalid, "COMPILE_COMPACT");
    }
    for field in ["first", "last"] {
        for value in [
            json!(-1),
            json!(1.0),
            json!(1.5),
            json!("1"),
            json!(true),
            json!(u64::from(u32::MAX) + 1),
            Value::Null,
        ] {
            let mut invalid = valid.clone();
            invalid["atoms"][0]["evidence"][0][field] = value;
            reject(&prepared, invalid, "COMPILE_COMPACT");
        }
    }
    let mut invalid = valid.clone();
    invalid["atoms"][0]["evidence"][0]["relation"] = json!("contradicts");
    reject(&prepared, invalid, "COMPILE_COMPACT");
    for (field, value) in [
        ("concept", json!(3)),
        ("kind", json!("summary")),
        ("content", Value::Null),
        ("qualifiers", json!({})),
        ("evidence", json!({})),
    ] {
        let mut invalid = valid.clone();
        invalid["atoms"][0][field] = value;
        reject(&prepared, invalid, "COMPILE_COMPACT");
    }
    for request in ["", "wrong-request", "authored-indexed-request "] {
        let mut invalid = valid.clone();
        invalid["request_id"] = json!(request);
        reject(&prepared, invalid, "COMPILE_BINDING");
    }
}

#[test]
fn indexed_qualifies_refutes_and_empty_evidence_cannot_substitute_for_supports() {
    let prepared = prepare_text("主张。\n限定。\n反证。\n无关尾句。");
    for evidence in [
        json!([]),
        json!([{"relation":"qualifies","first":2,"last":2}]),
        json!([{"relation":"refutes","first":3,"last":3}]),
        json!([{"relation":"qualifies","first":2,"last":2},{"relation":"refutes","first":3,"last":3}]),
    ] {
        let mut value = payload(1, 1);
        value["atoms"][0]["evidence"] = evidence;
        reject(&prepared, value, "EXTRACT_SUPPORT");
    }
}

#[test]
fn indexed_comparison_requires_measurement_but_qualitative_statement_accepts_null_or_omission() {
    let prepared = prepare_text("值未知，仅当 37 °C。\n独立尾句。");
    let mut omitted = payload(1, 1);
    omitted["atoms"][0]
        .as_object_mut()
        .unwrap()
        .remove("measurement");
    let implicit = decode(&prepared, omitted.clone()).unwrap();
    let explicit = decode(&prepared, payload(1, 1)).unwrap();
    assert_eq!(
        serde_json::to_value(&implicit).unwrap(),
        serde_json::to_value(&explicit).unwrap()
    );
    assert!(explicit.atoms[0].measurement.is_none());
    assert_eq!(
        explicit.atoms[0].atom.value_status,
        ValueStatus::NotApplicable
    );
    for mut value in [omitted, payload(1, 1)] {
        value["atoms"][0]["kind"] = json!("comparison_value");
        reject(&prepared, value, "EXTRACT_MEASUREMENT");
    }
    let mut valid = payload(1, 1);
    valid["atoms"][0]["kind"] = json!("comparison_value");
    valid["atoms"][0]["measurement"] =
        json!({"value_status":"unknown","value":null,"unit":null,"conditions":["37 °C"]});
    let decoded = decode(&prepared, valid.clone()).unwrap();
    assert_eq!(decoded.atoms[0].atom.value_status, ValueStatus::Unknown);
    assert!(
        decoded.atoms[0]
            .measurement
            .as_ref()
            .unwrap()
            .value
            .is_none()
    );
    assert_eq!(decoded.atoms[0].atom.qualifiers, ["37 °C"]);
    for measurement in [
        json!({"value_status":"unknown","value":"0","unit":null,"conditions":[]}),
        json!({"value_status":"known","value":null,"unit":"m/s","conditions":[]}),
        json!({"value_status":"known","value":"12","unit":null,"conditions":[]}),
        json!({"value_status":"known","value":"12","unit":"","conditions":[]}),
        json!({"value_status":"not_applicable","value":"12","unit":null,"conditions":[]}),
    ] {
        let mut invalid = valid.clone();
        invalid["atoms"][0]["measurement"] = measurement;
        reject(&prepared, invalid, "EXTRACT_MEASUREMENT");
    }
    for field in ["value_status", "value", "unit", "conditions"] {
        let mut invalid = valid.clone();
        invalid["atoms"][0]["measurement"]
            .as_object_mut()
            .unwrap()
            .remove(field);
        reject(&prepared, invalid, "COMPILE_COMPACT");
    }
    let mut extra = valid;
    extra["atoms"][0]["measurement"]["hidden"] = json!(true);
    reject(&prepared, extra, "COMPILE_COMPACT");
}

#[test]
fn indexed_duplicate_json_truncation_and_nonfinal_envelopes_are_rejected() {
    let prepared = prepare_text("有效主张。\n独立尾句。");
    let raw = payload(1, 1).to_string();
    for (needle, duplicate) in [
        (
            r#""request_id":"authored-indexed-request""#,
            r#""request_id":"authored-indexed-request","request_id":"authored-indexed-request""#,
        ),
        (r#""first":1"#, r#""first":1,"first":1"#),
        (r#""last":1"#, r#""last":1,"last":1"#),
        (
            r#""relation":"supports""#,
            r#""relation":"supports","relation":"supports""#,
        ),
    ] {
        assert!(raw.contains(needle));
        assert_eq!(
            decode_text(&prepared, &raw.replace(needle, duplicate))
                .unwrap_err()
                .code(),
            "EXTRACT_API_CANDIDATES"
        );
    }
    for invalid in [
        raw[..raw.len() - 1].to_owned(),
        format!("{raw} {{}}"),
        format!("~~~json\n{raw}\n~~~"),
    ] {
        assert_eq!(
            decode_text(&prepared, &invalid).unwrap_err().code(),
            "EXTRACT_API_CANDIDATES"
        );
    }
    for (finish, code) in [
        ("length", "EXTRACT_API_INCOMPLETE"),
        ("content_filter", "EXTRACT_API_REFUSAL"),
        ("tool_calls", "EXTRACT_API_OUTPUT"),
    ] {
        let mut response = envelope(&raw);
        response["choices"][0]["finish_reason"] = json!(finish);
        assert_eq!(
            provider::decode(&serde_json::to_vec(&response).unwrap(), &prepared, REQUEST)
                .unwrap_err()
                .code(),
            code
        );
    }
}

#[test]
fn indexed_empty_candidates_stay_empty_and_matching_names_stay_distinct_unverified_claims() {
    let prepared = prepare_text("首条主张。\n次条主张。\n无关尾句。");
    let empty = decode(&prepared, json!({"request_id":REQUEST,"atoms":[]})).unwrap();
    assert_eq!(empty.binding, prepared.binding);
    assert!(empty.concepts.is_empty());
    assert!(empty.evidence.is_empty());
    assert!(empty.atoms.is_empty());
    let mut first = atom(1, 1);
    first["content"] = json!("故意不受该引文支持的自造断言，不能因为字节吻合升级为科学已验。 ");
    let decoded = decode(
        &prepared,
        json!({"request_id":REQUEST,"atoms":[first.clone(),atom(2,2)]}),
    )
    .unwrap();
    assert_eq!(
        decoded.atoms[0].atom.content,
        first["content"].as_str().unwrap()
    );
    assert_eq!(decoded.concepts.len(), 2);
    assert_eq!(decoded.atoms.len(), 2);
    assert_eq!(decoded.evidence.len(), 2);
    assert_ne!(
        decoded.concepts[0].concept_id,
        decoded.concepts[1].concept_id
    );
    assert_ne!(decoded.atoms[0].atom.atom_id, decoded.atoms[1].atom.atom_id);
    for (index, candidate) in decoded.atoms.iter().enumerate() {
        assert_eq!(candidate.atom.verification, Verification::Unverified);
        assert!(!candidate.atom.required);
        assert!(crate::domain::is_id(&candidate.atom.atom_id));
        assert!(crate::domain::is_id(&decoded.concepts[index].concept_id));
        assert!(crate::domain::is_id(&decoded.evidence[index].evidence_id));
    }
}

#[test]
fn indexed_saved_config_unit_and_page_rebuild_identical_request_and_candidate_bytes() {
    let (unit, page) = fixture(
        "页首🙂。\n",
        "主张甲。\n主张乙。\n无关尾句。",
        "\n页尾。",
        json!([]),
    );
    let config = config(Some(6));
    let saved_config = serde_json::to_vec(&config).unwrap();
    let saved_unit = serde_json::to_vec(&unit).unwrap();
    let saved_page = serde_json::to_vec(&page).unwrap();
    let restored_config: CompileConfig = serde_json::from_slice(&saved_config).unwrap();
    let restored_unit: Unit = serde_json::from_slice(&saved_unit).unwrap();
    let restored_page: Value = serde_json::from_slice(&saved_page).unwrap();
    let original = prepare_page(&unit, &page, 6);
    let restored = provider::prepare_with_source_page(
        PROJECT,
        RUN,
        REQUEST,
        &restored_unit,
        &restored_config,
        &[],
        &restored_page,
    )
    .unwrap();
    assert_eq!(original.body, restored.body);
    assert_eq!(sha256(&original.body), sha256(&restored.body));
    assert_eq!(original.binding, restored.binding);
    assert_eq!(serde_json::to_vec(&restored_unit).unwrap(), saved_unit);
    assert_eq!(
        serde_json::to_vec(&decode(&original, payload(1, 2)).unwrap()).unwrap(),
        serde_json::to_vec(&decode(&restored, payload(1, 2)).unwrap()).unwrap()
    );
}

#[test]
fn indexed_schema_evidence_is_a_closed_relation_first_last_range() {
    let quoted = compact_evidence::schema();
    let indexed = compact_evidence::indexed_schema();
    let quoted_item = &quoted["properties"]["atoms"]["items"]["properties"]["evidence"]["items"];
    let item = &indexed["properties"]["atoms"]["items"]["properties"]["evidence"]["items"];
    // v5 的引文证据要求 relation+quote；编号证据必须真正替换掉这一形状。
    assert_eq!(quoted_item["required"], json!(["relation", "quote"]));
    assert_eq!(
        quoted_item["properties"]["quote"],
        json!({"type": "string", "minLength": 1})
    );
    assert_eq!(item["required"], json!(["relation", "first", "last"]));
    let mut properties: Vec<&str> = item["properties"]
        .as_object()
        .unwrap()
        .keys()
        .map(String::as_str)
        .collect();
    properties.sort_unstable();
    assert_eq!(properties, ["first", "last", "relation"]);
    assert!(item["properties"].get("quote").is_none());
    assert_eq!(item["type"], "object");
    assert_eq!(item["additionalProperties"], false);
    assert_eq!(
        item["properties"]["relation"]["enum"],
        json!(["supports", "qualifies", "refutes"])
    );
    assert_eq!(
        item["properties"]["first"],
        json!({"type": "integer", "minimum": 1})
    );
    assert_eq!(
        item["properties"]["last"],
        json!({"type": "integer", "minimum": 1})
    );
}

#[test]
fn indexed_schema_preserves_the_closed_v5_atom_shape_outside_evidence() {
    let quoted = compact_evidence::schema();
    let indexed = compact_evidence::indexed_schema();
    assert_eq!(indexed["type"], "object");
    assert_eq!(indexed["additionalProperties"], false);
    assert_eq!(indexed["required"], json!(["request_id", "atoms"]));
    let mut top_level: Vec<&str> = indexed["properties"]
        .as_object()
        .unwrap()
        .keys()
        .map(String::as_str)
        .collect();
    top_level.sort_unstable();
    // v5 紧凑线顶层只有 request_id/atoms，没有 concepts。
    assert_eq!(top_level, ["atoms", "request_id"]);
    assert_eq!(
        indexed["properties"]["request_id"],
        json!({"type": "string"})
    );
    let atom = &indexed["properties"]["atoms"]["items"];
    assert_eq!(atom["type"], "object");
    assert_eq!(atom["additionalProperties"], false);
    assert_eq!(
        atom["required"],
        json!(["concept", "kind", "content", "qualifiers", "evidence"])
    );
    let mut atom_fields: Vec<&str> = atom["properties"]
        .as_object()
        .unwrap()
        .keys()
        .map(String::as_str)
        .collect();
    atom_fields.sort_unstable();
    assert_eq!(
        atom_fields,
        [
            "concept",
            "content",
            "evidence",
            "kind",
            "measurement",
            "qualifiers"
        ]
    );
    assert_eq!(atom["properties"]["concept"], json!({"type": "string"}));
    assert_eq!(atom["properties"]["content"], json!({"type": "string"}));
    assert_eq!(
        atom["properties"]["kind"]["enum"],
        json!(["definition", "statement", "comparison_value"])
    );
    assert_eq!(
        atom["properties"]["qualifiers"],
        json!({"type": "array", "items": {"type": "string"}})
    );
    assert_eq!(
        atom["properties"]["measurement"],
        quoted["properties"]["atoms"]["items"]["properties"]["measurement"]
    );
    // 只替换 evidence 的 items 对象，数组本身仍保留 v5 的边界约束。
    assert_eq!(
        indexed["properties"]["atoms"]["items"]["properties"]["evidence"]["minItems"],
        quoted["properties"]["atoms"]["items"]["properties"]["evidence"]["minItems"]
    );
    assert_eq!(
        indexed["properties"]["atoms"]["items"]["properties"]["evidence"]["maxItems"],
        quoted["properties"]["atoms"]["items"]["properties"]["evidence"]["maxItems"]
    );
}

#[test]
fn indexed_schema_serialization_leaves_no_quote_residue() {
    let quoted = serde_json::to_string(&compact_evidence::schema()).unwrap();
    let indexed = serde_json::to_string(&compact_evidence::indexed_schema()).unwrap();
    assert!(quoted.contains("\"quote\""));
    assert!(!indexed.contains("\"quote\""));
}

#[test]
fn real_berg_pages_34_to_38_prepare_decode_and_reject_tampering() {
    const FIXTURE: &str = "tests/fixtures/b19-t03-berg-pages-34-38";
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(FIXTURE);
    let manifest: Value =
        serde_json::from_slice(&fs::read(root.join("manifest.json")).unwrap()).unwrap();
    for entry in manifest["files"].as_array().unwrap() {
        let bytes = fs::read(root.join(entry["path"].as_str().unwrap())).unwrap();
        assert_eq!(bytes.len(), entry["bytes"].as_u64().unwrap() as usize);
        assert_eq!(sha256(&bytes), entry["sha256"]);
    }
    let source: Value =
        serde_json::from_slice(&fs::read(root.join("source.json")).unwrap()).unwrap();
    let units: Vec<Unit> =
        serde_json::from_slice(&fs::read(root.join("units.json")).unwrap()).unwrap();
    assert_eq!(units.len(), 5);
    let mut cfg = config(Some(INDEXED_REQUEST_STRATEGY));
    cfg.max_chunk_bytes = 6000;
    cfg.max_output_tokens = 8192;
    cfg.request_timeout_ms = 60000;

    for (ordinal, unit) in units.iter().enumerate() {
        let page_number = 34 + ordinal as u32;
        let page: Value = serde_json::from_slice(
            &fs::read(root.join(format!("page-{page_number}.json"))).unwrap(),
        )
        .unwrap();
        // The frozen fixture must never leak the Windows evidence path.
        let stored_units = fs::read_to_string(root.join("units.json")).unwrap();
        assert!(!stored_units.contains("/mnt/d/"));
        assert!(crate::domain::is_sha(&unit.page_sha256));
        assert_eq!(unit.page_number, page_number);
        assert_eq!(
            unit.page_number,
            page["page_number"].as_u64().unwrap() as u32
        );
        assert_eq!(unit.source_id, source["source_id"]);
        assert_eq!(unit.source_sha256, source["content_sha256"]);
        assert_eq!(unit.page_sha256, page["page_sha256"]);
        assert_eq!(unit.text, page["text"]);
        assert_eq!(unit.start_byte, 0);
        assert_eq!(unit.end_byte, unit.text.len());
        assert!(unit.end_byte <= cfg.max_chunk_bytes);
        assert_eq!(
            unit.bbox,
            [
                0.0,
                0.0,
                page["width_pt"].as_f64().unwrap(),
                page["height_pt"].as_f64().unwrap()
            ]
        );
        assert_eq!(unit.source_status, page["status"]);
        let regions = page["regions"].as_array().unwrap();
        let joined = regions
            .iter()
            .map(|region| region["text"].as_str().unwrap())
            .collect::<Vec<_>>()
            .join("\n");
        assert_eq!(joined, unit.text);
        let expected = indexed_anchors::build(unit, &page).unwrap();
        let prepared =
            provider::prepare_with_source_page(PROJECT, RUN, &unit.unit_id, unit, &cfg, &[], &page)
                .unwrap();
        assert_eq!(prepared.strategy_version, 6);
        assert_eq!(
            prepared.units.len(),
            1,
            "one frozen unit must produce exactly one request unit"
        );
        assert_eq!(prepared.units[0].text, unit.text);
        assert_eq!(prepared.units[0].start_byte, 0);
        assert_eq!(prepared.units[0].end_byte, unit.end_byte);
        assert_eq!(prepared.binding.source_id, unit.source_id);
        assert_eq!(prepared.binding.content_sha256, unit.source_sha256);
        assert_eq!(
            prepared.binding.parse_id.as_deref(),
            Some(unit.page_sha256.as_str())
        );
        assert_eq!(
            prepared.binding.manifest_sha256.as_deref(),
            Some(unit.page_sha256.as_str())
        );
        assert_eq!(input(&prepared)["request_id"], unit.unit_id);
        let locator = serde_json::to_value(&prepared.units[0].locator).unwrap();
        assert_eq!(locator["kind"], "pdf");
        assert_eq!(locator["page_index"], page_number - 1);
        assert_eq!(locator["parse_id"], unit.page_sha256);
        assert_eq!(locator["resource_sha256"], unit.page_sha256);
        assert_eq!(locator["resource_id"], unit.unit_id);
        assert_eq!(locator["region_id"], unit.unit_id);
        assert_eq!(prepared.units[0].source_status, unit.source_status);
        let mut previous = 0usize;
        for (i, (anchor, line)) in expected.iter().zip(lines(&prepared)).enumerate() {
            assert_eq!(line, json!([i + 1, anchor.text, anchor.bbox]));
            assert_eq!(anchor.start_byte, previous);
            previous = anchor.end_byte;
            assert_eq!(&unit.text[anchor.start_byte..anchor.end_byte], anchor.text);
        }
        assert_eq!(previous, unit.end_byte);
        let mut valid = payload(1, 1);
        valid["request_id"] = json!(unit.unit_id);
        let raw = serde_json::to_vec(&envelope(&valid.to_string())).unwrap();
        let decoded = provider::decode(&raw, &prepared, &unit.unit_id).unwrap();
        assert_eq!(decoded.binding, prepared.binding);
        assert_eq!(decoded.atoms.len(), 1);
        assert_eq!(decoded.evidence.len(), 1);
        let evidence = &decoded.evidence[0];
        assert_eq!(evidence.quote, expected[0].text);
        assert_eq!(evidence.excerpt_start_byte, expected[0].start_byte);
        assert_eq!(evidence.excerpt_end_byte, expected[0].end_byte);
        assert_eq!(evidence.excerpt_sha256, sha256(evidence.quote.as_bytes()));
        assert_eq!(
            decoded.atoms[0].atom.evidence_links[0].evidence_id,
            evidence.evidence_id
        );
        assert_eq!(
            decoded.atoms[0].atom.evidence_links[0].relation,
            EvidenceRelation::Supports
        );
        assert_eq!(decoded.binding.source_id, unit.source_id);
        assert_eq!(
            decoded.binding.parse_id.as_deref(),
            Some(unit.page_sha256.as_str())
        );
        // Numbered evidence must name an existing, ascending, contiguous anchor
        // range. It is never relocated by searching the page text, so a reversed
        // range and an out-of-range index are both rejected.
        for (first, last) in [(2usize, 1usize), (1, expected.len() + 1)] {
            let mut invalid = payload(first, last);
            invalid["request_id"] = json!(unit.unit_id);
            let raw = serde_json::to_vec(&envelope(&invalid.to_string())).unwrap();
            assert_eq!(
                provider::decode(&raw, &prepared, &unit.unit_id)
                    .unwrap_err()
                    .code(),
                "COMPILE_EVIDENCE"
            );
        }
        let mut bad_request = valid;
        bad_request["request_id"] = json!("not-this-request");
        let raw = serde_json::to_vec(&envelope(&bad_request.to_string())).unwrap();
        assert_eq!(
            provider::decode(&raw, &prepared, &unit.unit_id)
                .unwrap_err()
                .code(),
            "COMPILE_BINDING"
        );
    }
}

#[test]
fn real_berg_page_identity_and_saved_sha_mismatches_are_rejected() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/b19-t03-berg-pages-34-38");
    let units: Vec<Unit> =
        serde_json::from_slice(&fs::read(root.join("units.json")).unwrap()).unwrap();
    let mut page: Value =
        serde_json::from_slice(&fs::read(root.join("page-34.json")).unwrap()).unwrap();
    let unit = &units[0];
    // A well-formed but unregistered UUID v4 reaches the source lookup, unlike a
    // non-UUID label which is rejected earlier as SOURCE_INVALID_ID.
    let unregistered = Uuid::new_v4().to_string();
    let temp = std::env::temp_dir().join(format!("noetome-indexed-real-page-{}", Uuid::new_v4()));
    let project = temp.join("project");
    fs::create_dir_all(&temp).unwrap();
    project::initialize(&project).unwrap();
    let corpus = project.join(".noetome-corpus");
    fs::create_dir(&corpus).unwrap();
    let db = rusqlite::Connection::open(corpus.join("corpus.sqlite")).unwrap();
    db.execute_batch(
        "CREATE TABLE metadata(singleton INTEGER PRIMARY KEY,project_id TEXT NOT NULL,schema_version INTEGER NOT NULL);CREATE TABLE sources(source_id TEXT PRIMARY KEY,page_count INTEGER);CREATE TABLE pages(source_id TEXT NOT NULL,page_number INTEGER NOT NULL,status TEXT NOT NULL,page_json TEXT,page_sha256 TEXT,PRIMARY KEY(source_id,page_number));CREATE TABLE page_revisions(source_id TEXT NOT NULL,page_number INTEGER NOT NULL,page_sha256 TEXT NOT NULL,page_json TEXT NOT NULL);",
    )
    .unwrap();
    let project_id = project::inspect(&project).unwrap().project_id;
    db.execute("INSERT INTO metadata VALUES(1,?1,1)", [project_id])
        .unwrap();
    db.execute("INSERT INTO sources VALUES(?1,38)", [&unit.source_id])
        .unwrap();
    // Use the exact stored page bytes to test the production SHA guard; the
    // reduced pretty-printed page above is a prepare() fixture, not canonical JSON.
    let saved = fs::read_to_string(root.join("page-34-saved.json")).unwrap();
    let original_page = saved.strip_suffix('\n').unwrap();
    assert_eq!(sha256(original_page.as_bytes()), unit.page_sha256);
    db.execute(
        "INSERT INTO pages VALUES(?1,?2,?3,?4,?5)",
        rusqlite::params![
            unit.source_id,
            34,
            page["status"].as_str().unwrap(),
            original_page,
            unit.page_sha256
        ],
    )
    .unwrap();
    assert!(corpus::page_revision(&project, &unit.source_id, 34, &unit.page_sha256).is_ok());
    let other_sha = "0".repeat(64);
    assert_eq!(
        corpus::page_revision(&project, &unit.source_id, 34, &other_sha)
            .unwrap_err()
            .code(),
        "CORPUS_PAGE_REVISION_NOT_FOUND"
    );
    assert_eq!(
        corpus::page_revision(&project, &unregistered, 34, &unit.page_sha256)
            .unwrap_err()
            .code(),
        "CORPUS_NOT_FOUND"
    );
    page["source_id"] = json!(SOURCE);
    assert_eq!(
        provider::prepare_with_source_page(
            PROJECT,
            RUN,
            REQUEST,
            unit,
            &config(Some(6)),
            &[],
            &page
        )
        .err()
        .unwrap()
        .code(),
        "COMPILE_EVIDENCE"
    );
    let mut changed_unit = unit.clone();
    changed_unit.page_sha256 = other_sha;
    assert_eq!(
        corpus::page_revision(
            &project,
            &changed_unit.source_id,
            34,
            &changed_unit.page_sha256
        )
        .unwrap_err()
        .code(),
        "CORPUS_PAGE_REVISION_NOT_FOUND"
    );
    drop(db);
    let _ = fs::remove_dir_all(temp);
}

#[test]
fn indexed_v6_overlong_atom_is_dropped_without_discarding_pinned_atoms() {
    let prepared = prepare_text("a\nb\nc\nd\ne\nf\n");
    assert_eq!(lines(&prepared).len(), 6);
    let pinned = atom(1, 2);
    let overlong = atom(1, 6);
    let decoded = decode(
        &prepared,
        json!({"request_id":REQUEST,"atoms":[overlong.clone(), pinned]}),
    )
    .unwrap();
    assert_eq!(decoded.atoms.len(), 1);
    assert_eq!(decoded.evidence.len(), 1);
    assert_eq!(decoded.evidence[0].quote, "a\nb\n");
    reject(
        &prepared,
        json!({"request_id":REQUEST,"atoms":[overlong]}),
        "COMPILE_EVIDENCE",
    );
}

fn t02_decode_with_decisions(
    prepared: &provider::Prepared,
    value: Value,
) -> (Result<ApiCandidates, ProjectError>, Vec<Option<Value>>) {
    let mut decisions = Vec::new();
    let decoded = provider::decode_with_decisions(
        &serde_json::to_vec(&envelope(&value.to_string())).unwrap(),
        prepared,
        REQUEST,
        &mut decisions,
    );
    (decoded, decisions)
}

fn t02_atom_with(name: &str, evidence: Value) -> Value {
    let mut value = atom(1, 1);
    value["concept"] = json!(name);
    value["evidence"] = evidence;
    value
}

fn t02_supports(name: &str, first: usize, last: usize) -> Value {
    let mut value = atom(first, last);
    value["concept"] = json!(name);
    value
}

#[test]
fn t02_indexed_unsupported_atoms_are_rejected_individually_without_discarding_supported_claims() {
    let prepared = prepare_text("主张甲。\n主张乙。\n限定丙。\n反证丁。\n主张戊。\n");
    assert_eq!(lines(&prepared).len(), 5);
    let atoms = json!([
        t02_supports("甲", 1, 1),
        t02_atom_with(
            "乙",
            json!([{"relation":"qualifies","first":3,"last":3},{"relation":"refutes","first":4,"last":4}])
        ),
        t02_atom_with("丙", json!([])),
        t02_supports("丁", 5, 5),
        t02_supports("戊", 2, 2),
    ]);
    let (decoded, decisions) =
        t02_decode_with_decisions(&prepared, json!({"request_id":REQUEST,"atoms":atoms}));
    let decoded = decoded.unwrap();
    assert_eq!(decisions.len(), 5);
    assert_eq!(decisions[0], None);
    assert_eq!(decisions[3], None);
    assert_eq!(decisions[4], None);
    for index in [1, 2] {
        let rejection = decisions[index].as_ref().expect("独立原子应被同步拒绝");
        let object = rejection.as_object().expect("拒绝处置必须是JSON对象");
        assert_eq!(object.len(), 2);
        assert_eq!(rejection["code"], "EXTRACT_SUPPORT");
        assert!(!rejection["reason"].as_str().unwrap().is_empty());
    }
    assert_eq!(
        decoded
            .atoms
            .iter()
            .map(|candidate| candidate.atom.atom_id.as_str())
            .collect::<Vec<_>>(),
        ["compact-atom-1", "compact-atom-2", "compact-atom-3"]
    );
    assert_eq!(
        decoded
            .concepts
            .iter()
            .map(|concept| concept.canonical_name.as_str())
            .collect::<Vec<_>>(),
        ["甲", "丁", "戊"]
    );
    assert_eq!(
        decoded
            .atoms
            .iter()
            .map(|candidate| candidate.atom.concept_ids[0].as_str())
            .collect::<Vec<_>>(),
        [
            "compact-concept-1",
            "compact-concept-2",
            "compact-concept-3"
        ]
    );
    assert_eq!(
        decoded
            .evidence
            .iter()
            .map(|evidence| evidence.evidence_id.as_str())
            .collect::<Vec<_>>(),
        [
            "compact-evidence-1",
            "compact-evidence-2",
            "compact-evidence-3"
        ]
    );
    assert_eq!(
        decoded
            .evidence
            .iter()
            .map(|evidence| evidence.quote.as_str())
            .collect::<Vec<_>>(),
        ["主张甲。\n", "主张戊。\n", "主张乙。\n"]
    );
    assert!(
        decoded
            .atoms
            .iter()
            .all(|candidate| candidate.atom.verification == Verification::Unverified)
    );
}

#[test]
fn t02_indexed_anchor_failure_keeps_priority_over_missing_supports() {
    let prepared = prepare_text("主张甲。\n主张乙。\n主张丙。\n主张丁。\n");
    let atoms = json!([
        t02_supports("甲", 1, 1),
        t02_atom_with("乙", json!([{"relation":"supports","first":2,"last":9}])),
        t02_atom_with(
            "丙",
            json!([{"relation":"qualifies","first":0,"last":1},{"relation":"refutes","first":3,"last":9}])
        ),
        t02_atom_with("戊", json!([{"relation":"refutes","first":2,"last":2}])),
        t02_supports("丁", 4, 4),
    ]);
    let (decoded, decisions) =
        t02_decode_with_decisions(&prepared, json!({"request_id":REQUEST,"atoms":atoms}));
    let decoded = decoded.unwrap();
    assert_eq!(decisions.len(), 5);
    assert_eq!(decisions[0], None);
    assert_eq!(decisions[4], None);
    let located = decisions[1].as_ref().expect("锚点错误应被拒绝");
    assert_eq!(located["code"], "COMPILE_EVIDENCE");
    assert_eq!(located["evidence_ordinal"], 1);
    assert_eq!(located["first"], 2);
    assert_eq!(located["last"], 9);
    assert_eq!(located["anchor_count"], 4);
    let first_illegal = decisions[2].as_ref().expect("锚点错误应先于缺支持");
    assert_eq!(first_illegal["code"], "COMPILE_EVIDENCE");
    assert_eq!(first_illegal["evidence_ordinal"], 1);
    assert_eq!(first_illegal["first"], 0);
    assert_eq!(first_illegal["last"], 1);
    assert_eq!(first_illegal["anchor_count"], 4);
    let unsupported = decisions[3].as_ref().expect("缺支持应被拒绝");
    let object = unsupported.as_object().unwrap();
    assert_eq!(object.len(), 2);
    assert_eq!(unsupported["code"], "EXTRACT_SUPPORT");
    assert!(!unsupported["reason"].as_str().unwrap().is_empty());
    assert_eq!(
        decoded
            .concepts
            .iter()
            .map(|concept| concept.canonical_name.as_str())
            .collect::<Vec<_>>(),
        ["甲", "丁"]
    );
    assert_eq!(
        decoded
            .atoms
            .iter()
            .map(|candidate| candidate.atom.atom_id.as_str())
            .collect::<Vec<_>>(),
        ["compact-atom-1", "compact-atom-2"]
    );
}

#[test]
fn t02_indexed_all_rejected_keeps_original_codes_and_empty_atoms_stay_empty() {
    let prepared = prepare_text("主张甲。\n主张乙。\n主张丙。\n");
    let unsupported_only = json!({"request_id":REQUEST,"atoms":[
        t02_atom_with("甲", json!([])),
        t02_atom_with("乙", json!([{"relation":"refutes","first":2,"last":2}])),
        t02_atom_with("丙", json!([{"relation":"qualifies","first":3,"last":3},{"relation":"refutes","first":1,"last":1}])),
    ]});
    let (decoded, decisions) = t02_decode_with_decisions(&prepared, unsupported_only.clone());
    assert_eq!(decoded.unwrap_err().code(), "EXTRACT_SUPPORT");
    assert_eq!(decisions.len(), 3);
    for decision in &decisions {
        let rejection = decision.as_ref().unwrap();
        assert_eq!(rejection.as_object().unwrap().len(), 2);
        assert_eq!(rejection["code"], "EXTRACT_SUPPORT");
        assert!(!rejection["reason"].as_str().unwrap().is_empty());
    }
    reject(&prepared, unsupported_only, "EXTRACT_SUPPORT");

    let located_only =
        json!({"request_id":REQUEST,"atoms":[t02_supports("甲", 1, 7), t02_supports("乙", 0, 1)]});
    let (decoded, decisions) = t02_decode_with_decisions(&prepared, located_only.clone());
    let failure = decoded.unwrap_err();
    assert_eq!(failure.code(), "COMPILE_EVIDENCE");
    assert_eq!(decisions.len(), 2);
    assert!(
        decisions
            .iter()
            .all(|decision| decision.as_ref().unwrap()["code"] == "COMPILE_EVIDENCE")
    );
    reject(&prepared, located_only, "COMPILE_EVIDENCE");

    let located_and_unsupported = json!({"request_id":REQUEST,"atoms":[t02_atom_with("甲", json!([{"relation":"qualifies","first":1,"last":9}]))]});
    let (decoded, decisions) =
        t02_decode_with_decisions(&prepared, located_and_unsupported.clone());
    assert_eq!(decoded.unwrap_err().code(), "COMPILE_EVIDENCE");
    assert_eq!(decisions.len(), 1);
    assert_eq!(decisions[0].as_ref().unwrap()["code"], "COMPILE_EVIDENCE");
    reject(&prepared, located_and_unsupported, "COMPILE_EVIDENCE");

    let mixed = json!({"request_id":REQUEST,"atoms":[t02_supports("甲", 1, 7), t02_atom_with("乙", json!([]))]});
    let (decoded, decisions) = t02_decode_with_decisions(&prepared, mixed.clone());
    assert_eq!(decoded.unwrap_err().code(), "EXTRACT_SUPPORT");
    assert_eq!(decisions.len(), 2);
    assert_eq!(decisions[0].as_ref().unwrap()["code"], "COMPILE_EVIDENCE");
    assert_eq!(decisions[1].as_ref().unwrap()["code"], "EXTRACT_SUPPORT");
    reject(&prepared, mixed, "EXTRACT_SUPPORT");

    let (decoded, decisions) =
        t02_decode_with_decisions(&prepared, json!({"request_id":REQUEST,"atoms":[]}));
    assert!(decoded.unwrap().atoms.is_empty());
    assert!(decisions.is_empty());
}

#[test]
fn t02_indexed_other_batch_failures_still_reject_the_whole_batch() {
    let prepared = prepare_text("主张甲。\n主张乙。\n主张丙。\n");
    let mut comparison = t02_supports("乙", 2, 2);
    comparison["kind"] = json!("comparison_value");
    let atoms = json!([
        t02_atom_with("甲", json!([])),
        comparison,
        t02_supports("丙", 3, 3),
    ]);
    let (decoded, decisions) = t02_decode_with_decisions(
        &prepared,
        json!({"request_id":REQUEST,"atoms":atoms.clone()}),
    );
    assert_eq!(decoded.unwrap_err().code(), "EXTRACT_MEASUREMENT");
    assert_eq!(decisions.len(), 3);
    assert_eq!(decisions[0].as_ref().unwrap()["code"], "EXTRACT_SUPPORT");
    assert_eq!(decisions[1], None);
    assert_eq!(decisions[2], None);
    reject(
        &prepared,
        json!({"request_id":REQUEST,"atoms":atoms}),
        "EXTRACT_MEASUREMENT",
    );
}

#[test]
fn t02_indexed_identity_shape_and_limit_failures_still_precede_per_atom_rejections() {
    let prepared = prepare_text("主张甲。\n主张乙。\n");
    let batch = |request_id: &str| {
        json!({"request_id":request_id,"atoms":[
            t02_atom_with("甲", json!([])),
            t02_atom_with("乙", json!([{"relation":"refutes","first":2,"last":2}])),
        ]})
    };
    let misbound = batch("authored-other-request");
    let (decoded, decisions) = t02_decode_with_decisions(&prepared, misbound.clone());
    assert_eq!(decoded.unwrap_err().code(), "COMPILE_BINDING");
    assert!(decisions.is_empty());
    reject(&prepared, misbound, "COMPILE_BINDING");

    let mut unknown_field = batch(REQUEST);
    unknown_field["atoms"][0]["hidden"] = json!(true);
    let (decoded, decisions) = t02_decode_with_decisions(&prepared, unknown_field.clone());
    assert_eq!(decoded.unwrap_err().code(), "COMPILE_COMPACT");
    assert!(decisions.is_empty());
    reject(&prepared, unknown_field, "COMPILE_COMPACT");

    let unsupported = (0..1025)
        .map(|_| t02_atom_with("甲", json!([])))
        .collect::<Vec<_>>();
    let over_limit = json!({"request_id":REQUEST,"atoms":unsupported});
    let (decoded, decisions) = t02_decode_with_decisions(&prepared, over_limit.clone());
    assert_eq!(decoded.unwrap_err().code(), "EXTRACT_CANDIDATE_LIMIT");
    assert!(decisions.is_empty());
    reject(&prepared, over_limit, "EXTRACT_CANDIDATE_LIMIT");

    let qualifies = (0..1025)
        .map(|_| json!({"relation":"qualifies","first":1,"last":1}))
        .collect::<Vec<_>>();
    let evidence_over_limit =
        json!({"request_id":REQUEST,"atoms":[t02_atom_with("甲", Value::Array(qualifies))]});
    let (decoded, decisions) = t02_decode_with_decisions(&prepared, evidence_over_limit.clone());
    assert_eq!(decoded.unwrap_err().code(), "EXTRACT_CANDIDATE_LIMIT");
    assert!(decisions.is_empty());
    reject(&prepared, evidence_over_limit, "EXTRACT_CANDIDATE_LIMIT");
}
