use super::*;
use serde_json::json;

fn atlas() -> Result<Snapshot> {
    book("atlas")?.snapshot("atlas")
}

fn rejects(mutate: impl FnOnce(&mut Snapshot)) {
    let mut snapshot = atlas().expect("atlas snapshot");
    mutate(&mut snapshot);
    assert!(bind(&snapshot).is_err());
}

#[test]
fn bind_accepts_exact_snapshot_and_plain_default() {
    let snapshot = atlas().expect("atlas snapshot");
    assert!(bind(&snapshot).expect("bind atlas").is_some());
    assert!(bind(&Snapshot::default()).expect("bind default").is_none());
}

#[test]
fn bind_rejects_page_fingerprint_and_text_changes() {
    rejects(|snapshot| snapshot.sources[0]["pages"][0]["sha"] = json!("tampered"));
    rejects(|snapshot| snapshot.sources[0]["pages"][0]["text"] = json!("tampered"));
}

#[test]
fn bind_rejects_source_swap_and_candidate_reordering() {
    rejects(|snapshot| {
        assert!(snapshot.sources.len() >= 2);
        snapshot.sources.swap(0, 1);
    });
    rejects(|snapshot| {
        assert!(snapshot.candidates.len() >= 2);
        snapshot.candidates.swap(0, 1);
    });
}

#[test]
fn bind_rejects_forged_receipt() {
    rejects(|snapshot| snapshot.attempts[0]["receipt"] = json!({"forged": true}));
}

#[test]
fn bind_rejects_cleared_scope_marker_with_simulated_attempts() {
    rejects(|snapshot| {
        for source in &mut snapshot.sources {
            let scope = source["scope"].as_object_mut().expect("scope object");
            assert!(scope.remove("kind").is_some());
            assert!(scope.remove("example").is_some());
        }
        assert!(
            snapshot
                .attempts
                .iter()
                .any(|attempt| attempt.get("simulated").is_some())
        );
    });
}

#[test]
fn book_rejects_paths_filenames_and_unknown_codes() {
    for key in [
        "fixtures/study-chapters-v1/atlas.json",
        "atlas.json",
        "unknown",
    ] {
        assert!(book(key).is_err(), "accepted {key}");
    }
}
