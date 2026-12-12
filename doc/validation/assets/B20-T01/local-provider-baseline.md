# B20-T01 旧 local_openai / 云端 env 拒绝基线

日期：2026-12-12。性质：改动前保护基线，纯离线；未调用模型、未访问网络、未读取任何凭据。

## 1. 目的

B20 计划要求在新增 `local_multimodal` profile 之前，先重放既有 `local_openai`、云端 env 和错误配置拒绝基线，证明新 profile 不是靠放宽旧保护实现。本文件只记录改动前（HEAD `3929e7e`）的实际测试结果，不证明新 profile 已实现。

## 2. 实际命令与结果

```text
$ cargo test -p noetome-desktop workbench::local_probe_tests -- --nocapture
running 4 tests
test workbench::local_probe_tests::local_status_rejects_a_loopback_service_that_is_not_listening ... ok
test workbench::local_probe_tests::local_status_accepts_a_real_loopback_model_metadata_handshake ... ok
test workbench::local_probe_tests::local_status_reports_ready_credential_and_authority_gates_ready ... ok
test workbench::local_probe_tests::local_status_rejects_wrong_model_http_error_and_oversized_metadata ... ok
test result: ok. 4 passed; 0 failed
```

```text
$ cargo test -p noetome-cli --lib local_tests -- --nocapture
running 3 tests
test production_compile::provider::local_tests::local_payload_uses_strict_json_schema ... ok
test production_compile::provider::local_tests::local_config_matrix ... ok
test production_compile::provider::local_tests::cloud_live_rejects_non_env_mode_and_wrong_env ... ok
test result: ok. 3 passed; 0 failed
```

## 3. 被重放的保护

- `local_openai` 必须 `credential_mode=none` 且 `credential_env` 为空；不得借用云端 env。
- endpoint 必须是字面 loopback 的 `http`、固定 `/v1/chat/completions`、无 query/fragment/userinfo；非 loopback、HTTPS、带端口路径变体均拒绝。
- 请求超时与输出 token 有上限；`usage_ledger` 必须指向既有累计账本，缺失时不创建新余额。
- 云端 `live` 只接受固定 endpoint、固定 model、`credential_env=NOETOME_DIESW_API_KEY`，且 `credential_mode=env`；非 env 模式、错误 env 名、空 env、http endpoint、错误 model/超时/输出上限均拒绝。
- `local_http_test` 仍只接受 `NOETOME_TEST_*`、`noetome-test-*`、loopback 固定路径。

## 4. 边界

- 这些测试使用 mock loopback 服务与静态配置，不证明真实 LM Studio 的 OCR/SVG 能力，也不证明任何科学质量。
- 本基线没有读取 `NOETOME_DIESW_API_KEY` 的值，没有 DPAPI 解密，没有发出网络请求。
- 新 profile 的 `none|bearer`、DPAPI 引用、远程 HTTPS 授权、redirect 禁止和 probe 失效规则仍须在 T03 实现并用新测试证明；不得把本文件当作新 profile 已通过。
