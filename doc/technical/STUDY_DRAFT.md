# 待审学习草稿 v1

入口为 `noetome_cli::study_draft`，CLI 与桌面共用。只接受 Berg 主运行 `210dde0b-2f51-4012-8ed5-d2ed64325b9b`（物理页 34 至 56）及可选重叠运行 `aeedb009-610b-41fc-b73c-7fbf6e133965`（34 至 38）。`import.rs` 的授权表固定四库 SHA-256；SQLite 只用 `mode=ro&immutable=1`，核对封存页修订、原单元、请求、回执、可解析响应和入库对象。只对账已选历史 IR，不重读整书 PDF，不读取配置，不重试旧失败。重叠候选独立入列，只有协调决策可归并。

```text
noetome draft init <新私有工作目录> <主项目> <主run> [<重叠项目> <重叠run>]
noetome draft status|next|identities <工作目录>
noetome draft apply|correct <工作目录> <响应.json>
noetome draft undo <工作目录> <当前head>
noetome draft export|verify <工作目录> <隔离Vault>
```

`draft.sqlite` 保存版本化输入和只追加的响应事件，`draft.v1` 固定初始摘要。每次重开校验并重放；不要修改、单独搬移文件或混用协议版本。工作目录须私有、可信、单写者；哈希防误改，不提供第三方签名。`next` 不改状态；完成后为 `null`。`apply` 提交一个事务，失败不推进。CLI 文件与库的字节输入均为 UTF-8 JSON，最多 128 KiB：`{"job":"原job","digest":"原digest","reply":{"ticket":"原ticket",…}}`。票据必须由模型照抄，不得由客户端代填。原文和候选均是不可信数据。

## Windows 生产通道（仅 B20-R02）

`study_draft::live::{status, pause, recheck, run}` 与 `draft live` 共用；`run(work, main, overlap, limit, resume)` 仅供受控子进程执行。桌面应复用同一个私有工作目录和 CLI 凭据桥，不把凭据、模型响应或可编辑的请求体交给前端。不要用 `apply`、`correct`、`undo` 手改尚需继续外发的作业。原 `compile run` 参数集不变。

Windows PowerShell 示例（**含付费操作**）。本轮授权已给出。主代理先核对离线结果及预算，再由受控入口试发。`$exe` 是可信原生 CLI，`$work` 为仓库和原项目外**新**目录，`$main`、`$overlap` 为两次已核准的原项目目录，`$dpapi` 为既有外部 DPAPI 文件路径；均用本机盘符绝对路径。只在首次执行 `init`，已初始化的作业直接查询状态。

```powershell
& $exe draft init $work $main 210dde0b-2f51-4012-8ed5-d2ed64325b9b $overlap aeedb009-610b-41fc-b73c-7fbf6e133965
& $exe draft live status $work $main $overlap
$worker = @{ Binary=$exe; CredentialFile=$dpapi; Work=$work; MainProject=$main; OverlapProject=$overlap }
& .\scripts\invoke_compile_credential.ps1 @worker -DraftLive run -Limit 1
```

查看退出码和 `live status`，核验试发结果后再选用以下独立命令。当前作业尚无经重验的正式单次实发回执时，`trial_required=true`，`run` 和 `resume` 均只接受 `-Limit 1`；预留、发送许可或暂停不解除首发限制。`Limit` 为此次命令最多尝试次数（1 至 48），不是新额度。遇错即停，不自动重发。暂停在下次发放发送许可前生效，已在途的单次调用继续完成结算。`resume` 是明确同意在未完成处以**新尝试**继续，可能再次计费。

```powershell
& .\scripts\invoke_compile_credential.ps1 @worker -DraftLive run -Limit 5
& $exe draft live pause $work
& $exe draft live status $work $main $overlap
& $exe draft live recheck $work $main $overlap
& .\scripts\invoke_compile_credential.ps1 @worker -DraftLive resume -Limit 1 -PauseRevision $observedRevision
```

- `$observedRevision` 取自用户确认时同一工作目录、同一作业的 `live status` 或 `live pause` 返回的 `pause_revision`，包括未暂停时的 `0`。桌面在点击时固定该值，排队后不重新取值。仅 `resume` 接受 `-PauseRevision`，桥接为 CLI 末尾的 `--pause-revision <非负十进制整数>`。未传时以 CLI 校验工作目录后的首次只读快照为准，早于四库重验、预算回放和执行锁；首次读取遇锁即停，不能覆盖子进程启动前的排队时间。
- `draft.sqlite` 的独立 `live_control` 记录不改草稿事件、`head` 或内容 `revision`。无记录且无旧标记时版本为 0。`pause` 不等待 `live.lock`，每次提交都置暂停并递增版本，包括重复暂停。`resume` 先核对传入版本，取得执行锁并通过回放检查后，再在同一写事务内比对版本并仅清除匹配的暂停，清除也递增版本。版本变化就停止，不新增预留，须重新确认。清除后到达的暂停仍由预留前和发送许可前的检查拦截；已预留但未获许可的尝试保持未决。
- 旧空文件 `live.pause` 在无控制记录时视作已暂停的版本 1，匹配恢复或再次暂停先提交控制记录，再移除旧标记。非空或异常标记拒绝处理；新旧记录并存时禁止继续，停用旧版后重新执行 `pause` 再核对。不要混用新旧执行器。
- `status`、`recheck` 不取凭据、不调用模型。重开时按两组原始指纹重建快照，逐字比对工作库输入。464 个可解析候选中 454 个入库，22 批核对后仅对未隔离主张协调，再对规范索引编排。只从原件和生产账本绑定的回执重建 `next`，不接受外部请求体、伪造快照、离线事件或其他工作目录副本。目录身份参与尝试票据，勿搬移、替换、跨版本续跑。只允许一个执行者。
- 本轮只 `BudgetAuthority::open` 本机 `%LOCALAPPDATA%/Noetome/model-services/tangmao-deepseek.usage.json`。核对已批准的 `SHA256(authority_id + ":" + baseline_sha256)` 与 331 条非本轮尝试，不迁移、不重置。固定 `run_id=B20-R02`，`unit_id=job`，`attempt_no` 为作业内递增尝试号。预留与原余额共用同一事务，各目录合计最多 48 次、500000 Token。每次按最终 UTF-8 字节数 + 1024 + 8192 预留。有效 usage 按实际计，内容不合格也记账；未知及未结算均保留整笔和次数。
- 本轮计量与内容验收分开。仅对无凭据回显、完整收到、各层无重复键的严格 JSON 核对顶级 `usage`。`prompt_tokens`、`completion_tokens`、`total_tokens` 必须是非负整数，前两项相加不得溢出且须等于第三项。HTTP 错误、缺 `id` 或 `model`、响应格式或内容不合格均不抹去有效计量，也不允许应用响应。截断、重复键或三项核对失败按未知占额；未超限但输入为零或用量明细校验失败也按未知占额。
- 输入超过最终请求字节数 + 1024、输出超过 8192 或总量超过预留，任一成立即须按三项实耗结算，记录 `usage_overrun`，不应用响应。即使明细异常或输入为 0、输出为 8193 也不得降为未知或未结算。账本重放据此标记 `budget.request_overrun=true`，本轮所有作业 `blocked=true`、`available_tokens=0`，禁止新预留和发放已有预留的发送许可；重启、换作业或 `resume` 均不解除。
- `budget.calls` 是本轮所有预留次数，包括未发完的尝试；`reserved_tokens` 是历次预留之和，不是实际占用。`known_tokens + unknown_tokens + pending_tokens` 为当前占用，`remaining_calls`、`remaining_tokens` 为本轮剩余；未超限时 `available_tokens` 取本轮余额和原累计余额 `cumulative_remaining_tokens` 的较小值。`next_reservation` 是下一次最终请求的保守预留，`forecast` 仍是离线估计，不作放行依据。`attempts` 只列当前作业的阶段、摘要、传输结果和计量。`resume_required` 表示暂停或上次失败；`recheck_required` 表示已正式结算而尚未提交最后一个投影事件，先 `recheck` 重验并补写，不重扣。`unsealed` 无正式回执，仅占额，不从本地文件补造结算。
- 唯一出口 `https://ai-ext.diesw.tech/v1/chat/completions`，模型 `DeepSeek-Flash`，`reasoning_effort=none`、`enable_thinking=false`、`thinking.type=disabled`。复用受控单次传输，60 秒，禁代理、重定向、隐式重试。DPAPI 只注入子进程 `NOETOME_DIESW_API_KEY`。请求和回包过凭据回显检查；回显不保存响应、预留保持未知。工作目录 `live-<请求UUID>` 保存 `request-body.json`、`receipt.json`、可保存时的 `response.bin`。账本只绑定摘要、身份与用量。
- 正式响应必须是单选择、`finish_reason=stop`、有效计量及严格 JSON，须照抄包含独立尝试后缀的完整 ticket。允许仅包裹整个内容的 JSON 代码围栏及首部 BOM；不补票据、不补候选。核对编号完整时，局部结构或逐字证据错误可整条降为 `weak` 隔离；整批无有效结构、重复键、错票或不完整编排均停止。原始响应不改写。`ready` 后沿用 `draft export` 和 `draft verify`，仍须人工验收。

### 生产提示更新与旧首批补核

新发请求只在生产通道替换提示，保持离线请求摘要、票据算法和发送字段不变。预留按最终请求字节重新计算。仅在重放作业第一次尝试时允许重建旧版核对提示。完整请求（含 SHA-256 与预留量）、请求原件、回执、用量和投影事件均须通过原有校验。新增语义风险不改变历史信封、回执的 `isolated_invalid` 或事件链头。当前 `isolated` 按新规则重算。

旧版首发已接受且 `ok` 主张含核对说明时，`live status` 在原 22 批之外显示一次待补核的首批。`status` 和 `recheck` 均不发送。用户手动继续后，先用新提示核对原首批全部候选，计入同一作业、调用次数和累计额度。补核成功后追加 `revisit` 事件，整体替换首批主张、拆分槽位和风险，再进入原第二批。缺检查点时仍由 `recheck` 从正式回执补写该事件。补核预留后即耗用这次机会，失败或未结算时保留原计量和隔离，停止并等待用户确认恢复。恢复后按原后续批次继续。新作业、仍含核对说明的补核结果均不会触发再次补核。

核对先从原主张选短词，优先连续 2 至 6 字。详解须逐字包含对象和宾语，至少 20 个汉字，建议 35 至 65 个汉字，直接解释知识并保留语境、条件、例外及否定。只允许完整支持的主张用 `ok`。规则隔离核对说明、缺少逐字支持的短引、仅在其他证据关系中出现的原文宾语及无据英文。英文按连续 ASCII 字母区分大小写比对原主张或所引 `supports`，原主张中已有的多字母大写缩写还须在所引 `supports` 和详解中独立出现。命中部分词语无法证明整条语义成立，仍需人工复核。

### 多行证据与正式解释复核

正式通道遇到跨行、多个证据或长片段时，按候选给原文行编号。模型只返回所引行号和其中一个关键行号。程序将这些行号映射回原证据序号，拒绝重复、越界或来自未引用行的关键行，再从原件恢复该行，保留空格、换行和字节范围。只在重放旧回执时接受与原请求全文哈希匹配的旧协议。单行短证据仍可直接逐字引用。

普通核对后，只为技术性失败的单主张安排一次补核。最多八批，每批最多十八条，按原始编号取证。已收录、冲突、量值与其他高风险项不能自动补核。正式作业进入和离开补核时均停下等待再次启动。新事件追加到原作业，先前回执、失败计次和余额不变。

使用编号证据的作业在协调前将拟入正文的解释与其支持证据逐一复核。每批最多三十六条，响应只能保留或隔离，不能增补正文。复核结束后再次启动才会协调。所有阶段均计入同一生产窗口，以正式状态中的实际预留和结算为准。全文、类型、量值、条件完全一致且未拆分的候选有相同等价类编号。归并仍需明确的协调结论和依据。自动复核不代表人工签署或正式科学验收。

## Windows 安装版桌面操作

1. 进入「任务中心 → 主题草稿」。旁边的「整理资料与章节」保留原流程。无需在「项目」中打开原库。粘贴主项目目录（34–56 页）、同章重叠项目目录（34–38 页）和私有草稿工作目录的本机盘符绝对路径。两个项目均选含 `.noetome-compile` 和 `.noetome-corpus` 的根目录。
2. 首次用「初始化草稿」创建新目录。续作粘贴相同的三个路径，选「打开已有草稿」。初始化后核验失败也请保留工作目录，排除原因后重新打开。打开和「查看状态」只核验来源、检查点、正式回执与本轮额度，不发送模型请求。修改任一来源或工作路径后需重新打开。目录应私有，位于项目、仓库、产品配置、安装目录和 Vault 之外，新目录的父目录须已存在。
3. 核对云端模型、预留和余额后，明确点击「开始核对」才会付费试发，首次限 1 次。有正式单次回执后，可选「本次批数」再点「继续核对」。每次操作有独立上限，任何失败立即停止。计数区分本作业与全轮，有回执的实发数只统计已正式结算的单次调用，未决预留仍占额。
4. 执行时可点「暂停核对」，切页后仍有暂停和返回入口。在途请求允许结算。暂停或失败后核实结果，点「恢复核对」才会发起新尝试。若提示缺检查点，用「复核检查点」从正式回执恢复。请勿同时用其他进程操作同一工作目录。
5. 正式作业编排完成且检查点齐全后，填入全新的隔离目录，点「导出主题草稿」。保留导出路径，在 Obsidian 打开前点「复验导出」检查文件、链接和证据。导出通过仍待人工复核，不证明科学正确性。离线投影不能在此作为正式作业导出。

桌面沿用 `compile_control`，旧整理使用原字符串操作。草稿使用独立的 `study_draft` 枚举。初始化和打开固定为 `B20-R02`，后续请求绑定上次核验的主路径、重叠项目、工作目录与作业。发送前重新核验完整状态，每份状态只接受一次启动。`resume` 原样传递点击时可见的十进制暂停版本，含 `0`，`run` 不传版本。执行期间每 8 秒最多读取一次本地 `draft status`，显示启动前的额度快照。暂停独立于执行锁。执行结束后等待已提交的暂停返回，再核验 `live status`。核验失败时保留旧进度显示并禁止继续发送或导出。

正式通道使用当前用户 `%LOCALAPPDATA%/Noetome`，隔离配置 `NOETOME_DESKTOP_DATA_ROOT` 下不会回退访问生产服务。发送前核对相邻载荷清单、CLI 和两个受控脚本的字节，安装目录须来自可信安装包。清单摘要用于发现漂移，不能替代外部安装包和载荷验收。生产凭据只由既有 Windows 桥读取，前端无法指定凭据、账本、命令行、模型或请求体。安装版仍需原生验证，离线测试使用模拟调用。

## 离线投影请求与回包

`Request` 提供 `job,digest,stage,ticket,body,reserve,timeout_seconds`。`body` 是不含模型名的聊天请求，包含系统契约和用户 JSON `{"ticket":…, "rows":…}`。后续受控调用方应先核实真实来源、模型、额度和请求身份，再绑定最终请求字节；单次最多 8192 输出、60 秒。收到完整成功响应后，向 `request.envelope(content)` 传入未经重编码的 `message.content`，再 `apply(work, &bytes)`。本层不联网、不结算、不证明传输或模型身份，始终显示 `offline_unverified` 和人工待审。`reserve` 为当前紧凑请求 UTF-8 字节数 + 1024 + 输出上限；`forecast` 只计单轮无重试，协调与编排各预留一次（请求体上限 54000、34000 字节）。实际接入按最终字节另算，重试或更正重排另计，超限停止；本层不授予任何调用额度。

- `review`：每批最多 21 条、连续三页窗口，候选数组累计最多 11500 字节。`rows` 每项 `[编号,物理页,概念,原主张,全部限定,量值,[[证据关系,逐字原文]]]`。回 `items:[[编号,[[裁决,对象,关系,宾语,中文详解,[证据序号],原文短引,疑点]]]]`，编号恰一次，每项 1 至 3 条主张，证据从 1 开始。`ok` 要求引自 `supports`；`number/formula/conflict/visual/weak/unrelated` 必须写疑点。缺证、限定风险或任一子主张不安全会隔离整个候选；结构检查不代替独立语义判断。
- `coordinate` 只列未隔离主张。回 `groups:[[主ID,[[成员ID,类型,中文依据]]]]`，未列者独立。根和成员 ID 全局互斥。类型 `duplicate/complement/condition/history/conflict/insufficient`。仅原主张、对象、关系、宾语和全部限定完全相同才允许 `duplicate`，保留一个解释和全部来源。后两类整组隔离。`identities` 给出当前关系、原名、原子与稳定 ID。`correct` 以 `digest=head,ticket=manual` 提交完整替换组，移出即拆分。`undo` 撤销最近一次更正。两者均使旧编排失效。
- `plan`：回 `topics:[[代表ID,[有序规范ID],[前置代表ID]]]`，只引用已核对知识，规范 ID 恰好覆盖一次，前提必须在先。输出只接受 ID，不接受改写正文。

导出目标必须全新，父目录已存在。暂存目录实读校验成功才发布。`verify` 以当前投影复算文件并检查块、链接、来源和唯一详解，拒绝新增、缺失或修改的文件，应在 Obsidian 创建配置前执行。正文至少覆盖已存候选的 10%，不同详解数至少为候选数的 5%，这是防空壳工程下限，不是学科质量门槛。风险、失败、未入库分母及原文随隔离 Vault 导出，按私有资料保管。
