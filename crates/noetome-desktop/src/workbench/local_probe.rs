use super::LocalProvider;
use std::{io::Read, time::Duration};

pub(super) fn probe_local_provider(provider: &LocalProvider) -> Result<(), String> {
    let mut endpoint = reqwest::Url::parse(&provider.endpoint)
        .map_err(|_| "DESKTOP_LOCAL_PROVIDER_HANDSHAKE：模型端点格式无效。".to_string())?;
    if endpoint.scheme() != "http"
        || !matches!(endpoint.host_str(), Some("127.0.0.1" | "localhost"))
        || endpoint.port().is_none()
        || endpoint.path() != "/v1/chat/completions"
        || endpoint.query().is_some()
        || endpoint.fragment().is_some()
        || !endpoint.username().is_empty()
        || endpoint.password().is_some()
    {
        return Err(
            "DESKTOP_LOCAL_PROVIDER_HANDSHAKE：仅允许明确端口的回环 /v1/chat/completions 端点。"
                .into(),
        );
    }
    endpoint.set_path("/v1/models");
    let response = reqwest::blocking::Client::builder()
        .use_native_tls()
        .http1_only()
        .no_proxy()
        .redirect(reqwest::redirect::Policy::none())
        .connect_timeout(Duration::from_secs(2))
        .timeout(Duration::from_secs(5))
        .build()
        .and_then(|client| {
            client
                .get(endpoint)
                .header("Accept", "application/json")
                .send()
        })
        .map_err(|_| "DESKTOP_LOCAL_PROVIDER_HANDSHAKE：无法读取本地模型服务。".to_string())?;
    if response.status() != reqwest::StatusCode::OK {
        return Err("DESKTOP_LOCAL_PROVIDER_HANDSHAKE：本地模型元数据请求未返回 HTTP 200。".into());
    }
    let bytes = response
        .take(65 * 1024 + 1)
        .bytes()
        .collect::<std::io::Result<Vec<_>>>()
        .map_err(|_| "DESKTOP_LOCAL_PROVIDER_HANDSHAKE：本地模型元数据读取失败。".to_string())?;
    if bytes.len() > 65 * 1024 {
        return Err("DESKTOP_LOCAL_PROVIDER_HANDSHAKE：本地模型元数据超出65536字节。".into());
    }
    let body: serde_json::Value = serde_json::from_slice(&bytes).map_err(|_| {
        "DESKTOP_LOCAL_PROVIDER_HANDSHAKE：本地模型元数据不是有效 JSON。".to_string()
    })?;
    let present = body
        .get("data")
        .and_then(serde_json::Value::as_array)
        .is_some_and(|models| {
            models.iter().any(|entry| {
                entry.get("id").and_then(serde_json::Value::as_str) == Some(provider.model.as_str())
            })
        });
    if !present {
        return Err(
            "DESKTOP_LOCAL_PROVIDER_HANDSHAKE：配置的模型未出现在本地服务元数据中。".into(),
        );
    }
    Ok(())
}
