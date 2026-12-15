use super::*;

fn positive(value: &Value) -> Result<usize> {
    let page = number(value)?;
    check(page > 0, "页码必须为正整数")?;
    Ok(page)
}

impl Snapshot {
    pub(in crate::study_draft) fn physical_pages(&self) -> Result<BTreeSet<usize>> {
        let mut pages = BTreeSet::new();
        // Only synthetic fixtures omit the authorized run and page index.
        #[cfg(test)]
        if self.sources.is_empty() {
            for unit in &self.units {
                pages.insert(positive(&unit["page"])?);
            }
            for candidate in &self.candidates {
                check(candidate.page > 0, "页码必须为正整数")?;
                pages.insert(candidate.page);
            }
            check(!pages.is_empty(), "缺少物理页")?;
            return Ok(pages);
        }
        let mut index = BTreeMap::new();
        for source in &self.sources {
            let run = source["run"].as_str().ok_or("来源缺少运行")?;
            let entries = source["pages"].as_array().ok_or("来源缺少页列表")?;
            check(
                !run.is_empty() && !entries.is_empty(),
                "来源运行或页列表为空",
            )?;
            for entry in entries {
                let page = positive(&entry["page"])?;
                let sha = entry["sha"]
                    .as_str()
                    .filter(|s| !s.is_empty())
                    .ok_or("来源页缺少指纹")?;
                check(index.insert((run, page), sha).is_none(), "同运行来源页重复")?;
                pages.insert(page);
            }
        }
        check(!pages.is_empty(), "缺少物理页")?;
        for rows in [&self.units, &self.attempts, &self.rejected] {
            for row in rows {
                let run = row["run"].as_str().ok_or("记录缺少运行")?;
                let page = positive(&row["page"])?;
                let ok = index.contains_key(&(run, page));
                check(ok, "记录页码不在来源内")?;
            }
        }
        for candidate in &self.candidates {
            let key = (candidate.run.as_str(), candidate.page);
            let found = index.get(&key).ok_or("候选页码不在来源内")?;
            check(*found == candidate.page_sha, "候选原页指纹不符")?;
        }
        Ok(pages)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn candidate(run: &str, page: usize, page_sha: &str) -> Candidate {
        serde_json::from_value(
            json!({"run": run, "page": page, "page_sha": page_sha, "unit": "",
            "request": "", "ordinal": 0, "atom": "", "concept": "", "name": "", "text": "",
            "kind": "", "conditions": [], "measure": null, "evidence": []}),
        )
        .unwrap()
    }
    fn source(run: &str, pages: &[(usize, &str)]) -> Value {
        let mut list = Vec::new();
        for &(page, sha) in pages {
            list.push(json!({"page": page, "sha": sha}));
        }
        json!({"run": run, "pages": list})
    }
    #[test]
    fn sources_define_scope_including_blank_pages_and_merge_runs() {
        let mut input = Snapshot::default();
        input.sources = vec![
            source("a", &[(34, "a34"), (35, "a35")]),
            source("b", &[(35, "b35"), (36, "b36"), (37, "b37")]),
        ];
        input.units = vec![json!({"run": "a", "page": 34, "status": "failed"})];
        input.attempts = vec![json!({"run": "b", "page": 36, "state": "failed"})];
        input.rejected = vec![json!({"run": "a", "page": 35})];
        input.candidates = vec![candidate("a", 34, "a34"), candidate("b", 36, "b36")];
        let got = input.physical_pages().unwrap();
        assert_eq!(got, BTreeSet::from([34, 35, 36, 37]));
    }

    #[test]
    fn sources_reject_bad_page_scope() {
        let base = || {
            let mut input = Snapshot::default();
            input.sources = vec![source("a", &[(1, "s1")])];
            input
        };
        for pages in [&[(1, "s1"), (1, "s1")][..], &[(0, "s0")][..]] {
            let mut input = base();
            input.sources[0] = source("a", pages);
            assert!(input.physical_pages().is_err());
        }
        for invalid in [json!([]), json!([{"page": 1}]), json!([{"sha": "s1"}])] {
            let mut missing = base();
            missing.sources[0]["pages"] = invalid;
            assert!(missing.physical_pages().is_err());
        }
        for candidate in [candidate("a", 1, "other"), candidate("a", 2, "s1")] {
            let mut input = base();
            input.candidates = vec![candidate];
            assert!(input.physical_pages().is_err());
        }
        let mut outside = base();
        outside.units = vec![json!({"run": "a", "page": 2})];
        assert!(outside.physical_pages().is_err());
        outside.units = vec![];
        outside.attempts = vec![json!({"run": "b", "page": 1})];
        assert!(outside.physical_pages().is_err());
        outside.attempts = vec![];
        outside.rejected = vec![json!({"run": "a", "page": 2})];
        assert!(outside.physical_pages().is_err());
    }

    #[test]
    fn synthetic_scope_uses_units_and_candidates_only() {
        let mut input = Snapshot::default();
        input.units = vec![json!({"page": 3}), json!({"page": 4})];
        input.candidates = vec![candidate("a", 4, ""), candidate("b", 5, "")];
        input.attempts = vec![json!({"run": "a", "page": 99})];
        input.rejected = vec![json!({"run": "a", "page": 98})];
        assert_eq!(input.physical_pages().unwrap(), BTreeSet::from([3, 4, 5]));
        assert!(Snapshot::default().physical_pages().is_err());
        let mut zero = Snapshot::default();
        zero.units = vec![json!({"page": 0})];
        assert!(zero.physical_pages().is_err());
    }
}
