# B19-T03 安装生命周期真实行为独立终审

- 审查日期：2026-12-11
- Timeline：`tree-dac5e8893bc2ff33` / `lifecycle-review`；采纳独立 `lifecycle-evidence-final` 的最终 GO。
- 源提交：`53352a9adc80e8b4d07b483e95b0e4cac7dc0fa0`。
- 证据根：`D:/Noetome/.artifacts/b19-t03/install-lifecycle-53352a9-20261211-2012/`。
- 审查方式：只读核验原始 JSON、状态及文件 SHA256；未执行安装、卸载、GUI、模型或进程操作，未修改任何原始收据。

## 最终结论：GO

**真实卸载、零残留、同源重装及保护对象对照通过；无产品 P1 阻断，可以完成 B19-T03。**

本 GO 判断实际产品行为，不把 driver 脚本失败重新包装为成功。原始 `summary.json` 的 `status` 和 `failure` 均必须原样保留。剩余问题是 driver 的 **P2 脚本误断言**，不影响本条已由收据证明的真实生命周期行为，也不构成产品 P1。

## 行为与证据闭环

| 环节 | 独立复核结果 | 原始证据与 SHA256 |
| --- | --- | --- |
| 卸载 | 实际命令执行完毕；`state=exited`，`exit_code=0=expected_exit_code`，stdout/stderr 为空 | `commands/uninstall.result.json`：`b931beb3be4c4f3be7ee35433785ba51aad5b1d363dfefd73260c9152cc73926` |
| 零残留 | `install_exists=false`；`registrations=[]`、`processes=[]`、`shortcuts=[]`，四项均无残留 | `reinstall-only-2050/zero-residue.json`：`ba80cd55d7c67bf5ada7e9564dd32838dbe796e16ae1982667ec5f55ac33cbb5` |
| 同源重装 | 同一已 pin 安装器以 `/S` 和原安装路径重装；`exit_code=0`，耗时 `25.0s`，stdout/stderr 为空 | `reinstall-only-2050/commands/reinstall.result.json`：`d509cc042c446d7448cd348dd7db213bf0c6a5b06353df39f29bf8bf3d9f05f3` |
| 保护对象 | 独立审计 `pass=true`，`before_sha256=de07c0c422b31a65ca3e692c9fb25a136caa1dcd5930dfe94de4330a8efaedc5`；独立前后 diff 为 `{}` | `post-reinstall-protection-audit.json`：`efa01af6d59e543cd3fd00c892270e43c3e2ffb744618a850137b11a58e4f538` |

### 卸载前状态与快捷方式

`pre-state.json` 证明卸载前安装目录存在。HKCU 的 64/32 registry view 各显示一条记录，归并后为**同一逻辑注册项**，不是两个独立安装：`registry_key=Noetome`、`DisplayVersion=0.3.0`，`InstallLocation` 与 `UninstallString` 均带引号，分别指向目标安装根及其 `uninstall.exe`。

两个实际快捷方式均有效，target、arguments、working directory 与该安装根及预期调用匹配。辅助路径 `Noetome/Noetome.lnk` 不存在属于 optional 状态，不是缺失必需快捷方式，也不能据此判产品失败。卸载前检查未观察到 Noetome 进程。

### 同源与二进制锁定

三个汇总的 `source_commit` 均为上述 `53352a9`；安装器、desktop、CLI、uninstaller 与 manifest 锁定一致。本次只读复算得到以下完整哈希：

- 安装器 `Noetome_0.3.0_x64-setup.exe`：`e51215039f7b3123d8cbcceed5b3986913c0978d2bbc2c724d20ae5f0ae94c1a`。
- `noetome-desktop.exe`：`3e9c028c2edacdfe06e3ddb1064f3f5977cf6f7d0d02c28f6c4b13097605506f`。
- CLI `noetome.exe`：`5ce6d656bf5dc230b0ae485d71a946275d659f658320cdc112b555c6cc3faf5d`。
- `uninstall.exe`：`116781c353f11c50c2fa0bb97f36bb079381b584df9daa8fc1a77c743bc25180`。
- manifest 的锁定值以 `b8bd4d7a` 开头，与独立生命周期复核采用的同源清单一致。

## 数据保护边界

`reinstall-only-2050/protected-before.json` 与 `protected-after-cleanup.json` 的文件 SHA256 均为 `de07c0c422b31a65ca3e692c9fb25a136caa1dcd5930dfe94de4330a8efaedc5`；独立 current 审计通过且独立 diff 为 `{}`，支持受保护的 app config、WebView config 与测试项目未发生已记录快照变化。

生产 Vault 的证据范围**仅为根 metadata 未变**，其 scope 明示 `metadata_only_not_content_verified`。本报告不宣称生产 Vault 内容哈希已验证，也不将 metadata 对照扩大为全内容不变证明。

## 必须保留的原始失败状态与 P2 定级

| 原始汇总 | 必须保留的记录 | 独立行为判读 |
| --- | --- | --- |
| 根 `summary.json` | `status=failed`；预检找不到 desktop 可执行文件 | 预检路径/时序误断言；后续真实卸载与重装收据单独证明行为 |
| `reinstall-only/summary.json` | `status=failed`；`failure="'path'"` | driver 取值错误，不是产品生命周期失败 |
| `reinstall-only-2050/summary.json` | `status=failed`；`failure="shortcut state mismatch"` | optional shortcut 状态被脚本错误地纳入必需断言 |

**绝不能将上述原始 `failed` 改为 `passed`，也不能删除 failure。** 最终 GO 来自对实际命令、零残留、同源二进制及保护证据的独立复核，不是改写 driver 汇总得到的结果。P2 脚本误断言可另行修复，但不是关闭本真实行为验收的前置条件。

## 验收决定与限制

1. 卸载成功、零残留成立，同源重装成功；无产品 P1，独立最终 **GO**。
2. B19-T03 可据此完成；剩余 driver P2 不得被隐匿，也不应被误报为产品失败。
3. 本报告没有重新运行生命周期，不声称新执行了 GUI、模型、兼容性、性能或生产 Vault 内容哈希验证。
4. 除本报告外未修改仓库、证据、Git 或系统状态。
