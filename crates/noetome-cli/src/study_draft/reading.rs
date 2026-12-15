//! Optional reading choices never enter the saved outline or coordination.
//! A shared passage is a reason to compare two phrasings, not a verdict of
//! equivalence. Only explicit selections move a detail to the source index.
use super::*;
use organize::Kind;

struct Pair<'a> {
    root: usize,
    member: usize,
    kind: Kind,
    quote: &'a str,
}

impl State {
    pub(super) fn parallel(&self, key: usize) -> bool {
        self.reading.contains(&key)
            || self
                .edition
                .as_ref()
                .is_some_and(|ed| ed.parallel.contains(&key))
    }

    fn supports(&self, key: usize) -> Vec<(&str, String)> {
        let item = self.item(key);
        self.claims[&key]
            .refs
            .iter()
            .filter_map(|index| {
                let proof = item.evidence.get(index.checked_sub(1)?)?;
                if proof.relation != "supports" {
                    return None;
                }
                let normalized = import::normalized_quote(&proof.quote);
                (!normalized.is_empty()).then_some((proof.quote.as_str(), normalized))
            })
            .collect()
    }

    // Original outlines use containment alone. For new choices the shorter
    // quote must also have exactly one location on each full page. Keep the
    // longest qualifying witness for the preview, never join evidence slots.
    pub(super) fn passage_quote(&self, root: usize, member: usize, unique: bool) -> Option<&str> {
        let left = self.item(root);
        let right = self.item(member);
        if left.page != right.page || left.run == right.run {
            return None;
        }
        let first = self.supports(root);
        let second = self.supports(member);
        let mut best = None;
        let mut longest = 0;
        for a in &first {
            for b in &second {
                let (short, long) = if a.1.len() <= b.1.len() {
                    (a, b)
                } else {
                    (b, a)
                };
                let len = short.1.chars().count();
                if len > longest
                    && long.1.contains(&short.1)
                    && (!unique
                        || self
                            .input
                            .shared
                            .contains(&(left.page, hash(short.1.as_bytes()))))
                {
                    best = Some(short.0);
                    longest = len;
                }
            }
        }
        best
    }

    fn options(&self) -> Result<Vec<Pair<'_>>> {
        let edition = self.edition.as_ref().ok_or("需要已核验的本地提纲")?;
        let total = self.input.candidates.len();
        let whole = |id: usize| {
            (1..=total).contains(&id)
                && self.claims.contains_key(&id)
                && !self.claims.contains_key(&(id + total))
                && !self.risks.contains_key(&id)
                && !self.holds.contains(&id)
                && !edition.held.contains(&id)
        };
        let mut pairs = Vec::new();
        for (&root, members) in &self.roots {
            if !whole(root) {
                continue;
            }
            for &(member, kind, _) in members {
                if matches!(kind, Kind::Complement | Kind::Condition)
                    && whole(member)
                    && !edition.parallel.contains(&member)
                    && let Some(quote) = self.passage_quote(root, member, true)
                {
                    pairs.push(Pair {
                        root,
                        member,
                        kind,
                        quote,
                    });
                }
            }
        }
        pairs.sort_by_key(|pair| (self.item(pair.root).page, pair.root, pair.member));
        Ok(pairs)
    }

    pub(super) fn reading_pairs(&self) -> Result<Value> {
        let edition = self.edition.as_ref().ok_or("需要已核验的本地提纲")?;
        let side = |id| {
            let item = self.item(id);
            json!({"id":id,"name":item.name,"detail":self.claims[&id].detail,
                "conditions":item.conditions,"measure":item.measure})
        };
        let pairs = self
            .options()?
            .into_iter()
            .map(|pair| {
                json!({"page":self.item(pair.root).page,"kind":pair.kind.label(),
                "quote":pair.quote,"root":side(pair.root),"member":side(pair.member)})
            })
            .collect::<Vec<_>>();
        Ok(json!({"job":self.job,"digest":edition.digest,"pairs":pairs}))
    }

    pub(super) fn select_reading(&mut self, ids: &[usize]) -> Result<()> {
        check(ids.len() <= self.input.candidates.len(), "对读选择数量不符")?;
        let requested: BTreeSet<_> = ids.iter().copied().collect();
        let available: BTreeSet<_> = self.options()?.iter().map(|pair| pair.member).collect();
        check(
            requested.len() == ids.len() && requested.is_subset(&available),
            "对读选择有重复或已不可用，请重新查看同段对读",
        )?;
        self.reading = requested;
        Ok(())
    }
}
