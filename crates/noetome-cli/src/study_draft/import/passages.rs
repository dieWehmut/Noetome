use super::*;

#[derive(Default)]
pub(super) struct Pages {
    pages: BTreeMap<usize, BTreeMap<&'static str, String>>,
}

impl Pages {
    pub(super) fn add(&mut self, run: &'static str, page: usize, text: &str) -> Result<()> {
        check(page > 0, "页码必须为正整数")?;
        let runs = self.pages.entry(page).or_default();
        check(!runs.contains_key(run), "同运行同页原文重复")?;
        check(runs.len() < 2, "同页超过两个运行")?;
        runs.insert(run, normalized_quote(text));
        Ok(())
    }

    pub(super) fn finish(self, data: &mut Snapshot) {
        data.shared.clear();
        let mut checked = BTreeSet::new();
        for candidate in &data.candidates {
            let Some(runs) = self.pages.get(&candidate.page) else {
                continue;
            };
            if runs.len() != 2 || !runs.contains_key(candidate.run.as_str()) {
                continue;
            }
            for evidence in &candidate.evidence {
                if evidence.relation != "supports" {
                    continue;
                }
                let quote = normalized_quote(&evidence.quote);
                if quote.is_empty() || !checked.insert((candidate.page, quote.clone())) {
                    continue;
                }
                if runs.values().all(|text| unique(text, &quote)) {
                    data.shared.insert((candidate.page, hash(quote.as_bytes())));
                }
            }
        }
    }
}

// Advance by one Unicode scalar to include overlapping matches. A second
// occurrence, even within the first, disqualifies this support.
fn unique(text: &str, needle: &str) -> bool {
    let (Some(first), Some(start)) = (needle.chars().next(), text.find(needle)) else {
        return false;
    };
    !text[start + first.len_utf8()..].contains(needle)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn candidate(run: &str, page: usize, evidence: &[(&str, &str)]) -> Candidate {
        let evidence: Vec<Value> = evidence
            .iter()
            .enumerate()
            .map(|(index, (relation, quote))| {
                json!({
                    "id": index.to_string(),
                    "start": 0,
                    "end": 0,
                    "quote": quote,
                    "relation": relation
                })
            })
            .collect();
        serde_json::from_value(json!({
            "run": run, "page": page, "page_sha": "", "unit": "", "request": "",
            "ordinal": 0, "atom": "", "concept": "", "name": "", "text": "", "kind": "",
            "conditions": [], "measure": null, "evidence": evidence
        }))
        .unwrap()
    }

    #[test]
    fn duplicate_run_page_is_rejected() {
        let mut pages = Pages::default();
        pages.add("a", 1, "same").unwrap();
        assert!(pages.add("a", 1, "same").is_err());
        pages.add("b", 1, "same").unwrap();
        assert!(pages.add("c", 1, "same").is_err());
    }

    #[test]
    fn unicode_whitespace_is_removed_on_both_sides() {
        let mut pages = Pages::default();
        pages.add("a", 4, "甲\u{3000}乙\n丙").unwrap();
        pages.add("b", 4, "甲\u{00a0}乙丙").unwrap();
        let mut data = Snapshot::default();
        data.candidates = vec![candidate("a", 4, &[("supports", "甲 乙 丙")])];
        pages.finish(&mut data);
        assert_eq!(
            data.shared,
            BTreeSet::from([(4, hash("甲乙丙".as_bytes()))])
        );
    }

    #[test]
    fn overlapping_or_repeated_occurrences_do_not_mark() {
        let mut pages = Pages::default();
        pages.add("a", 1, "aaa").unwrap();
        pages.add("b", 1, "aaa").unwrap();
        pages.add("a", 2, "ab").unwrap();
        pages.add("b", 2, "ab ab").unwrap();
        let mut data = Snapshot::default();
        data.candidates = vec![
            candidate("a", 1, &[("supports", "aa")]),
            candidate("a", 2, &[("supports", "ab")]),
        ];
        pages.finish(&mut data);
        assert!(data.shared.is_empty());
    }

    #[test]
    fn mark_requires_same_page_and_both_runs_exactly_once() {
        let mut pages = Pages::default();
        pages.add("a", 7, "共同 原文").unwrap();
        pages.add("b", 7, "共同原文").unwrap();
        pages.add("a", 8, "只在一页").unwrap();
        pages.add("b", 8, "别的内容").unwrap();
        pages.add("a", 9, "单独运行").unwrap();
        let mut data = Snapshot::default();
        data.candidates = vec![
            candidate("a", 7, &[("supports", "共同原文")]),
            candidate("a", 8, &[("supports", "只在一页")]),
            candidate("c", 7, &[("supports", "共同原文")]),
            candidate("a", 9, &[("supports", "单独运行")]),
            candidate("a", 10, &[("supports", "共同原文")]),
        ];
        pages.finish(&mut data);
        assert_eq!(
            data.shared,
            BTreeSet::from([(7, hash("共同原文".as_bytes()))])
        );
    }

    #[test]
    fn empty_and_non_support_evidence_do_not_mark() {
        let mut pages = Pages::default();
        pages.add("a", 1, "abc").unwrap();
        pages.add("b", 1, "abc").unwrap();
        let mut data = Snapshot::default();
        data.candidates = vec![
            candidate("a", 1, &[("supports", "")]),
            candidate("a", 1, &[("supports", " \u{3000}\n")]),
            candidate("a", 1, &[("contradicts", "abc")]),
        ];
        pages.finish(&mut data);
        assert!(data.shared.is_empty());
    }

    #[test]
    fn shared_metadata_does_not_change_serialization() {
        let mut data = Snapshot::default();
        data.candidates = vec![candidate("a", 1, &[("supports", "共同原文")])];
        let before = serde_json::to_value(&data).unwrap();
        let mut pages = Pages::default();
        pages.add("a", 1, "共同原文").unwrap();
        pages.add("b", 1, "共同原文").unwrap();
        pages.finish(&mut data);
        assert_eq!(data.shared.len(), 1);
        assert_eq!(serde_json::to_value(&data).unwrap(), before);
        let back: Snapshot = serde_json::from_value(before).unwrap();
        assert!(back.shared.is_empty());
    }
}
