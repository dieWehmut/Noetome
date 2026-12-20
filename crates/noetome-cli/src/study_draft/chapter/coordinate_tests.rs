use super::super::input::{Quantity, Row};
use super::{Kind, Verdict};

fn row(text: &str) -> Row {
    Row {
        id: "r1".into(),
        source: "s1".into(),
        page: 1,
        line: 1,
        concept: "c1".into(),
        topic: "t1".into(),
        name: "甲".into(),
        relation: "与乙反应".into(),
        object: "生成丙".into(),
        text: text.into(),
        conditions: vec!["加热".into()],
        exceptions: vec!["除丁外".into()],
        period: "古代".into(),
        quantity: None,
    }
}

fn with_quantity(mut row: Row, value: &str, unit: &str) -> Row {
    row.quantity = Some(Quantity {
        value: value.into(),
        unit: unit.into(),
    });
    row
}

#[test]
fn support_requires_verbatim_and_complete_fields() {
    let base = "加热时甲与乙反应，生成丙，除丁外，古代适用。";
    assert_eq!(super::support(&row(base), base), (Verdict::Ok, ""));
    assert_eq!(
        super::support(
            &row(base),
            "加热时甲与乙反应，生成丙，除丁外，古代适用。补充"
        ),
        (Verdict::Unrelated, "定位存在，但原段不支持该段摘录")
    );

    let weak = "对象、关系或限定在原段中不完整";
    for text in [
        "甲与乙反应，生成丙，除丁外，古代适用。",
        "加热时甲与乙反应，生成丙，除丁外适用。",
        "加热时甲与乙反应，生成丙，古代适用。",
        "加热时甲生成丙，除丁外，古代适用。",
    ] {
        assert_eq!(super::support(&row(text), text), (Verdict::Weak, weak));
    }

    let quantity = "量值或单位在原段中不完整";
    let present = "加热时甲与乙反应，生成丙3克，除丁外，古代适用。";
    assert_eq!(
        super::support(&with_quantity(row(present), "3", "克"), present),
        (Verdict::Ok, "")
    );
    let no_value = "加热时甲与乙反应，生成丙若干克，除丁外，古代适用。";
    assert_eq!(
        super::support(&with_quantity(row(no_value), "3", "克"), no_value),
        (Verdict::Weak, quantity)
    );
    let no_unit = "加热时甲与乙反应，生成丙3，除丁外，古代适用。";
    assert_eq!(
        super::support(&with_quantity(row(no_unit), "3", "克"), no_unit),
        (Verdict::Weak, quantity)
    );
}

#[test]
fn support_isolates_formulas() {
    let reason = "公式与适用条件待核";
    for text in [
        "加热时甲与乙反应，生成丙＝1，除丁外，古代适用。",
        "加热时甲与乙反应，生成丙公式，除丁外，古代适用。",
    ] {
        assert_eq!(super::support(&row(text), text), (Verdict::Formula, reason));
    }
}

#[test]
fn role_classifies_unconflicted_same_entity() {
    let base = "加热时甲与乙反应，生成丙，除丁外，古代适用。";
    let root = row(base);
    assert_eq!(
        super::role(&root, &row(base)),
        (
            Kind::Duplicate,
            "同一概念的完整原段、关系、取值与适用范围一致"
        )
    );

    let detail = "加热时甲与乙反应，生成丙，除丁外，古代适用，另见附注。";
    assert_eq!(
        super::role(&root, &row(detail)),
        (Kind::Complement, "同一关系和取值，另有原文细节")
    );

    let mut relation = row("加热时甲与戊反应，生成丙，除丁外，古代适用。");
    relation.relation = "与戊反应".into();
    assert_eq!(
        super::role(&root, &relation),
        (Kind::Complement, "概念身份一致，原文说明不同关系")
    );

    let mut condition = row("加压时甲与乙反应，生成丙，除丁外，古代适用。");
    condition.conditions = vec!["加压".into()];
    assert_eq!(
        super::role(&root, &condition),
        (Kind::Condition, "适用条件或例外不同，保留各自的原段")
    );

    let mut exception = row("加热时甲与乙反应，生成丙，除戊外，古代适用。");
    exception.exceptions = vec!["除戊外".into()];
    assert_eq!(
        super::role(&root, &exception),
        (Kind::Condition, "适用条件或例外不同，保留各自的原段")
    );

    let mut history = row("加热时甲与乙反应，生成丙，除丁外，近代适用。");
    history.period = "近代".into();
    assert_eq!(
        super::role(&root, &history),
        (Kind::History, "同一关系的原文注明了不同的适用时期")
    );
}
