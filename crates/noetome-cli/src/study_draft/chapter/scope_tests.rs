use serde_json::json;

use super::super::organize::{Kind, Member};
use super::Row;
use super::coordinate::group_rows;

fn row(id: usize, concept: &str, name: &str, object: &str, conditions: &[&str]) -> Row {
    serde_json::from_value(json!({
        "id": format!("r{id}"), "source": "s", "page": 1, "line": id,
        "concept": concept, "topic": "t", "name": name, "relation": "等于",
        "object": object, "text": format!("{name} 等于 {object}"),
        "conditions": conditions, "exceptions": [], "period": "", "quantity": null,
    }))
    .unwrap()
}

fn ids(group: &(usize, Vec<Member>)) -> Vec<usize> {
    std::iter::once(group.0)
        .chain(group.1.iter().map(|member| member.0))
        .collect()
}

#[test]
fn conflict_scope_quarantines_all_and_ignores_duplicate_majority() {
    let rows = [
        row(1, "c", "甲", "一", &["冷"]),
        row(2, "c", "甲", "一", &["冷"]),
        row(3, "c", "甲", "二", &["冷"]),
    ];
    let groups = group_rows([(1, &rows[0]), (2, &rows[1]), (3, &rows[2])]);

    assert_eq!(groups.len(), 1);
    assert_eq!(ids(&groups[0]), vec![1, 2, 3]);
    assert!(groups[0].1.iter().any(|member| member.1 == Kind::Conflict));
}

#[test]
fn other_conditions_stay_outside_conflict_group() {
    let rows = [
        row(1, "c", "甲", "一", &["冷"]),
        row(2, "c", "甲", "二", &["冷"]),
        row(3, "c", "甲", "一", &["热"]),
        row(4, "c", "甲", "一", &["干"]),
    ];
    let groups = group_rows([(1, &rows[0]), (2, &rows[1]), (3, &rows[2]), (4, &rows[3])]);

    assert_eq!(groups.len(), 2);
    assert_eq!(ids(&groups[0]), vec![1, 2]);
    assert!(groups[0].1.iter().any(|member| member.1 == Kind::Conflict));
    assert_eq!(ids(&groups[1]), vec![3, 4]);
    assert_eq!(
        groups[1]
            .1
            .iter()
            .map(|member| (member.0, member.1))
            .collect::<Vec<_>>(),
        vec![(4, Kind::Condition)]
    );
}

#[test]
fn conflicting_values_do_not_quarantine_a_separate_predicate() {
    let first = row(1, "c", "甲", "一", &["冷", "干"]);
    let second = row(2, "c", "甲", "二", &["干", "冷"]);
    let mut third = row(3, "c", "甲", "三", &["干", "冷"]);
    third.relation = "依赖".into();
    let groups = group_rows([(1, &first), (2, &second), (3, &third)]);
    assert_eq!(groups.len(), 1);
    assert_eq!(ids(&groups[0]), vec![1, 2]);
    assert_eq!(groups[0].1[0].1, Kind::Conflict);
}

#[test]
fn same_name_with_different_concepts_does_not_merge() {
    let rows = [
        row(1, "c1", "同名", "一", &[]),
        row(2, "c2", "同名", "一", &[]),
    ];
    assert!(group_rows([(1, &rows[0]), (2, &rows[1])]).is_empty());
}

#[test]
fn one_sided_conditions_are_insufficient_in_both_directions() {
    let rows = [
        row(1, "c1", "甲", "一", &["冷"]),
        row(2, "c1", "甲", "二", &[]),
        row(3, "c2", "甲", "一", &[]),
        row(4, "c2", "甲", "二", &["冷"]),
    ];
    let groups = group_rows([(1, &rows[0]), (2, &rows[1]), (3, &rows[2]), (4, &rows[3])]);
    assert_eq!(groups.len(), 2);
    assert_eq!(ids(&groups[0]), vec![1, 2]);
    assert_eq!(groups[0].1[0].1, Kind::Insufficient);
    assert_eq!(ids(&groups[1]), vec![3, 4]);
    assert_eq!(groups[1].1[0].1, Kind::Insufficient);
}

#[test]
fn one_sided_period_is_insufficient_in_both_directions() {
    let mut first = row(1, "c1", "甲", "一", &[]);
    first.period = "2024".into();
    let second = row(2, "c1", "甲", "二", &[]);
    let third = row(3, "c2", "甲", "一", &[]);
    let mut fourth = row(4, "c2", "甲", "二", &[]);
    fourth.period = "2024".into();
    let groups = group_rows([(1, &first), (2, &second), (3, &third), (4, &fourth)]);
    assert_eq!(groups.len(), 2);
    assert_eq!(ids(&groups[0]), vec![1, 2]);
    assert_eq!(groups[0].1[0].1, Kind::Insufficient);
    assert_eq!(ids(&groups[1]), vec![3, 4]);
    assert_eq!(groups[1].1[0].1, Kind::Insufficient);
}

#[test]
fn true_conflict_and_incomparable_predicate_are_grouped_separately() {
    let conflict_a = row(1, "c", "甲", "一", &["冷"]);
    let conflict_b = row(2, "c", "甲", "二", &["冷"]);
    let mut incomplete_a = row(3, "c", "甲", "一", &["冷"]);
    incomplete_a.relation = "依赖".into();
    let mut incomplete_b = row(4, "c", "甲", "二", &[]);
    incomplete_b.relation = "依赖".into();
    incomplete_b.period = "2024".into();
    let groups = group_rows([
        (1, &conflict_a),
        (2, &conflict_b),
        (3, &incomplete_a),
        (4, &incomplete_b),
    ]);
    assert_eq!(groups.len(), 2);
    assert_eq!(ids(&groups[0]), vec![1, 2]);
    assert!(groups[0].1.iter().all(|member| member.1 == Kind::Conflict));
    assert_eq!(ids(&groups[1]), vec![3, 4]);
    assert_eq!(groups[1].1[0].1, Kind::Insufficient);
}

#[test]
fn no_unscoped_singleton_can_escape_a_disputed_predicate() {
    let known = row(1, "c", "甲", "一", &["冷"]);
    let contrary = row(2, "c", "甲", "二", &["冷"]);
    let unspecified = row(3, "c", "甲", "一", &[]);
    let mut other = row(4, "c", "甲", "三", &[]);
    other.relation = "依赖".into();
    let groups = group_rows([(4, &other), (3, &unspecified), (2, &contrary), (1, &known)]);
    assert_eq!(groups.len(), 1);
    assert_eq!(ids(&groups[0]), vec![1, 2, 3]);
    assert!(groups[0].1.iter().all(|m| m.1 == Kind::Insufficient));
}
