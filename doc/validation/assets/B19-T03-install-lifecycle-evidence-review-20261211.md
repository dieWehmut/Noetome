# B19-T03 安装生命周期证据只读复核（2026-12-11）

## 结论

**NO-GO（P1 证据缺口）**。当前提交 `53352a9adc80e8b4d07b483e95b0e4cac7dc0fa0` 的安装来源、安装成功和安装后三个关键可执行文件哈希有一致证据；这只证明安装通过，**不等于卸载、零残留、同源重装组成的完整生命周期通过**。缺口是缺少当前构建的卸载前后及重装前后收据，不是已观察到卸载或重装失败。

本次仅只读核对现有文件、JSON 和 SHA256；未安装、卸载、重装，未启动 GUI、模型或进程，未修改证据或其他仓库文件。没有当前构建的生命周期收据时，不应为补齐表面状态而盲目重跑；如获用户明确授权，应针对真实安装路径一次完成受控卸载、零残留检查和同源重装，并保留完整收据后再验收。

## 已核实的当前构建证据

| 项目 | 只读复核结果 |
| --- | --- |
| 构建清单 | `D:/NoetomeBuilds/b19-t03-53352a9-manifest.json`；SHA256 `e7bc5e4cebd7e4c4a80de9d04a88e2a2d1176457bfd6a914bfc496db9adb36b1`；`commit=53352a9adc80e8b4d07b483e95b0e4cac7dc0fa0`；解析 `files` 数组为 **19,850** 条。 |
| 安装器 | `D:/NoetomeBuilds/b19-t03-53352a9-target/release/bundle/nsis/Noetome_0.3.0_x64-setup.exe`；343,280,055 B；SHA256 `e51215039f7b3123d8cbcceed5b3986913c0978d2bbc2c724d20ae5f0ae94c1a`。 |
| 安装收据 | `D:/Noetome/.artifacts/b19-t03/53352a9-install/desktop-install.json`；1,374 B；SHA256 `b86b886b129dbf6c65f539694c136b7c27d92d87079325cf150f764a43bcf712`。 |
| 安装结果 | 收据 `desktop-install.json:3-18` 记录 `status=installed`、`installer_exit_code=0`、同一 source commit、同一安装器哈希和安装根 `C:/Users/Lyinn/AppData/Local/Programs/Noetome-B19-T03-53352a9`；完成时间为 `2026-12-10T20:55:32.6360476+08:00`。 |
| 当前 desktop | `noetome-desktop.exe` SHA256 `3e9c028c2edacdfe06e3ddb1064f3f5977cf6f7d0d02c28f6c4b13097605506f`，与收据 `desktop-install.json:10` 一致。 |
| 当前 CLI | `noetome.exe` SHA256 `5ce6d656bf5dc230b0ae485d71a946275d659f658320cdc112b555c6cc3faf5d`，与收据 `desktop-install.json:12` 一致。 |
| 当前卸载器 | `uninstall.exe` SHA256 `116781c353f11c50c2fa0bb97f36bb079381b584df9daa8fc1a77c743bc25180`，与收据 `desktop-install.json:14` 一致。 |

因此，安装器 → 安装收据 → 当前三个文件的这条**安装侧**证据链一致。这里没有声称逐项重算 19,850 个 manifest 条目的内容哈希，也没有把三个文件哈希一致扩大解释为全部 payload、全部机器状态或完整生命周期通过。

## P1 阻断证据缺口

只读列出的 `D:/Noetome/.artifacts/b19-t03/53352a9-install/` 根目录只有 `desktop-install.json` 及六个运行/重试日志（`live2.log`、`live3.log`、`resume.log`、`retry.log`、`retry2.log`、`retry3.log`）；未见卸载、零残留或重装收据。当前安装目录和三个文件仍然存在且哈希匹配，与“已安装”状态相容，但不能代替卸载及重装证据。

当前构建缺少以下可复核链条：

1. **卸载前基线**：安装根、desktop/CLI/uninstaller、payload、注册项、精确快捷方式路径及保护对象的卸载前状态和哈希收据。
2. **实际卸载结果**：对应当前安装器/安装根的卸载命令、退出码、起止时间和结果收据。
3. **卸载后零残留**：安装目录、注册项和精确快捷方式均不存在的检查后证据，以及保护对象未被修改的前后对照。仅有卸载退出码不能证明零残留。
4. **同源重装结果**：使用同一已 pin 安装器的重装命令、退出码、时间和结果收据。
5. **重装后一致性与数据保护**：重装后 desktop/CLI/uninstaller 等哈希、payload/PE 验证、注册项唯一性及保护对象前后对照。

上述任一项都不能由 `installer_exit_code=0`、当前文件哈希或运行日志反推。因而生命周期必须保持 **NO-GO**，直到当前构建的完整前后证据实际产生并复核。

## 文档口径冲突

- `doc/execution/B19-T03_INDEXED_CLOSURE_20261210_NIGHT.md:34-38` 明确写明：唯一剩余验收块是安装生命周期，卸载/零残留/同源重装必须一次完成并留前后哈希与收据，主代理保持只读复核。
- `doc/execution/B19-T03_HANDOFF_20261210_NIGHT.md:13` 却写“至此 B19-T03 验收范围全部完成”；第 15 行又将卸载、零残留、同源重装及前后收据列为剩余项。后者与同文件剩余项及前者的明确未验收口径冲突。
- 本报告按可核实证据采用“**完整生命周期未验收**”，不把交接文档的完成宣称当作行为证据。该冲突应由有权修改交接文档的主代理更正；本次未修改它。

## 旧构建与独立 run/export 证据的边界

- 仓库内旧报告 `doc/validation/assets/B19-T03-diesw-install-lifecycle-20261208.md` 的 SHA256 已核实为 `355bfea0f9ee1bff308a9e65659a385714c751a3c76db4f836bcb8b5282505a1`。其 `5-6` 行限定对象为提交 `9760b3aa46ac61ce108e712e1fcb83f20bf2cee3` 和另一证据根，`13-14` 行的安装器及文件哈希也不同于当前构建；`20-21` 行还保留原始编排 failed 和非 CI 通过的限制。**不得把该旧对象、旧安装器或旧收据移植为 53352a9 的生命周期证据。**
- run `aeedb009-610b-41fc-b73c-7fbf6e133965` 的真实五页 run/export 独立 GO 仍按既有记录成立；`doc/execution/B19-T03_INDEXED_CLOSURE_20261210_NIGHT.md:28-31` 的导出边界也没有因此次复核改变。该 GO 只覆盖运行与同快照导出，不覆盖卸载、零残留或同源重装，不能用来关闭本报告的 P1 缺口。

## 后续唯一有效关闭路径

在用户明确授权真实安装路径的受控生命周期操作后，对当前 53352a9 安装一次完成卸载前基线 → 卸载及退出码 → 零残留与保护对照 → 同一安装器重安装 → 重装后哈希/payload/注册项/保护对照，并将机器可读收据置于当前构建证据目录。主代理随后只读复核这些原始收据，而不是用旧构建报告、运行日志或再次无差别安装代替验收。
