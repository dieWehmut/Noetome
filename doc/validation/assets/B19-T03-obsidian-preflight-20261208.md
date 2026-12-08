# B19-T03 双版 Obsidian 只读预检（obsidian-preflight）

- 共享任务：task-7「准备双版 Obsidian 只读验收」，tree=tree-f88050adc04f1e92（tasks=reading），已 claim（revision 1→2）。
- 执行者：obsidian-preflight（qoder/Qwen4-Max max）；日期：2026-12-08（Asia/Shanghai，实测窗口 18:41–19:04）。
- 权威树：`/home/lyinn/project/Noetome-mainline`（WSL Ubuntu-22.04），分支 `codex/b19-t03-local-provider`，HEAD `c9e7edf`。本文件是本轮唯一写入文件；未改任何其他文件。
- 边界遵守：全程未启动/关闭任何 Obsidian、未创建 vault、未读取任何 vault 笔记正文、未读取 `C:\Users\Lyinn\AppData\Roaming\obsidian` 内容（仅 Test-Path 存在性=True）。只读对象限于 exe/asar 二进制指纹、注册表元数据、进程名/路径、harness 脚本与既有验收 JSON。未发模型请求，未调用 OpenViking/记忆工具。

## 0. 结论摘要

1. 本机安装版 Obsidian = **1.6.7**（`C:\Program Files\Obsidian\Obsidian.exe`，与产品最低支持基线一致，字节与 B06V-T03 冻结记录完全一致）。
2. 当前官方稳定版实测 = **1.15.1**（官方 stable 频道 `latestVersion=1.15.1`，beta=1.16.0 不纳入）。项目记录中的 1.15.1 属实：B19-T03 证据目录已有完整 1.15.1 运行时与 2026-11-26/12-01 两轮真实阅读结果；1.15.0 是 B06V-T03 时代（2026-11-06）的稳定版，现已过期。
3. **本机不存在已安装的 1.15.1**：1.15.1 只以测试运行时形式存在于 `D:\Noetome\.artifacts\b19-t03\obsidian\app-1.15.1\`。双版验收应使用「安装版 1.6.7 + 证据目录 1.15.1 运行时」组合，两者字节均已实测锁定。
4. 测量时（18:41、18:51、19:04 三次复核）**没有任何 Obsidian 进程在运行**（count=0）。
5. 已有可复用的安全验收入口（B19-T03 harness，见 §4），但其 `PINS.json` 与磁盘现状存在 **2 处未登记漂移**（capture/ps1 在 fix3 钉值之后又被修改），且现有 `runtime-identity.json` 钉的是 1.6.7+1.15.0 旧组合——直接跑会验错版本对。**必须先重建 identity 与 PINS 再执行**（§6 步骤 1–2）。
6. 真实章节导出尚未发生：B19-T03 于 2026-12-08T04:31Z 因 diesw 凭据 GROUP_DELETED 阻塞、08:35Z 凭据迁移后 reopen/start。现有 vault-t03-* 是 11 月 v6 历史导出的复制品，不是本轮真实导出。本预检不宣称任何阅读验收通过。

## 1. 环境与测量方法

- OS：Microsoft Windows 11 Pro，10.0.26300（build 26300），x64。
- 测量通道：DSH `pwsh`（Windows PowerShell，Get-Item/VersionInfo/Get-FileHash/Get-CimInstance/注册表只读）、`fl_bash`+node（asar 头解析）、WSL `python3`（JSON 记录核对）。所有命令只读；未执行任何安装器、未调用 obsidian:// 协议。
- 关键实测命令（可复现）：

```powershell
# exe 版本/字节/SHA（对每个候选路径）
$i = Get-Item -LiteralPath $p; $i.VersionInfo.FileVersion; $i.VersionInfo.ProductVersion
(Get-FileHash -LiteralPath $p -Algorithm SHA256).Hash
# 运行状态（只取名称/路径，不取命令行，避免读到 vault 路径以外的私人信息）
Get-CimInstance Win32_Process -Filter "Name LIKE '%obsidian%'" | Select-Object ProcessId,Name,ExecutablePath
# 安装登记与协议处理器（只读注册表，不触发）
Get-ItemProperty 'HKLM:\SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall\*','HKCU:\SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall\*' | Where-Object DisplayName -like '*Obsidian*'
(Get-ItemProperty 'Registry::HKEY_CLASSES_ROOT\obsidian\shell\open\command').'(default)'
```

```bash
# asar 内 package.json 版本（node 只读解析，不解包、不执行应用代码）
node -e 'const b=fs.readFileSync(p);const size=b.readUInt32LE(4);const strLen=b.readUInt32LE(12);
  const h=JSON.parse(b.slice(16,16+strLen).toString("utf8"));const ds=8+size;
  const e=h.files["package.json"];const pj=JSON.parse(b.slice(ds+ +e.offset,ds+ +e.offset+e.size).toString("utf8"));
  console.log(pj.name,pj.version)'
# 官方稳定频道（只读 HTTP GET）
curl -s https://raw.githubusercontent.com/obsidianmd/obsidian-releases/master/desktop-releases.json
```

## 2. 实测盘点：路径 / 版本 / 字节 / SHA256

### 2.1 可执行文件（全部 2026-12-08 实测）

| # | 路径 | 存在 | FileVersion | ProductVersion | 字节 | SHA256 |
| --- | --- | --- | --- | --- | --- | --- |
| A | `C:\Program Files\Obsidian\Obsidian.exe` | 是 | 1.6.7 | 1.6.7.0 | 176761056 | `2156f15d12da8cc292fe0cc1884f32410fa187fede67beb6102cfcdc6442fbe2` |
| B | `D:\Noetome\.artifacts\b19-t03\obsidian\app-1.15.1\Obsidian.exe` | 是 | 1.15.1 | 1.15.1.0 | 238317328 | `c49cdc4621c3817e52c525517ae9698646002b68577ff58e787464e057167fcb` |
| C | `D:\Noetome\.artifacts\b19-t03\obsidian\app-1.6.7\Obsidian.exe` | 是 | 1.6.7 | 1.6.7.0 | 176761056 | `2156f15d…442fbe2`（与 A 逐字节同 SHA） |
| D | `D:\Noetome\.artifacts\b06v-t03-runtime-20261106\win-x64\Obsidian.exe` | 是 | 1.15.0 | 1.15.0.0 | 239209744 | `7cf93dfb355d834eb1868e91cc55927199dbf3673d28526e688e38232f93c4ea` |
| E | `C:\Users\Lyinn\AppData\Local\Obsidian\Obsidian.exe` | 否 | — | — | — | — |
| F | `C:\Users\Lyinn\AppData\Local\Programs\Obsidian\Obsidian.exe` | 否 | — | — | — | — |
| G | `D:\Noetome\.artifacts\b06v-t01-v2-20261106\stable-runtime\Obsidian.exe` | 否（目录已不存在） | — | — | — | — |

- A 的 LastWriteTime=2024-07-18T22:53:32+08:00；B=2026-11-12T22:53:08+08:00；D=2026-10-31T03:29:04+08:00。
- A/C 与 B06V-T03 冻结记录 `doc/validation/assets/B06V-T03/runtime/minimum-runtime-prepared.json` 的 exe SHA 完全一致；B/D 与 `b19-t03/obsidian/shas.json`（2026-11-26 生成）及 `obsidian-t03-*-result.json` 内钉值一致。
- 递归搜索 `D:\Noetome\.artifacts` 下全部 `Obsidian.exe`：仅 B、C、D 三处（加安装版 A），无其他隐藏副本。

### 2.2 ASAR 与包版本（node 只读解析 app.asar 内 package.json）

| 路径 | 字节 | SHA256 | 包版本 |
| --- | --- | --- | --- |
| `C:\Program Files\Obsidian\resources\app.asar` | 1172522 | `4e6cab84d7d1ff5f63e6cb8fe742e99a8522cf4ee0d3e6c22495fb49928d2ad0` | obsidian 1.6.7 |
| `C:\Program Files\Obsidian\resources\obsidian.asar` | 22737197 | `ec2f038fc2f6ba59764bd737461afa21b5b32e5726b4922fdf1e2fd7c3b5cb8c` | —（运行时 asar） |
| `D:\Noetome\.artifacts\b19-t03\obsidian\app-1.15.1\resources\app.asar` | 73446 | `57ef210c4e901f2f91f27f2365bdc082b8527a176b03a630921aabf1f888010b` | obsidian 1.15.1 |
| `D:\Noetome\.artifacts\b19-t03\obsidian\app-1.15.1\resources\obsidian.asar` | 24715194 | `42bf7f34782752f159d63c17ac6bac4ad01dd55709578f9879f76f8295abb2eb` | — |
| `D:\Noetome\.artifacts\b19-t03\obsidian\app-1.6.7\resources\app.asar` | 1172522 | `4e6cab84…28d2ad0`（同安装版） | obsidian 1.6.7 |
| `D:\Noetome\.artifacts\b19-t03\obsidian\app-1.6.7\resources\obsidian.asar` | 22737197 | `ec2f038f…b5cb8c`（同安装版） | — |
| `D:\Noetome\.artifacts\b06v-t03-runtime-20261106\win-x64\resources\app.asar` | 73446 | `53cf8fd4a59718bb941db2e4b82eedc775f3e3ae38e978d9692cb0eab5ae65eb` | obsidian 1.15.0 |
| `D:\Noetome\.artifacts\b06v-t03-runtime-20261106\win-x64\resources\obsidian.asar` | 24553884 | `0e6383301078a798f0f3bdb42bdb606d904ada77eab8c8fc89da533573979248` | — |

- B 目录含完整运行时（`app.asar.unpacked`、`Obsidian.com`、ffmpeg.dll 等），可独立启动；C 目录与安装版字节一致。

### 2.3 安装登记 / 协议 / 运行状态

- 卸载登记（HKLM）：DisplayName=Obsidian，DisplayVersion=**1.6.7**，UninstallString=`"C:\Program Files\Obsidian\Uninstall Obsidian.exe" /allusers`（全机器安装；InstallLocation 字段为空）。无 1.15.x 安装登记。
- `obsidian://` 协议处理器（HKCR，只读未触发）：`"C:\Program Files\Obsidian\Obsidian.exe" "%1"` → 协议调用会打开 1.6.7 安装版，验收时禁止用协议入口以免误启日常配置。
- 进程：`Get-CimInstance Win32_Process -Filter "Name LIKE '%obsidian%'"` 三次（18:41/18:51/19:04）均 **0 条**。
- `%APPDATA%\obsidian`（日常配置目录）存在=True，**内容未读取**；后续验收必须用隔离 `--user-data-dir`，不得触碰该目录。
- 工具链：node `C:\Program Files\nodejs\node.exe` v24.18.0；Windows Python `C:\Users\Lyinn\anaconda3\python.exe` 3.12.7；WSL python3 3.10.12。

## 3. 官方稳定版核实（1.15.1 属实）

- 2026-12-08 经 web-search-safe `web_fetch` 只读获取 `https://raw.githubusercontent.com/obsidianmd/obsidian-releases/master/desktop-releases.json`（HTTP 200，未截断）：
  - stable：`minimumVersion=1.1.9`，`latestVersion=1.15.1`，`downloadUrl=https://github.com/obsidianmd/obsidian-releases/releases/download/v1.15.1/obsidian-1.15.1.asar.gz`，`hash=P2gIwUIEBjNJ1aelm58vY3lYBj+oXu6+dn4T4G0xTA8=`（base64-SHA256）。
  - beta：`latestVersion=1.16.0`（不纳入验收）。
- 本地已存官方安装器与更新包（`D:\Noetome\.artifacts\b19-t03\obsidian\downloads\`，2026-12-08 重测 SHA 与 `shas.json` 一致）：
  - `Obsidian-1.15.1.exe`：339406872 B，`218c7d30acc065355ce94719dd996d5e2a2347cde3811ea5dc29380583f02b58`
  - `Obsidian-1.6.7.exe`：247126040 B，`a5f647be9200c9cd82fd0bdd8b86fa6a8ed958fbc7e1651ea7e921c282a17f1f`
  - `obsidian-1.15.1.asar.gz`：8562390 B，`3f6808c14204063349d5a7a59b9f2f637958063fa85eeebe767e13e06d314c0f`
- **频道 hash 与本地 asar.gz 逐字节匹配**：base64 解码 `P2gIwUIE…` = `3f6808c1…314c0f`（python3 实测 MATCH）。即本地 1.15.1 更新包就是当前官方 stable 频道原件。
- 历史脉络：B06V-T03（2026-11-06）时 stable=1.15.0、1.15.1 尚为 beta（见 `doc/validation/B06V-T03.md` 与 `official-changelog-page.bin`）；B17（2026-11-18）profile 内已出现 `obsidian-1.15.1.asar`；B19-T03（2026-11-26 起）已按 1.15.1 建立运行时并跑过两轮。`doc/technical/VISUAL_COMPATIBILITY.md` 的矩阵仍写 1.15.0（历史快照），按该文件自身规则「后续稳定版变化必须另行核官方原件并真实验收」，本轮双版阅读验收应以 1.15.1 为当前稳定版重新取证，不得沿用 1.15.0 结论。
- 注：DSH 内置 `web_fetch`（DeepSeek fetch 端点）对该 URL 返回 HTTP 404 失败；改用 web-search-safe MCP fetch 成功。失败通道已如实记录，不影响结论（成功通道为官方 raw.githubusercontent.com 原件）。

## 4. 已有安全 UI/CLI 检查入口（只读盘点，均未执行）

### 4.1 B19-T03 阅读验收 harness（首选，位于 D 盘证据区）

目录：`D:\Noetome\.artifacts\b19-t03-obsidian-20261204\harness\`（WSL 视角 `/mnt/d/Noetome/.artifacts/b19-t03-obsidian-20261204/harness/`）

| 文件 | 作用 | 关键安全性质（源码实读） |
| --- | --- | --- |
| `launch-obsidian.mjs`（7873 B） | 启动单个钉定版本 | 拒绝已存在 work 目录；把导出 vault 逐字节复制到 `<work>/vault`（复制前后 SHA 核对，源只读）；写隔离 profile `<work>/profile`，`obsidian.json` 只含该副本 vault；`spawn(exe,['--user-data-dir=<profile>','--remote-debugging-port=<port>','--remote-debugging-address=127.0.0.1','--no-sandbox'])`；随机回环端口；`--identity` 按路径+bytes+SHA 匹配钉值，不匹配拒绝启动；**永不写源 vault** |
| `capture-obsidian.mjs`（现 100768 B） | Playwright/CDP 读取渲染结果 | 支持 `--format-floor`（格式下限声明）与 `--source-census`（源侧计数三分支：expected>0&&observed==0→fail；expected==0&&observed==0→FORMAT_NOT_APPLICABLE；expected==0&&observed>0→FORMAT_UNEXPECTED；未提供 census 保持 fail-closed） |
| `run-reading-acceptance.ps1`（现 18010 B） | 双版本编排 | 必填 `-Vault -WorkRoot -Out -FormatFloor`；可选 `-Identity`（默认取 harness 上级目录 `runtime-identity.json`）、`-SourceCensus -ExpectedExportRunId -EvidenceRunId -HumanReviewDir -RunId -Versions -CaptureTimeoutMs -LaunchTimeoutMs`；要求 identity 恰含 2 个不同 file_version；校验 vault 内 `export-manifest.json` 存在且运行前后 SHA 不变（SOURCE_EXPORT_CHANGED 即 overall 失败）；每轮独立输出目录；只回收自己启动的 pid（exe+profile+port 三重核对后 taskkill /T /F）；`$LASTEXITCODE` 逐步检查；overall≠passed 时 exit 1 |
| `run-selftest.mjs` / `make-fixture.mjs` | 合成夹具自测 | 仅生成/使用 harness 内 fixture-vault*，不触真实导出 |
| `lib/list-obsidian.ps1`（268 B） | 只读列出 Obsidian 进程（pid/ppid/cmd） | 纯 Get-CimInstance，无副作用 |
| `lib/check-ps1.ps1`（364 B） | PS1 语法解析检查 | Parser::ParseFile，只读 |
| `lib/common.mjs`（2367 B） | 指纹/路径/JSON 工具 | 只读工具函数 |
| `PINS.json`（32804 B） | fix3 后钉值清单 | status=fix3-updated（2026-12-04T01:48Z）；**与磁盘现状有漂移，见 §5-G1** |
| `REPORT.md`（24937 B） | harness 交付报告 | 明示「合成夹具两版本（1.6.7/1.15.0）自测 passed；真实导出 Vault 阅读验收未运行」 |

- 依赖：Playwright 模块 `D:\Noetome\.artifacts\b19-t03\ui\runtime\node_modules\playwright\index.mjs`（存在=True，ps1 默认值）；node 固定 `C:/Program Files/nodejs/node.exe`（存在，v24.18.0）。
- 既有 identity：`D:\Noetome\.artifacts\b19-t03-obsidian-20261204\runtime-identity.json`（2026-12-04T00:42Z）钉的是 **min-1.6.7（安装版）+ stable-1.15.0（b06v-t03-runtime）**，不含 1.15.1 → 不能直接用于本轮双版验收（§6 步骤 1 重建）。
- 既有探针脚本 `probe-runtime.ps1`（同目录上级）：只读刷新 identity 的模板，硬编码 1.6.7+1.15.0 两路径，可改路径后复用（本轮未执行、未修改）。
- fix3 审查链（只读参考）：`b19-t03-obsidian-harness-fix3/REPORT.md`（13 条 P1 修复+合成夹具双版本 passed、4 轮负向夹具 failed、15 个自启 pid 全部回收）；`b19-t03-obsidian-review-fix3-b/REPORT.md`（定稿：harness 有条件 GO，G1–G7 未满足前不得出具验收判定；真实导出阅读 NO-GO）；`b19-t03-lead-check/D-32-obsidian-b-review-ruling.md`（P1-10 三分支裁定、P1-5 条件/单位核对缺口、规模彩排数据）。
- 规模彩排（2026-12-04，历史导出 415 篇）：`b19-t03-obsidian-scale-rehearsal/out/reading-scale-20261204-125236/reading-acceptance.json` overall=**failed**（两版本均 failed；正文完整性/条件单位核对缺口）。这是历史彩排不是本轮验收，但证明大语料下必须带 format-floor+census+正文断言。

### 4.2 更早的 B06V 视觉验收入口（仓库内，备用）

- `doc/validation/assets/B06V-T01/native/launch_capture.py`（152 行）：隔离 profile+CDP+Playwright 截图链路，finally 中只清理自有 pid/port/profile；配套 `capture_image.mjs`。历史上用于 1.6.7/1.15.0 明暗 64 组合矩阵（`doc/validation/B06V-T03.md`）。
- `doc/validation/assets/B06V-T03/runtime/`：冻结的最低/稳定运行时记录、官方原件与解包命令（`extraction-commands.json`），可作为「新测试目录解包、不覆盖安装」的操作范本。
- 11 月 B19 阅读入口：`D:\Noetome\.artifacts\b19-t03\obsidian\run-t03.mjs` → `run-acceptance.mjs`（playwright-core 路径 `…/b19-t03/obsidian/node_modules/playwright-core/index.js`），源 vault 固定 `NOETOME_VAULT_SOURCE=D:/Noetome/.artifacts/b19-t02-chapter-20261120/vault-indexed-v6-chapter-768-t03`；产物 `obsidian-t03-1.15.1-result.json` / `obsidian-t03-1.6.7-result.json`（2026-12-01T10:23Z，schema=b19-t03.obsidian-reading-acceptance/1，failures=[]）。**这些是 v6 历史导出的结果，不证明本轮真实章节导出已验收。**

### 4.3 仓库内只读 CLI（WSL python3 实测 --help 成功）

- `scripts/prepare_scan_obsidian.py`：把已捕获的 live 扫描结果准备成新 Obsidian 捕获输入；自述「never runs the product CLI, launches Obsidian, accesses credentials, or initiates a recognition request」。参数 `--vault --case --api-config … --playwright-module`。属 B06V 扫描线，非本轮章节阅读必需。
- `scripts/verify_managed_vault.py`：B07-T03 托管 vault 更新链只读校验器（control/baseline/vault/releases + SQLite + owner.json），退出码 0/1/2。仅当本轮导出走 managed-vault 链时适用。
- 两者 --help 均在 WSL python3 3.10.12 下退出 0；未对任何真实 vault 执行。

## 5. 缺口与风险（执行前必须处置）

- **G1（硬）harness 钉值漂移**：PINS.json（fix3-updated，2026-12-04T01:48Z）钉 capture=52093 B/`cb708031…`、ps1=12956 B/`d7d0d665…`；磁盘实测 capture=**100768 B/`8535e678e321b719d13b5069fa61ef1e588848a85f835f36d456e2ae3c5b224e`**（mtime 2026-12-06 17:34）、ps1=**18010 B/`b403db2fc3d6a3db78a2c1fe462583db20c6fb766e668ae1c00d13ca2ade46fe`**（mtime 2026-12-04 19:46）。其余 7 个钉值文件（launch/run-selftest/make-fixture/lib×3/REPORT）全部 MATCH。新哈希未登记进 PINS（grep 0 命中），即 fix3 之后又有一轮未归档修改（ps1 已含 P0-1 format-floor 强制、P1-10 census、P1-9 轮次隔离；capture 已含 source-census）。**处置：由 lead 指派补一轮 fix4 登记/复审，重建 PINS 与 REPORT 后再用于正式判定；本预检未改动 harness 任何文件。**
- **G2（硬）identity 版本对过期**：现有 runtime-identity.json 钉 1.6.7+1.15.0；本轮双版=1.6.7+1.15.1。ps1 要求恰 2 个不同版本且 launch 按 SHA 匹配，直接跑会启动 1.15.0 或拒绝。**处置：按 §6 步骤 1 生成新 identity（新文件，不覆盖旧记录）。**
- **G3（硬）真实导出未发生**：B19-T03 账本 2026-12-08T04:31Z block（diesw 五次 HTTP 403，GROUP_DELETED），08:35Z 凭据迁移后 reopen/start；真实章节编译/导出仍在进行。vault-t03-*（11 月）与 b17 reading vault 均为历史产物。**处置：等待本轮真实导出落盘并带 export-manifest.json 后才启动阅读验收；此前不得读取任何「新隔离 vault」。**
- **G4（中）条件/单位人工核对缺口**：D-32 裁定 P1-5——历史 415 篇中 excerpt 非空仅 4 且全是标题，human_review 全 null；DESKTOP_ACCEPTANCE.md:23 要求「条件/单位核对」。现 ps1 有 `-HumanReviewDir` 参数，但需要真实人工/独立核对产物填充，不能由渲染截图代替。
- **G5（中）VISUAL_COMPATIBILITY 矩阵过期**：`doc/technical/VISUAL_COMPATIBILITY.md` 仍钉 1.15.0/MathJax4.1.3/Pele1.8.0；1.15.1 的 MathJax/流程引擎版本未实测。若本轮章节含公式/流程图，须按 B06V 方法在 1.15.1 运行时重新取 window 版本与执行脚本 SHA；纯文本+链接章节可先按阅读验收口径执行并如实记录引擎未测。
- **G6（低）playwright-core 路径未复核**：4.2 的 11 月入口引用 `…/b19-t03/obsidian/node_modules/playwright-core/index.js`，本轮未单独确认其存在（4.1 首选入口用的 playwright/index.mjs 已确认存在）。若回退到 11 月入口需先 Test-Path。
- **G7（低）安装版卸载/重装回执未做**：B19-T03 验收条款要求「干净用户目录安装、卸载及重装并保存回执」。本机 Obsidian 为 /allusers 安装（Program Files），与 Noetome 安装版 currentUser 模式不同；Obsidian 侧是否需卸载重装由 lead 按验收口径裁定——若需要，必须在新测试目录解包官方安装器（已有 1.6.7/1.15.1 安装器原件+SHA），不得覆盖日常安装。
- 其他事实：`%APPDATA%\obsidian` 存在但内容未读；D 盘 `D:\Noetome` 是另一份 main 分支工作树（HEAD c707ec8，含 B19_T03_DIESW_HANDOFF_20261208.md 等未跟踪交接文档），本预检只读引用其 .artifacts 证据，未改其文件；权威树以 WSL `Noetome-mainline`（codex/b19-t03-local-provider）为准。

## 6. 可行验收步骤（待真实导出后执行；本轮均未执行）

前置：G1 处置完成（harness 重新钉值+复审）、G3 解除（本轮真实章节导出落盘，含 `export-manifest.json`，源 SHA 冻结）。以下命令均为将来执行模板，路径以实测为准。

1. **重建双版 identity（新文件，只读测量）**：仿照 `probe-runtime.ps1`，把 versions 改为
   - `min-1.6.7` → `C:/Program Files/Obsidian/Obsidian.exe`（sha `2156f15d…`）
   - `stable-1.15.1` → `D:/Noetome/.artifacts/b19-t03/obsidian/app-1.15.1/Obsidian.exe`（sha `c49cdc46…`）
   输出到新路径（如 `…/b19-t03-obsidian-20261208/runtime-identity-1.6.7-1.15.1.json`），不覆盖 2026-12-04 旧件。
2. **重新钉值 harness**：对 fix4 后的 capture/ps1 等重算 bytes+SHA 写入新 PINS（保留旧 PINS 原件），跑 `lib/check-ps1.ps1` 语法检查与 `run-selftest.mjs` 合成夹具双版本自测（1.6.7+1.15.1），负向夹具至少覆盖 format-floor=0 恒真、census 缺失 fail-closed、空链接/空标题。
3. **准备隔离阅读副本**：真实导出 vault（只读源）→ 由 launcher 自动逐字节复制到 `<work>/vault`；导出侧同时产出 format-floor 声明（每格式最小计数）与 source-census（源侧每格式计数，独立于渲染）。
4. **双版本阅读验收**（Windows PowerShell，node v24.18.0）：

```powershell
& 'D:\Noetome\.artifacts\b19-t03-obsidian-20261204\harness\run-reading-acceptance.ps1' `
  -Vault '<本轮真实导出vault>' `
  -WorkRoot 'D:\Noetome\.artifacts\b19-t03-obsidian-20261208\work' `
  -Out 'D:\Noetome\.artifacts\b19-t03-obsidian-20261208\out' `
  -Identity 'D:\Noetome\.artifacts\b19-t03-obsidian-20261208\runtime-identity-1.6.7-1.15.1.json' `
  -FormatFloor '<本轮格式下限声明.json>' `
  -SourceCensus '<本轮源侧计数.json>' `
  -ExpectedExportRunId '<本轮导出run id>' `
  -EvidenceRunId '<取证轮id，须与RunId不同>' `
  -HumanReviewDir '<条件/单位人工核对产物目录>'
```

   期望：两版本 status=passed、failures=[]、identity_verified=true、source_export_unchanged=true、overall=passed；任何 FORMAT_NOT_APPLICABLE 须有 census 支撑并留明细供人审。
5. **截图与人工核对**：每版本浅色/深色阅读截图（CDP/Playwright），条件/单位逐条人工核对写入 HumanReviewDir；公式/流程图若出现，按 G5 补 1.15.1 引擎实测。
6. **回收与复核**：ps1 自动只回收自有 pid；执行后再跑 `lib/list-obsidian.ps1` 确认 0 残留；核对源导出 SHA 未变、日常 `%APPDATA%\obsidian` 未被触碰。
7. **记录**：结果 JSON+截图+identity+PINS 归档到本轮证据目录，验收报告写入权威树 `doc/validation/`（由 lead 指派的任务执行，非本预检范围）；未执行项如实写 not_run。

## 7. 本轮实际执行清单（全部只读）

| 时间(约) | 动作 | 结果 |
| --- | --- | --- |
| 18:37 | team_task_list/get/claim task-7 | claim 成功 revision 2 |
| 18:41 | pwsh 盘点 A–G 路径/版本/SHA、asar、进程、注册表、协议 | §2 全部数据；进程 0 |
| 18:42 | web_fetch 官方频道（内置端点 404 失败）→ web-search-safe fetch 成功 | stable=1.15.1，beta=1.16.0 |
| 18:48–18:51 | 读 B06V/B19 harness 源码、PINS、REPORT、D-32、fix3 审查链 | §4/§5 依据 |
| 18:49–18:58 | pwsh 重测 B19 运行时 exe/asar SHA、安装器 SHA、node/python、OS | §2.1/2.2/§3 数据 |
| 18:51–19:02 | node 解析 4 个 app.asar 包版本；WSL python3 核对 shas.json/结果 JSON/彩排 | 1.6.7/1.15.0/1.15.1 包版本；彩排 overall=failed |
| 19:00–19:04 | PINS 9 文件逐一 SHA 对比；频道 hash base64 解码比对；进程三连复核 | G1 漂移 2 处；asar.gz MATCH；进程 0 |
| 19:05 | 写本文件（唯一写入） | 完成 |

未执行（如实声明）：任何 Obsidian 启动/关闭、vault 创建/正文读取、安装/卸载、harness 运行、模型请求、记忆/OpenViking 调用、git 提交。本文件不构成阅读验收通过证据。