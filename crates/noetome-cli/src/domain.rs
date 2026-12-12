//! Shared knowledge values and structural rules, independent of input producers.
//!
//! Callers validate source bindings, evidence bytes and review policy separately.
//! Passing these rules does not grant scientific verification or publication.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

macro_rules! model {
    ($name:ident { $($field:ident : $kind:ty),* $(,)? }) => {
        #[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
        #[serde(deny_unknown_fields)]
        pub struct $name { $(pub $field: $kind),* }
    };
}

macro_rules! enumeration {
    ($name:ident { $($variant:ident),* $(,)? }) => {
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
        #[serde(rename_all = "snake_case")]
        pub enum $name { $($variant),* }
    };
}

enumeration!(AtomKind {
    Definition,
    Statement,
    ComparisonValue
});
// The historical reviewed variant remains part of the existing wire contract.
// Its interpretation belongs to the caller's review policy, not this module.
enumeration!(Verification {
    FixtureReviewed,
    Unverified
});
enumeration!(ValueStatus {
    Known,
    Unknown,
    NotApplicable
});
enumeration!(EvidenceRelation {
    Supports,
    Refutes,
    Qualifies
});

model!(Concept {
    concept_id: String,
    revision: u64,
    canonical_name: String,
    aliases: Vec<String>,
    needs_full_explanation: bool,
});

model!(KnowledgeAtom {
    atom_id: String,
    revision: u64,
    kind: AtomKind,
    concept_ids: Vec<String>,
    content: String,
    qualifiers: Vec<String>,
    evidence_links: Vec<EvidenceLink>,
    required: bool,
    verification: Verification,
    value_status: ValueStatus,
});

model!(EvidenceLink {
    evidence_id: String,
    relation: EvidenceRelation
});
model!(Issue { rule_id: String, object_refs: Vec<String>, message: String });

impl Issue {
    pub fn new(rule: &str, refs: Vec<String>, message: &str) -> Self {
        Self {
            rule_id: rule.into(),
            object_refs: refs,
            message: message.into(),
        }
    }
}

/// Structural identifier syntax only; persistent identity policies are separate.
pub fn is_id(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 128
        && value.as_bytes()[0].is_ascii_alphanumeric()
        && value
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'_' || byte == b'-')
}

pub fn is_sha(value: &str) -> bool {
    value.len() == 64
        && value
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
}

pub fn nonempty(value: &str) -> bool {
    !value.trim().is_empty() && !value.contains('\0')
}

#[cfg(test)]
thread_local! {
    pub(crate) static LEGACY_PLAIN_TEXT: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Flat formulas only: 1–8 real element symbols, optional counts 1–99 (ASCII
/// or subscript), and one optional terminal charge. No valence inference.
/// A lone neutral symbol with or without a number is too close to a label.
fn formula_charge(formula: &str) -> Option<bool> {
    const ELEMENTS: [&str; 118] = [
        "H", "He", "Li", "Be", "B", "C", "N", "O", "F", "Ne", "Na", "Mg", "Al", "Si", "P", "S",
        "Cl", "Ar", "K", "Ca", "Sc", "Ti", "V", "Cr", "Mn", "Fe", "Co", "Ni", "Cu", "Zn", "Ga",
        "Ge", "As", "Se", "Br", "Kr", "Rb", "Sr", "Y", "Zr", "Nb", "Mo", "Tc", "Ru", "Rh", "Pd",
        "Ag", "Cd", "In", "Sn", "Sb", "Te", "I", "Xe", "Cs", "Ba", "La", "Ce", "Pr", "Nd", "Pm",
        "Sm", "Eu", "Gd", "Tb", "Dy", "Ho", "Er", "Tm", "Yb", "Lu", "Hf", "Ta", "W", "Re", "Os",
        "Ir", "Pt", "Au", "Hg", "Tl", "Pb", "Bi", "Po", "At", "Rn", "Fr", "Ra", "Ac", "Th", "Pa",
        "U", "Np", "Pu", "Am", "Cm", "Bk", "Cf", "Es", "Fm", "Md", "No", "Lr", "Rf", "Db", "Sg",
        "Bh", "Hs", "Mt", "Ds", "Rg", "Cn", "Nh", "Fl", "Mc", "Lv", "Ts", "Og",
    ];
    let unsigned = formula.strip_suffix(['+', '-', '−', '⁺', '⁻']);
    let mut body = match unsigned {
        Some(base) => base
            .strip_suffix(['¹', '²', '³', '⁴', '⁵', '⁶', '⁷', '⁸', '⁹'])
            .unwrap_or(base),
        None => formula,
    };
    let mut terms = 0;
    while !body.is_empty() {
        let width = 1 + usize::from(body.as_bytes().get(1).is_some_and(u8::is_ascii_lowercase));
        let (symbol, tail) = body.split_at_checked(width)?;
        if terms == 8 || !ELEMENTS.contains(&symbol) {
            return None;
        }
        terms += 1;
        body = match tail.chars().next() {
            Some('0' | '₀') => return None,
            Some('1'..='9') => tail.trim_start_matches(|digit: char| digit.is_ascii_digit()),
            Some('₁'..='₉') => tail.trim_start_matches(|digit| matches!(digit, '₀'..='₉')),
            _ => tail,
        };
        if tail[..tail.len() - body.len()].chars().count() > 2 {
            return None;
        }
    }
    (terms > 0 && (unsigned.is_some() || terms > 1)).then_some(unsigned.is_some())
}

/// Only two adjacent, non-nested groups of at most 32 UTF-8 bytes each.
/// At least one must carry a charge; never extend the exception to a chain.
fn concentration_bracket(value: &str, open: usize, close: usize) -> bool {
    #[cfg(test)]
    if LEGACY_PLAIN_TEXT.get() {
        return false;
    }
    const MAX_BYTES: usize = 32;
    let left = &value[open + 1..close];
    if left.len() > MAX_BYTES || value[..open].ends_with(['\\', ']']) {
        return false;
    }
    let Some(right) = value[close + 1..].strip_prefix('[') else {
        return false;
    };
    let Some(end) = right
        .bytes()
        .take(MAX_BYTES + 1)
        .position(|byte| byte == b']')
    else {
        return false;
    };
    !right[end + 1..].starts_with(['[', ']'])
        && matches!(
            (formula_charge(left), formula_charge(&right[..end])),
            (Some(true), Some(_)) | (Some(_), Some(true))
        )
}

/// plain-text-v1 forbids hidden content and undeclared links or images.
/// Single brackets and mathematical comparisons remain ordinary text.
pub fn plain_text(value: &str) -> bool {
    if value
        .chars()
        .any(|character| character.is_control() && !matches!(character, '\n' | '\t'))
        || value.contains("%%")
        || value.contains("[[")
        || value.contains("![")
        || value.as_bytes().windows(2).any(|pair| {
            pair[0] == b'<' && (pair[1].is_ascii_alphabetic() || b"/!?".contains(&pair[1]))
        })
    {
        return false;
    }
    let mut depth = 0_usize;
    let mut open = 0;
    for (offset, bracket) in value.match_indices(['[', ']']) {
        if bracket == "[" {
            if depth == 0 {
                open = offset;
            }
            depth += 1;
            continue;
        }
        let rest = value[offset + 1..].trim_start();
        if rest.starts_with('(')
            || rest.starts_with(':')
            || (rest.starts_with('[')
                && (depth != 1 || !concentration_bracket(value, open, offset)))
        {
            return false;
        }
        depth = depth.saturating_sub(1);
    }
    !value.match_indices('<').any(|(offset, _)| {
        value[offset + 1..]
            .split_once('>')
            .is_some_and(|(inside, _)| {
                inside.contains('@') && !inside.chars().any(char::is_whitespace)
            })
    })
}

fn add(issues: &mut Vec<Issue>, rule: &str, refs: &[&str], message: &str) {
    issues.push(Issue::new(
        rule,
        refs.iter().map(|reference| (*reference).into()).collect(),
        message,
    ));
}

fn id_counts<'a>(ids: impl Iterator<Item = &'a str>) -> BTreeMap<&'a str, usize> {
    let mut counts = BTreeMap::new();
    for id in ids {
        *counts.entry(id).or_insert(0) += 1;
    }
    counts
}

/// Identity, revision, plain-text and unique-reference rules only.
/// Evidence validity and required/support/review policies belong to the caller.
pub fn validate_basics<'a>(
    concept_entries: &[Concept],
    evidence_ids: impl Iterator<Item = &'a str>,
    atom_entries: &[&KnowledgeAtom],
) -> Vec<Issue> {
    let mut issues = Vec::new();
    let concepts = id_counts(
        concept_entries
            .iter()
            .map(|concept| concept.concept_id.as_str()),
    );
    let evidence = id_counts(evidence_ids);
    let atoms = id_counts(atom_entries.iter().map(|atom| atom.atom_id.as_str()));
    for counts in [&concepts, &evidence, &atoms] {
        for (id, count) in counts {
            if !is_id(id) || *count != 1 {
                add(
                    &mut issues,
                    "KNOWLEDGE_ID",
                    &[id],
                    "实体ID必须格式有效且在同类清单中唯一。",
                );
            }
        }
    }
    for concept in concept_entries {
        if concept.revision == 0 {
            add(
                &mut issues,
                "KNOWLEDGE_REVISION",
                &[&concept.concept_id],
                "概念修订号必须为正整数。",
            );
        }
        if !nonempty(&concept.canonical_name)
            || !plain_text(&concept.canonical_name)
            || concept
                .aliases
                .iter()
                .any(|alias| !nonempty(alias) || !plain_text(alias))
        {
            add(
                &mut issues,
                "KNOWLEDGE_CONCEPT",
                &[&concept.concept_id],
                "概念名称和每个已声明别名必须为非空明文，链接须由结构化引用声明。",
            );
        }
    }
    for atom in atom_entries {
        if atom.revision == 0 {
            add(
                &mut issues,
                "KNOWLEDGE_REVISION",
                &[&atom.atom_id],
                "原子修订号必须为正整数。",
            );
        }
        if !nonempty(&atom.content)
            || !plain_text(&atom.content)
            || atom
                .qualifiers
                .iter()
                .any(|qualifier| !nonempty(qualifier) || !plain_text(qualifier))
        {
            add(
                &mut issues,
                "KNOWLEDGE_ATOM_CONTENT",
                &[&atom.atom_id],
                "原子正文和每个已声明条件、单位或例外必须为非空明文。",
            );
        }
        let concept_refs: BTreeSet<_> = atom.concept_ids.iter().map(String::as_str).collect();
        if concept_refs.is_empty()
            || concept_refs.len() != atom.concept_ids.len()
            || concept_refs
                .iter()
                .any(|id| !is_id(id) || concepts.get(id) != Some(&1))
        {
            add(
                &mut issues,
                "KNOWLEDGE_ATOM_REFERENCE",
                &[&atom.atom_id],
                "原子概念引用必须非空、不重复且唯一解析到已有概念ID。",
            );
        }
        let mut link_refs = BTreeSet::new();
        for link in &atom.evidence_links {
            let relation = match link.relation {
                EvidenceRelation::Supports => 0u8,
                EvidenceRelation::Refutes => 1,
                EvidenceRelation::Qualifies => 2,
            };
            if !is_id(&link.evidence_id)
                || evidence.get(link.evidence_id.as_str()) != Some(&1)
                || !link_refs.insert((link.evidence_id.as_str(), relation))
            {
                add(
                    &mut issues,
                    "KNOWLEDGE_ATOM_REFERENCE",
                    &[&atom.atom_id, &link.evidence_id],
                    "原子证据关系必须唯一引用已有证据，不得重复同一关系。",
                );
            }
        }
    }
    issues
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::Value;

    #[test]
    fn existing_candidate_fields_and_enum_values_round_trip_without_extensions() {
        let payload: Value = serde_json::from_str(include_str!(
            "../../../fixtures/extraction-gateway-v1/response.json"
        ))
        .unwrap();
        for value in payload["concepts"].as_array().unwrap() {
            let concept: Concept = serde_json::from_value(value.clone()).unwrap();
            assert_eq!(serde_json::to_value(concept).unwrap(), *value);
        }
        for candidate in payload["atoms"].as_array().unwrap() {
            let value = &candidate["atom"];
            let atom: KnowledgeAtom = serde_json::from_value(value.clone()).unwrap();
            assert_eq!(serde_json::to_value(&atom).unwrap(), *value);
            assert_eq!(atom.verification, Verification::Unverified);
            let mut extra = value.clone();
            extra["published"] = Value::Bool(true);
            assert!(serde_json::from_value::<KnowledgeAtom>(extra).is_err());
            let mut missing = value.clone();
            missing.as_object_mut().unwrap().remove("verification");
            assert!(serde_json::from_value::<KnowledgeAtom>(missing).is_err());
        }
    }

    #[test]
    fn plain_text_allows_adjacent_concentration_brackets() {
        assert!(plain_text("K = [H+][OH-]/[H2O]。"));
        assert!(plain_text("[H+][OH−]/[H2O]"));
        assert!(plain_text("[Na+][Cl−]"));
        assert!(plain_text("[Na+][Cl-]"));
        assert!(plain_text("[H+] 与 [OH-] 同时存在"));
        assert!(plain_text("[H+] = [OH−] 时呈中性。"));
        assert!(plain_text("[H+][H2O]"));
        assert!(!plain_text("[幽灵][target]"));
        assert!(!plain_text("[label][target]"));
        assert!(!plain_text("[A][B]"));
        assert!(!plain_text("[A1][B]"));
        assert!(!plain_text("[A1][B2]"));
        assert!(!plain_text("[Label1][Target2]"));
        assert!(!plain_text("[H+] [x]"));
        assert!(!plain_text("[H+] [OH-]"));
        assert!(!plain_text("[H+]\n[OH-]"));
        assert!(!plain_text("[H+][OH−]: URL"));
        assert!(!plain_text("[H+][OH−](URL)"));
        assert!(!plain_text("[A1][H+][OH−]"));
        assert!(!plain_text("[H+][OH−][B2]"));
        assert!(!plain_text("[H+][OH−] [H+][OH−]"));
        assert!(!plain_text("![Na+][Cl−]"));
        assert!(!plain_text("[[H+][OH−]]"));
        assert!(!plain_text("[H+][x]"));
        assert!(!plain_text("[H+][target]"));
        assert!(!plain_text("[H+][OH−][x]"));
        assert!(!plain_text("[C6H12O6][x]"));
        assert!(!plain_text("[H+][]"));
        assert!(!plain_text("[label](https://example.com)"));
        assert!(!plain_text("[label]: https://example.com"));
        assert!(!plain_text("![alt](image.png)"));
    }

    #[test]
    fn concentration_pairs_accept_other_ions_and_mixed_notation() {
        for text in [
            "[K+][Cl-]",
            "[Ca2+][Cl−]",
            "浓度积 [Mg²⁺][SO₄²⁻]，以及 [NH₄⁺][NO3−]。",
            "[H₂O][Fe3+]",
            "[HCO₃−][C6H12O6]",
        ] {
            assert!(plain_text(text), "{text}");
        }
    }

    #[test]
    fn concentration_pairs_reject_labels_invalid_formulas_and_markdown() {
        for text in [
            "[NaCl][H₂O]",
            "[Ref2][K+]",
            "[K+][B2]",
            "[Xx2+][Cl−]",
            "[Ca2+][Zz₃−]",
            "[К+][Cl-]",
            "[K+][Cl−−]",
            "[Ca+2][Cl−]",
            "[K+][−]",
            "[K+][O₀H−]",
            "[H02+][Cl-]",
            "[C2₃+][Cl-]",
            "[H100+][Cl-]",
            "[K+][CHCHCHCHC−]",
            "[K+][Na₁₂Na₁₂Na₁₂Na₁₂−]",
            "[K+]\u{a0}[Cl−]",
            "[K+][Cl\u{200b}−]",
            "[K+][Cl-][Ca2+]",
            "[注 [K+][Cl-] 释]",
            r"\[K+][Cl-]",
            "[K+][Cl-] (url)",
            "[K+][Cl-]\n: url",
            "[K+][Cl-] 与 [说明][链接]",
            "![Mg²⁺][SO₄²⁻]",
        ] {
            assert!(!plain_text(text), "{text}");
        }
    }

    #[test]
    fn structural_validation_leaves_required_review_and_source_support_to_callers() {
        let concept = Concept {
            concept_id: "concept-1".into(),
            revision: 1,
            canonical_name: "速度".into(),
            aliases: vec![],
            needs_full_explanation: true,
        };
        let mut atom = KnowledgeAtom {
            atom_id: "atom-1".into(),
            revision: 1,
            kind: AtomKind::Statement,
            concept_ids: vec![concept.concept_id.clone()],
            content: "速度有方向。".into(),
            qualifiers: vec![],
            evidence_links: vec![],
            required: true,
            verification: Verification::Unverified,
            value_status: ValueStatus::Known,
        };
        assert!(validate_basics(&[concept.clone()], std::iter::empty(), &[&atom]).is_empty());
        assert_eq!(atom.verification, Verification::Unverified);
        atom.concept_ids.push(concept.concept_id.clone());
        let issues = validate_basics(&[concept], std::iter::empty(), &[&atom]);
        assert_eq!(issues.len(), 1);
        assert_eq!(issues[0].rule_id, "KNOWLEDGE_ATOM_REFERENCE");
    }
}
