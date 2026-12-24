//! Synthetic inputs, no credentials or live provider.
use super::*;

#[test]
fn headings_are_short_statements_not_questions_or_truncated_predicates() {
    for heading in [
        "温度如何影响降水",
        "温度和降水有关系吗",
        "什么影响降水？",
        "地理学包括",
        "水循环的定义为",
        "地理学是否重要",
        "## 标题",
        "地形与气候之间存在复杂的相互作用而且还会受到其他因素的影响",
    ] {
        assert!(!audit::heading(heading), "{heading}");
    }
    for title in [
        "地形影响降水分布",
        "陆地不是均匀受热的平面",
        "山区降水具有多种来源",
    ] {
        assert!(audit::heading(title), "{title}");
    }
}

fn case(text: &str) -> Value {
    json!({"records":{"x":{"atom":{"atom_id":"x","content":text,"qualifiers":[],
        "evidence_links":[{"relation":"supports","evidence_id":"e"}]}}},
        "evidence":{"e":{"start_byte":0,"end_byte":text.len(),"quote":text}}})
}

#[test]
fn preserves_units_signs_qualifiers_and_rejects_disconnected_prose() {
    for (source, wrong) in [
        ("脉冲为 5 ms。", "脉冲为 5 s。"),
        ("高度分别为 2 m 和 3 cm。", "高度分别为 2 cm 和 3 m。"),
        ("温度为 −5℃。", "温度为 5℃。"),
        ("长度为 10⁻⁶ m。", "长度为 10⁶ m。"),
        ("山地通常更冷。", "山地更冷。"),
        ("降雨会影响流量。", "降雨不会影响流量。"),
        ("草原分布受降水影响。", "地形与气温决定了沙漠的边界。"),
    ] {
        let data = case(source);
        audit::claim(&data, "x", source, source).unwrap();
        assert!(audit::claim(&data, "x", wrong, source).is_err(), "{wrong}");
    }
    let mut data = case("线段长度为 2 cm。");
    data["records"]["x"]["atom"]["qualifiers"] = json!(["仅限图一"]);
    assert!(audit::claim(&data, "x", "线段长度为 2 cm。", "线段长度为 2 cm。").is_err());
}

#[test]
fn differing_conditions_are_parallel_but_same_conditions_with_different_values_are_held() {
    let mut data = json!({"order":["a","b","c"]});
    for (id, value, condition) in [("a", "3", "甲图"), ("b", "5", "甲图"), ("c", "5", "乙图")]
    {
        data["records"][id]["atom"] = json!({"content":format!("边长为 {value} cm。"),
            "qualifiers":[condition,"cm"],"measurement":{"value_status":"known","unit":"cm","value":value,"conditions":[condition]}});
    }
    assert_eq!(
        audit::contradictions(&data).unwrap(),
        BTreeSet::from(["a".into(), "b".into()])
    );
}

#[test]
fn independent_accounting_rejects_resealed_output_and_forged_source_ranges() {
    let text = "降水影响流量。";
    let input = json!({"data":{"records":{"x":{"atom":{"qualifiers":[],"evidence_links":[{"evidence_id":"e","relation":"supports"}]},"decision":{"source_id":"a","page_number":2}}},
        "evidence":{"e":{}},"order":["x"],"no_atoms":[]}});
    let index = json!({"coverage":{"x":{"destination":"body","start_byte":0,"end_byte":text.len(),"claim":{"phrase":text}}},
        "paragraphs":[{"start_byte":0,"end_byte":text.len(),"sha256":sha256(text.as_bytes()),"atom_ids":["x"]}]});
    let mut files = Files::from([
        (BODY, text.as_bytes().to_vec()),
        (INDEX, encode(&index).unwrap()),
    ]);
    audit::reconcile(&input, &files).unwrap();
    let mut altered = index.clone();
    altered["coverage"]["x"]["start_byte"] = json!(1);
    files.insert(INDEX, encode(&altered).unwrap());
    assert!(audit::reconcile(&input, &files).is_err());
    let mut altered = index.clone();
    let other = "低温影响流量。";
    files.insert(BODY, other.as_bytes().to_vec());
    altered["paragraphs"][0]["sha256"] = json!(sha256(other.as_bytes()));
    files.insert(INDEX, encode(&altered).unwrap());
    assert!(audit::reconcile(&input, &files).is_err());
}

#[test]
fn compound_units_and_repeated_clauses_preserve_real_differences() {
    for (a, b) in [
        ("m/s", "m/min"),
        ("m/s²", "m/s"),
        ("W/(m·K)", "W/(cm·K)"),
        ("L/100km", "L/100m"),
        ("MB/s", "Mb/s"),
    ] {
        let s = format!("图上读数为 2.5 {a}。");
        let data = case(&s);
        audit::claim(&data, "x", &s, &s).unwrap();
        assert!(audit::claim(&data, "x", &s.replace(a, b), &s).is_err());
    }
    let prior = BTreeSet::from([
        "河岸由多种沉积物组成".to_owned(),
        "上游常出现明显的侵蚀现象".to_owned(),
    ]);
    assert!(organize::repeated(
        "河岸由多种沉积物组成；上游常出现明显的侵蚀现象。",
        &prior,
        &Default::default()
    ));
    assert!(!organize::repeated(
        "河岸由多种沉积物组成；下游另有岛屿分布。",
        &prior,
        &Default::default()
    ));
    for title in [
        "P37 第三节",
        "在哪里生长",
        "能不能成立",
        "哪一年提出",
        "有几种形式",
    ] {
        assert!(!audit::heading(title), "{title}");
    }
}

#[test]
fn moved_comma_does_not_repeat_the_same_claim() {
    let earlier = BTreeSet::from(["研究表明高度影响气温".to_string()]);
    assert!(organize::repeated(
        "研究表明，高度影响气温。",
        &earlier,
        &Default::default()
    ));
    assert!(!organize::repeated(
        "研究表明，高度不影响气温。",
        &earlier,
        &Default::default()
    ));
}

#[test]
fn withheld_rejections_and_orphan_concepts_do_not_copy_descriptions() {
    let data = json!({"order":["a","b"],"records":{
        "a":{"atom":{"concept_ids":["kept","shared"]},"decision":{"source_id":"s","page_number":1}},
        "b":{"atom":{"concept_ids":["removed","shared"]},"decision":{"source_id":"s","page_number":2}}},
        "concepts":{"shared":{"name":"shared term"},"kept":{"name":"visible"},"removed":{"name":"private"},"orphan":{"name":"private"}},
        "rejected":[{"source_id":"s","page_number":2,"detail":"private"}]});
    let profile = Profile {
        schema_version: 1,
        run_id: "abc".into(),
        ir_revision: 1,
        title: "地理".into(),
        mode: Mode::Offline,
        review_only: vec![("s".into(), 2)],
        retained_plan_sha256: None,
        section_titles: BTreeMap::new(),
    };
    let ch = Chapter {
        input: json!({"data":data}),
        profile,
        pin: String::new(),
        groups: Vec::new(),
        held: BTreeMap::new(),
        aliases: BTreeMap::new(),
    };
    let mut index = json!({"input":data});
    notes::redact_extra(&ch, &mut index).unwrap();
    assert!(!index.to_string().contains("private"));
    assert_eq!(index["input"]["concepts"]["shared"]["name"], "shared term");
    assert_eq!(index["input"]["concepts"]["kept"]["name"], "visible");
    assert_eq!(index["input"]["rejected"][0]["disposition"], "rejected");
}

#[test]
fn compound_denominators_are_not_separate_measurements() {
    assert_eq!(
        audit::quantities("车辆油耗为 2.5 L/100km。"),
        ["2.5L/100km"]
    );
    assert_eq!(
        audit::quantities("加速度为 2.5 m/s2，时长为 3 s。"),
        ["2.5m/s2", "3s"]
    );
    assert_eq!(audit::quantities("5.2 W/m²"), ["5.2W/m²"]);
    assert_eq!(audit::quantities("5.2 W/(m·K)"), ["5.2W/(m·K)"]);
    assert_ne!(
        audit::quantities("5.2 W/(m·K)"),
        audit::quantities("5.2 W/m·K")
    );
}

#[test]
fn near_repetition_needs_a_recent_match_and_preserves_different_limits() {
    let a = "河岸由多种沉积物组成";
    let b = "上游常出现明显的侵蚀现象并且水流速度超过3米每秒";
    let prior = BTreeSet::from([a.to_owned(), b.to_owned()]);
    let recent = std::collections::VecDeque::from([a.to_owned(), b.to_owned()]);
    let text = format!("{a}；{}。", b.replace("常", "常常"));
    assert!(organize::repeated(&text, &prior, &recent));
    assert!(!organize::repeated(&text, &prior, &Default::default()));
    assert!(!organize::repeated(
        &text.replace('3', "4"),
        &prior,
        &recent
    ));
}

#[test]
fn exponents_preserve_the_base_sign_and_attached_unit() {
    for (ascii, pretty, wrong) in [
        ("5 m^2", "5 m²", "5 m 2"),
        ("5 s^-1", "5 s⁻¹", "5 s¹"),
        ("5 m/s^2", "5 m/s²", "5 m/s"),
        ("10^{6} m", "10⁶ m", "106 m"),
        ("10^-6 m", "10⁻⁶ m", "10⁶ m"),
    ] {
        let content = format!("读数为{ascii}。");
        let phrase = audit::display_powers(&content);
        assert_eq!(phrase, format!("读数为{pretty}。"));
        assert_eq!(audit::quantities(ascii), audit::quantities(pretty));
        assert_eq!(audit::quantities(pretty).len(), 1);
        assert_ne!(audit::quantities(pretty), audit::quantities(wrong));
        let data = case(&content);
        audit::claim(&data, "x", &phrase, &content).unwrap();
        assert!(audit::claim(&data, "x", &format!("读数为{wrong}。"), &content).is_err());
    }
    assert_eq!(audit::quantities("以 Hz/s^2 记录"), ["Hz/s²"]);
    assert_ne!(
        audit::quantities("以 m^2 记录"),
        audit::quantities("以 cm² 记录")
    );
    assert_eq!(audit::quantities("单位是 s⁻¹。"), ["s⁻¹"]);
    let mut d = case("面积为5 m^2。");
    d["records"]["x"]["atom"]["measurement"] =
        json!({"value_status":"known","value":"5","unit":"m^2","conditions":[]});
    audit::claim(&d, "x", "面积为5 m²。", "面积为5 m^2。").unwrap();
    assert!(!audit::heading("P37 第三节"));
    assert!(audit::heading("p53 蛋白参与细胞调控"));
    assert!(audit::heading("P53 基因具有调节作用"));
    assert_eq!(audit::display_powers("正文 ^nt-01"), "正文 ^nt-01");
}
