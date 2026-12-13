use super::section_flow::{coordinate_packet, prepared_chapter};
use super::*;

fn outline(state: &State) -> Value {
    json!({
        "version": 1,
        "job": state.job,
        "head": state.head,
        "groups": [],
        "topics": [
            [1, "类别的基础", (1..=14).collect::<Vec<_>>(), []],
            [15, "分类与联系", (15..=22).collect::<Vec<_>>(), [1]]
        ]
    })
}

fn checkpoint() -> (Fixture, State) {
    let fixture = prepared_chapter();
    fixture.drive(1, false, coordinate_packet).unwrap();
    let state = fixture.audit().unwrap().state;
    (fixture, state)
}

fn rejected(state: &State, value: &Value) {
    assert!(local::project(state, value.to_string().as_bytes()).is_err());
}

#[test]
fn local_outline_projects_exports_and_keeps_the_projection() {
    let (fixture, state) = checkpoint();
    let database = fs::read(fixture.work.join("draft.sqlite")).unwrap();
    let head = store::open(&fixture.work).unwrap().head;
    let projected = local::project(&state, outline(&state).to_string().as_bytes()).unwrap();
    assert_eq!(projected.head, head);
    let titles = &projected.edition.as_ref().unwrap().titles;
    assert_eq!(titles[&1].as_str(), "类别的基础");
    assert_eq!(titles[&15].as_str(), "分类与联系");
    assert!(projected.roots[&1].iter().any(|member| member.0 == 23));
    let output = fixture.root.join("local-outline");
    vault::export(&projected, &fixture.work, &output).unwrap();
    vault::verify(&projected, &output).unwrap();
    let home = fs::read_to_string(output.join("首页.md")).unwrap();
    assert!(home.contains("本地编排"));
    assert!(home.contains("类别的基础"));
    assert!(home.contains("分类与联系"));
    assert_eq!(
        fs::read(fixture.work.join("draft.sqlite")).unwrap(),
        database
    );
    assert_eq!(store::open(&fixture.work).unwrap().head, head);
}

#[test]
fn local_outline_rejects_foreign_incomplete_and_unsafe_edits() {
    let (fixture, state) = checkpoint();
    let database = fs::read(fixture.work.join("draft.sqlite")).unwrap();
    let mut cases = Vec::new();
    let mut value = outline(&state);
    value["head"] = json!("stale");
    cases.push(value);
    value = outline(&state);
    value["job"] = json!("other");
    cases.push(value);
    value = outline(&state);
    value["topics"][0][2]
        .as_array_mut()
        .unwrap()
        .push(json!(24));
    cases.push(value);
    value = outline(&state);
    value["topics"][1][2].as_array_mut().unwrap().pop();
    cases.push(value);
    value = outline(&state);
    value["topics"][0][2]
        .as_array_mut()
        .unwrap()
        .push(json!(23));
    cases.push(value);
    value = outline(&state);
    value["groups"] = json!([[2, [[3, "duplicate", "名称相似不能证明重复"]]]]);
    cases.push(value);
    value = outline(&state);
    value["groups"] = json!([[22, [[23, "complement", "已归并来源不得再次归并"]]]]);
    cases.push(value);
    value = outline(&state);
    value["topics"][0][1] = json!("类别[注入](https://bad)");
    cases.push(value);
    value = outline(&state);
    value["topics"][0][1] = json!("类别\n基础");
    cases.push(value);
    value = outline(&state);
    value["topics"][1][1] = json!("类别的基础");
    cases.push(value);
    value = outline(&state);
    value["topics"][0][1] = json!("A 1");
    cases.push(value);
    value = outline(&state);
    value["body"] = json!("伪造正文");
    cases.push(value);
    value = outline(&state);
    value["topics"][1][3] = json!([2]);
    cases.push(value);
    for case in cases {
        rejected(&state, &case);
    }
    let mut supplemented = outline(&state);
    supplemented["groups"] = json!([[2, [[3, "complement", "同一对象的互补细节"]]]]);
    supplemented["topics"][0][2]
        .as_array_mut()
        .unwrap()
        .retain(|id| id.as_u64() != Some(3));
    let projected = local::project(&state, supplemented.to_string().as_bytes()).unwrap();
    assert_eq!(projected.roots[&1][0].0, 23);
    assert_eq!(projected.roots[&2][0].0, 3);
    let groups = &projected.coordination.as_ref().unwrap().groups;
    assert_eq!((groups[0].0, groups[0].1[0].0), (1, 23));
    assert_eq!((groups[1].0, groups[1].1[0].0), (2, 3));
    assert_eq!(
        fs::read(fixture.work.join("draft.sqlite")).unwrap(),
        database
    );
}
