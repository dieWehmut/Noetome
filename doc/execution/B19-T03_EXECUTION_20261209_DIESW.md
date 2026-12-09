# B19-T03 当前状态与执行清单（2026-12-09 diesw 审查恢复）

## 权威状态

- 权威树：`/home/lyinn/project/Noetome-mainline`；分支：`codex/b19-t03-local-provider`；基线：`3952c01`。不得使用会话 cwd 的 `Noetome` 或 `D:/Noetome` 代替。
- `dev-log/tasks.json` 中 B19-T03 仍为 blocked；真实失败 run `1281b9e5-5981-4fd4-877e-fa69681e59ed` 保留原状，不重试、不释放 unknown、不用于导出或 Obsidian 验收。
- 既有固定源和安装版为 `917332b`；构建、安装、PDF 解析和退出后只读查询不等于真实章节闭环、暂停恢复或同快照导出通过。
- 用户已明确授权后续子代理使用 `provider=diesw`、`model=Kimi-K3.1-Pro`、`reasoning_effort=max`。这取代旧交接中“不可换模型”的执行限制，不表示 qoder 服务已恢复。

## 本轮可验收交付

1. 由独立子代理完成真实 Berg 固定页的只读诊断，落到 `doc/validation/assets/B19-T03-indexed-timeout-diagnosis-20261209.md`。
2. 诊断必须区分两类失败：34/35 页无响应的 `EXTRACT_TIMEOUT`；36–38 页 HTTP 200 后的严格 `COMPILE_EVIDENCE`。不得互相归因。
3. 对策略 6/v6 核对真实生产 `prepare_with_source_page`、页/region/source_id/claim 编号、请求绑定与响应重验；已有 synthetic 测试不能替代真实固定页证据。
4. 对桌面配置门核对显式策略、超时、输出预算和重试边界；只提出有证据的最小实现与测试方案，不在诊断阶段发模型请求或改产品。
5. 主代理核验报告和实际文件后再派实现及独立对抗审查。诊断报告本身不构成真实模型或科学质量通过。

## 后续按依赖执行

- **实现与审查**：仅在诊断明确后进行小步实现；实现与对抗审查分属不同子代理，写范围分离。严格逐字、连续、唯一、字节区间引文校验不放宽。
- **真实闭环**：仅使用审查后的新固定源；若产品变化则重新构建并固定 SHA。真实 run 达到 running 且至少 2 confirmed 后才允许暂停，再验收退出、重开、恢复及七类只读查询。
- **一致导出**：从同一 SQLite 读快照导出，核对 manifest 的完整文件集合、大小、SHA、映射和链接；只写新的测试 Vault。
- **双版阅读**：合法导出后分别用 Obsidian 1.6.7 和实际核实的当前稳定版 1.15.1 阅读，保留版本、Vault、链接与截图证据。
- **安装生命周期**：对最终同源 pin 做干净卸载和重装，核验注册、进程、数据保留与文件指纹；旧版本回执不代替本轮。
- **收尾**：真实更新验证文档和账本，运行适用测试、`python3 scripts/devlog.py check`、`git diff --check`，独立审查后小步提交并推送；未运行项保持未验收。

## 当前分工与门槛

- Timeline：`tree-f88050adc04f1e92`；当前叶：`indexed-independent-diagnosis`。
- 共享任务：`task-20`；唯一允许写入上述诊断报告。
- 当前禁止：真实模型请求、旧 run 重试/恢复/导出、安装卸载、产品源码改动、生产 Vault 写入、自动重试失败请求、释放预算预留。
- 进入下一阶段的条件：指定诊断报告存在、内容可复核、共享任务完成且主代理已核验；之后再分别派实现与对抗审查。

## 独立诊断回执与实现轮计划（2026-12-09 11:40）

- 已核验 task-20 rev119=completed；报告 SHA256 `8dcb627c40781a4ee9c9ba30f9a28c924b93cece9355db96bb5406bcd67bea0e`，只有该报告为未跟踪新增文件。
- 旧 run `1281b9e5` 持久化 strategy=3；p34/35 无响应超时与 p36–38 HTTP 200 后引文失败严格分离。独立隔离 target 的 indexed_tests 为 25 passed/0 failed，但真实页生产准备器直接 fixture 仍缺。
- 当前实现范围只包括：冻结并测试真实 Berg 34–38 页的生产 `prepare_with_source_page` 输入、输出与编号/绑定；桌面 live 显式选择 v6 且有行为测试。不得把缺省 2000 字节误当桌面实际上限，不得自动重试或改旧 run。
- 60s 超时暂不放宽：只有 p34/35 两个无响应样本，且诊断发现抽取进度事件实际固化在 result 中，尚不足以证明延长会提高确认率；实现者须保留这一限制，后续用更充分证据另行决策。
- 实现与对抗审查分离。实现完成后主代理审查 diff 和测试，再派 diesw/Kimi-K3.1-Pro max 独立审查；未 GO 前不构建、不发真实模型。
