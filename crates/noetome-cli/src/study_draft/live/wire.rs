use super::*;
use crate::extraction_api_wire::{
    chat_candidate_value, chat_metadata, strict_json, valid_chat_usage,
};
use crate::production_budget::DRAFT_OUTPUT;

pub(super) const ENDPOINT: &str = "https://ai-ext.diesw.tech/v1/chat/completions";
const MODEL: &str = "DeepSeek-Flash";
pub(super) const RESPONSE_LIMIT: usize = 1 << 20;

pub(super) struct Prepared {
    pub request: BudgetRequest,
    pub body: Vec<u8>,
    pub stage: &'static str,
    pub digest: String,
    pub ticket: String,
}

pub(super) fn prepare(work: &Path, state: &State, number: u32, id: &str) -> Result<Prepared> {
    let request = state.next()?.ok_or("作业已完成")?;
    let hint = match request.stage {
        "review" => {
            "每个编号形如[编号,[[...]]]，即使只有一条主张也不能少一层数组。短引选连续原文，不改大小写、标点或空格。存在量值、公式、电荷、图示或证据不确实时直接写非ok与具体疑点。"
        }
        "coordinate" => {
            "只列确需归并或隔离的组；组间主ID与成员ID不可复用。依据用6至24个汉字，限定不完全相同不得判duplicate。"
        }
        "plan" => {
            "先清点全部ID。代表必须也列在本组第二项数组内。第一组前置为空，其余引用1至6个更早的代表。返回前复查无遗漏或重复。"
        }
        _ => return Err("非本轮授权用途".into()),
    };
    let nonce = hash(&serde_json::to_vec(&(
        &request.digest,
        number,
        id,
        crate::compile_identity::identity(work)?,
    ))?);
    let ticket = format!("{}.{}", request.ticket, &nonce[..16]);
    let mut payload = request.body;
    let mut input: Value = serde_json::from_str(
        payload["messages"][1]["content"]
            .as_str()
            .ok_or("缺少投影输入")?,
    )?;
    input["ticket"] = json!(ticket);
    payload["messages"][1]["content"] = json!(input.to_string());
    let instruction = payload["messages"][0]["content"]
        .as_str()
        .ok_or("缺少投影契约")?;
    payload["messages"][0]["content"] = json!(format!(
        "{instruction}{hint}完整照抄ticket（含点号及后缀），只输出紧凑JSON。"
    ));
    payload["model"] = json!(MODEL);
    payload["reasoning_effort"] = json!("none");
    payload["enable_thinking"] = json!(false);
    payload["max_tokens"] = json!(DRAFT_OUTPUT);
    let body = serde_json::to_vec(&payload)?;
    check(
        body.len() <= 56_000 && request.timeout_seconds == 60,
        "本轮请求超限",
    )?;
    Ok(Prepared {
        request: BudgetRequest {
            key: BudgetAttemptKey {
                run_id: DRAFT_RUN.to_owned(),
                unit_id: state.job.clone(),
                attempt_no: number,
                request_id: id.to_owned(),
            },
            request_sha256: hash(&body),
            reserved_tokens: body.len() as u64 + 1024 + DRAFT_OUTPUT,
        },
        body,
        stage: request.stage,
        digest: request.digest,
        ticket,
    })
}

#[derive(Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub(super) struct Transfer {
    pub status: Option<u16>,
    pub complete: bool,
    pub failure: Option<String>,
    pub provider_request_sha256: Option<String>,
}

pub(super) struct Decision {
    pub code: &'static str,
    pub usage: Option<BudgetUsage>,
    pub isolated: usize,
    pub envelope: Option<Vec<u8>>,
}

fn unwrap_json(content: &str) -> &str {
    let text = content.trim().trim_start_matches('\u{feff}').trim();
    if let Some((start, rest)) = text.split_once('\n')
        && matches!(start.trim_end(), "```json" | "```JSON" | "```")
        && let Some(inner) = rest.strip_suffix("```")
    {
        return inner.trim();
    }
    text
}

fn normalize(state: &State, prepared: &Prepared, mut reply: Value) -> Result<(Vec<u8>, usize)> {
    let echoed = reply["ticket"].as_str().ok_or("缺少票据")?;
    check(echoed == prepared.ticket, "尝试票据不符")?;
    reply["ticket"] = json!(echoed.split_once('.').ok_or("缺少尝试号")?.0);
    let isolated = if prepared.stage == "review" {
        Review::isolate_invalid(state, &mut reply)?
    } else {
        0
    };
    let request = state.next()?.ok_or("作业已完成")?;
    let bytes = request.envelope(&reply.to_string())?;
    state.clone().process("apply", &bytes)?;
    Ok((bytes, isolated))
}

fn usage_counters(raw: &Value) -> Option<BudgetUsage> {
    let usage = BudgetUsage {
        input_tokens: raw["prompt_tokens"].as_u64()?,
        output_tokens: raw["completion_tokens"].as_u64()?,
        total_tokens: raw["total_tokens"].as_u64()?,
    };
    (usage.input_tokens.checked_add(usage.output_tokens) == Some(usage.total_tokens))
        .then_some(usage)
}

pub(super) fn decide(
    state: &State,
    prepared: &Prepared,
    transfer: &Transfer,
    bytes: &[u8],
) -> Decision {
    let mut result = Decision {
        code: "transport_failed",
        usage: None,
        isolated: 0,
        envelope: None,
    };
    if transfer.failure.as_deref() == Some("credential_echo") {
        result.code = "credential_echo";
        return result;
    }
    if !transfer.complete {
        return result;
    }
    let transport_ok = transfer.status == Some(200) && transfer.failure.is_none();
    if transport_ok {
        result.code = "invalid_metadata_or_usage";
    }
    let Ok(mut raw) = strict_json(bytes) else {
        return result;
    };
    let Some(usage) = usage_counters(&raw["usage"]) else {
        return result;
    };
    if prepared.request.draft_overrun(&usage) {
        result.code = "usage_overrun";
        result.usage = Some(usage);
        return result;
    }
    if usage.input_tokens == 0 || !valid_chat_usage(&raw["usage"]) {
        return result;
    }
    let has_output = usage.output_tokens > 0;
    result.usage = Some(usage);
    if !transport_ok {
        return result;
    }
    let Ok(metadata) = chat_metadata(&raw) else {
        return result;
    };
    result.code = "invalid_service_response";
    if !has_output || metadata.model != MODEL || !raw["error"].is_null() {
        return result;
    }
    result.code = "invalid_choice_or_content";
    let Some(content) = raw["choices"][0]["message"]["content"].as_str() else {
        return result;
    };
    if content.len() > MAX_REPLY {
        return result;
    }
    raw["choices"][0]["message"]["content"] = json!(unwrap_json(content));
    let Ok(reply) = chat_candidate_value(raw.to_string().as_bytes()) else {
        return result;
    };
    result.code = "ticket_mismatch";
    if reply["ticket"] != prepared.ticket {
        return result;
    }
    result.code = "projection_rejected";
    if let Ok((bytes, isolated)) = normalize(state, prepared, reply) {
        result.code = "accepted";
        result.isolated = isolated;
        result.envelope = Some(bytes);
    }
    result
}
