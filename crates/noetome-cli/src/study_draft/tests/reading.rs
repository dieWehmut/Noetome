use super::*;
use organize::Kind;

// Synthetic local edition: claim 3 is the canonical root (page 34, main run)
// and claim 4 its member (page 34, overlap run). The two support quotes only
// nest after Unicode whitespace is removed, and the shorter quote has one
// shared witness on that page.
const ROOT: usize = 3;
const MEMBER: usize = 4;
const LONG: &str = "prefix\u{3000}beta gamma suffix";
const SHORT: &str = "beta\u{00a0}gamma";

fn stripped(quote: &str) -> String {
    quote
        .chars()
        .filter(|letter| !letter.is_whitespace())
        .collect()
}

fn reading_state() -> State {
    let mut state = ready_state_for_vault_tests();
    state.edition = Some(local::Edition {
        digest: "fake-reading-edition".into(),
        titles: BTreeMap::from([
            (1, state.item(1).name.clone()),
            (3, state.item(3).name.clone()),
        ]),
        confirmed_packets: 1,
        total_packets: 2,
        confirmed_groups: 2,
        held: BTreeSet::new(),
        parallel: BTreeSet::new(),
        missing_pages: vec![],
    });
    state.input.candidates[2].run = "fake-main".into();
    state.input.candidates[3].run = "fake-overlap".into();
    state.input.candidates[2].evidence[0].quote = LONG.into();
    state.input.candidates[3].evidence[0].quote = SHORT.into();
    state.claims.get_mut(&ROOT).unwrap().refs = vec![1];
    state.claims.get_mut(&MEMBER).unwrap().refs = vec![1];
    state
        .input
        .shared
        .insert((34, hash(stripped(SHORT).as_bytes())));
    state
}

fn no_reading_pairs(state: &State) {
    let preview = state.reading_pairs().unwrap();
    assert!(
        preview["pairs"].as_array().unwrap().is_empty(),
        "unexpected reading pair: {preview}"
    );
}

#[test]
fn reading_pairs_need_local_edition_and_expose_the_shorter_original_quote() {
    let mut ordinary = ready_state_for_vault_tests();
    assert!(ordinary.reading_pairs().is_err());
    assert!(ordinary.select_reading(&[MEMBER]).is_err());
    assert!(ordinary.reading.is_empty());

    assert!(stripped(LONG).contains(&stripped(SHORT)));
    assert!(!LONG.contains(SHORT));

    let mut state = reading_state();
    for kind in [Kind::Complement, Kind::Condition] {
        state.roots.get_mut(&ROOT).unwrap()[0].1 = kind;
        let preview = state.reading_pairs().unwrap();
        assert_eq!(preview["job"], json!(state.job));
        assert_eq!(preview["digest"], json!("fake-reading-edition"));
        let pairs = preview["pairs"].as_array().unwrap();
        assert_eq!(pairs.len(), 1);
        let pair = &pairs[0];
        assert_eq!(pair["page"], json!(34));
        assert_eq!(pair["kind"], kind.label());
        assert_eq!(pair["quote"], json!(SHORT));
        let side = |id: usize| {
            json!({
                "id": id,
                "name": state.item(id).name,
                "detail": state.claims[&id].detail,
                "conditions": state.item(id).conditions,
                "measure": state.item(id).measure,
            })
        };
        assert_eq!(pair["root"], side(ROOT));
        assert_eq!(pair["member"], side(MEMBER));
        assert!(pair["root"]["measure"].is_null());
        assert!(pair["member"]["measure"].is_null());
    }

    // The shorter original quote can belong to the root as well.
    let mut flipped = reading_state();
    flipped.input.candidates[2].evidence[0].quote = SHORT.into();
    flipped.input.candidates[3].evidence[0].quote = LONG.into();
    let preview = flipped.reading_pairs().unwrap();
    assert_eq!(preview["pairs"][0]["quote"], json!(SHORT));
    assert_eq!(preview["pairs"][0]["root"]["id"], json!(ROOT));
}

#[test]
fn select_reading_replaces_choice_atomically_and_merges_parallel() {
    let mut state = reading_state();
    assert!(state.reading.is_empty());
    assert!(!state.parallel(MEMBER));
    assert!(!state.parallel(ROOT));

    let mut inherited = reading_state();
    inherited.edition.as_mut().unwrap().parallel.insert(MEMBER);
    assert!(inherited.parallel(MEMBER));
    assert!(inherited.reading.is_empty());

    state.select_reading(&[MEMBER]).unwrap();
    assert_eq!(state.reading, BTreeSet::from([MEMBER]));
    assert!(state.parallel(MEMBER));
    assert!(!state.parallel(ROOT));
    assert!(!state.edition.as_ref().unwrap().parallel.contains(&MEMBER));

    for ids in [
        vec![MEMBER, MEMBER],
        vec![ROOT],
        vec![ROOT, MEMBER],
        vec![MEMBER, 0],
        vec![MEMBER, 99],
        vec![2],
        vec![7],
    ] {
        assert!(state.select_reading(&ids).is_err(), "{ids:?}");
        assert_eq!(state.reading, BTreeSet::from([MEMBER]));
    }

    let mut fresh = reading_state();
    assert!(fresh.select_reading(&[ROOT, MEMBER]).is_err());
    assert!(fresh.reading.is_empty());

    state.select_reading(&[]).unwrap();
    assert!(state.reading.is_empty());
    assert!(!state.parallel(MEMBER));

    state.select_reading(&[MEMBER]).unwrap();
    let status = state.status().unwrap();
    assert!(status.get("reading").is_none());
    assert!(status.get("pairs").is_none());
    assert!(!status.to_string().contains("beta"));
}

#[test]
fn reading_rejects_members_without_an_exact_witnessed_same_passage() {
    let cases: Vec<(&str, fn(&mut State))> = vec![
        ("same run", |state| {
            state.input.candidates[3].run = "fake-main".into();
        }),
        ("cross page", |state| {
            state.input.candidates[3].page = 35;
            state
                .input
                .shared
                .insert((35, hash(stripped(SHORT).as_bytes())));
        }),
        ("concatenated quotes", |state| {
            state.input.candidates[2].evidence[0].quote = "alpha gamma".into();
            let mut second = state.input.candidates[2].evidence[0].clone();
            second.id = "fake-concat".into();
            second.quote = "delta beta".into();
            state.input.candidates[2].evidence.push(second);
            state.claims.get_mut(&ROOT).unwrap().refs = vec![1, 2];
            state.input.candidates[3].evidence[0].quote = "gamma delta".into();
            state.input.shared.clear();
            state
                .input
                .shared
                .insert((34, hash(stripped("gamma delta").as_bytes())));
        }),
        ("qualified root evidence", |state| {
            state.input.candidates[2].evidence[0].relation = "qualifies".into();
        }),
        ("qualified member evidence", |state| {
            state.input.candidates[3].evidence[0].relation = "qualifies".into();
        }),
        ("unreferenced evidence", |state| {
            let mut extra = state.input.candidates[2].evidence[0].clone();
            extra.id = "fake-unreferenced".into();
            extra.quote = "unrelated alpha".into();
            state.input.candidates[2].evidence.push(extra);
            state.claims.get_mut(&ROOT).unwrap().refs = vec![2];
        }),
        ("empty root quote", |state| {
            state.input.candidates[2].evidence[0].quote = "\u{3000}\n".into();
            state.input.shared.insert((34, hash(b"")));
        }),
        ("empty member quote", |state| {
            state.input.candidates[3].evidence[0].quote = "\u{3000}\n".into();
            state.input.shared.insert((34, hash(b"")));
        }),
        ("no containment", |state| {
            state.input.candidates[3].evidence[0].quote = "unrelated member".into();
            state.input.shared.clear();
            state
                .input
                .shared
                .insert((34, hash(stripped("unrelated member").as_bytes())));
        }),
        ("no witness", |state| {
            state.input.shared.clear();
        }),
        ("witness on another page", |state| {
            state.input.shared.clear();
            state
                .input
                .shared
                .insert((35, hash(stripped(SHORT).as_bytes())));
        }),
        ("already parallel", |state| {
            state.edition.as_mut().unwrap().parallel.insert(MEMBER);
        }),
        ("outline hold", |state| {
            state.edition.as_mut().unwrap().held.insert(MEMBER);
        }),
        ("risked member", |state| {
            state.risks.insert(MEMBER, "合成隔离".into());
        }),
        ("held member", |state| {
            state.holds.insert(MEMBER);
        }),
    ];
    for (name, mutate) in cases {
        let mut state = reading_state();
        mutate(&mut state);
        let preview = state.reading_pairs().unwrap();
        assert!(
            preview["pairs"].as_array().unwrap().is_empty(),
            "{name}: {preview}"
        );
        let mut copy = state.clone();
        assert!(copy.select_reading(&[MEMBER]).is_err(), "{name}");
        assert!(copy.reading.is_empty(), "{name}");
    }

    for kind in [
        Kind::Duplicate,
        Kind::History,
        Kind::Conflict,
        Kind::Insufficient,
    ] {
        let mut state = reading_state();
        state.roots.get_mut(&ROOT).unwrap()[0].1 = kind;
        no_reading_pairs(&state);
        let mut copy = state.clone();
        assert!(copy.select_reading(&[MEMBER]).is_err());
        assert!(copy.reading.is_empty());
    }

    let mut split = reading_state();
    let total = split.input.candidates.len();
    let extra = split.claims[&MEMBER].clone();
    split.claims.insert(MEMBER + total, extra);
    no_reading_pairs(&split);
    assert!(split.select_reading(&[MEMBER]).is_err());
    assert!(split.select_reading(&[MEMBER + total]).is_err());
    assert!(split.reading.is_empty());
}
