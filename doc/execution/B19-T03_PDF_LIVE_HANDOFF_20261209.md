# B19-T03 917332b 真实验收交接（2026-12-09）

## 状态

B19-T03 未完成。旧 qoder 独立诊断持续 HTTP 503；2026-12-09 用户明确授权后续子代理改用 `diesw/Kimi-K3.1-Pro`、`max` 后，task-20 独立诊断成功并已提交推送为 `5017b71`。随后 task-21 实现与 task-23 只读预检多次续接仍连续 HTTP 502，没有完成回执；账本再次 block，历史保留。当前状态、分工和阶段门槛见[本轮执行清单](B19-T03_EXECUTION_20261209_DIESW.md)。

不得把固定源构建、PDF 解析、凭据预检或退出后只读查询扩大为暂停/恢复/导出通过。真实失败 run 不重试、不释放 unknown，不创建空 Vault。task-21 留下未跟踪目录 `crates/noetome-cli/tests/fixtures/b19-t03-berg-pages-34-38/` 的 8 个 JSON（manifest/source/units 与 page-34..38），并部分修改 `crates/noetome-desktop/src/workbench.rs`；尚无生产准备器测试或实现报告，不能视为已验证或独立审查通过。主代理复读发现当前部分diff把 `Some(6)` 错放进 local return 分支、live 仍为 `None`，续接必须纠正并分别断言，不能沿用该中间状态。task-23 指定预检报告在阻塞记录时尚不存在。保留这些部分产物，续接时先核对文件和任务状态，不重置、不覆盖、不重复生成。尚未发起新真实模型请求、构建、导出、Obsidian 阅读或安装卸载。

## 固定源与安装

- 权威树：`/home/lyinn/project/Noetome-mainline`，分支 `codex/b19-t03-local-provider`。
- 提交：`917332bf8650b5f783e328ef24776eb85446e79b`，已推送。
- 固定源：`D:/NoetomeBuilds/b19-t03-pdf-fidelity-source-917332b`，19,827 个白名单文件。
- 源清单：`D:/NoetomeBuilds/b19-t03-pdf-fidelity-manifest-917332b.json`。
- 构建根：`D:/NoetomeBuilds/b19-t03-pdf-fidelity-target-917332b` 和 `...-output-917332b`。
- 正式回执：`status=built_not_installed`；随后 NSIS 静默安装到新根。
- 安装器：`D:/NoetomeBuilds/b19-t03-pdf-fidelity-target-917332b/release/bundle/nsis/Noetome_0.3.0_x64-setup.exe`，343,281,642 B，SHA256 `5cec23c309673c8a431a1c16f32bc894ce80e68b5e2fdf54524da3eedc54e46a`。
- 安装根：`C:/Users/Lyinn/AppData/Local/Programs/Noetome-B19-T03-917332b`。
- desktop SHA256 `b458e994f1224e463598954cc3670b78284ec99b246b140bdb3f121d4e4da470`；CLI `f455ee51a30d09f1d3eb0ec0f2beab7d4b4f89de58c2f247292dc776932dbe4b`；uninstall `116781c353f11c50c2fa0bb97f36bb079381b584df9daa8fc1a77c743bc25180`。
- 安装注册表 HKCU Noetome 指向新根。构建完成和安装后文件存在不等于完整生命周期通过。
- `pty-1` 构建/安装 shell 已退出，构建 job 已完成；UI job `pwsh-5416711de42b4fd5` 已完成（驱动 UI_EXIT=1）。

## UI 与真实模型证据

- 清单：`D:/Noetome/.artifacts/b19-t03/ui/manifests/pdf-917332b-live.json`，SHA256 `4284320a1bce451554083712f20d18bd73980c446c2f31361b6d2d70e9fec0b8`。
- 证据根：`D:/Noetome/.artifacts/b19-t03/ui/evidence/pdf-917332b-live-0045`。
- 项目：`D:/Noetome/.artifacts/b19-t03/ui/projects/pdf-fidelity-917332b-live`。
- project_id：`8844840f-0e69-4be3-9eaa-e4f65adf4a11`。
- run_id：`1281b9e5-5981-4fd4-877e-fa69681e59ed`。
- 来源：Berg PDF，SHA256 `129405d0b3e7ade5f7da01a91b99dc738e3b1a9e1ed21bdee08265044c43c37b`，1227 物理页，选择 34–56，共 23 页。
- PDF 实际终态 `needs_review`、processed=1227、failed=0、needs_ocr=0、text=1226、blank=1、OCR=11、review=1215。选定 23 页 UI/DB 回读通过。
- 所有选定页 parser adapter SHA256 为 `a20b3b7ab9fd22a5aeabe406b2172ef62dd026d2acf6e8cde7c3205d9be250a5`，与提交 917332b 的 `sidecars/corpus_pdf/worker.py` 字节一致；修复已进入安装运行路径。
- 真实请求 5 次，0 confirmed、5 failed、0 concepts/atoms/evidence。
- 结果：`result.json status=failed`；`steps/07-start-pause.json` 为 `RUN_FINISHED_BEFORE_PAUSE: failed`。暂停门要求 active 且至少 2 confirmed，故没有合法暂停、退出后重开恢复或同快照导出。
- `cleanup/fatal-cleanup.json` 确认 graceful_exit_confirmed=true，residual_install_root_processes=[]；这是失败后的清理，不是暂停恢复通过。

## 离线分类证据

只读审计：`D:/Noetome/.artifacts/b19-t03/ui/evidence/pdf-917332b-live-0045/query/post-exit/offline-failure-audit.json`。使用 attempts/receipt.json、request-body.json、response.bin 和 SQLite，无网络或模型调用。

| 物理页 | request_id | 实际回执 | 离线引文结果 |
| --- | --- | --- | --- |
| 34 | 099c6f42-2cee-48e0-b37c-f5ae910da352 | EXTRACT_TIMEOUT，HTTP 状态空，response=0B | 无模型响应，不能声称引文错误 |
| 35 | b91989f9-2a4a-4fc2-85b0-081d007bceb3 | EXTRACT_TIMEOUT，HTTP 状态空，response=0B | 无模型响应，不能声称引文错误 |
| 36 | d18af6f2-6320-4283-afa6-53e0ba7783cb | HTTP 200，finish=stop | 16 条，13 精确唯一，ev_1/ev_11/ev_16 不存在 |
| 37 | 35107420-2d67-4de5-9dbb-5715089e5896 | 200，stop | 17 条，15 精确唯一，tmp_evidence_16/17 不存在 |
| 38 | 1278dd8d-6398-4f0b-8775-aa4a9c295dd2 | 200，stop | 14 条，11 精确唯一，e6/e12/e14 不存在 |

三个响应单元 issues 表均记录 COMPILE_EVIDENCE；run 级连续失败保护为 COMPILE_UNIT_FAILURES。缺失引文包括换行/断词/图注差异，但此证据本身不证明全部应由 PDF adapter 修复；必须逐条做有见证的原文比对，不得放宽 `precise_evidence.rs` 的逐字、连续、唯一、字节区间校验。

## 预算和退出后只读查询

- `query/post-exit/status.json` 及 concepts/atoms/evidence/issues/pages/units 六类查询均 exit 0，使用 0 50 分页。
- production ledger `C:/Users/Lyinn/AppData/Local/Noetome/model-services/tangmao-deepseek.usage.json`：accounted=1,466,988，pending_reserved=793,754，remaining=7,739,258，model_attempts=322。
- 旧基线 accounted=1,447,471，pending=754,068，remaining=7,798,461，model_attempts=317。历史账本名保留，不迁移改名或重置。
- 生产事件 SQLite 最后 head_sequence=936，head_sha256=`054434ff4d7ffbeac81ea2f8a4c7d97ff90bd7100528d8be8ccc4982d43132d2`；最后结算为失败请求。不得释放未知/预留。
- 顶层 ledger 的 accounted=33,185 等值属于另一子结构，不能替代 run 的 production 快照。

## 载荷核验限制（不是通过）

- 原 payload manifest SHA256 `1b367cb6aedfbd4faa6529f6687f164e2ba2fbf5db6ca256b433daea39e6e5d6`；4,383 文件、138,401,958 B。
- 外部运行时树：`D:/Noetome/.artifacts/b19-t03/pdf-fidelity-install-917332b/runtime-tree-manifest.json`，4,325 文件，tree SHA256 `ca79ffdf49fc2d3bbb78e75915f3d84fe5e1961a34d97fdc9866b93fe128d8f2`。
- 运行时树映射、字节与 SHA 核验通过。
- `verify_windows_installer_payload.py` 的 release 门仍失败：原始清单未声明 NSIS 安装的 `noetome-desktop.exe` 和 `uninstall.exe`；`native_runtime_probe` 因前项失败未启动。不得以辅助观察清单替代原始 pin 或宣称探针通过。
- 本轮未执行新 917332b 的卸载/重装生命周期；旧 9760b3a 结果不能代替。

## 下一步执行清单

1. 先读取本文件、dev-log/tasks.json 和离线审计。B19-T03 真实闭环尚未通过，不重新构建同一源或重试同一 run。
2. 历史执行限制为 provider=qoder、model=Qwen4-Max、reasoning_effort=max；task-17 与 task-19 的入口/失败审查多次 HTTP 503，无报告、未完成。2026-12-09 用户已明确授权后续子代理改用 provider=diesw、model=Kimi-K3.1-Pro、reasoning_effort=max；该授权取代此处的旧模型限制，但不把主代理观察当独立审查，也不表示 qoder 已恢复。
3. 只有经独立实现与对抗性审查后，才对已观察证据做小步修复。超时和引文是两类问题；不能把超时说成 PDF 污染，也不能把模型改写自动补全为引文。
   - 恢复后只读补充（2026-12-09）：桌面 `crates/noetome-desktop/src/workbench.rs:847-884` 的 `compile_config` 对 live/local 均固定 `request_strategy_version: None`、`request_timeout_ms: 60000`、`max_output_tokens: 8192`；live 使用 `reasoning_effort: "none"`。
   - `model.rs:7-12` 已有显式 `INDEXED_REQUEST_STRATEGY=6`；`compact_evidence.rs:166-199` 从固定原文编号范围恢复 quote、偏移与 SHA，再运行原有严格校验。它是候选诊断入口，不是允许新 run 直接切换的验收证明。
   - 主代理实际复跑 `cargo test -p noetome-cli production_compile::indexed_tests --lib`：**25 passed，0 failed**（0.01s；974 filtered）。测试仅证明离线协议/字节行为，不证明 diesw 真实模型、网络、PDF 或科学质量。
   - 独立诊断代理 `indexed-timeout-diagnosis`、`indexed-timeout-retry`、`indexed-timeout-resume`、`indexed-timeout-continuation` 均指定 qoder/Qwen4-Max max，仍 HTTP 503 无报告；task-20 未完成。按项目规则不得换模型或由主代理自审替代。
   - 继续只读核实：`production_compile/mod.rs:64-74` 新建 run 将缺省策略归一化为 v3；历史缺字段配置由 `model.rs:50-67` 按 v1 解释。不能把旧 v3 响应当成 v6 重放，也不要修改旧 run 的策略。
   - 生产请求及接收重验都从固定 `page_json` 调用 `provider::prepare_with_source_page`（`mod.rs:656-686,869-904`、`store.rs:1360-1417`），v6 再按 regions 生成编号。真实固定单元可作为独立离线诊断输入，不能用纯 synthetic 测试替代真实 PDF 单元。
   - 云端 `request_timeout_ms` 上限在 `provider.rs:120-132` 明确为 60,000，和桌面配置相同；若诊断要求延长，必须走有测试的配置门变更和独立审查，不能在 UI 驱动里绕过。
   - 再次只读核验真实页 34–38：`page_sha256` 均匹配；text region 均有 `ordinal`、非空 `text`，非空文本 region 按 `\n` 连接与固定 `page_json.text` 逐字节相等（34/35/36/37/38 分别 94/109/161/154/259 个 text region）。所以 v6 请求输入基础存在，但不证明模型能按编号产出有效知识。
   - `mod.rs:347-365` v6 正文拆分上限为 2000 字节；真实五单元分别 2198/2272/3525/2615/3019 字节，v6 各会生成两个新请求，而不是旧 v3 的一个请求。必须在新 run/新准备记录中固定字节，不能复用旧请求体或伪造暂停状态。
   - `indexed-unit-diagnosis`、`indexed-prepare-diagnosis` 指定 qoder/Qwen4-Max max 仍 HTTP503，无报告。上述为只读事实，未运行真实 v6 prepare、未发模型、未修改产品，不能充当独立审查。
   - 现有 `indexed_tests.rs:147-170` 明确：v1–v5 的 `prepare_with_source_page` 与旧 `prepare` 字节/binding/strategy/units 相同，v6 缺固定页必须报 COMPILE_EVIDENCE。`store.rs:1387-1417` 的候选提交重验也复用同一生产准备器、原请求字节和原响应 decode。后续独立实现可在不发送模型的真实固定页 fixture 中调用生产准备器，校验 v6 字节与编号切片，而不是另造一套协议。
   - `indexed_tests.rs:211-395` 已覆盖空 region 文本、保留精确 geometry、错误 bbox 降级、重复 region 的绝对顺序、跨页 source_id 冲突；但都是 synthetic 构造页，未直接读取本次真实 Berg 页。新增诊断实现应以真实固定页只读副本做生产准备器 fixture，并保留请求/页/region/切片的 SHA；不能把已有 25/25 扩大为真实页已验证。
   - `indexed-final-diagnosis` 指定 qoder/Qwen4-Max max 仍 HTTP503，无报告；独立 task-20 仍未完成。只读覆盖核对不构成实现或独立审查通过。
   - 续接后通过 `runs.config_json` 只读盘点当前证据项目：仅旧 run `1281b9e5-5981-4fd4-877e-fa69681e59ed`，status=failed、strategy=3、model=DeepSeek-Flash、timeout=60000；没有可复用的策略 6 run。不得靠恢复/导出/阅读旧项目绕过新请求诊断。向现有 `indexed-unit-diagnosis` 请求状态也再次 HTTP503，无报告。
   - 再次只读核对真实 34–38 页非空 text region 分别为 62/36/84/102/87，按 `\n` 拼接均逐字等于 `page_json.text`；各最长非空 region 76/95/91/80/92 字节，低于 `indexed_anchors.rs:5` 的 128 字节上限。构建器在 `indexed_anchors.rs:57-99` 逐行按 UTF8 边界切分，geometry 仅作提示。字段与长度不是放行 v6 的证据，仍缺真实生产 prepare fixture 的独立执行。
   - `indexed-real-fixture` 指定 qoder/Qwen4-Max max 仍 HTTP503，无报告；task-20 仍未完成。
   - 续接后 `indexed-ui-config` 仍 HTTP503，无报告。只读发现历史 v6 整章证据（`doc/validation/B19-T02.md:65-75`）：固定物理页 34–56、23 页、125 单元，run `210dde0b-2f51-4012-8ed5-d2ed64325b9b` 于 2026-11-26 11:56:34–13:11:44 运行，needs_review、确认 100/失败 25、413 atoms/678 evidence；质量门未通过。固定 pin `d8b997902ad6a20a037eeca7c25ed4ab44e75987c1419b3b36d54dbf03eb301a` / `81e5f11eda234fb34866e4002153de07bd4f0af3f5b01a7c6abde142b45ddcc9`，旧 23 页项目与编排不可用于当前 Berg 34–38 五页，且不得恢复旧 run 或放宽严格引文校验。
4. 新受控 run 仅在修复及离线验证后进行，预算与程序指纹固定；达到真实 running + 2 confirmed 才能暂停，随后执行退出/重开/恢复、七类查询和同快照导出。
5. 新合法导出之后才可使用 Obsidian 1.6.7 与 1.15.1 做独立阅读。当前 1.15.1 仅有证据目录运行时，旧 harness pin/identity 需重新固定；历史 vault/截图无效。
6. 对 917332b 单独完成干净卸载与同源重装、pin/注册/进程/数据保留检查。旧安装根不动。
7. 主代理只派发、整合与验收。提交仅包含本交接和 devlog 真实历史；不得混入无关产品修改。

## 已执行检查

- `python3 scripts/devlog.py check`：65 项通过。
- `git diff --check`：通过。
- UI `VALIDATION OK` 只读预检 exit 0；真实 UI 验收 exit 1，错误见上。
- 独立复核 HTTP 503：未完成，不计通过。
- 2026-12-09 文档轮误用系统 Python 3.10 执行全量 `python3 -m unittest discover -s tests -p "test_*.py"`：`Ran 1447 tests`，`FAILED (failures=56, errors=21, skipped=58)`；明确出现缺少 `PIL`/`pdfplumber`、worker 要求 Python 3.12.14、WSL 调 Windows PowerShell `Exec format error` 等环境错误，也含未在本轮归因的既有断言失败。该结果不是通过证据，不归因于本次纯文档/账本改动，后续须用任务选定解释器重跑适用检查。
