use super::*;

/// Keep atom order without copying a claim or its evidence into every group.
pub(super) fn group<'a>(
    concepts: &'a [Value],
    atoms: &'a [Value],
    precise: bool,
) -> Result<BTreeMap<&'a str, Vec<&'a Value>>, ProjectError> {
    let mut buckets: BTreeMap<&'a str, Vec<&'a Value>> = BTreeMap::new();
    for concept in concepts {
        let concept_id = field_nonempty_str(concept, "concept_id")?;
        if buckets.insert(concept_id, Vec::new()).is_some() {
            return Err(integrity(format!("概念索引重复：{concept_id}。")));
        }
    }

    let mut atom_ids = BTreeSet::new();
    for atom in atoms {
        let atom_id = field_nonempty_str(atom, "atom_id")?;
        if !atom_ids.insert(atom_id) {
            return Err(integrity(format!("原子索引重复：{atom_id}。")));
        }
        let concept_ids = field_array(atom, "concept_ids")?;
        if concept_ids.is_empty() {
            return Err(integrity(format!("原子没有概念关联：{atom_id}。")));
        }
        let mut seen = BTreeSet::new();
        for raw_id in concept_ids {
            let Some(concept_id) = raw_id.as_str() else {
                return Err(integrity(format!("原子概念关联不是字符串：{atom_id}。")));
            };
            if !seen.insert(concept_id) {
                if precise {
                    return Err(integrity(format!("原子概念关联重复：{atom_id}。")));
                }
                continue;
            }
            let Some(bucket) = buckets.get_mut(concept_id) else {
                return Err(integrity(format!("原子引用未知概念：{concept_id}。")));
            };
            bucket.push(atom);
        }
    }

    Ok(buckets)
}
