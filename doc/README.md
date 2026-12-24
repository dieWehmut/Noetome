# 开发标准文件入口

本目录是 Noetome 的需求、技术、设计和执行标准入口。用户已经采纳原需求文档 D01 至 D15 的建议；按已定基线小步执行，不重复询问相同默认策略。

[桌面主题阅读](technical/CHAPTER_READING.md)可从可信的本机阅读入口打开同一份笔记，在段落或待核项中切换来源并高亮原文。两版 Obsidian 和 Windows 应用的检查见 [R12 验证](validation/B20-R12.md)。

[整章学习笔记](technical/STUDY_CHAPTER.md)复用普通 PDF 任务的保存结果，按主题编排正文，另列证据、待核项和逐项对账。见[真实运行及复验范围](validation/B20-R11.md)。

[离线主题样章](technical/STUDY_SAMPLE.md)从普通编译项目的指定页面读取保存结果。手工计划生成连续正文，按段落在独立索引查证。参见[样章核对结果](validation/B20-R10.md)。

[桌面章节对读](validation/B20-R07.md)支持点段落看原文、搜索主题与按页核对缺口。B20 的 Berg 第 1 章待审草稿可从[阅读和验收结果](validation/B20-R02.md)查看覆盖范围和缺页。新版[按页阅读](validation/B20-T02.md#按页阅读学习稿)从物理页直达主题段落和逐条引文。[手选同段对读](validation/B20-T02.md#手选同段对读的实测)可收起重合解释并逐条返回原文。恢复、停机和隔离导出按[学习草稿契约](technical/STUDY_DRAFT.md)操作。前序记录见 [T01 冻结样本](validation/assets/B20-T01/closure.md)和 [R01 生产链路](validation/B20-R01.md)。

本机打开方式见[学习草稿与隔离回滚](validation/B20-R03.md)。[更新对照演练](validation/B20-R04.md)可查看已有批注、新稿与上次生成稿，试用逐篇选择和保存意见。演练只用于独立测试副本。操作步骤及恢复限制见[托管契约](technical/MANAGED_VAULT_UPDATE_CONTRACT.md#b20-r04-计划前的人工改动)。

[多来源离线练习](technical/STUDY_DRAFT.md#多来源离线练习)提供三套原创中文样例。可从原段查看重复出处、限定条件及不同的隔离原因。首跑和修复后的差异见[样例核验](validation/B20-R05.md)。

[离线章节回读](validation/B20-T02.md#离线章节回读)按物理页或 14 条必要缺口查看连续原文、样本和关联证据。正文仅在本机的私有目录中。[无正文追踪表](validation/assets/B20-T02/text-trace.json)可按 ID 查到请求、单元、证据及实际笔记。人工签署和新运行仍待完成，继续执行第 127 次请求后的停机决定。[具名复核工作台](validation/B20-T02.md#离线工作台)支持分次填写、导出和载入未签意见。工作台、具名打印页、意见文件及回读页均须与盲审者隔离。

近期开发、最初 PRD 核验与发布安排见以下入口。[近期步骤](execution/NEXT_STEPS.md) · [B19 章节质量计划](execution/B19_CHAPTER_QUALITY_PLAN.md) · [B19 范围验证](validation/B19-T01.md) · [B19 精确证据与章节评测](validation/B19-T02.md) · [B18 核验](validation/B18-T02.md) · [Release 路线](execution/RELEASE_ROADMAP.md) · [真实缺口](execution/KNOWN_GAPS.md)

B16-T02 的真实整书来源、75份预检、32页现成OCR对照和最终同源Windows桌面/恢复结果见[本项验证](validation/B16-T02.md)。来源层与后续真实IR、整书知识编译及0.2安装闭环的边界分别保留，不以来源登记完成推定知识全部核验。

当前可亲自安装的版本见 [Noetome 0.1.0 Windows 测试版](windows/TEST_RELEASE.md)，包含固定 Release 下载、SHA256 和从离线自检到自己的 PDF 的操作步骤。按用户 2026-11-10 指令，本次以当前电脑运行实测为范围。

2026-11-09 Windows 上手实测交付按 [B15 三步](execution/B15_STEPS.md)执行：锁定环境回归、桌面资料与离线流程、完整 NSIS 安装交付。验收记录与下载产物形成后分别链接到这里。

## 开始一轮工作

1. 阅读根目录 [AGENTS.md](../AGENTS.md)。
2. 阅读 [当前状态](../dev-log/STATUS.md) 和 [待办事项](../dev-log/TODO.md)，以账本状态为准。
3. 在 [近期步骤](execution/NEXT_STEPS.md) 中找到本轮任务，只读与它相关的需求和标准。
4. 按 [工作流程](standards/WORKFLOW.md) 记录开始、实现、验证、完成及提交。

## 标准文件地图

| 文件 | 负责什么 | 何时更新 |
| --- | --- | --- |
| [产品需求](requirements/PRD.md) | 40组功能及完整产品验收边界 | 产品行为或验收范围变化 |
| [决策基线](requirements/DECISIONS.md) | D01至D15已采纳建议及执行解释 | 有依据的新决定或实验结果 |
| [已授权模型服务](requirements/MODEL_SERVICE.md) | 用户选定网关、模型、累计预算、本机凭据及复用入口 | 真实模型调用前复用；用户改变配置时更新 |
| [架构规范](technical/ARCHITECTURE.md) | 模块边界、技术方向和阶段约束 | 跨模块接口或责任变化 |
| [数据契约](technical/DATA_CONTRACTS.md) | 当前最小实体、身份、来源和版本语义 | 增加持久字段、Schema或接口 |
| [Parser sidecar 协议](technical/SIDECAR_PROTOCOL.md) | 单请求 wire、资源能力、限额与进程宿主错误 | parser 协议或生命周期边界变化 |
| [生产整书来源契约](technical/CORPUS_SOURCE_CONTRACT.md) | 真实PDF按页存储、流式获取、共享桌面/CLI、恢复及OCR适配 | B16生产资料入口或持久字段变化 |
| [生产持久编译契约](technical/PRODUCTION_COMPILE_CONTRACT.md) | 固定真实页、版本化知识、整书调度、累计预算与新Vault | B16生产IR、动态任务、预算恢复或知识导出变化 |
| [PDF 解析沙盒契约](technical/PDF_PARSE_CONTRACT.md) | 原始PDF、完整物理页、CropBox坐标、逐页UTF8及只读重查 | 文本PDF解析、定位或报告变化 |
| [PDF 来源登记契约](technical/PDF_SOURCE_CONTRACT.md) | Schema3、原始版本、独立解析尝试、复用键及缓存保护 | PDF项目登记、迁移、重解析或持久报告变化 |
| [知识抽取网关契约](technical/EXTRACTION_CONTRACT.md) | 严格候选、真实来源绑定、单请求预算、失败审计及离线fake边界 | 抽取请求、候选、provider或输出保护变化 |
| [单请求文本API契约](technical/EXTRACTION_API_CONTRACT.md) | Responses配置、外部凭据引用、预算预留、原响应及API候选报告 | 文本API、用量、HTTP故障或凭据保护变化 |
| [模型候选笔记预览](technical/EXTRACTION_PREVIEW_CONTRACT.md) | 真实片段选择、保存结果重查、共享预算和新目录待核验 Obsidian 笔记 | preview 命令、桌面资料流程或预览身份变化 |
| [有界来源知识核对](technical/EXTRACTION_REVIEW_CONTRACT.md) | 已保存候选、独立作者gold、真实来源证据及离线测量核对 | extract verify输入、判据、分母或输出保护变化 |
| [有界多来源知识协调](technical/KNOWLEDGE_COORDINATION_CONTRACT.md) | 显式身份映射、来源依据重验、重复/互补保留与待复核分母 | knowledge coordinate输入、关系或保护变化 |
| [条件与来源时间协调](technical/KNOWLEDGE_VARIANTS_CONTRACT.md) | 严格v2条件状态、来源背景、并列变体与历史先后 | 条件、时间证据、协调版本或分母变化 |
| [有据冲突与证据不足](technical/KNOWLEDGE_CONFLICTS_CONTRACT.md) | 严格v3冲突、可比较十进制、反证保留与逐原出现处理记录 | 冲突分类、证据不足、处理记录或相关分母变化 |
| [有据主动表达](technical/ACTIVE_PRESENTATION_CONTRACT.md) | 来源与协调重验、比较表/正文选择、逐格映射及新测试Vault | knowledge present、表达计划、渲染与预览报告变化 |
| [有界过程与流程表达](technical/PROCESS_FLOW_CONTRACT.md) | 独立过程来源核对、明确步骤/关系、流程图及有据文字回退 | process-review、flow、节点/边映射与目标能力变化 |
| [明确选定公式保真](technical/FORMULA_FIDELITY_CONTRACT.md) | 原始 TeX、作者语义声明、公式 PNG 区域及 MathJax/原图回退 | formula、公式源码/附件、语义及目标能力变化 |
| [明确选定图像保真](technical/IMAGE_FIDELITY_CONTRACT.md) | 原 PNG、作者手工结构声明、有限 SVG 与原图/阻断决策 | image、标签/箭头/单位/图例/空间及图像能力变化 |
| [明确扫描公式重建](technical/SCAN_FORMULA_CONTRACT.md) | 原扫描页/区域、单请求视觉识别、原响应及等价表达核对 | scan-formula、识别策略、原件映射与关键未知阻断 |
| [视觉目标兼容](technical/VISUAL_COMPATIBILITY.md) | 精确能力组合、独立运行时证据和严格流程引擎版本 | 跨版本矩阵、目标能力或渲染引擎身份变化 |
| [有限运行检查点](technical/RUN_CHECKPOINT_CONTRACT.md) | 固定六单元、独立运行日志、严格 snapshot/intent、控制与发布恢复边界 | Run字段、恢复门禁、版本失效或调度控制变化 |
| [持久请求预算](technical/REQUEST_BUDGET_CONTRACT.md) | 人工环回请求、原子预留、未知承诺、attempt结算及有限重试 | run api、预算策略/事件、传输原件或恢复门槛变化 |
| [研究候选队列](technical/RESEARCH_QUEUE_CONTRACT.md) | 三类内容划分、候选八字段、拒绝记忆与重开、归并与只追加事件 | research 动词、候选字段、状态机或控制目录布局变化 |
| [有界检索](technical/RETRIEVAL_BUDGET_CONTRACT.md) | 检索计划、预留即计入的持久预算、结果分类、七类终止理由的证据判据 | retrieve 动词、预算口径、终止理由或控制目录布局变化 |
| [章节粗对齐](technical/OUTLINE_ALIGNMENT_CONTRACT.md) | 作者包与冻结根、章节身份与概念身份、七类对齐警告判据、输出根的字节确定性 | outline 动词、警告规则、冻结根或输出根布局变化 |
| [水平与相关性筛选](technical/RELEVANCE_FILTER_CONTRACT.md) | 用户水平必要性判据、排除理由登记与正文落点、必要前提拒绝、双密度原子不减少、输出根字节确定性 | relevance 动词、理由白名单、必要性判据或输出根布局变化 |
| [同类结构一致性与导航复习](technical/STRUCTURE_NAVIGATION_CONTRACT.md) | 章节骨架与四类偏离判据、概念唯一解释位置、链接解析与转义、导航确定性生成、输出根字节确定性 | structure 动词、骨架/链接规则或输出根布局变化 |
| [小节提升与链接迁移](technical/LINK_MIGRATION_CONTRACT.md) | 引用按知识对象而不是文件名核对、重定向位置保留、四种变更判据、身份保持与断链为零、输出根字节确定性 | migrate 动词、对象/计划字段、身份判据或输出根布局变化 |
| [可移植来源索引](technical/SOURCE_INDEX_CONTRACT.md) | 四区互斥、正文来源负担拒绝、来源按字节摘要识别、重定位三态、输出根字节确定性与所有权身份 | index 动词、区域判定、重定位判据或输出根布局变化 |
| [全库链接与解释审计](technical/LIBRARY_AUDIT_CONTRACT.md) | 标题与章节归属、完整解释标记、链接六种解析依据与三态、原子召回门槛、口径不适用与输出字节确定性 | audit 动词、标记或链接判据、召回门槛或输出根布局变化 |
| [教材式自适应规划](technical/ADAPTIVE_PLAN_CONTRACT.md) | 教学顺序与前置环拒绝、笔记与文件夹规划、多重归属只留一个主要位置、反应链拆分理由、原子必须落在主目标、输出字节确定性 | plan 动词、排序或拆分判据、错误码或输出根布局变化 |
| [主题阅读目标与结构模板](technical/TEMPLATE_STRUCTURE_CONTRACT.md) | 模板作为结构规范（省略合法、空章节拒绝）、命名与导航深度偏离须理由、同类同层一致性、唯一解释位置、输出字节确定性 | template 动词、模板或一致性判据、错误码或输出根布局变化 |
| [锁定位置与规划变更](technical/LOCKED_CHANGE_CONTRACT.md) | 五类锁定的命中判据、锁定冲突转候选、影响范围的漏报与多报、重构安全性与引用变化、未受影响笔记指纹 | change 动词、锁定或影响范围判据、错误码或输出根布局变化 |
| [规模实测](technical/SCALE_HARNESS_CONTRACT.md) | 合成语料的确定性生成、千页规模真实跑文本分析与章节对齐、耗时与结构产物分离、规划上限如实列为未达标 | scale 动词、生成规则、上限声明或输出根布局变化 |
| [大库规模实测](technical/LIBRARY_BENCH_CONTRACT.md) | 合成库的确定性生成与四阶段计时、nearest_rank P95 口径、耗时与确定性产物分离、NFR-11 界面条款如实标为未验证 | bench 动词、生成规则、分位数口径或输出根布局变化 |
| [长时运行 soak](technical/SOAK_HARNESS_CONTRACT.md) | 逐轮工作单元与读数、暂停闸门只在一处判断并用计数证明、覆盖率按参数如实标为未达成或部分测量、读数与确定性产物分离 | soak 动词、闸门或覆盖率判据、错误码或输出根布局变化 |
| [审计事件日志](technical/AUDIT_JOURNAL_CONTRACT.md) | 四层可定位失败、三张表统一按任务排序、事件先后由序号决定、凭据字样整包拒绝、输出字节确定性与身份机制 | journal 动词、事件或排序判据、凭据标记或输出根布局变化 |
| [诊断导出](technical/DIAGNOSTICS_EXPORT_CONTRACT.md) | 勾选决定导出内容、未勾选如实记为未导出、绝对路径（含句中路径）与凭据整包拒绝、敏感类别需记录同意、导出清单不含时间戳 | diagnostics 动词、范围或勾选判据、拒绝码或输出根布局变化 |
| [保留与清理计划](technical/RETENTION_CLEANUP_CONTRACT.md) | 受保护即整条拒绝、逐条动作与理由、恢复能力与追溯链影响说明、只生成计划不删文件、输出字节确定性 | retention 动词、保留或保护判据、错误码或输出根布局变化 |
| [写作反馈修订](technical/REVISION_FEEDBACK_CONTRACT.md) | 缺口问题与候选分离、新 IR 版本与依赖重编译、无新证据不推翻、超限升级 | revision 动词、原子/表示字段、修订闸门或控制目录布局变化 |
| [设计标准](standards/DESIGN.md) | CLI、报告、笔记和后续桌面交互 | 用户可见行为和呈现变化 |
| [测试标准](standards/TESTING.md) | 阶段门槛、fixture和独立验证规则 | 引入新能力或新故障类型 |
| [工作流程](standards/WORKFLOW.md) | 每轮范围、日志、Git和验证顺序 | 开发协作方式变化 |
| [桌面安装验收](standards/DESKTOP_ACCEPTANCE.md) | 安装后人工验收清单与判定规则 | 打包目标、窗口与命令面或桌面入口变化 |
| [阶段路线](execution/ROADMAP.md) | 后续阶段目标及进入条件 | 阶段验收后滚动修订 |
| [近期步骤](execution/NEXT_STEPS.md) | 下一批最多3个可执行任务卡 | 当前批次完成后展开下一批 |
| [任务模板](templates/TASK.md) | 新任务卡的必填内容 | 工作卡结构变化 |

状态不在这些文件中重复手工维护。[任务账本](../dev-log/tasks.json) 是事实来源，[已完成事项](../dev-log/DONE.md) 和其他日志视图由工具生成。计划里的“预期结果”不等于已实现能力。

Windows 11 x64 安装实测见[快速开始](windows/QUICKSTART.zh-CN.md)和[安装资源契约](technical/WINDOWS_INSTALLER_CONTRACT.md)。安装产物的源提交、字节摘要、实际体积与原生检查由本次构建记录；开发机依赖与旧版本截图不作为新安装验收。

当前有界来源核对的真实CLI、独立校验、完整回归与保存输入保护见[B04-T03验证](validation/B04-T03.md)；用户追加的移除系统标题行、单行菜单与实际安装窗口操作见[窗口验证](validation/B04-T03-ui-single-row.md)。验证记录保留实际结果和收束状态，不替代任务账本。

B04R收束提交已普通推送并核对远端，执行卡归档于[B04R步骤](execution/B04R_STEPS.md)。[B05归档步骤](execution/B05_STEPS.md)规定重复/互补、条件/历史和冲突/证据不足三项；用户本轮优先追加侧栏、分类设置及默认main，执行入口见[近期步骤](execution/NEXT_STEPS.md)。当前协调实施依据见[B05-T01计划](execution/B05-T01_COORDINATION_PLAN.md)，状态仍由账本生成，计划中的命令和预期不算验收证据。

[B05-T01验证记录](validation/B05-T01.md)登记实测两事实/三处来源、多支持保留、独立作者原件、完整回归、审查修复及原始归档；最终限定复查包含重复证据链接同步伪造的拒绝验证。记录保留每次失败与当时状态，完成状态只由任务账本生成；明确身份的自造样例不证明真实文献独立性或科学正确率。

[B05-T02计划](execution/B05-T02_VARIANTS_PLAN.md)与[新作者样例](../fixtures/knowledge-coordination-v2/README.md)定义严格v2的条件与来源时间范围，真实检查按[B05-T02记录](validation/B05-T02.md)追加。调用前原文、旧Gold2及独立expected先冻结；计划和标准中的新接口须有本项实际验收才能算完成。

`requirements/PRD.html` 是由 Markdown 生成的阅读版；只修改 Markdown 后重新构建。其他标准文件以 Markdown 为准。旧 `docs` 路径仅保留迁移入口。

用户追加的窄图标栏、分组侧栏、独立分类设置与太阳/月亮主题切换见[B05U-T01验收](validation/B05U-T01.md)。记录分别保存浏览器、完整视觉对照、安装版真实IPC/保存/重启及回归证据；GitHub默认main和远端HEAD已实际核对。当前执行入口仍由账本和近期步骤维护。

遇到标准冲突时：当前用户指令优先，其次已采纳产品需求与决策；技术和设计负责具体实现；近期步骤缩小本轮范围，不得取消产品硬约束。将实质冲突写入日志并修正文档，不暗中选择方便的一边。

B05 三项已完成实际验收，[B05-T03记录](validation/B05-T03.md)保留完整 Windows 回归、真实路径保护、独立审查及失败历史。[B06执行卡](execution/B06_STEPS.md)中的主动比较表与有据流程图已完成，来源重建、完整回归、独立语义篡改、NTFS和真实Obsidian证据分别见[B06-T01记录](validation/B06-T01.md)与[B06-T02记录](validation/B06-T02.md)。原始TeX/公式原图回退按[公式契约](technical/FORMULA_FIDELITY_CONTRACT.md)推进，真实状态仍见[近期步骤](execution/NEXT_STEPS.md)及账本；当前工程预览不代表科学核实或生产发布。

[B06V-T01记录](validation/B06V-T01.md)保存明确PNG/作者手工声明的有限重绘、原图回退、关键未知阻断，以及真实原生不可读/布局反例与修复、独立同步篡改、完整回归和干净Obsidian证据。边界由[图像契约](technical/IMAGE_FIDELITY_CONTRACT.md)约束；一般自动识别、扫描重建和跨版本支持分别验收，不从有界工程样例推定科学质量。

[B06V-T02实施方案](execution/B06V-T02_SCAN_PLAN.md)限定一个公开自造扫描页公式、冻结的清晰/关键缺损状态与一个固定识别方案。原件、真实识别和语义核对分开；失败不修改独立 expected，不用正确阻断代替清晰公式重建验收。规则见[扫描契约](technical/SCAN_FORMULA_CONTRACT.md)，真实状态仍由账本维护。

[B06V-T03验收](validation/B06V-T03.md)记录最低1.6.7与当时稳定1.15.0的Windows明暗64组合、实际MathJax/Pele/安装指纹、原生数学/箭头/图片/链接、手写格式探针、完整回归及全部失败历史。[精确能力契约](technical/VISUAL_COMPATIBILITY.md)约束未知与混配版本的回退，兼容声明不能放宽源语义或推成科学/通用OCR/生产发布通过。

[B07-T01计划](execution/B07-T01_RUN_PLAN.md)与[运行检查点契约](technical/RUN_CHECKPOINT_CONTRACT.md)限定一个先验冻结的 fixture 六单元流程，运行日志与原六表编译数据库分别保存调度和发布依据。真实中断、控制、版本失效、原件保护与完整回归各自验收；计划和接口不表示已通过24小时、生产Vault或其他平台恢复，状态仍由账本维护。

[B07验证](validation/B07-T03.md)记录托管测试集合六动词（adopt/plan/approve/publish/status/rollback）、sqlite Schema1 托管根、approve 四样绑定与 publish 的 stage-verify-commit 恢复语义；端到端矩阵41项、独立审计126项检查通过，Windows 原生门禁在 T03 上未运行。[B08执行卡](execution/B08_STEPS.md)依据路线图B08行与 PRD FR-11/FR-12/FR-13/FR-14 只展开三张todo：候选队列与授权边界、批准范围内的本地合成检索与七类终止理由、写作反馈缺口回到修订与依赖重编译。研究能力目前在编译报告中如实显示为未请求；真实互联网检索、付费模型研究、科学质量与规模门槛仍分别实测，执行卡本身不构成实现或验收。

[B09执行卡](execution/B09_STEPS.md)依据路线图B09行与 PRD 第14章只展开三张 todo：桌面项目入口与真实工程状态、桌面任务中心只读投影、个人版打包配置与安装验收清单。
[B09-T01验收](validation/B09-T01.md)记录桌面新增 `pick_directory`/`project_create`/`project_open` 三条命令、共六项字段全部来自 `noetome_cli::project` 的 `initialize`/`inspect`、`PROJECT_*` 错误码原样透传与零写入快照；Windows 原生安装内交互与系统目录选择器未运行。[B09-T02验收](validation/B09-T02.md)记录桌面任务中心对六单元运行、研究队列、有界检索、写作反馈修订四类根的只读投影，四维状态按确定性规则分开计数、缺失显示为「尚未建立」而损坏保留 CLI 原错误码、读取前后快照证明零写入；从桌面发起运行/检索/修订、审批与发布仍未接入。桌面交互仍须在安装后的应用内验收，静态预览与浏览器构建不能替代。

[B09-T03验收](validation/B09-T03.md)记录 `crates/noetome-desktop/packaging-frozen.json` 冻结的十个打包面成员（`tauri.conf.json`、能力清单、图标清单、五个图标、`package.json`、安装后验收清单）、只读审计器 `scripts/verify_desktop_package.py` 的七十二项检查与三十四项反例测试、以及安装后人工清单九个章节。本机只有 `x86_64-unknown-linux-gnu` 目标且没有 NSIS 工具链，Windows 原生安装包未产出、未安装、未卸载，清单全部条目尚未执行，均单列为未运行；不以此宣布个人版发布或生产可用。

[B10执行卡](execution/B10_STEPS.md)依据路线图B10行与 PRD 剩余结构类需求只展开三张 todo：章节粗对齐与全局概念清单、用户水平与相关性筛选的可审计记录、同类结构一致性与导航复习组织。三项均为确定性规划层，只读已登记 Span 与已核对 IR，零模型调用、零网络请求、只写新测试根，不新增模型提供商，不同时做完整阅读器与编辑器。

[B11执行卡](execution/B11_STEPS.md)依据路线图B11行与 PRD 第9章笔记结构与知识关联、第10章来源追溯与结果交付只展开三张 todo：小节提升为独立笔记与链接批量更新、可移植来源索引与原始资料重定位、全库链接可用性与唯一解释位置审计。三项仍为确定性解析与审计层，只读已冻结作者包与已核对 IR，零模型调用、零网络请求、只写新测试根，不做完整阅读器与编辑器；链接迁移、重定位与审计本身的实测证据必须分别落盘，执行卡不构成实现或验收。
