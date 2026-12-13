use super::*;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::thread;
use std::time::Instant;

fn read_post(stream: &mut TcpStream) -> Vec<u8> {
    stream.set_nonblocking(false).unwrap();
    stream
        .set_read_timeout(Some(Duration::from_secs(5)))
        .unwrap();
    let mut input = BufReader::new(stream.take(64 << 10));
    let mut lines = input.by_ref().lines();
    assert_eq!(
        lines.next().unwrap().unwrap(),
        "POST /v1/chat/completions HTTP/1.1"
    );
    let mut size = None;
    let mut authorized = false;
    for line in lines {
        let line = line.unwrap();
        if line.is_empty() {
            break;
        }
        let (name, value) = line.split_once(':').unwrap();
        if name.eq_ignore_ascii_case("content-length") {
            size = Some(value.trim().parse::<usize>().unwrap());
        }
        if name.eq_ignore_ascii_case("authorization") {
            authorized = value.trim() == format!("Bearer {SYNTHETIC}");
        }
    }
    let size = size.unwrap();
    assert!(authorized && size <= 56_000);
    let mut body = vec![0; size];
    input.read_exact(&mut body).unwrap();
    assert_eq!(
        serde_json::from_slice::<Value>(&body).unwrap()["model"],
        "DeepSeek-Flash"
    );
    assert!(!String::from_utf8_lossy(&body).contains("private-"));
    body
}

#[test]
fn fake_live_redirect_or_rate_limit_stops_at_one_post_even_with_48_batches() {
    for status in [307, 429] {
        let fixture = section_flow::prepared_chapter();
        let before = fixture.audit().unwrap();
        assert!(!before.trial_required);
        let attempt_count = before.attempts.len();
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let endpoint = format!("http://{addr}/v1/chat/completions");
        let server = thread::spawn(move || {
            listener.set_nonblocking(true).unwrap();
            let deadline = Instant::now() + Duration::from_secs(10);
            let (mut stream, peer) = loop {
                match listener.accept() {
                    Ok(connection) => break connection,
                    Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                        assert!(Instant::now() < deadline, "loopback request timeout");
                        thread::park_timeout(Duration::from_millis(2));
                    }
                    Err(error) => panic!("loopback accept failed: {error}"),
                }
            };
            assert!(peer.ip().is_loopback());
            let body = read_post(&mut stream);
            let response = if status == 307 {
                format!("307 Temporary Redirect\r\nLocation: http://{addr}/redirected")
            } else {
                "429 Too Many Requests\r\nRetry-After: 0".into()
            };
            stream
                .set_write_timeout(Some(Duration::from_secs(5)))
                .unwrap();
            write!(
                stream,
                "HTTP/1.1 {response}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
            )
            .unwrap();
            // Keep the listener alive to detect a second connection, even on failure.
            (listener, hash(&body))
        });
        let result = drive(
            &fixture.work,
            &fixture.initial,
            &mut fixture.budget(),
            48,
            None,
            SYNTHETIC,
            |bytes, start| {
                send_with_start(
                    &endpoint,
                    SYNTHETIC,
                    bytes,
                    Duration::from_secs(5),
                    wire::RESPONSE_LIMIT,
                    &|_| Ok(()),
                    start,
                )
            },
        );
        let (listener, digest) = server.join().unwrap();
        assert!(result.unwrap_err().to_string().contains("transport_failed"));
        assert_eq!(
            listener.accept().unwrap_err().kind(),
            std::io::ErrorKind::WouldBlock
        );
        let failed = fixture.audit().unwrap();
        assert!(failed.retry);
        assert_eq!(failed.attempts.len(), attempt_count + 1);
        let last = &failed.attempts[attempt_count];
        assert_eq!(last["result"], "transport_failed");
        assert_eq!(last["transfer"]["status"], status);
        let report = failed.report(&fixture.work).unwrap();
        assert_eq!(report["resume_required"], true);
        assert_eq!(report["sections"], json!({"completed":0,"total":2}));
        let (window, ledger) = fixture.budget().inspect(&fixture.initial.job).unwrap();
        assert_eq!(ledger.len(), attempt_count + 1);
        let attempt = &ledger[attempt_count];
        assert_eq!(attempt.request.request_sha256, digest);
        assert_eq!(attempt.state, BudgetAttemptState::Unknown);
        assert_eq!(attempt.settlement.as_ref().unwrap().network_attempts, 1);
        assert_eq!(window.pending_calls, before.window.pending_calls);
        assert_eq!(window.unknown_calls, before.window.unknown_calls + 1);
        assert_eq!(
            window.available_tokens,
            before.window.available_tokens - attempt.request.reserved_tokens
        );
        assert!(
            fixture
                .drive(48, false, |_| panic!("reopen must not send"))
                .is_err()
        );
        let (reopened, entries) = fixture.budget().inspect(&fixture.initial.job).unwrap();
        assert_eq!(entries, ledger);
        assert_eq!(reopened.available_tokens, window.available_tokens);
    }
}
