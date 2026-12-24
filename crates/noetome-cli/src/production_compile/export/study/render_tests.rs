use super::*;

#[test]
fn rejects_hidden_markers_and_preserves_real_units() {
    for text in [
        "第 17 页",
        "A.PDF",
        "第九至十一页",
        "图.jpeg中的符号",
        "参考.HTML",
        "草稿.markdown",
        "<!-- note -->",
        "%%fold%%",
        "^nt-123",
        "[脚注]",
        "查看原文",
        "限定条件：甲",
        "a\u{200b}b",
        "x 123e4567-e89b-12d3-a456-426614174000",
        "1. list",
    ] {
        assert!(plain(text).is_err(), "{text}");
    }
    plain("front-end 和 count-based 都是普通英文写法。").unwrap();
    plain("2024 年的示例中，1 μm 等于 10⁻⁶ m。").unwrap();
}

#[test]
fn two_sources_merge_at_one_phrase_and_keep_conditions_exceptions_and_refutations() {
    let mut data = json!({"sources":{"a":"甲","b":"乙"},"pages":[],"rejected":[],"no_atoms":[]});
    for (id, source, text, conditions) in [
        ("x", "a", "等边三角形也叫正三角形。", vec![]),
        ("alias", "b", "正三角形", vec![]),
        ("size", "a", "图一的边长为 3 cm。", vec!["图一", "cm"]),
        (
            "other",
            "b",
            "图二除虚线外，边长为 5 cm。",
            vec!["图二", "除虚线外"],
        ),
        ("disputed", "b", "所有边都相等。", vec![]),
    ] {
        data["records"][id]["atom"] = json!({"atom_id":id,"qualifiers":conditions,
            "evidence_links":[{"relation":"supports","evidence_id":id}]});
        data["evidence"][id] = json!({"source_id":source,"quote":text,"page_number":1,"start_byte":0,"end_byte":text.len()});
    }
    data["records"]["size"]["atom"]["measurement"] =
        json!({"value_status":"known","value":"3","unit":"cm","conditions":["图一"]});
    data["records"]["disputed"]["atom"]["evidence_links"]
        .as_array_mut()
        .unwrap()
        .push(json!({"relation":"refutes","evidence_id":"other"}));
    let input = json!({"input_sha256":"frozen","data":data});
    let mut plan = json!({"schema_version":1,"input_sha256":"frozen","selection":{"schema_version":1,"ir_revision":1,"run_id":"demo","pages":[["a",1],["b",1]]},
        "title":"几何","topics":[{"title":"读图","paragraphs":[
        {"text":"等边三角形也叫正三角形。","claims":[
            {"atom_id":"x","phrase":"等边三角形也叫正三角形。","anchors":[["等边三角形","等边三角形"]],"conditions":[]},
            {"atom_id":"alias","phrase":"正三角形","anchors":[["正三角形","正三角形"]],"merge_into":"x","conditions":[]}]},
        {"text":"图一的边长为 3 cm。图二除虚线外，边长为 5 cm。","claims":[
            {"atom_id":"size","phrase":"图一的边长为 3 cm。","anchors":[["边长","边长"]],"conditions":[["图一","图一"],["cm","cm"]]},
            {"atom_id":"other","phrase":"图二除虚线外，边长为 5 cm。","anchors":[["5 cm","5 cm"]],"conditions":[["图二","图二"],["除虚线外","除虚线外"]]}]}]}],
        "pending":[{"atom_id":"disputed","reason":"图示有异，暂不采用。"}]});
    let build = |p: &Value| compile(&serde_json::from_value(p.clone()).unwrap(), &input, "pin");
    let (files, report) = build(&plan).unwrap();
    assert_eq!(report["merged"], 1);
    let sources = std::str::from_utf8(&files[SOURCES]).unwrap();
    assert!(sources.contains("甲") && sources.contains("乙"));
    assert!(
        std::str::from_utf8(&files[PENDING])
            .unwrap()
            .contains("反证")
    );
    for (from, to) in [
        ("3 cm", "3 mm"),
        ("3 cm", "13 cm"),
        ("除虚线外", ""),
        ("5 cm", "6 cm"),
    ] {
        let mut changed = plan.clone();
        let p = &mut changed["topics"][0]["paragraphs"][1];
        p["text"] = json!(p["text"].as_str().unwrap().replace(from, to));
        for c in p["claims"].as_array_mut().unwrap() {
            c["phrase"] = json!(c["phrase"].as_str().unwrap().replace(from, to));
        }
        assert!(build(&changed).is_err(), "{to}");
    }
    plan["pending"] = json!([]);
    assert!(build(&plan).is_err());
    plan["topics"][0]["paragraphs"].as_array_mut().unwrap().push(json!({"text":"所有边都相等。","claims":[
        {"atom_id":"disputed","phrase":"所有边都相等。","anchors":[["相等","相等"]],"conditions":[]}]}));
    assert!(build(&plan).is_err());
}
