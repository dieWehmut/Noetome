# B19-T03 Ralph 接续状态与执行清单（2026-12-07）

## 范围

- Ralph 总目标：持续实现并验收 `doc/requirements/PRD.md`、已采纳决策及全部 FR/NFR/AC；每轮只推进一个有界小任务，局部验收不等于全产品完成。
- 当前唯一账本任务：B19-T03；本小步只验证本地模型预检的真实握手。禁止 OCR、无关 GUI、全模型 SDK、知识图谱及旧 D 盘大脚本修复。
- 唯一源码、正式脚本、文档、账本与 Git 权威树：`/home/lyinn/project/Noetome-mainline`，分支 `codex/b19-t03-local-provider`，HEAD `ffdf6109691c66c08900668f32a22aadac56299c`。

## 已核验输入

- `/mnt/d/Noetome/B19_T03_HANDOFF_20261207_1239.md`：12064 B、115 行，SHA256 `d56f039ac28db8621560df3043a337fbc2820ed5ade169f108cd6aff9b5f1dd4`，只作历史交接。
- `dev-log/tasks.json`：SHA256 `359942bfc0817b9b1114ab443c89919ee33fde6b6a8af56ac4354fb81d53f5b6`；B19-T03 当前 `in_progress`，最近记录为 `2026-12-07T10:47:14+08:00` 的 start。真实安装、真实模型、恢复、双版 Obsidian 均未验收。
- `dev-log/STATUS.md`、`dev-log/TODO.md`、`doc/execution/NEXT_STEPS.md`、`doc/README.md`、`doc/execution/KNOWN_GAPS.md`、`doc/standards/TESTING.md` 和 `doc/standards/WORKFLOW.md` 已读取。产品文档仍是旧规划，不能替代本清单中的当前握手入口。
- 全部子代理模型和推理强度跟随父智能体；不得指定 provider/model/effort。

## 保留边界

不得 reset、clean、checkout 或覆盖交接列出的既有改动。另保留交接后出现的 `doc/execution/B19-T03_WSL_CONTINUATION_20261207.md`。`D:\Noetome` 只作历史证据和隔离 Windows 验收产物位置。

## 2026-12-07 16:08 候选复核

- 原候选握手已独立甲审 PASS（workbench SHA256 `8f50e5e02f33048ed48426582244702b9a53b9a362ff843ea2d0d9cbec7194e5`），随后为隔离交接前 dirty diff 原样拆到 `crates/noetome-desktop/src/workbench/local_probe.rs`，只增加 `Read` 导入和 `pub(super)` 可见性。
- 当前固定 SHA256：probe `9a73186057e6f85dd786de85a92f9f4d44984d50808e03911ff7c3162b2e975f`；测试 `2245e64bd3093743b1a727e53d0d39dfa7abf9055aa0b5eeb93078b22de5f372`；workbench `fcbc557f2da4ff25ab2f3e65e2afac8994c6134d53d661ff50e9664663f4d0e4`。请求整体超时为 5 秒，连接 2 秒，上限 65536 B。
- `timeout 60 cargo test -p noetome-desktop --bin noetome-desktop local_status_ -- --test-threads=1`：4 passed，含真实回环、未监听、错误模型、非 200、超限和权威 ready gate。`timeout 60 cargo test -p noetome-desktop --bin noetome-desktop`：62 passed；`cargo check -p noetome-desktop`、`cargo fmt --all --check`、`git diff --check`、`python3 scripts/devlog.py check` 均 exit 0。均有现存 warning。
- Python 全量检查不是通过：60 秒退出 124；PDF focused 检查退出 1，原因是 WSL Python 3.10 不满足 worker 要求的 3.12.14。排除 PDF 后的检查另有 `test_knowledge_conflicts_verifier` 序列化错误（45 秒超时栈见 `/tmp/noetome-python-tests-verbose2.log`），不能记为通过。
- 交接时已有本地 provider 配置、账本隔离和编译入口的 workbench dirty diff，已与本小步接线作为连贯候选审查；未丢弃这些既有改动，也未提交其他 PDF、runner 或 AGENTS 改动。
- `handshake-final-a` 于 2026-12-07 对固定三文件候选复核 PASS：focused 4 passed，probe 拆分前后语义一致，HTTP/1.1 CRLF fixture 与动态负例有效。`probe-review-quota-retry` 于 2026-12-07 独立乙审 PASS：focused 4 passed，确认未监听、错误模型、非 200、超限拒绝、精确模型匹配和权威 ready gate，共享任务 task-2 已完成。此前 `handshake-final-negative` 的 `QUOTA` 失败没有结论，不计作审查。
- 整合者实际运行：`cargo check --workspace`、`cargo fmt --all --check`、`git diff --check`、`python3 scripts/devlog.py check` 均 exit 0。`timeout 60 cargo test --workspace` exit 124，日志 `/tmp/noetome-b19-workspace-tests.log` 已显示 PDF/sidecar 等多项 FAILED，不能记为工作区测试通过；不借此关闭 B19-T03。真实模型、Windows 安装/恢复、双版 Obsidian 仍未执行。

## 当前小步：本地模型预检握手

1. Ralph 首轮已真实复现：桌面 `local_model_status` 旧逻辑只读账本、不探测实际回环服务，负例测试缺少 `DESKTOP_LOCAL_PROVIDER_HANDSHAKE`。
2. 候选仅在 `workbench.rs` 增加 `/v1/models` 握手和测试，并在桌面 `Cargo.toml` 引入与 CLI 锁定的 `reqwest =0.13.5`。请求约束：回环、显式端口、禁止重定向/代理、连接 2 秒、整体请求 5 秒、响应上限 65536 B。
3. 初候选 SHA256：workbench `876f19e6f4cb05af4c2110f553465ef5894b795b5987aac83ad84396a0a1d4e1`，Cargo.toml `cabb1eed8a53b9f868bc3a85dd2947c7ef2c32fab2f5d622fd64f88e5829a612`。独立实际编译 exit 101：`workbench.rs:795` 对 `Bytes` 使用不存在的 `map_err`。
4. 修复代理后 workbench SHA256 `60750f76ed02cfb56ce5ceb10ac63765ec760cb37f87345d9f54b0f076dbb6e1`。独立 `timeout 60 cargo test -p noetome-desktop --bin noetome-desktop local_status_ -- --test-threads=1 --nocapture` exit 101：未监听负例通过，两个回环正向夹具在 `workbench.rs:1603` 读到 `WouldBlock`；没有测试通过结论。
5. 以上是已修复的历史失败，不是当前候选结论；当前固定候选已经甲、乙两次独立 PASS。此通过仅覆盖离线握手及本地预算门控，B19-T03 仍不得标记完成。

## 本小步验收条件

- 保留旧行为失败证据；修正 fixture 的真实回环读取与 join，不用无条件重试掩盖问题。
- 有界正向：真实 `/v1/models` 回环元数据与配置的模型匹配；合法本地账本后才由 `production_model_status` 决定 ready。合成 usage 不得冒充真实云端账本。
- 独立负例：未监听、错误模型必须阻止 ready；检查请求及读取超时和字节上限，未实际运行的负例不得宣称通过。
- 所有命令有进程级 timeout；先完成聚焦 `--bin noetome-desktop` 测试，再固定完整 diff SHA 交两位独立审查。审查者不无限修理。
- 产品代码双独立审查通过后，整合者才运行相关 Rust/Python/账本检查、更新文档和账本，提交并推送。预检通过不自动启动真实长模型任务。

## 下一小步

当前小步关闭后，再按真实账本拆 B19-T03 的下一个最小可复现入口；真实构建、模型和 Obsidian 只在前置链证实可用后运行。B19-T03 完成后再滚动其余需求矩阵。
