//! The two older layouts remain read-only. Choose one complete set of
//! files from the manifest before comparing bytes or following any links.
use super::*;

const PHYSICAL: &str = "physical_pages_v1";
const CLAIMS: &str = "claim_links_v1";

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Layout {
    Flat,
    RiskPages,
    Guide,
}

impl Layout {
    pub(super) fn current(state: &State) -> Self {
        if state.edition.is_some() {
            Self::Guide
        } else {
            Self::Flat
        }
    }

    pub(super) fn read(state: &State, manifest: &Value) -> Result<Self> {
        check(
            manifest.get("local_outline").is_some() == state.edition.is_some(),
            "本地编排标记不符",
        )?;
        if state.reading.is_empty() {
            check(manifest.get("reading").is_none(), "草稿含未选择的对读项")?;
        } else {
            let edition = state.edition.as_ref().ok_or("对读选择缺少本地提纲")?;
            check(
                manifest["page_guide"] == CLAIMS
                    && manifest["reading"]
                        == json!({"version":1,"digest":edition.digest,"parallel":state.reading}),
                "对读选择与草稿不符",
            )?;
        }
        match (
            state.edition.is_some(),
            manifest.get("risk_layout"),
            manifest.get("page_guide"),
        ) {
            (_, None, None) => Ok(Self::Flat),
            (true, Some(risk), None) if risk == PHYSICAL => Ok(Self::RiskPages),
            (true, Some(risk), Some(guide)) if risk == PHYSICAL && guide == CLAIMS => {
                Ok(Self::Guide)
            }
            _ => Err("未知或混用的学习草稿版式".into()),
        }
    }

    // Before the guide, coverage was computed from units. A blank page with
    // no unit must not invalidate an export made by either historic renderer.
    pub(super) fn legacy_view(state: &State) -> Result<std::borrow::Cow<'_, State>> {
        let mut view = std::borrow::Cow::Borrowed(state);
        let units = Self::unit_pages(state)?;
        let edition = state.edition.as_ref().ok_or("缺本地编排")?;
        if edition.missing_pages.iter().any(|p| !units.contains(p)) {
            let copy = view.to_mut().edition.as_mut().ok_or("缺本地编排")?;
            copy.missing_pages.retain(|p| units.contains(p));
        }
        Ok(view)
    }

    pub(super) fn unit_pages(state: &State) -> Result<BTreeSet<usize>> {
        state
            .input
            .units
            .iter()
            .map(|unit| {
                Ok(usize::try_from(
                    unit["page"].as_u64().ok_or("缺少单元页码")?,
                )?)
            })
            .collect()
    }

    pub(super) fn stamp(self, manifest: &mut Value) {
        if self != Self::Flat {
            manifest["risk_layout"] = json!(PHYSICAL);
        }
        if self == Self::Guide {
            manifest["page_guide"] = json!(CLAIMS);
        }
    }
}
