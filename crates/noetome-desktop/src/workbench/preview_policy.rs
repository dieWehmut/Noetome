const RETIRED_MESSAGE: &str = "旧任务保持停机，可查看已保存内容。请按当前模型设置新建任务。";

pub(super) fn ensure_current(
    config: &noetome_cli::production_compile::CompileConfig,
) -> Result<(), String> {
    if config.transport_mode == "local_openai" {
        return Ok(());
    }
    let expected = super::compile_config(config.usage_ledger.clone(), None);
    let expected = if config.metered() {
        expected.with_metering()
    } else {
        expected
    };
    let exact = config.schema_version == expected.schema_version
        && config.endpoint == expected.endpoint
        && config.model == expected.model
        && config.credential_env == expected.credential_env
        && config.credential_mode == expected.credential_mode
        && config.reasoning_effort == expected.reasoning_effort
        && config.transport_mode == expected.transport_mode
        && config.usage_ledger == expected.usage_ledger
        && config.max_chunk_bytes == expected.max_chunk_bytes
        && config.max_output_tokens == expected.max_output_tokens
        && config.request_timeout_ms == expected.request_timeout_ms
        && config.request_strategy_version == expected.request_strategy_version;
    if exact {
        Ok(())
    } else {
        Err(RETIRED_MESSAGE.into())
    }
}

// The UI reads the run's saved binding, never the currently selected provider.
// Keep credential paths and the raw endpoint out of webview state.
impl super::WorkbenchState {
    pub fn compile_policy(
        &self,
        project: &std::path::Path,
        run_id: &str,
    ) -> Result<serde_json::Value, String> {
        noetome_cli::production_compile::preflight_run_launch(project, run_id, |config| {
            let service = reqwest::Url::parse(&config.endpoint)
                .map_err(|_| "无法确认任务绑定的服务。".to_owned())?
                .origin()
                .ascii_serialization();
            #[cfg(windows)]
            let blocked = ensure_current(config)
                .and_then(|()| super::compile_launcher(&super::profile_root()?, config).map(|_| ()))
                .err();
            #[cfg(not(windows))]
            let blocked = ensure_current(config)
                .err()
                .or_else(|| Some("请在 Windows 桌面端运行。".to_owned()));
            Ok(serde_json::json!({
                "run_id":run_id,"mode":config.transport_mode,"service":service,
                "model":config.model,"reasoning_effort":config.reasoning_effort,
                "output_tokens":config.max_output_tokens,"timeout_ms":config.request_timeout_ms,
                "metered":config.metered(),
                "blocked":blocked,
            }))
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use noetome_cli::production_compile::CompileConfig;

    fn live() -> CompileConfig {
        super::super::compile_config("synthetic-ledger".into(), None)
    }

    fn assert_retired(config: &CompileConfig) {
        assert_eq!(ensure_current(config).unwrap_err(), RETIRED_MESSAGE);
    }

    #[test]
    fn rejects_old_live_configs() {
        let mut config = live();
        config.request_timeout_ms = 60_000;
        assert_retired(&config);
        let mut config = live();
        config.reasoning_effort = None;
        assert_retired(&config);
        let mut config = live();
        config.model = "wrong-model".into();
        assert_retired(&config);
        let mut config = live();
        config.request_strategy_version = Some(5);
        assert_retired(&config);
        let mut config = live();
        config.max_output_tokens = 8193;
        assert_retired(&config);
        let mut config = live();
        config.endpoint = "http://127.0.0.1:18080/v1".into();
        assert_retired(&config);
        let mut config = live();
        config.transport_mode = "unknown".into();
        assert_retired(&config);
    }

    #[test]
    fn provider_managed_jobs_preserve_the_binding() {
        let current = live().with_metering();
        assert!(ensure_current(&current).is_ok());
        let mut changed = current.clone();
        changed.max_output_tokens = 8192;
        assert_retired(&changed);
        let mut changed = current.clone();
        changed.endpoint = "https://example.invalid/v1/chat/completions".into();
        assert_retired(&changed);
        let mut changed = current;
        changed.reasoning_effort = Some("none".into());
        assert_retired(&changed);
    }

    #[test]
    fn accepts_current_local_and_live() {
        let current = live();
        assert!(ensure_current(&current).is_ok());
        let mut local = live();
        local.transport_mode = "local_openai".into();
        assert!(ensure_current(&local).is_ok());
    }
}
