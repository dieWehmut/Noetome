use super::*;
use serde_json::{Value, json};
use std::fs;
use std::path::{Path, PathBuf};

struct TempDir {
    root: PathBuf,
    work: PathBuf,
}

impl TempDir {
    fn new() -> Result<Self> {
        let root =
            std::env::temp_dir().join(format!("noetome-chapter-event-{}", uuid::Uuid::new_v4()));
        fs::create_dir(&root)?;
        Ok(Self {
            work: root.join("work"),
            root,
        })
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.root);
    }
}

fn state_view(state: &State) -> Result<Value> {
    Ok(json!({
        "job": &state.job,
        "revision": state.revision,
        "head": &state.head,
        "reviewed": state.reviewed,
        "batches": state.batches.len(),
        "claims": state.claims.len(),
        "risks": state.risks.len(),
        "holds": state.holds.len(),
        "previous": state.previous.len(),
        "status": state.status()?,
        "next": state.next()?,
    }))
}

fn assert_rejected(
    work: &Path,
    state: &State,
    label: &str,
    action: &str,
    bytes: &[u8],
) -> Result<()> {
    let before = state_view(state)?;
    let mut probe = state.clone();
    assert!(
        probe.process(action, bytes).is_err(),
        "{label} was accepted in memory"
    );
    assert_eq!(
        state_view(&probe)?,
        before,
        "{label} changed in-memory state"
    );

    assert!(
        store::append(work, action, bytes).is_err(),
        "{label} was committed"
    );
    let reopened = store::open(work)?;
    assert_eq!(
        state_view(&reopened)?,
        before,
        "{label} changed committed state"
    );
    Ok(())
}

#[test]
fn example_rejects_tampered_replies_and_ordinary_actions() -> Result<()> {
    let temp = TempDir::new()?;
    store::create(&temp.work, &[], book("echo")?.snapshot("echo")?)?;
    let mut seen = BTreeSet::new();
    loop {
        let state = store::open(&temp.work)?;
        let Some(req) = state.next()? else {
            assert_eq!(state.revision as usize, state.batches.len() + 2);
            break;
        };
        seen.insert(req.stage);
        let answer = state
            .chapter
            .as_ref()
            .ok_or("missing binding")?
            .answer(&state, &req)?;
        let mut reply: Value = serde_json::from_slice::<Value>(&answer)?["reply"].clone();
        // Keep the original envelope encoding, ticket, job and digest. In
        // particular, a reordered plan would pass ordinary schema validation.
        assert_eq!(reply["ticket"], req.ticket);
        assert_eq!(req.envelope(&reply.to_string())?, answer);
        let mut injected = reply.clone();
        injected["forged"] = json!(true);
        assert_rejected(
            &temp.work,
            &state,
            "injected field",
            VERSION,
            &req.envelope(&injected.to_string())?,
        )?;
        match req.stage {
            "review" => reply["items"][0][1][0][4] = json!("替换原段的无依据说法"),
            "coordinate" => reply["groups"][0][1][0][2] = json!("替换协调依据"),
            "plan" => reply["topics"][0][1].as_array_mut().unwrap().swap(0, 1),
            _ => panic!("unexpected example step"),
        }
        let changed = req.envelope(&reply.to_string())?;
        assert_ne!(changed, answer);
        assert_rejected(&temp.work, &state, req.stage, VERSION, &changed)?;
        assert_rejected(&temp.work, &state, "ordinary apply", "apply", &answer)?;
        assert_rejected(
            &temp.work,
            &state,
            "ordinary undo",
            "undo",
            state.head.as_bytes(),
        )?;
        let correction = json!({"job":state.job,"digest":state.head,"reply":reply});
        assert_rejected(
            &temp.work,
            &state,
            "correction",
            "correct",
            &serde_json::to_vec(&correction)?,
        )?;
        store::append(&temp.work, VERSION, &answer)?;
        assert_eq!(store::open(&temp.work)?.revision, state.revision + 1);
    }
    assert_eq!(seen, BTreeSet::from(["review", "coordinate", "plan"]));
    Ok(())
}

#[test]
fn unknown_claim_of_approval_cannot_vanish_during_deserialization() -> Result<()> {
    let temp = TempDir::new()?;
    let work = &temp.work;
    store::create(work, &[], book("atlas")?.snapshot("atlas")?)?;
    let state = store::open(work)?;
    let mut raw = serde_json::to_vec(&state.input)?;
    assert_eq!(raw.pop(), Some(b'}'));
    raw.extend_from_slice(br#","signed":true}"#);
    let pin = hash(&[state.job.as_bytes(), &raw].concat());
    let db = Connection::open(work.join("draft.sqlite"))?;
    db.execute(
        "UPDATE projection SET input=?,head=?",
        rusqlite::params![raw, pin],
    )?;
    drop(db);
    fs::write(work.join("draft.v1"), pin)?;
    let error = store::open(work).err().expect("accepted extra fields");
    assert!(error.to_string().contains("非标准字段"));
    Ok(())
}
