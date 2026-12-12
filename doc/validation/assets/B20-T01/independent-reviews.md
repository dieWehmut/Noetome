# B20-T01 最终独立复审

2026-12-12，当前分支 258c00f1 上的七个文件，代码对应 7b4d55f9、980f9530。执行环境为 Ubuntu-22.04，WSL Codex CLI 0.169.0，gpt-6.3-astra，max；只读工作区，禁用并行代理，锁内分两次独立启动。两端当前会话推理强度是否完全相同无法证明。

初次两份审查通过了冻结回放，指出浓度例外误拒钾离子、提示词漂移被强制要求、资源上限只核算结束时文件。主代理要求修正前两项，并对修正后的相同版本再次分别派发。下方最终报告保留各自实测边界。临时文件数值是清理前大小，不据此声称全程磁盘峰值已测。

## 同版七文件 SHA-256

```text
df516b1cd35ff4e9043c28d4b6a7992bebefc7c3ca1b842043e7848378de1765  crates/noetome-cli/src/domain.rs
28b1f8a4e151ce3af01d8095ac3b863c30bcc233e1d85bfdf811727d181ea222  crates/noetome-cli/src/production_compile/provider.rs
42ed379ce596bd315c70d3e0b7abed3cb3e01903f51ae57a6a3d911587f79479  crates/noetome-cli/src/production_compile/replay_tests.rs
43521b6eb50e317bac54b3cdb9a05affda99d7e9df9bbc19f1f001b9c2cc6ed0  scripts/b20/extract_t01_fixtures.py
b79ef51b78bfde2099d19be73f331a031b29b00a33452f54bf40110ae728e0d3  tests/test_b20_replay.py
7f75c8f918b297fdce4f2510d5f8ff99ecbdb628677de2d263497c5b017c7dbb  doc/validation/assets/B20-T01/closure.md
08a4ec6355fde23c89c64db3824645307d7c3d0a1678f809d10997b2481bb7e7  doc/validation/assets/B20-T01/offline-replay.md

```

## 来源绑定与失败处理

GO：B20-T01 当前七文件独立只读审查通过，R1–R8 未发现阻塞问题。

- `sha256sum -c <临时目录>/t1.final`：7/7 一致。
- `git diff 258c00f1`、`rg`、Perl SHA/JSON 复核：现行提示词摘要与记录一致；125 单元复算分层 13/9/1/1/1/23，23 对照均为每页最小序号，候选总数 102/102/138。
- `replay_tests.rs:169` 核验请求字节；`provider.rs:294` 历史策略仅测试启用；`mod.rs:914` 生产请求漂移仍拒绝。`replay_tests.rs:337` 失败码、状态与批次断言完整。
- `extract_t01_fixtures.py:225` 验证 ID 双射及引用；`:293` 异常路径仍复核旧库。`python3 -B -m unittest discover -s tests -p test_b20_replay.py -k ControlMappingTests -v`：4/4 通过。

边界：`domain.rs:155` 明文规则影响生产，化学式与同形引用仍存在语法歧义。未构建、未独立重跑原库重放、未验证 L2。无修改。

## 资源边界与生产回归

GO（B20-T01，限 L1 离线回归）

- **阻塞项：无。** 静态核对 R1–R8，现有证据支持 48/48 通过。`replay_tests.rs:169、255、316、355` 核验请求、超时注入、策略漂移及失败落库；`extract_t01_fixtures.py:225、294` 核验候选映射及旧库不漂移。历史策略仅在 `cfg(test)` 生效。
- **非阻塞风险：** `extract_t01_fixtures.py:286、291` 仅限制 Cargo 等待时间、事后统计临时文件，不能保证峰值及全程超时；建议增加全过程截止时间和磁盘配额。`domain.rs:113` 保守拒绝 `[H+][O2]`，属于已声明语法边界；`knowledge_presentation_render.rs:454` 转义标点，未发现新增活动 Markdown 链接。
- **实查：** `sha256sum -c <临时目录>/t1.final` 七项通过；另用 `git diff`、`rg`、`nl`、`sha256sum` 核对调用及报告指纹。
- **边界：** 未构建、重放或独立读取旧库；不覆盖 L2、人工签署及实际资源峰值。
