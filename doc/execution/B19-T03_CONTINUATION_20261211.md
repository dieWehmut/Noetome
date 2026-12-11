# B19-T03 续接状态与执行清单（2026-12-11）

## 权威基线

- 仓库：`/home/lyinn/project/Noetome-mainline`，分支 `codex/b19-t03-local-provider`。
- 起点 HEAD：`eab75059e94be55f782d5502a85fb11c0b944190`，与远端同名分支一致。
- B19-T03 仍为进行中；不重复已独立验收的五页模型运行、两次导出或双版阅读。同源卸载/重装的完成说法已被 20:03 独立证据审查推翻，须见文末证据缺口，不再按旧交接视为已验收。

## 本轮已发生

- 指定 `qoder/Qwen4-Max` 的旧子代理多次启动即返回 HTTP 503，没有产物。
- 子代理 `diag-fix` 未按指定模型派发，报告实际使用 `Kimi-K3.1-Pro`，因此不能作为项目要求的独立审查通过。
- `diag-fix` 已修改且仅修改 `doc/validation/assets/B19-T03-indexed-timeout-diagnosis-20261209.md`，未提交；当前为 13 行新增、13 行删除，`git diff --check` 通过。
- 主代理实算：`crates/noetome-cli/src/extraction_api_transport.rs` 在 `ee34d41` 共 579 行，测试 `timeout_and_cancel_drop_future_and_keep_partial_body` 起于 388、429 闭合，430 为下一测试属性。
- 主代理实算：独立审查报告 `B19-T03-indexed-timeout-diagnosis-review-20261209.md` 在 `b2c18ff` 为 30,092 B / `09dcaf355bbb184ec5ea3c8cf19960df595466c1b3a04df0dd68e6f68ef551ec`；当前修订却写成 `424aaa1`，必须纠正。复审报告在 `424aaa1` 的 30,908 B / `0b0054ad8be5b277091adbaa29f62028f57a705a78692bf6b6f08d0494f35143` 已匹配。
- 修订表仍保留 `compact_evidence.rs:237-298`（应为映射主体 `:240-298`）和正文 `mod.rs:330-380`（应为函数 `:308-386`、调用 `:575-581`），不能仅凭执行者完成回执认定三条 P1 已全部闭环。
- 随后按 `qoder/Qwen4-Max` / `max` 单点派发 `diagnosis-compliant-review`，仍在启动阶段返回 HTTP 503，没有审查报告或新增修改。
- 2026-12-11 06:14 复核：路由目录仍列出 `qoder/Qwen4-Max` 和 `max`，但只能证明可配置，不能证明服务恢复；当时无有效子代理或普通后台任务，旧代理 503 通知仍重复注入。`B19-T03-diagnosis-p1-compliant-review-20261211.md` 仍不存在，不得将其视为已审查。
- 已读取 `dev-log/STATUS.md`、生成待办及 `dev-log/tasks.json`：账本 65 项中仅 B19-T03 为 `in_progress`，其余 64 项完成。当前仅有诊断报告 13 增 13 删和本续接清单未提交，HEAD 与远端同名分支仍为 `eab75059e94be55f782d5502a85fb11c0b944190`。

## 规则冲突

`AGENTS.md` 要求所有子代理显式使用 `qoder/Qwen4-Max`、`reasoning_effort=max`；夜间交接第 90–99 行却写跟随父代理。账本还记录用户曾于 2026-12-09 授权 `diesw/Kimi-K3.1-Pro max`，与当前 `AGENTS.md` 冲突，不能由主代理自行选一条覆盖另一条。实际执行模型已经偏离，本轮不更换模型；后续须由用户明确统一规则，或恢复 Qoder 后按当前 `AGENTS.md` 执行。

## 执行清单

1. 用指定 `qoder/Qwen4-Max` / `max` 单点派发诊断修订的对抗性审查；审查当前未提交 diff、原始审查和真实 Git 对象，列出必须修正项。服务不可用时保留修改并记录阻断，不自动换模型。
2. 若审查提出修复，按指定模型派发一个小步修订任务，再由指定模型独立复核；不将 `diag-fix` 的自我完成结论视为验收。
3. 诊断修订闭环后，按指定模型派发对 run `aeedb009-610b-41fc-b73c-7fbf6e133965`、导出收据和两个隔离 Vault 的独立证据审查；只读真实运行，不重新生成。
4. Obsidian 双版阅读仍以最小 Vault 和可核验截图为目标，不写生产 Vault；先核对仓库实际证据和已加载范围，不虚称科学质量通过。
5. 所有修改通过必要检查及指定模型对抗审查后，再决定提交和推送；B19-T03 的账本完成只能以完整验收条件为准。

## 2026-12-11 10:22 主代理整合更新

- 用户已统一子代理规则：所有实现、验收和对抗性审查子代理必须使用与主代理一致的模型和思考强度；不再指定固定模型，上述历史 `qoder/Qwen4-Max` 阻断由当前用户指令解除。
- `AGENTS.md` 已改为强制继承；`diagnosis-final-review` 与 `evidence-final-review` 均通过未指定模型参数的派发路径启动。
- 诊断修订已更正 `b2c18ff` 独立审查对象、映射主体 `:240-298` 和 `production_compile/mod.rs:308-386` / 调用 `:575-581`；等待独立终审，不视为验收通过。
- 真实五页证据位置以 `B19-T03_INDEXED_CLOSURE_20261210_NIGHT.md` 和 `B19-T03_HANDOFF_20261210_NIGHT.md` 为准：项目 `D:/Noetome/.artifacts/b19-t03/ui/projects/b19-t03-53352a9-live-b-20261210-2152`，导出 `D:/Noetome/.artifacts/b19-t03/ui/exports/b19-t03-53352a9-vault-20261210-2217` 与 `-2218`。
- 新双版阅读将只在新 EvidenceRoot 和显式命名的五页测试 Vault 副本上进行；禁止连接用户既有 Obsidian 实例或生产 Vault。旧 `run-acceptance.mjs` 含旧任务固定文件数断言，复用前必须审查并改为新 Vault 的实际 manifest，而非把旧成功数字套到新运行。

## 2026-12-11 11:00 独立审查结果

- 诊断修订：`diagnosis-final-review` 第二轮 GO，四项 P1 全闭；去重后诊断 35,312 B / SHA256 `35affb966fbf7e80940bafe201b0c8351db4f79cba78c0ae5806606c5a6fdf2f`。报告：`doc/validation/assets/B19-T03-diagnosis-compliant-review-20261211.md`。
- 五页运行与导出：`evidence-final-review` 对指定 run、恢复和双 Vault 导出给 GO；报告：`doc/validation/assets/B19-T03-run-export-evidence-review-20261211.md`。两 Vault 清单 54 条均无差异、43 条证据切片逐字一致、41 个相对链接目标存在。
- 保留范围：scientific_quality=not_run，15 个 PDF issue 待人工；首次 driver 有 BUDGET_SENT_WITHOUT_SETTLEMENT fatal-error；retry-resume.cjs 实算 3,805 B / `8b072d34…`，不是旧交接 3,699 B；UI query 保存目录为空，不能把交接的 query 全过当验收；安装生命周期与双版阅读仍待本任务实测。
- 阅读实现子代理首次 PI_AI_ERROR 且无实际文件，已按继承模型路径重试；没有 GUI 启动、没有生产 Vault 写入。

## 2026-12-11 11:46 阅读工具边界

- `reading-harness` 交付新工具；Windows 20/20、WSL 19 pass / 1 Windows skip，未运行 GUI。独立 `reading-code-review` NO-GO，报告 `doc/validation/assets/B19-T03-obsidian-harness-review-20261211.md`：独立预期链接、junction canonical 防护、完整 Playwright 树与外联阻断、spawn 进程树清理四项 P1 未满足。
- `reading-hardening` 正在原两份文件内修复并离线测试；未启动 Obsidian。原计划 EvidenceRoot `D:/NoetomeBuilds/b19-t03-reading-20261211-1135` 尚未创建，不得把参数预检当作真实运行。

## 2026-12-11 12:06 加固中间态与主代理整合

- `aa3d849` 已推送：仅包含已独立 GO 的规则、诊断和真实导出证据，不含未完成阅读脚本。
- `reading-hardening` 已停止修改：独立链接图、canonical 路径、完整 Playwright 两包 pin、renderer route/offline 参数和定向进程树 helper 已接入；WSL 为 14 pass / 5 fail / 1 skip，当前不得启动 GUI。
- 主代理接手整合测试及实现审查：真实链接 parser 与 resolvedLinks、截图双射、Windows 重定向、包锁生成、进程树存活身份和失败清理。真实执行前必须重新独立 GO，不接受仅有 helper 或源码正则。

## 2026-12-11 12:48 阅读候选版本待独立复核

- 已固定完整 Playwright 1.65.1 两包 176 个文件，锁文件 `doc/validation/assets/B19-T03-playwright-1.65.1-lock-20261211.json`；源 Vault 54 文件/43 Markdown/41 内部链接。
- Windows 原生离线测试 25/25 通过，包含 NTFS junction 拒绝；WSL 25 项 23 pass/2 Windows-only skip。不是 GUI 通过。
- `reading-code-rereview` 正在只读复核，收到 GO 前不启动 Obsidian。

## 2026-12-11 13:24 独立复核与修复

- `reading-code-rereview` NO-GO：源链接图空时 `not_present` 仍可直接 PASS。已修复为空图 failed、评估永不放行，并绑定冻结 manifest/run/54文件/43 Markdown/41链接；失败的链接覆盖不再记 executed。
- 新增/更新离线负例，Windows 25/25 通过；`reading-final-review` 正在只读确认此闭环。未启动 GUI，未写生产 Vault。
- 全量 Python 回归超时终止；账本+compile 17 pass/2 skip，PDF 套件因解释器 3.10 而非 worker 固定 3.12.14 失败，不宣称全量通过。

## 2026-12-11 14:01 真实运行失败与恢复

- `reading-final-review` 仅对修复后的代码和离线测试给 GO，报告 `doc/validation/assets/B19-T03-obsidian-harness-final-review-20261211.md`；不是 GUI 通过。
- 已实际启动隔离 Obsidian 1.6.7（root PID 21256，动态 CDP 55889），写入新目录 `D:/NoetomeBuilds/b19-t03-reading-20261211-1250`，有 metadata-cache 46 条、索引顶部/滚动截图。运行随后报 `Error: EBUSY: resource busy or locked, read`，未生成 result.json；取消 job `pwsh-7098b6d378574276` 后已确认 Obsidian 进程 0、55889 listener 0。旧目录保留不改。
- `runtime-failure-hardening` 正补齐异常时 result/failure 证据、清理 deadline 和运行时文件读取边界。真实链接截图未遍历，1.15.1 尚未启动；整体 B19-T03 仍不可 complete。

## 2026-12-11 15:28 异常证据修复已落盘

- `runtime-failure-hardening` 出现多次 HTTP 503 后返回完成；主代理核对 runner `7a89dc8f6b7ceec517768155d859fce1655cc4e7226ac80922f197bb43f15835`、test `d50663b8de2300168dd9a4e575a2e07063eed8d7c44762f48906b55f462c6614`。
- Windows 主代理复跑 `node --check` 两文件通过、`node:test` 31/31；新增运行时 `.obsidian` 读取失败记录、清理超时、顶层失败落盘等负例。未启动第二次 GUI。
- `runtime-failure-review` 正独立检查最终清理与证据；收到 GO 前不重复真实运行。旧失败目录保持冻结。

## 2026-12-11 16:15 第三次真实结果与诊断

- `runtime-helper-review` 代码 GO；新目录 `D:/NoetomeBuilds/b19-t03-reading-20261211-1603` 两版 runtimeVersionMatch true、正文预览和 41 internalLinks/listItems 可见，但 layoutReady false、getCache 产生46条空链接伪记录、41链接未遍历，Stop 后 root+3 descendants/CDP 残留，均失败。job `pwsh-fdd8cfda98a14cb9` 取消后已核实 Obsidian=0、53968/60889=0。旧目录不改。
- 只读 `gui-behavior-diagnosis` 定位：须 getFileCache(TFile)，先等待 workspace.layoutReady；左右选择器应匹配 mod-left/right-split；/Date(ms)/ 统一 UTC，Stop code0 不等于消失，必须 root/children CIM 复查为零+CDP关闭。`gui-behavior-repair` 正在实现；禁止放弃真实链接/截图要求。

## 2026-12-11 19:57 双版真实阅读闭环

- 最终真实 EvidenceRoot：`D:/NoetomeBuilds/b19-t03-reading-20261211-1945`，只在新隔离目录与测试 Vault 副本运行；旧失败证据目录与原始 run/导出均未修改。
- 固定 runner `scripts/acceptance/b19_t03_obsidian_reading.mjs` SHA256 `6dcf04b509d0acedd7918a600a5e58b6ef12844aa2e5abe3b21a0c06fc616a0a`；测试 `66f5fe7eeab63fd47d210e2ba41adeaeae76c8697c8d2bb22636215c84798499`。主代理 Windows 56/56，WSL 50 pass / 6 Windows-only skip；CDP 无监听专项审查 GO，见 `doc/validation/assets/B19-T03-obsidian-cdp-notfound-review-20261211.md`。
- 两版真实运行均 pass：43 个 manifest 文件缓存、41 个唯一内部链接目标全部打开并正文渲染，41 张逐链接截图加索引顶部/滚动各 43 张；unresolved/anchorMissing/openFailure、console/page/request errors 均为 0。
- 两版源 Vault 与隔离副本前后 hash 不变、运行版本与布局通过；每版 root + 3 verified descendants 定向停止，remaining=0，动态 CDP 关闭。当前独立进程查询无 Obsidian.exe。
- `final-fingerprint.json` 的规范化 summary SHA256 为 `cf41ff646642e8639fd1ad2e7478612c260af11a9eb24bd22085cadb1482db53`，文件自身 SHA256 为 `82adce2b7e241f1643a0bf3be03bc508ecd4371aa08f54eded8d91ba5688dd29`；独立 `real-reading-evidence-review` GO，348 项证据逐文件 bytes/SHA 无差异，报告见 `doc/validation/assets/B19-T03-obsidian-real-reading-review-20261211.md`。
- 本次不代表逐张 86 图语义审查、科学知识质量、PDF/模型抽取正确率或全部产品验收；这些边界仍保留。

## 2026-12-11 20:03 同源安装生命周期独立证据 NO-GO

- `install-evidence-review` 只读核验：`53352a9adc80e8b4d07b483e95b0e4cac7dc0fa0` 构建 manifest、安装器和 `desktop-install.json` 的真实 source commit / installer exit 0 一致；当前 desktop `3e9c028c2edacdfe06e3ddb1064f3f5977cf6f7d0d02c28f6c4b13097605506f`、cli `5ce6d656bf5dc230b0ae485d71a946275d659f658320cdc112b555c6cc3faf5d`、uninstaller `116781c353f11c50c2fa0bb97f36bb079381b584df9daa8fc1a77c743bc25180` 与安装收据一致。
- P1 证据缺口：`D:/Noetome/.artifacts/b19-t03/53352a9-install` 只有安装收据与运行日志，没有干净卸载前后指纹、zero-residue、post-verify、同源重装或三 hash 前后一致收据。`D:/NoetomeBuilds` 与 artifacts 现有 `zero-residue/post-verify` 属于 `install-lifecycle-diesw-9760b3a`，不是本提交。
- `doc/execution/B19-T03_INDEXED_CLOSURE_20261210_NIGHT.md:34-38` 原本明确生命周期未验收；`doc/execution/B19-T03_HANDOFF_20261210_NIGHT.md` 的“完成”说法已按证据更正，不能再自动重复本条。完整安装生命周期保持未验收，B19-T03 不 complete。
- 会话历史检索当前不可用，无法从该渠道发现另一份收据；文件路径穷举只找到上述缺口。报告：`doc/validation/assets/B19-T03-install-lifecycle-evidence-review-20261211.md`。不冒用旧 9760b3a 收据，也不把这一证据审查误记为生命周期通过。
## 2026-12-11 20:58 同源安装生命周期真实行为 GO

- 前文 20:03 的 NO-GO 是当时证据缺口结论；随后已按同一固定测试安装执行真实生命周期，旧 `9760b3a` 收据没有移植。新证据根：`D:/Noetome/.artifacts/b19-t03/install-lifecycle-53352a9-20261211-2012`。
- 真实 `commands/uninstall.result.json`：固定 root 的 `uninstall.exe /S _?=<root>` exit 0，SHA256 `b931beb3be4c4f3be7ee35433785ba51aad5b1d363dfefd73260c9152cc73926`。`reinstall-only-2050/zero-residue.json` SHA256 `ba80cd55d7c67bf5ada7e9564dd32838dbe796e16ae1982667ec5f55ac33cbb5`，安装根、注册、三候选快捷方式与进程均零。
- 真实 `reinstall-only-2050/commands/reinstall.result.json`：固定安装器 `/S /D=<root>` exit 0、25 秒，SHA256 `d509cc042c446d7448cd348dd7db213bf0c6a5b06353df39f29bf8bf3d9f05f3`。当前 desktop/CLI/uninstaller 三 hash、source `53352a9`、payload manifest `b8bd4d7a…`、HKCU 64/32 同一逻辑注册、两个真实快捷方式及无运行进程均独立核实。
- 受保护配置、WebView 配置和测试项目 before/cleanup/current 完全一致；补充只读 `post-reinstall-protection-audit.json` pass=true。生产 Vault 仅根元数据未变，未声称内容级 hash。
- 独立 `lifecycle-evidence-final` 对真实行为 GO、无产品 P1。保留脚本 P2：可选 `Programs/Noetome/Noetome.lnk` 被误要求存在，原始 `reinstall-only-2050/summary.json` 保持 failed，不能改写为 passed；同样保留此前预检、helper 指纹和目录使用失败的全部历史。真实行为与原始 driver 全绿是不同结论。报告：`doc/validation/assets/B19-T03-install-lifecycle-real-review-20261211.md`。

## 当前禁止

- 不重复五页真实模型运行、导出、同源安装或卸载。
- 不修改生产 Vault、旧 run、原始请求/响应或失败证据。
- 不提交尚未完成独立复核的诊断报告，不将子代理任务板 completed 当作验收通过。