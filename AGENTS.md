# Noetome 开发指引

## 工作记忆 · 2026-12-15

- 简单任务优先拆给 WSL Codex 子代理。按独立工作项大量并发，有足够任务时一轮可开 20–30 个，不够继续补派，不设固定数量上限。每个会话只负责一个明确的小任务，例如定位、计数、补单个测试、局部改动或核对一条失败路径。不要为凑数量重复派发。
- 主代理把握顶层架构、产品质量和关键取舍，确定契约与验收标准，整合并复核结果。开发子代理并发与产品模型调用权限分开，不能借并发增加外发范围或解除项目停机。

## 分工与执行顺序

- **Windows Codex 主代理**负责产品边界、架构和数据契约、任务拆分、真实状态、集成、验收、账本及 Git。来源绑定、语义判据、持久化与迁移、外发范围和预算策略由主代理决定。主代理阅读实际差异并复验，不以子代理自报代替验收。
- **WSL Codex** 按主代理给定的输入、输出、可写文件和验收条件，执行检索、样本构造、局部实现、机械迁移、回归或独立审查。每个会话只处理一次委派，返回改动、实际检查、风险和未验证项后退出。遇到契约缺失或冲突先报告，禁止自行扩大范围、改变架构或降低断言。
- 主代理可同时派发多个独立的 WSL 会话，不设固定并发上限。仍只推进一个进行中的产品任务。写任务互斥到文件，共用接口和冲突由主代理整合。构建缓存、测试数据库、端口和输出目录有冲突时隔离或错峰。子代理不得再派发、另起 Codex、启动遗留后台任务、切分支、提交或推送。
- 每轮先读状态和交接，检查 Git 差异，明确执行范围与验收条件。优先使用下方 Linux CLI 入口，不使用 Windows 内置子代理。除用户要求停止、重大决策、必须人工验收或确实阻塞外，继续推进。

## WSL 并行派发

在仓库根目录用 PowerShell 将单项任务以 UTF-8 标准输入传入 Ubuntu-22.04。每项包含角色、可写范围、契约、验收与报告要求。使用 WSL 当前配置的开发模型，无需与主代理同型号或同推理强度。不要硬编码模型、供应商或推理参数。更换开发模型不改变产品模型、外发授权或预算。

```powershell
$OutputEncoding = [System.Text.UTF8Encoding]::new($false)
$task | wsl.exe -d Ubuntu-22.04 -u lyinn -e bash -lc 'set -e; cd "$(git rev-parse --show-toplevel)"; cli=$(type -P codex); [[ "$cli" == /* && "$cli" != /mnt/* ]]; exec "$cli" exec -c web_search=disabled --disable multi_agent --disable multi_agent_v2 --sandbox read-only -'
```

- 默认只读。仅指定文件的实现任务使用 `workspace-write`。各会话独立收集退出码和报告。禁止向开发代理提供凭据、未经授权的私人材料或生产作业原文。真实教材外发和正式预算操作由主代理按授权控制。
- 每次返回后核对变更和验收结果，失败或报告缺失时排查并重试。超时先核实原进程，避免重复写入。无法恢复时记录阻塞，继续可独立完成的工作。
- 新增代码实现和自测完成后，每个冻结版本只派一个未参与实现的 WSL 子代理，用全新只读会话独立审查。收到一份明确通过的报告即满足代码审查要求。审查覆盖来源绑定、失败路径、资源边界、回归风险及未验收范围。修复后重新验证并按同一规则复审最终版本。自测、退出码和等待中的审查均不能代替明确通过的报告。
- 单人审查只适用于开发代码。实现和测试仍可按独立工作项并发，主代理负责最终复核。人工签署、盲审和产品验收要求保持不变。

## 每轮先读

1. `dev-log/STATUS.md`：当前批次和进行中任务。
2. `dev-log/TODO.md` 与 `dev-log/tasks.json`：真实待办、依赖及验收。
3. `doc/execution/NEXT_STEPS.md`：当前任务的执行步骤。
4. `doc/README.md` 及与本任务相关的标准文件。

不要仅凭聊天摘要判断“上次已做完”。不存在的产物和未运行检查都不能算完成。

## 标准文件路径

| 类别 | 路径 |
| --- | --- |
| 产品开发需求 | `doc/requirements/PRD.md` |
| 已采纳决策 | `doc/requirements/DECISIONS.md` |
| 工程架构 | `doc/technical/ARCHITECTURE.md` |
| 最小数据契约 | `doc/technical/DATA_CONTRACTS.md` |
| 用户界面和输出设计 | `doc/standards/DESIGN.md` |
| 测试与验收 | `doc/standards/TESTING.md` |
| 开发工作流程 | `doc/standards/WORKFLOW.md` |
| 分阶段路线 | `doc/execution/ROADMAP.md` |
| 最近最多三步 | `doc/execution/NEXT_STEPS.md` |
| 新任务卡模板 | `doc/templates/TASK.md` |
| 日志规则和工具 | `dev-log/README.md`、`scripts/devlog.py` |
| 已完成事项 | `dev-log/DONE.md` |

当前用户指令优先；产品需求和已采纳决策约束技术、设计及执行计划。发现实质冲突要记录并修正相关文件。D01至D15已经接受建议，照基线推进；明确要求以后实测的数值在对应任务补齐，不把它们重新变成待审批障碍。

## 范围与节奏

- 一次普通开发请求默认只推进一个可验收任务，完成该任务必要的实现、验证和修复后汇报。用户要求连续推进时可顺序做多个，每项仍独立验收和记录。
- 同时最多一个 `in_progress`；子代理只做当前任务内的独立分工，不各自推进后续产品阶段。
- 每批最多3个详细任务，远期只维护阶段目标。当前批次完成后按真实结果滚动细化。
- 从 `dev-log/tasks.json` 读取当前批次和进行中任务，按任务卡限定范围。没有进行中任务时按依赖和近期步骤选择可启动项。不得顺带扩展无关 GUI、模型 SDK、OCR 或知识图谱功能。
- 样例和fake provider要明确标记；它们不证明真实PDF、模型抽取或科学正确率已经通过。
- 临时Vault原型只写新的测试目录。人工保护未验收前不写用户生产Vault，不扫描未经选取的私人资料。

## 开发日志必须随工作维护

`dev-log/tasks.json` 是唯一事实源。`TODO.md`、`DONE.md`、`STATUS.md` 为生成文件，禁止手工改状态。每轮执行者自动完成以下步骤，无需用户提醒：

```text
python scripts/devlog.py start <ID> --note "本轮范围"
python scripts/devlog.py complete <ID> --note "完成内容" --validation "实际运行的检查和结果" --artifact <仓库内产物>
python scripts/devlog.py check
```

失败可修复则继续修复；真实阻塞用 `block`，解除用 `reopen` 后重新 `start`。新增任务只编辑定义并运行 `render`；已有状态和历史通过工具维护。当前批次验收后用 `batch` 切换，不自动启动下一项。历史只追加，不能抹去失败与重新打开记录。

完成说明必须附真实验证和文件产物，不能用计划、提交成功或文件存在代替验收。不要把账本和生成日志作为自身完成证据。工具保存证据和指纹，不会自动证明测试真实。

## 验证与Git

- 先看Git状态，保留用户改动。分支默认 `codex/<task-id>-<topic>`，避免多个代理同时改同一文件。
- 当前文档和日志工具检查：`python -m unittest discover -s tests -p "test_*.py"`、`python scripts/devlog.py check`、`git diff --check`。
- 改PRD后执行 `python scripts/build_prd.py`；只修改Markdown源，不手改生成HTML。
- Rust工具链建好后按任务运行 `cargo fmt --all --check`、`cargo check --workspace`、`cargo test --workspace`；新增能力还需任务指定的行为验证。
- 命令里的 `python` 指可用的选定解释器。使用Codex提供的工作区运行时时用其返回的绝对路径，不把本机路径写死进仓库文件。
- 一项工作可拆多个有意义commit，最终提交同步标准和日志。检查通过后 `git push -u origin <当前分支>`，核对远端结果；不force push，不擅自修改全局身份。
- 结尾说明改了什么、如何验证、仍未完成什么及下一步。不能宣称未执行的兼容性、真实性或性能测试通过。
- 主代理复核最终差异并记录结果。所有相关检查和适用的独立审查通过后合并任务分支。普通提交和推送已获授权，无需重复询问。
