# B19-T03 diesw 安装生命周期复核（主代理整合）

## 范围与证据

- 目标仅为 `C:/Users/Lyinn/AppData/Local/Programs/Noetome-B19-T03-9760b3a`，源提交 `9760b3aa46ac61ce108e712e1fcb83f20bf2cee3`。
- 证据根：`D:/Noetome/.artifacts/b19-t03/install-lifecycle-diesw-9760b3a/`。
- `install-lifecycle` 子代理报告驱动只执行一次卸载和一次同源重装；主代理读取了 `summary.json`、`commands/uninstall.result.json`、`zero-residue.json` 与 `post-verify.json`，未重复运行驱动。
- 原始 `summary.json` 为 `status=failed`，不得覆盖或改写；失败原因是安装后新增注册唯一性断言误把同一 HKCU 项的 64/32 位视图当作两条记录。

## 实际产品行为

1. 卸载：`uninstall.exe /S _?=<隔离安装根>`，退出码 0，2.016 秒；安装目录、注册项和三个精确快捷方式路径均无残留。
2. 同源重装：`Noetome_0.3.0_x64-setup.exe /S /D=<隔离安装根>`，退出码 0，30.531 秒。安装器 SHA256 `560faa489196b7e89454a50272569fc99bab8f6fc82056a263d6e30093870133`。
3. 安装后 desktop SHA256 `d0541e791803915b7e48e117fa2bbf485514c61faa898c3ef7d54384fd3b1017`，uninstall SHA256 `f498c6c5915bce528ed160e7181e2da796fff0d09ad7953086b29f89268fbad0`，均与固定 pin 匹配。
4. `post-verify.json`：`payload_files=4381`、`payload_bytes=138325817`、`pe_count=74`，payload/PE 均通过；`distinct_physical_count=1`，同一 HKCU `Noetome` 项在 `seen_in_views=[64,32]` 中重复枚举。
5. 卸载及重装前后保护哨兵无差异：旧安装、凭据/账本文件元数据、真实项目与样例夹具均未修改；未发模型请求，未读取凭据明文。

## 结论与限制

- 本次隔离安装的卸载、零残留、同源重装、payload/PE 与数据保护行为有实际证据。原始编排工具的 failed 状态来自新增的视图去重断言，不能称为工具全绿，也未把该 harness 修改合并进产品。
- 这是本机隔离安装生命周期核验，不是 `verify_windows_installation.py main()` 的 CI 通过；未设置 CI 环境变量，未运行其 main，也未重建产品。
- 该结果不证明真实模型章节、暂停恢复、导出或 Obsidian 阅读通过；真实 run 仍见 diesw handoff 的失败边界。
