//! Lossless indexed evidence over a caller-verified, pinned source page.
use crate::project::ProjectError;
use serde_json::Value;

const MAX_ANCHOR_BYTES: usize = 128;
const MAX_SPAN_ANCHORS: usize = 4;
const MAX_SPAN_BYTES: usize = 384;

#[derive(Clone, Debug)]
pub(super) struct Anchor {
    pub start_byte: usize,
    pub end_byte: usize,
    pub text: String,
    pub bbox: Option<[f64; 4]>,
}

struct RegionHint {
    start_byte: usize,
    end_byte: usize,
    bbox: Option<[f64; 4]>,
}

pub(super) fn build(
    unit: &super::model::Unit,
    page: &serde_json::Value,
) -> Result<Vec<Anchor>, crate::project::ProjectError> {
    let page_source = match page.get("source_id") {
        None => None,
        Some(Value::String(source)) => Some(source.as_str()),
        Some(_) => {
            return Err(super::error(
                "COMPILE_EVIDENCE",
                "索引锚点的固定页 source_id 不是字符串。",
            ));
        }
    };
    if page["page_number"].as_u64() != Some(u64::from(unit.page_number))
        || page_source.is_some_and(|source| source != unit.source_id)
    {
        return Err(super::error(
            "COMPILE_EVIDENCE",
            "索引锚点的固定页身份与片段不符。",
        ));
    }
    let text = page["text"]
        .as_str()
        .ok_or_else(|| super::error("COMPILE_EVIDENCE", "索引锚点的固定页缺少原文。"))?;
    if unit.end_byte.checked_sub(unit.start_byte) != Some(unit.text.len())
        || text.get(unit.start_byte..unit.end_byte) != Some(unit.text.as_str())
    {
        return Err(super::error(
            "COMPILE_EVIDENCE",
            "索引锚点片段不是固定页的原始 UTF8 字节切片。",
        ));
    }

    // Geometry is advisory. Its failure must never change the fixed source bytes.
    let regions = aligned_regions(page, text).unwrap_or_default();
    let mut region_index = 0;
    let mut anchors = Vec::new();
    let mut start_byte = unit.start_byte;
    for line in unit.text.split_inclusive('\n') {
        let mut offset = 0;
        while offset < line.len() {
            let mut end = offset.saturating_add(MAX_ANCHOR_BYTES).min(line.len());
            while !line.is_char_boundary(end) {
                end -= 1;
            }
            if end < line.len() {
                if let Some((byte, ch)) = line[offset..end]
                    .char_indices()
                    .rev()
                    .find(|(byte, ch)| *byte >= MAX_ANCHOR_BYTES / 2 && ch.is_whitespace())
                {
                    end = offset + byte + ch.len_utf8();
                }
            }
            let piece = &line[offset..end];
            let end_byte = start_byte + piece.len();
            while region_index < regions.len() && regions[region_index].end_byte <= start_byte {
                region_index += 1;
            }
            let bbox = regions
                .get(region_index)
                .filter(|region| {
                    region.start_byte <= start_byte
                        && end_byte <= region.end_byte
                        && !piece.trim().is_empty()
                })
                .and_then(|region| region.bbox);
            anchors.push(Anchor {
                start_byte,
                end_byte,
                text: piece.into(),
                bbox,
            });
            start_byte = end_byte;
            offset = end;
        }
    }
    Ok(anchors)
}

pub(super) fn span(
    anchors: &[Anchor],
    first: u32,
    last: u32,
) -> Result<(usize, usize), ProjectError> {
    let invalid = || super::error("COMPILE_EVIDENCE", "索引证据编号或连续原文跨度无效。");
    let first = usize::try_from(first)
        .ok()
        .and_then(|value| value.checked_sub(1))
        .ok_or_else(invalid)?;
    let last = usize::try_from(last)
        .ok()
        .and_then(|value| value.checked_sub(1))
        .ok_or_else(invalid)?;
    if first > last || last >= anchors.len() {
        return Err(super::error(
            "COMPILE_EVIDENCE",
            "索引证据编号反序或超出固定锚点范围。",
        ));
    }
    if last - first >= MAX_SPAN_ANCHORS {
        return Err(super::error(
            "COMPILE_EVIDENCE",
            "索引证据超过四个连续锚点。",
        ));
    }
    let selected = anchors.get(first..=last).ok_or_else(invalid)?;
    if selected.len() > 1 && selected.len() == anchors.len() {
        return Err(super::error(
            "COMPILE_EVIDENCE",
            "索引证据不能用多个锚点覆盖整个片段。",
        ));
    }
    let start = selected[0].start_byte;
    let mut end = start;
    let mut bytes = 0usize;
    let mut has_text = false;
    for anchor in selected {
        if anchor.start_byte != end
            || anchor.start_byte >= anchor.end_byte
            || anchor.end_byte.checked_sub(anchor.start_byte) != Some(anchor.text.len())
            || anchor.text.len() > MAX_ANCHOR_BYTES
        {
            return Err(invalid());
        }
        bytes = bytes.checked_add(anchor.text.len()).ok_or_else(invalid)?;
        if bytes > MAX_SPAN_BYTES {
            return Err(super::error("COMPILE_EVIDENCE", "索引证据超过 384 字节。"));
        }
        end = anchor.end_byte;
        has_text |= !anchor.text.trim().is_empty();
    }
    if !has_text {
        return Err(super::error(
            "COMPILE_EVIDENCE",
            "索引证据不能只有空白原文。",
        ));
    }
    Ok((start, end))
}

fn aligned_regions(page: &Value, text: &str) -> Option<Vec<RegionHint>> {
    let regions = page["regions"].as_array()?;
    // PDF text pages historically mark only prose blocks as kind=text, while OCR
    // pages keep MinerU's own block labels (title, list, table, ...). Try the
    // historical subset first, then the exact non-empty sequence that produced
    // the saved page text.
    let preferred = regions
        .iter()
        .filter(|region| region["kind"].as_str() == Some("text"))
        .collect::<Vec<_>>();
    align_regions(page, text, &preferred)
        .or_else(|| align_regions(page, text, &regions.iter().collect::<Vec<_>>()))
}

fn align_regions(page: &Value, text: &str, regions: &[&Value]) -> Option<Vec<RegionHint>> {
    let regions = regions
        .iter()
        .copied()
        .filter(|region| {
            region["text"]
                .as_str()
                .is_some_and(|value| !value.is_empty())
        })
        .collect::<Vec<_>>();
    let mut hints = Vec::with_capacity(regions.len());
    let mut cursor = 0usize;
    for (index, region) in regions.iter().enumerate() {
        if index > 0 {
            let next = cursor.checked_add(1)?;
            if text.get(cursor..next) != Some("\n") {
                return None;
            }
            cursor = next;
        }
        let region_text = region["text"].as_str()?;
        let content_end = cursor.checked_add(region_text.len())?;
        if text.get(cursor..content_end) != Some(region_text) {
            return None;
        }
        // The joining LF belongs to the preceding region for a line-inclusive anchor.
        let end_byte = if index + 1 < regions.len() {
            content_end.checked_add(1)?
        } else {
            content_end
        };
        hints.push(RegionHint {
            start_byte: cursor,
            end_byte,
            bbox: if region_text.trim().is_empty() || region.get("bbox_scope").is_some() {
                None
            } else {
                region_bbox(region, page)
            },
        });
        cursor = content_end;
    }
    (cursor == text.len()).then_some(hints)
}

fn region_bbox(region: &Value, page: &Value) -> Option<[f64; 4]> {
    let values = region["bbox"]
        .as_array()
        .filter(|values| values.len() == 4)?;
    let mut bbox = [0.0; 4];
    for (target, value) in bbox.iter_mut().zip(values) {
        *target = value.as_f64().filter(|value| value.is_finite())?;
    }
    // Preserve the corpus coordinate tolerance without repairing the saved geometry.
    if bbox[0] < -0.01 || bbox[1] < -0.01 || bbox[2] <= bbox[0] || bbox[3] <= bbox[1] {
        return None;
    }
    for (field, edge) in [("width_pt", bbox[2]), ("height_pt", bbox[3])] {
        if let Some(value) = page.get(field) {
            let limit = value
                .as_f64()
                .filter(|value| value.is_finite() && *value > 0.0)?;
            if edge > limit + 0.01 {
                return None;
            }
        }
    }
    Some(bbox)
}
