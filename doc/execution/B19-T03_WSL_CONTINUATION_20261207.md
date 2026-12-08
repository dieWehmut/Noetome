# B19-T03 WSL 正式接续：本地模型预检与启动链

日期：2026-12-07；范围：当前 B19-T03 的一个最小产品实现与独立验收。

## 权威边界
- 产品实现、测试、文档、账本与 Git 只在 `/home/lyinn/project/Noetome-mainline`。
- `D:\Noetome` 仅为历史只读证据及 Windows 原生隔离产物，不是开发树。
- B19-T03 的完整 Windows 安装、真实模型、恢复与双版 Obsidian 仍未验收。本轮不把它缩小成预检通过。
- 保留所有已有工作区修改，不 reset/clean，不覆盖历史。

## 已核验事实
- 当前分支 `codex/b19-t03-local-provider`，HEAD `ffdf6109691c66c08900668f32a22aadac56299c`。
- `dev-log/tasks.json` 的 B19-T03 为唯一 `in_progress`，最后 start 于 2026-12-02。
- `cargo test -p noetome-cli production_compile::preflight_tests --no-fail-fast`：8/8 通过。
- `cargo test -p noetome-desktop workbench::tests --no-fail-fast`：21/21 通过，0 failed。
- 现有未提交 `preflight_run_launch` 位于 `crates/noetome-cli/src/production_compile/mod.rs:167-184`；桌面 `crates/noetome-desktop/src/workbench.rs:352` 已调用它。它们是保留的既有工作，不冒充本轮新成果。
- CLI `provider.rs:137-147` 对 `local_openai` 请求使用严格 `json_schema`，避免 LM Studio 对 `json_object` 返回 HTTP400；预检需核对同一协议约束，不能只检查端口。

## 本轮唯一任务：本地模型预检真实握手

目标：在 WSL 正式产品代码中，核实本地模型配置/协议/可启动性的单一缺口，做最小可审查修复。禁止真实云端调用、禁止真实 Vault、禁止改动无关导出或 PDF。

1. 实现子代理最多 12 次工具调用，先读取 `production_compile/provider.rs`、`mod.rs` 的 `preflight_run_launch`、`desktop/workbench.rs` 和现有测试，确定一个可以复现的实际失败。
2. 若没有真实失败，交付具体测试路径与未闭合原因，不制造“修复”。若存在，先添加一个能区分旧错误行为的回归测试，再做最小修改。
3. 本地握手只能使用子代理新建的临时 loopback 服务，或用户已配置的本机只读模型元数据；不能请求云端或写生产凭据。
4. 每个进程有明确 timeout；只运行聚焦的正向、负例和现有预检测试，不重跑旧 Windows 大脚本。
5. 交付实际命令、exit code、修改 diff 和未验收边界。不得 commit/push，由主代理在独立审查后处理。

## 验收与后续
- 第二位独立子代理复核实现，运行一个正向和一个独立负例，并检查是否保留已有改动。
- 任何产品代码必须双独立审查后才能合并/推送。预检通过不自动启动真实模型长任务。
- 本轮交付后读取正式构建入口，采用小步、有超时的 Windows 原生构建和独立门禁；旧 D 盘 R107 只作失败历史。

旧恢复记录 `/mnt/d/Noetome/B19_T03_HANDOFF_20261207_1239.md` 只用于保留历史，不作为正式开发入口。