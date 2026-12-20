use serde_json::{Value, json};

use super::input::Chapter;

fn candidate(
    id: &str,
    source: &str,
    page: usize,
    line: usize,
    concept: &str,
    topic: &str,
) -> Value {
    json!({
        "id": id,
        "source": source,
        "page": page,
        "line": line,
        "concept": concept,
        "topic": topic,
        "name": "名称",
        "relation": "关系",
        "object": "对象",
        "text": "原文",
        "conditions": [],
        "exceptions": [],
        "period": "",
        "quantity": null
    })
}

fn sample() -> Value {
    json!({
        "version": 1,
        "chapter": "自编测试章",
        "topics": [
            {"id": "later", "title": "后续主题", "after": ["base"]},
            {"id": "base", "title": "基础主题", "after": []}
        ],
        "sources": [
            {
                "id": "sourcea",
                "title": "第一资料",
                "pages": [
                    ["甲一", "甲二"],
                    [],
                    ["甲三"]
                ]
            },
            {
                "id": "sourceb",
                "title": "第二资料",
                "pages": [["乙一"]]
            }
        ],
        "candidates": [
            candidate("rowa", "sourcea", 1, 1, "concepta", "base"),
            candidate("rowb", "sourcea", 1, 2, "conceptb", "later"),
            candidate("rowc", "sourcea", 3, 1, "conceptc", "base"),
            candidate("rowd", "sourceb", 1, 0, "conceptd", "later")
        ],
        "failures": [
            {"source": "sourceb", "page": 1, "line": 1, "reason": "无法抽取"}
        ]
    })
}

fn validation_error(value: Value) -> String {
    let chapter: Chapter = serde_json::from_value(value).expect("样例应可反序列化为 Chapter");
    match chapter.validate() {
        Ok(()) => panic!("预期章节校验失败"),
        Err(error) => error.to_string(),
    }
}

fn parse_error(value: Value) -> serde_json::Error {
    match serde_json::from_value::<Chapter>(value) {
        Ok(_) => panic!("预期未知字段反序列化失败"),
        Err(error) => error,
    }
}

#[test]
fn accepts_self_authored_sample_with_edge_cases() {
    let chapter: Chapter = serde_json::from_value(sample()).expect("样例应可反序列化");
    chapter
        .validate()
        .expect("包含空页、无定位、失败段和逆序主题依赖的样例应通过");
}

#[test]
fn rejects_duplicate_topic_prerequisite() {
    let mut value = sample();
    value["topics"][0]["after"] = json!(["base", "base"]);
    assert_eq!(validation_error(value), "前置重复");
}

#[test]
fn rejects_missing_topic_prerequisite() {
    let mut value = sample();
    value["topics"][0]["after"] = json!(["missing"]);
    assert_eq!(validation_error(value), "前置缺失");
}

#[test]
fn rejects_cyclic_topic_prerequisites() {
    let mut value = sample();
    value["topics"][1]["after"] = json!(["later"]);
    assert_eq!(validation_error(value), "前置成环");
}

#[test]
fn rejects_uncovered_paragraph() {
    let mut value = sample();
    value["sources"][0]["pages"][1] = json!(["未覆盖段落"]);
    assert_eq!(validation_error(value), "段落未覆盖");
}

#[test]
fn rejects_failure_overlapping_candidate() {
    let mut value = sample();
    value["failures"][0]["source"] = json!("sourcea");
    assert_eq!(validation_error(value), "失败绑定");
}

#[test]
fn rejects_invalid_lines() {
    let mut embedded_newline = sample();
    embedded_newline["sources"][0]["pages"][0][0] = json!("甲一\n甲二");
    assert_eq!(validation_error(embedded_newline), "段落换行");

    let mut out_of_range = sample();
    out_of_range["candidates"][0]["line"] = json!(9);
    assert_eq!(validation_error(out_of_range), "候选绑定");

    let mut unlocated_failure = sample();
    unlocated_failure["failures"][0]["line"] = json!(0);
    assert_eq!(validation_error(unlocated_failure), "失败绑定");
}

#[test]
fn rejects_same_concept_across_topics() {
    let mut value = sample();
    value["candidates"][1]["concept"] = json!("concepta");
    assert_eq!(validation_error(value), "概念跨主题");
}

#[test]
fn rejects_unknown_fields() {
    let mut root = sample();
    root["extra"] = json!(true);
    assert!(parse_error(root).to_string().contains("unknown field"));

    let mut nested = sample();
    nested["candidates"][0]["extra"] = json!(true);
    assert!(parse_error(nested).to_string().contains("unknown field"));
}
