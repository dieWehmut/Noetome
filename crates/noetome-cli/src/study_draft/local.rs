//! Optional local editorial layer. It never appends to the signed projection,
//! substitutes for a transport response, or changes the send policy.
use super::*;

pub(super) const FILE: &str = "local-outline.v1.json";
type Topic = (usize, String, Vec<usize>, Vec<usize>);

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Outline {
    version: u32,
    job: String,
    head: String,
    groups: Vec<(usize, Vec<Member>)>,
    topics: Vec<Topic>,
    #[serde(default)]
    hold: Vec<(usize, String)>,
    #[serde(default)]
    parallel: Vec<usize>,
}

#[derive(Clone, Serialize)]
pub(super) struct Edition {
    pub digest: String,
    pub titles: BTreeMap<usize, String>,
    pub confirmed_packets: usize,
    pub total_packets: usize,
    pub confirmed_groups: usize,
    pub held: BTreeSet<usize>,
    pub parallel: BTreeSet<usize>,
    pub missing_pages: Vec<usize>,
}

impl State {
    pub(super) fn parallel(&self, key: usize) -> bool {
        self.edition
            .as_ref()
            .is_some_and(|ed| ed.parallel.contains(&key))
    }

    // This only moves a second phrasing into the source index, never
    // deletes it. The outline must explicitly select an existing member.
    fn same_passage(&self, left_id: usize, right_id: usize) -> bool {
        let left = self.item(left_id);
        let right = self.item(right_id);
        if left.page != right.page || left.run == right.run {
            return false;
        }
        let quotes = |key: usize| {
            let item = self.item(key);
            self.claims[&key]
                .refs
                .iter()
                .filter_map(|index| {
                    let proof = &item.evidence[index - 1];
                    if proof.relation != "supports" {
                        return None;
                    }
                    let quote = proof
                        .quote
                        .chars()
                        .filter(|ch| !ch.is_whitespace())
                        .collect::<String>();
                    (!quote.is_empty()).then_some(quote)
                })
                .collect::<Vec<_>>()
        };
        let left_quotes = quotes(left_id);
        let right_quotes = quotes(right_id);
        left_quotes.iter().any(|left_quote| {
            right_quotes.iter().any(|right_quote| {
                left_quote.contains(right_quote) || right_quote.contains(left_quote)
            })
        })
    }

    pub(super) fn edition_summary(&self) -> Value {
        self.edition.as_ref().map_or(Value::Null,|ed|json!({
            "digest":ed.digest,"topics":ed.titles.len(),"concepts":self.roots.len(),
            "isolated":self.risks.len()+self.holds.len(),"confirmed_packets":ed.confirmed_packets,
            "total_packets":ed.total_packets
        }))
    }
}

pub(super) fn project(state: &State, bytes: &[u8]) -> Result<State> {
    let outline: Outline = serde_json::from_slice(bytes)?;
    check(
        outline.version == 1 && outline.job == state.job && outline.head == state.head,
        "本地编排与当前作业或核对版本不符",
    )?;
    check(
        state.support.complete()
            && state.reviewed == state.batches.len()
            && state.coordination.is_none()
            && state.plan.is_none()
            && state.edition.is_none(),
        "只有已复核且待协调的检查点可本地编排",
    )?;
    let parts = state.sections.as_ref().ok_or("没有待完成的协调批次")?;
    let (mut groups, confirmed_packets, total_packets) = parts.checkpoint();
    let confirmed_groups = groups.len();
    // A local addition must not collapse a different triple. Previously
    // settled decisions remain unchanged and remain attributable to their source.
    for (root, members) in &outline.groups {
        for (other, kind, _) in members {
            if *kind == organize::Kind::Duplicate {
                let a = state.claims.get(root).ok_or("无效规范主张")?;
                let b = state.claims.get(other).ok_or("无效重复主张")?;
                check(
                    a.subject == b.subject && a.relation == b.relation && a.object == b.object,
                    "本地编排不能折叠不同关系",
                )?;
            }
        }
    }
    groups.extend(outline.groups);
    let mut result = state.clone();
    result.sections = None;
    let mut held = BTreeSet::new();
    for (id, reason) in outline.hold {
        check(
            state.claims.contains_key(&id)
                && !state.risks.contains_key(&id)
                && held.insert(id)
                && review::chinese(&reason) >= 6
                && reason.len() <= 384,
            "本地疑点缺少依据或编号不符",
        )?;
        result.risks.insert(id, format!("本地待审：{reason}"));
    }
    let digest = hash(bytes);
    let ticket = format!("local-{digest}");
    result.coordinate(
        Coordination {
            ticket: ticket.clone(),
            groups,
        },
        &ticket,
    )?;
    let mut parallel = BTreeSet::new();
    for id in outline.parallel {
        let root = result
            .roots
            .iter()
            .find_map(|(&root, members)| {
                members
                    .iter()
                    .any(|m| {
                        m.0 == id
                            && matches!(m.1, organize::Kind::Complement | organize::Kind::Condition)
                    })
                    .then_some(root)
            })
            .ok_or("平行表述必须是已协调的互补或条件成员")?;
        check(
            parallel.insert(id) && result.same_passage(root, id),
            "平行表述不是两份来源中同页同段的主张",
        )?;
    }
    let mut unique = BTreeSet::new();
    let mut titles = BTreeMap::new();
    let mut topics = Vec::new();
    for (head, title, keys, prerequisites) in outline.topics {
        check(
            title == title.trim()
                && title.chars().count() <= 36
                && review::chinese(&title) >= 2
                && title.chars().all(|ch| {
                    matches!(ch, '\u{3400}'..='\u{9fff}' | ' ') || ch.is_ascii_alphanumeric()
                })
                && unique.insert(title.replace(' ', "").to_lowercase())
                && titles.insert(head, title).is_none(),
            "本地主题名不安全或重复",
        )?;
        topics.push((head, keys, prerequisites));
    }
    result.organize(
        Plan {
            ticket: ticket.clone(),
            topics,
        },
        &ticket,
    )?;
    let mut missing: BTreeSet<_> = state
        .input
        .units
        .iter()
        .filter_map(|u| u["page"].as_u64())
        .map(|p| p as usize)
        .collect();
    for (root, members) in &result.roots {
        missing.remove(&state.item(*root).page);
        for (id, _, _) in members {
            missing.remove(&state.item(*id).page);
        }
    }
    result.edition = Some(Edition {
        missing_pages: missing.into_iter().collect(),
        digest,
        titles,
        confirmed_packets,
        total_packets,
        confirmed_groups,
        parallel,
        held,
    });
    Ok(result)
}

pub(super) fn read(work: &Path, state: &State) -> Result<State> {
    let path = work.join(FILE);
    crate::compile_identity::identity(&path)?;
    project(state, &files::read(&path, MAX_REPLY)?)
}
