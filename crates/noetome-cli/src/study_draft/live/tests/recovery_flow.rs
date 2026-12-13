use super::*;

fn span_fixture() -> Fixture {
    Fixture::custom(|input| {
        let sample = input.candidates[2].clone();
        let first = &mut input.candidates[0];
        first.name = "可信类别".into();
        first.text = "可信类别属于样例类别。".into();
        first.evidence[0].quote =
            "Example category appears here.\nA second line names the category.".into();
        first.evidence[0].end = first.evidence[0].quote.len();

        let technical = &mut input.candidates[1];
        technical.name = "数值类别".into();
        technical.text = "数值类别的比例为100%。".into();
        technical.evidence[0].quote = "The measured proportion is 100 percent.".into();
        technical.evidence[0].end = technical.evidence[0].quote.len();

        let risky = &mut input.candidates[2];
        risky.name = "图示类别".into();
        risky.text = "图示类别依赖右侧图示。".into();
        risky.evidence[0].quote = "See the right panel in the figure.".into();
        risky.evidence[0].end = risky.evidence[0].quote.len();

        let mut trusted = sample;
        trusted.ordinal = 4;
        trusted.atom = "fake-trusted".into();
        trusted.concept = "援引类别".into();
        trusted.name = "援引类别".into();
        trusted.text = "援引类别属于样例类别。".into();
        trusted.evidence[0].id = "private-id-trusted".into();
        trusted.evidence[0].quote = "Example category appears in the supporting statement.".into();
        trusted.evidence[0].end = trusted.evidence[0].quote.len();
        input.candidates.push(trusted);
    })
}

fn row_ids(rows: &[Value]) -> Vec<u64> {
    rows.iter().map(|row| row[0].as_u64().unwrap()).collect()
}

fn ids(input: &Value) -> Vec<u64> {
    row_ids(input["rows"].as_array().unwrap())
}

fn initial_reply(input: Value) -> TransportResult {
    assert_eq!(ids(&input), vec![1, 2, 3, 4]);
    assert_eq!(
        input["rows"][0][6][0][1],
        json!([
            [1, "Example category appears here.\n"],
            [2, "A second line names the category."]
        ])
    );
    assert_eq!(
        input["rows"][1][6][0][1],
        json!([[1, "The measured proportion is 100 percent."]])
    );
    assert_eq!(
        input["rows"][2][6][0][1],
        json!([[1, "See the right panel in the figure."]])
    );
    let mut reply = review(&input);
    reply["items"][0][1][0][6] = json!(99);
    reply["items"][1][1][0][6] = json!(1);
    reply["items"][2][1][0] = json!(["unrelated", "", "", "", "", [], 0, "原文与主张无关"]);
    reply["items"][3][1][0][6] = json!(1);
    transport(chat(&reply.to_string()))
}

fn open_supplement(fixture: &Fixture) -> Value {
    fixture.drive(1, false, initial_reply).unwrap()
}

fn valid_supplement(input: Value) -> TransportResult {
    assert_eq!(ids(&input), vec![1]);
    assert_eq!(input["rows"][0][0], json!(1));
    assert_eq!(input["rows"][0][6][0][1].as_array().unwrap().len(), 2);
    let mut reply = review(&input);
    reply["items"][0][1][0][6] = json!(1);
    transport(chat(&reply.to_string()))
}

#[test]
fn numbered_supplement_repairs_one_line_and_keeps_the_receipt() {
    let fixture = span_fixture();
    let first = open_supplement(&fixture);
    assert_eq!(first["supplement"], true);
    assert_eq!(first["reviewed_batches"], 1);
    let before = fixture.audit().unwrap();
    assert_eq!(
        before.state.risks.keys().copied().collect::<Vec<_>>(),
        vec![1, 2, 3]
    );
    assert_eq!(row_ids(&before.state.index(false)), vec![4]);
    assert_eq!(before.state.batches.len(), 2);
    assert!(before.state.batches[1].supplement);
    assert_eq!(row_ids(&before.state.batches[1].rows), vec![1]);
    let attempt = fixture.attempt(0);
    let receipt = fs::read(attempt.join("receipt.json")).unwrap();
    let response = fs::read(attempt.join("response.bin")).unwrap();

    let mut calls = 0;
    let second = fixture
        .drive(2, false, |input| {
            calls += 1;
            valid_supplement(input)
        })
        .unwrap();
    assert_eq!(calls, 1);
    assert_eq!(second["supplement"], false);
    assert_eq!(second["reviewed_batches"], 2);
    assert_eq!(second["attempts"][0], first["attempts"][0]);
    assert_eq!(fs::read(attempt.join("receipt.json")).unwrap(), receipt);
    assert_eq!(fs::read(attempt.join("response.bin")).unwrap(), response);

    let replay = fixture.audit().unwrap();
    assert!(!replay.state.risks.contains_key(&1));
    assert_eq!(
        replay.state.risks.keys().copied().collect::<Vec<_>>(),
        vec![2, 3]
    );
    assert_eq!(row_ids(&replay.state.index(false)), vec![1, 4]);
}

#[test]
fn wrong_supplement_id_is_rejected_and_needs_explicit_resume() {
    let fixture = span_fixture();
    let first = open_supplement(&fixture);

    assert!(
        fixture
            .drive(1, false, |input| {
                let mut reply = review(&input);
                reply["items"][0][0] = json!(4);
                transport(chat(&reply.to_string()))
            })
            .is_err()
    );
    let failed = fixture.audit().unwrap();
    assert_eq!(failed.state.head, first["head"]);
    assert_eq!(failed.state.apply_action(), review::SUPPLEMENT);

    let mut calls = 0;
    assert!(
        fixture
            .drive(1, false, |_| {
                calls += 1;
                panic!("must not retry")
            })
            .is_err()
    );
    assert_eq!(calls, 0);

    let report = fixture.drive(1, true, valid_supplement).unwrap();
    assert_eq!(report["reviewed_batches"], 2);
    assert_eq!(report["attempts"].as_array().unwrap().len(), 3);
    assert_eq!(report["supplement"], false);
    assert!(!fixture.audit().unwrap().state.risks.contains_key(&1));
}
