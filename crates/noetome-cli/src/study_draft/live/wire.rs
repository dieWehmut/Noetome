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

const NUMBERED_REVIEW: &str = r#"独立核对教材。输入每行[候选编号,物理页,概念,原主张,限定,量值,证据数组]。一条证据是[关系,[[行号,原文],...]]。每个候选独立编号，证据序号是证据在本候选数组中的顺序，从1开始。行号是原文左侧给出的整数，与证据序号不同。逐条读完原文，必要时把同一候选的各行连读，绝不补写原文。
仅返回紧凑JSON {"ticket":"照抄","items":[[候选编号,[[裁决,对象,关系,宾语,中文详解,[证据序号],关键行号,疑点]]]]}。每个候选都要有1至3条主张，各编号恰一次。不要照抄英文段落。关键行号只能选所引supports中能够直接支持解释、原文至少8字符的一行。证据序号涵盖全部相关证据，跨行也只选一个关键行号。
所有原主张信息及详解都获原文完整支持才用ok。特别检查对象、条件、例外、限定、否定、缩写。与原文无关用unrelated，部分支持、缺字或只能靠推断用weak，数字单位用number，电荷公式用formula，依赖图表用visual，矛盾用conflict。非ok写具体疑点，其他字段可空，行号填0。
ok先选原主张内各连续2至6字作为对象和宾语，关系用简短动词。面向学生写35到65字自然中文，至少20个汉字，逐字包含所选对象和宾语。保留原有且有据的术语、缩写和所有限定；不得新造英文、虚构因果，不写审核过程。疑点留空。
格式例：原主张为“月光是月球表面反射的太阳光。”证据为[["supports",[[1,"Moonlight is sunlight "],[2,"reflected from the lunar surface."]]]]。输出单项[7,[["ok","月光","来自","太阳光","太阳光照到月球表面后被反射，反射出来的太阳光就是月光。",[1],2,""]]]。"#;

const LINE_REVIEW: &str = r#"逐条对照教材英文原文核对中文候选。每行[候选ID,物理页,概念,原主张,限定,量值,证据组]。每组形如[关系,[[行号,原文],...]]。只使用行号，跨组连续，每个候选重新计数。将本候选的原文按顺序连读，不能凭常识补缺。
只答紧凑JSON {"ticket":"照抄","items":[[候选ID,[[裁决,对象,关系,宾语,中文详解,[引用行号],关键行号,疑点]]]]}。每个候选恰一次，1至3条主张，单条也要双层数组。引用行号写出所依据的各行，不重复，合计覆盖所有证据组。关键行号为引用的supports行之一，选直接支持主张且至少8字符的英文行。不要输出英文引文。
原主张和详解的全部事实都获原文完整支持才可用ok。数字、量值或单位用number，公式电荷用formula，依赖图表用visual，无关用unrelated，冲突用conflict，有遗漏、仅部分支持或不确定用weak。非ok写具体中文疑点，其他字段可空，引用填[]，关键行填0。
ok要选原主张中连续2至6字作为对象和宾语，不要改字。关系为短谓语。写自然、明确、不重复的中文解释，至少20个汉字，逐字包含对象和宾语，保留限定、条件、否定、例外与有依据的原缩写。禁止添加外部知识、自创缩写、重复同义句或写审查说明。
格式例：原主张“月光是月球表面反射的太阳光。”证据组[["supports",[[1,"Moonlight is sunlight "],[2,"reflected from the lunar surface."]]]]。单项[7,[["ok","月光","来自","太阳光","太阳光照到月球表面后被反射，反射出来的太阳光就是月光。",[1,2],2,""]]]。"#;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Format {
    Legacy,
    Quoted,
    Numbered,
    Lines,
}

pub(super) struct Prepared {
    pub thinking: bool,
    pub numbered: bool,
    line_refs: bool,
    pub request: BudgetRequest,
    pub body: Vec<u8>,
    pub stage: &'static str,
    pub digest: String,
    pub ticket: String,
}

pub(super) fn prepare(work: &Path, state: &State, number: u32, id: &str) -> Result<Prepared> {
    build(work, state, number, id, current_format(state), true)
}

/// Rebuild a v1 request with the original encoder. For newly initialized
/// projections only, bind the exact provider-managed body to a separate
/// ledger namespace. The nonce and evidence indices do not change.
pub(super) fn prepare_for_job(
    work: &Path,
    state: &State,
    number: u32,
    id: &str,
    metered: bool,
) -> Result<Prepared> {
    let mut item = prepare(work, state, number, id)?;
    if metered {
        let mut value: Value = serde_json::from_slice(&item.body)?;
        let body = value.as_object_mut().ok_or("缺少请求正文")?;
        check(
            body.remove("max_tokens") == Some(json!(DRAFT_OUTPUT)),
            "请求版本不一致",
        )?;
        item.body = serde_json::to_vec(&value)?;
        item.request.request_sha256 = hash(&item.body);
        item.request.reserved_tokens = item.body.len() as u64 + 1024 + 32_768;
        item.request.key.run_id = crate::production_budget::METERED_DRAFT_RUN.into();
    }
    Ok(item)
}

pub(super) fn prior(work: &Path, state: &State, number: u32, id: &str) -> Result<Prepared> {
    build(work, state, number, id, current_format(state), false)
}

fn current_format(state: &State) -> Format {
    if state
        .batches
        .get(state.reviewed)
        .is_some_and(Batch::needs_lines)
    {
        Format::Lines
    } else {
        Format::Quoted
    }
}

// Earlier formats can only be used during a byte-identical replay.
pub(super) fn numbered_legacy(
    work: &Path,
    state: &State,
    number: u32,
    id: &str,
) -> Result<Prepared> {
    build(work, state, number, id, Format::Numbered, false)
}
pub(super) fn quoted(work: &Path, state: &State, number: u32, id: &str) -> Result<Prepared> {
    build(work, state, number, id, Format::Quoted, false)
}

pub(super) fn legacy_trial(work: &Path, state: &State, id: &str) -> Result<Prepared> {
    check(
        state.revision == 0 && state.reviewed == 0,
        "旧提示仅限首发回放",
    )?;
    build(work, state, 1, id, Format::Legacy, false)
}

fn build(
    work: &Path,
    state: &State,
    number: u32,
    id: &str,
    format: Format,
    thinking: bool,
) -> Result<Prepared> {
    let legacy = format == Format::Legacy;
    let numbered = matches!(format, Format::Numbered | Format::Lines);
    let request = state.next()?.ok_or("作业已完成")?;
    let instruction = request.body["messages"][0]["content"]
        .as_str()
        .ok_or("缺少投影契约")?;
    let hint = match request.stage {
        "review" if legacy => {
            "每个编号形如[编号,[[...]]]，即使只有一条主张也不能少一层数组。短引选连续原文，不改大小写、标点或空格。存在量值、公式、电荷、图示或证据不确实时直接写非ok与具体疑点。"
        }
        "review" if format == Format::Lines => LINE_REVIEW,
        "review" if numbered => NUMBERED_REVIEW,
        "review" => REVIEW,
        "coordinate" if state.checking_support() && thinking => {
            "拒绝理由需有至少六个汉字，英文字母不计入汉字。原文不支持时写明缺失内容。请直接判读，不复述材料。"
        }
        "coordinate" if state.checking_support() => "",
        "coordinate" => {
            r#"只用各行首列的整数ID。每组一个根和至少一个其他成员，根不列入成员，所有根与成员全局互斥，不串组。形如[7,[[9,"condition","同一过程适用条件有别"]]]。依据用6至24个汉字。等价类相同且非零的多个来源，即使名称和谓语表述不同，也请逐一确认是否同一事实，重复的用duplicate并选其中一个为根。不同类和零号绝不可用duplicate。摘要可能截断，同题异义不要合并，同对象的不同事实保留为complement，条件有别用condition。无法确认同一身份就独立，无组返回groups空数组。"#
        }
        "plan" if state.sections.is_some() => {
            "只用rows各行首列作为本批规范ID。每个ID恰好出现一次。代表必须在本组，前置只列此前主题的代表，不能引用自身。末组不能落单。prior只用于选择前置。"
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
    if numbered {
        check(request.stage == "review", "编号证据只可用于核对")?;
        spans::encode(&mut input["rows"])?;
    }
    input["ticket"] = json!(ticket);
    payload["messages"][1]["content"] = json!(input.to_string());
    payload["messages"][0]["content"] = json!(system);
    payload["model"] = json!(MODEL);
    if thinking {
        crate::extraction_api_wire::enable_flash_max(&mut payload);
    } else {
        payload["reasoning_effort"] = json!("none");
        payload["thinking"]["type"] = json!("disabled");
        payload["enable_thinking"] = json!(false);
    }
    payload["max_tokens"] = json!(DRAFT_OUTPUT);
    let body = serde_json::to_vec(&payload)?;
    check(
        body.len() <= 56_000 && request.timeout_seconds == 60,
        "本轮请求超限",
    )?;
    Ok(Prepared {
        thinking,
        numbered,
        line_refs: format == Format::Lines,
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
        let invalid_lines = if prepared.numbered {
            spans::resolve(state, &mut reply, prepared.line_refs)?
        } else {
            0
        };
        let total = invalid_lines + Review::isolate_invalid(state, &mut reply)?;
        check(
            total < state.batches[state.reviewed].rows.len(),
            "整批没有有效回包",
        )?;
        total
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
