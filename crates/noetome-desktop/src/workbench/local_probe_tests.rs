use super::*;
use tests::TestRoot;

#[test]
fn local_status_rejects_a_loopback_service_that_is_not_listening() {
    let root = TestRoot::new();
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap();
    drop(listener);
    let provider = LocalProvider {
        transport_mode: "local_openai".into(),
        endpoint: format!("http://{address}/v1/chat/completions"),
        model: "local-loopback-model".into(),
    };
    let status = local_model_status(&provider, &root.0.join("missing.usage.json"));
    assert!(
        !status.ready,
        "an unreachable provider was presented as ready"
    );
    assert!(status.message.contains("DESKTOP_LOCAL_PROVIDER_HANDSHAKE"));
}
fn loopback_model_provider() -> (LocalProvider, std::thread::JoinHandle<()>) {
    loopback_response_provider(200, br#"{"data":[{"id":"local-loopback-model"}]}"#.to_vec())
}
fn loopback_response_provider(
    status: u16,
    body: Vec<u8>,
) -> (LocalProvider, std::thread::JoinHandle<()>) {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    listener.set_nonblocking(true).unwrap();
    let endpoint = format!(
        "http://{}/v1/chat/completions",
        listener.local_addr().unwrap()
    );
    let worker = std::thread::spawn(move || {
        let deadline = std::time::Instant::now() + Duration::from_secs(30);
        let (mut stream, _) = loop {
            match listener.accept() {
                Ok(connection) => break connection,
                Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                    assert!(
                        std::time::Instant::now() < deadline,
                        "loopback handshake timed out"
                    );
                    std::thread::sleep(Duration::from_millis(10));
                }
                Err(error) => panic!("loopback accept failed: {error}"),
            }
        };
        stream.set_nonblocking(false).unwrap();
        stream
            .set_read_timeout(Some(Duration::from_secs(30)))
            .unwrap();
        stream
            .set_write_timeout(Some(Duration::from_secs(30)))
            .unwrap();
        let mut request = Vec::new();
        while !request.windows(4).any(|window| window == b"\r\n\r\n") {
            assert!(request.len() < 8192, "loopback request headers too large");
            let mut buffer = [0_u8; 1024];
            let count = match stream.read(&mut buffer) {
                Ok(count) => count,
                Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                    assert!(
                        std::time::Instant::now() < deadline,
                        "loopback request timed out"
                    );
                    std::thread::sleep(Duration::from_millis(10));
                    continue;
                }
                Err(error) => panic!("loopback read failed: {error}"),
            };
            assert_ne!(count, 0, "loopback request ended before its headers");
            request.extend_from_slice(&buffer[..count]);
        }
        assert!(String::from_utf8_lossy(&request).starts_with("GET /v1/models HTTP/1.1\r\n"));
        write!(
                stream,
                "HTTP/1.1 {} Response\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                status,
                body.len()
            )
            .unwrap();
        stream.write_all(&body).unwrap();
    });
    let provider = LocalProvider {
        transport_mode: "local_openai".into(),
        endpoint,
        model: "local-loopback-model".into(),
    };
    (provider, worker)
}
#[test]
fn local_status_rejects_wrong_model_http_error_and_oversized_metadata() {
    let cases = [
        (
            200,
            br#"{"data":[{"id":"a-different-model"}]}"#.to_vec(),
            "配置的模型未出现",
        ),
        (
            503,
            br#"{"data":[{"id":"local-loopback-model"}]}"#.to_vec(),
            "未返回 HTTP 200",
        ),
        (200, vec![b' '; 65 * 1024 + 1], "超出65536字节"),
    ];
    for (status, body, message) in cases {
        let (provider, worker) = loopback_response_provider(status, body);
        let result = probe_local_provider(&provider);
        assert!(
            result.as_ref().is_err_and(|error| error.contains(message)),
            "{result:?}"
        );
        worker.join().unwrap();
    }
}
#[test]
fn local_status_accepts_a_real_loopback_model_metadata_handshake() {
    let root = TestRoot::new();
    let ledger = root.0.join("local-openai.usage.json");
    let (provider, worker) = loopback_model_provider();
    let status = local_model_status(&provider, &ledger);
    assert_eq!(status.credential_state, "ready", "{}", status.message);
    worker.join().unwrap();
    assert_eq!(status.ledger_state, "missing");
    assert!(!status.ready);
}
/// ④ Local has no credential by design: credential_state is "ready" and the
/// production authority still decides `ready` from stopped/remaining.
#[test]
fn local_status_reports_ready_credential_and_authority_gates_ready() {
    use noetome_cli::production_budget::BudgetAuthority;
    let root = TestRoot::new();
    let (provider, worker) = loopback_model_provider();
    let absent = root.0.join("model-services").join(LOCAL_LEDGER_NAME);
    let missing = local_model_status(&provider, &absent);
    assert_eq!(missing.credential_state, "ready");
    assert_eq!(missing.ledger_state, "missing");
    assert!(!missing.ready);
    assert_eq!(missing.endpoint, provider.endpoint);
    assert_eq!(missing.model, provider.model);
    // Synthetic authority in a throwaway root; no .usage.json is created and the
    // real local-openai baseline is never touched.
    let ledger = root.0.join("synthetic-local-authority.json");
    fs::write(
        &ledger,
        serde_json::to_vec(&serde_json::json!({
            "schema_version":1,"approved_total_tokens":1000000,"accounted_tokens":0,
            "pending_reserved_tokens":0,"remaining_tokens":1000000,"model_attempts":0,
            "records":[],"updated_at":"2026-12-04T00:00:00Z"
        }))
        .unwrap(),
    )
    .unwrap();
    drop(BudgetAuthority::migrate(&ledger).unwrap());
    let current = production_model_status(missing, &ledger).unwrap();
    assert_eq!(current.credential_state, "ready");
    assert_eq!(current.ledger_state, "production_ready");
    assert_eq!(current.remaining_tokens, Some(1000000));
    assert_eq!(current.accounted_tokens, Some(0));
    assert_eq!(current.pending_reserved_tokens, Some(0));
    assert!(current.ready);
    worker.join().unwrap();
    // The gate is real: an unavailable provider still disables the UI.
    let refused = production_model_status(
        ModelStatus {
            credential_state: "unavailable".into(),
            ..current
        },
        &ledger,
    )
    .unwrap();
    assert!(!refused.ready);
    assert!(!refused.ready);
    #[cfg(windows)]
    {
        let mut permission = fs::metadata(&ledger).unwrap().permissions();
        permission.set_readonly(false);
        fs::set_permissions(&ledger, permission).unwrap();
    }
}
