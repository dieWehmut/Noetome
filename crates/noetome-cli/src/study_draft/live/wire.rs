use super::*;
use crate::extraction_api_wire::{
    chat_candidate_value, chat_metadata, strict_json, valid_chat_usage,
};
use crate::production_budget::DRAFT_OUTPUT;

pub(super) const ENDPOINT: &str = "https://ai-ext.diesw.tech/v1/chat/completions";
const MODEL: &str = "DeepSeek-Flash";
pub(super) const RESPONSE_LIMIT: usize = 1 << 20;

const REVIEW: &str = r#"独立核对教材。每行[编号,物理页,概念,原主张,限定,量值,证据数组]，证据为[关系,逐字原文]。逐条对照全部原文，穷尽拆成1至3个主张。只答 {"ticket":"照抄","items":[[编号,[[裁决,对象,关系,宾语,中文详解,[证据序号],逐字短引,疑点]]]]}。每个编号恰一次，单条也保留双层数组。
只有所引supports完整支持原主张的全部信息及详解且无风险才能用ok。逐项核实对象、关系、语境、条件、单位、电荷、例外、否定和必要英文。定位正确不等于支持。错列、漏字、仅部分支持、疑似编造缩写或需要常识补全时用weak，禁止删掉不支持部分来通过。数字、单位或量值用number，公式或电荷用formula，依赖图表用visual，矛盾用conflict，无关用unrelated。非ok也须写具体疑点，其余字符串可空，序号可用[]。
ok先选短词，再写句子。对象、宾语优先各照抄原主张中连续2至6字，不改字，不拼接。对象限概念或原主张连续2至18字，宾语限原主张或所引supports连续2至20字。关系用简短谓语。详解面向学生，直接用自然中文讲清知识，逐字包含所选对象和宾语，至少20个汉字，建议35至65个汉字。沿用原主张和原文术语，保留限定、例外、否定和已有且有据的缩写。禁止审核说明、“对象为”“宾语为”“与原文一致”等元话语。禁止编造英文或取首字母造缩写，例如原主张有GPS且原文也有才照抄GPS，没有就不写。证据序号从1起不重复，合计覆盖每条证据。短引连续照抄所引supports中能支持主张的原文，至少8字符，保留大小写、空格和标点。疑点填空串。
无关句法例，勿照搬。原主张“月光是月球表面反射的太阳光。”，单项为[7,[["ok","月光","是反射的","太阳光","太阳光照到月球表面后被反射，反射出来的太阳光就是月光。",[1],"Moonlight is sunlight reflected from the lunar surface.",""]]]。"#;

pub(super) struct Prepared {
    pub request: BudgetRequest,
    pub body: Vec<u8>,
    pub stage: &'static str,
    pub digest: String,
    pub ticket: String,
}

pub(super) fn prepare(work: &Path, state: &State, number: u32, id: &str) -> Result<Prepared> {
    build(work, state, number, id, false)
}

pub(super) fn legacy_trial(work: &Path, state: &State, id: &str) -> Result<Prepared> {
    check(
        state.revision == 0 && state.reviewed == 0,
        "旧提示仅限首发回放",
    )?;
    build(work, state, 1, id, true)
}

fn build(work: &Path, state: &State, number: u32, id: &str, legacy: bool) -> Result<Prepared> {
    let request = state.next()?.ok_or("作业已完成")?;
    let instruction = request.body["messages"][0]["content"]
        .as_str()
        .ok_or("缺少投影契约")?;
    let hint = match request.stage {
        "review" if legacy => {
            "每个编号形如[编号,[[...]]]，即使只有一条主张也不能少一层数组。短引选连续原文，不改大小写、标点或空格。存在量值、公式、电荷、图示或证据不确实时直接写非ok与具体疑点。"
        }
        "review" => REVIEW,
        "coordinate" => {
            r#"只用各行首列的整数ID。每组一个根和至少一个其他成员，根不列入成员，所有根与成员全局互斥，不串组。形如[7,[[9,"condition","同一过程适用条件有别"]]]。依据用6至24个汉字。仅原主张、对象、关系、宾语和全部限定完全相同才能用duplicate。摘要可能截断，同题异义不要合并，同对象的不同事实保留为complement，条件有别用condition。无法确认同一身份就独立，无组返回groups空数组。"#
        }
        "plan" => {
            "仅首列整数是规范ID，可能不连续，页码和组内数量均非ID。第二项数组合计恰好覆盖所有输入ID各一次，每组含自己的代表，不能补回已归并成员。第一组前置为空，其余仅列1至6个不同的更早主题代表，不能引用自身或普通成员。形如[[7,[7,9],[]],[12,[11,12],[7]]]。按前提和条件组织，检查末组不落单。"
        }
        _ => return Err("非本轮授权用途".into()),
    };
    let instruction = if request.stage == "review" && !legacy {
        PREAMBLE
    } else {
        instruction
    };
    let system = format!("{instruction}{hint}完整照抄ticket（含点号及后缀），只输出紧凑JSON。");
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
    payload["messages"][0]["content"] = json!(system);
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
    state.clone().process(state.apply_action(), &bytes)?;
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
