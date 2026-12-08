# B19-T03 真实安装版模型验收证据（2026-12-08）

## 范围与结论

- 当前权威树为 `/home/lyinn/project/Noetome-mainline`，执行时 HEAD `f283242c627ba74176ece5000031f729f5170436`；`B19-T03` 仍为 `in_progress`。
- 已运行真实 Windows 安装版、真实 PDF 和真实 `deepseek-flash` 请求。模型编译**未通过**：上游五次均返回 HTTP 403，错误体为 `{"code":"GROUP_DELETED","message":"API Key 所属分组已删除"}`。
- 上游需要恢复该 API Key 所属分组或提供可用的新凭据。未读取、记录或输出密钥，未擅自更换供应商、模型、凭据或放宽预算语义；不重复发送无意义请求。

## 实际执行

- 安装版路径：`C:/Users/Lyinn/AppData/Local/Programs/Noetome-B19-T03-f283242`。真实安装预检、程序 SHA、注册表安装位置和 WebView2 CDP 身份绑定通过。
- 证据目录：`D:/Noetome/.artifacts/b19-t03/ui/evidence/installed-20261208-033837`。项目 `fa8c415e-b1b9-47aa-8b06-e7b651d264fe`，run `6a289e91-f8cf-42f9-a8a2-1995ce563c40`，固定物理页 34–56，共 23 个单元。
- PDF 为 55,663,426 B、SHA256 `129405d0b3e7ade5f7da01a91b99dc738e3b1a9e1ed21bdee08265044c43c37b`、1227 页。
- 真实模型发出 5 个单元请求，均为 HTTP 403 `EXTRACT_API_HTTP_AUTH`；run 终态为 `failed`，0 个确认单元、5 个失败单元。没有生成通过验收的知识、章节或导出。
- 预算事件 880–894 对五请求依次形成 `reserved → sent → settled(unknown)`；无 usage。事件头 894，累计 `pending_reserved_tokens=754068`，`remaining_tokens=7856144`，`model_attempts=308`。未知预留按产品 fail-closed 语义保留，未伪造已释放。

## 失败后的真实 UI 重开

- 独立收据：`D:/Noetome/.artifacts/b19-t03/ui/evidence/installed-20261208-033837/recovery-probe-20261208042257/result.json`。
- 使用真实 DPAPI live manifest 和安装版 WebView2；两轮桌面 PID 为 57540、58352，均重新打开同一项目并读取同一失败 run。
- 两轮均保持 `failed`、0 确认、5 失败；“重试失败片段”可见且可用，带失败标记时“恢复整理”禁用。未点击重试、恢复或暂停，未产生模型请求。
- 探针前后事件头、预算值、SQLite 事件库和 JSON 账本 SHA 不变；安装树进程清理确认。DPAPI live 不启动 relay，收据以 `not_applicable=true`、`exit_code=null` 表示；本地 relay 模式仍严格要求真实退出码 0。
- 此探针只证明失败任务可重开且错误前缀和预算保留，不证明暂停/退出恢复成功。

## 验收侧修复与边界

- 工具 `D:/Noetome/.artifacts/b19-t03/ui/native-ui-acceptance.cjs` 修正了 owner 基线与事件投影的计数映射，以及 `ModelStatus` 仅有公开四字段的比对。owner 的 `history_count` 与迁移历史比对，累计预留数来自事件投影，不读取不存在的 `owner.attempt_count`。
- 该工具在真实失败时原先未持久化最后轮询的 run 终态；恢复探针因此只读项目 SQLite 的 `runs`/`units` 表重建失败前缀，未修改 run。
- `stopDesktop` 先保存清理收据再检查 relay 退出；无 relay 的 DPAPI live 明确标记不适用。
- 上述工具修改未合并到权威产品树；不是新安装器或产品版本。工具 SHA256：验收 `46599fc3d5977fbe0e23906201e6a3bcac3f2abb691cd3bc473f4c3a0f97300a`，恢复探针 `7437b14b9f39cbcca402d02868b4b05894cee566fced81e937d2d530e40c6a64`。

## 剩余验收与恢复步骤

1. 由凭据所有者恢复 API Key 分组或设置可用凭据；在产品中完成 DPAPI 凭据更新。不要把密钥粘贴到聊天或证据。
2. 在同一项目 UI 点击“重试失败片段”，再开始整理；真实通过至少一个请求后，继续验证暂停、进程退出、重新打开和恢复。
3. 成功后复核知识/证据、同快照导出及外部修改/删除/替换/未知文件拒绝，并在 Obsidian 1.6.7/1.15.1 实读本章。
4. 安装收据复核：`uninstall-fixed-candidate.stdout.json` 证明指定隔离根消失、注册表/快捷方式清空，58 项独立测试证据和人工 sentinel 不变；`reinstall-payload-pe-v2.json` 记录官方 `verify_payload` 的 4381 文件全量 SHA 及 `verify_pe` 的 74 个 PE 核验通过，`shortcuts.json` 绑定新安装根。`old_install_preserved=true` 仅检查早期 D 盘目录仍存在，不是旧 B16 全树 SHA 保护证明；旧 B16 全树和原注册表/快捷方式恢复尚未形成完整闭环收据，不能宣称恢复通过。
5. 不把局部 PDF、合成上游、relay、UI 重开或工具自测当作 B19-T03 完成，不宣称全量测试、科学质量、24 小时稳定性或全部 PRD 已验收。