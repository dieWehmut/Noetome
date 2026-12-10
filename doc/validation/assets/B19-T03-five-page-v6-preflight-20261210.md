# B19-T03 五页 v6 零模型预检记录（2026-12-10）

本记录只证明「同源安装版 + 34–38 五页范围 + live 策略 v6」已在零模型条件下就绪，**不构成真实章节闭环**。

## 固定对象

- 源码提交：`b2c18ff7c486dc7ef20dc64f3216776b63b9377c`（`git archive` 干净树，19,844 文件/2.9 GB；诊断报告 34,434 B / `1cfb0be8…`；`crates/noetome-desktop/src/workbench.rs:884` 为 `request_strategy_version: Some(6)`）。
- 源清单：`D:\NoetomeBuilds\b19-t03-b2c18ff-manifest.json`，19,844 条 bytes/sha256，5,143,351 B / `6917a1f4…`。
- 构建门：`build_windows_release.ps1 -ValidateOnly` → `status=validated_only`、`source_files=19844`、`product_version=0.3.0`；真实构建回执 `status=built_not_installed`。
- 安装器：`Noetome_0.3.0_x64-setup.exe`，343,285,820 B / `377373a2…`；静默安装到 `C:\Users\Lyinn\AppData\Local\Programs\Noetome-B19-T03-b2c18ff`。
- 安装后指纹：desktop `51fa0b4c…`、cli `243183d4…`、uninstaller `116781c3…`；HKCU 卸载项 InstallLocation 指向该根。

## 预检驱动与清单

- 驱动：`D:\Noetome\.artifacts\b19-t03\ui\native-ui-acceptance-p34-38.cjs`，240,597 B / `6b9999b4…`；范围固定 34–38（5 页、范围外 1222），断言新 run 与 `compile_status` 的 `request_strategy_version` 均为 6，并新增 `--preflight-only`：建 run 后写就绪回执、不启动整理。
- 清单：`manifests/pdf-b2c18ff-preflight-20261210-1935.json`，内含 `driver.name/bytes/sha256` 钉；`invoke-acceptance.ps1` 现按 `-Driver`/`-RangeText` 实际传递入口。

## 实跑结果

- 命令：`node native-ui-acceptance-p34-38.cjs <manifest> --preflight-only`，退出码 0，末行 `PREFLIGHT OK`。
- 证据根：`D:\Noetome\.artifacts\b19-t03\ui\evidence\pdf-b2c18ff-preflight-20261210-1935`。
- 回执：`preflight-result.json` 840 B / `b6598490…`，`status=ready_for_live`，`run_id=579861fb-c985-431b-9368-b7f4f4ab461b`，`request_strategy_version=6`，`status_request_strategy_version=6`，`selected_pages=5`，`out_of_scope_pages=1222`，`start_page=34`，`end_page=38`，`status=queued`。
- `compile/create.json` 3,004 B / `a09eb8a5…`；`corpus/pages-34-38.json` 992,601 B / `751e8ec0…`（恰好 34、35、36、37、38 五页）。
- 全部语料解析 1227 页、failed_pages=0；PASS 项含 `preflight.five_page_v6_ready`、`cleanup.primary.verified_install_root_stop`。
- 零模型证据：预检结束时 `compile/compile.sqlite` 尚不存在，未产生任何编译 attempt 或模型请求。

## 明确未验收

- 真实模型编译、严格逐字引文、预算 unknown、暂停与恢复；同 SQLite 快照一致导出；Obsidian 双版阅读；卸载/重装生命周期。
- 预检 ready 只表示可以进入真实五页 live 尝试，不代表问题已修复。
