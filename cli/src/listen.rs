//! `stats webhooks listen`: a local HTTP server that verifies the webhooks posted to it and prints their events

use std::io::Write;
use std::net::SocketAddr;
use std::sync::{Arc, Mutex, PoisonError};

use anyhow::{Context, Result};
use axum::Router;
use axum::body::Bytes;
use axum::extract::State;
use axum::http::{HeaderMap, StatusCode};
use axum::routing::any;
use owo_colors::{OwoColorize, Stream};
use statscc::Error;
use statscc::webhooks::Webhook;

use crate::output;

/// Where the server prints: standard output in use, a buffer in tests
pub type Sink = Arc<Mutex<dyn Write + Send>>;

#[derive(Clone)]
struct Listener {
    webhook: Arc<Webhook>,
    json: bool,
    out: Sink,
    err: Sink,
}

/// The receiver: any method on any path, verified against `webhook`. A verified request gets `204` and its event is
/// printed; anything else gets `400` with the reason, which is printed too
pub fn router(webhook: Webhook, json: bool, out: Sink, err: Sink) -> Router {
    Router::new().fallback(any(receive)).with_state(Listener {
        webhook: Arc::new(webhook),
        json,
        out,
        err,
    })
}

async fn receive(
    State(listener): State<Listener>,
    headers: HeaderMap,
    body: Bytes,
) -> (StatusCode, String) {
    match listener.webhook.verify(&body, &headers) {
        Ok(event) => {
            let text = if listener.json {
                let value = serde_json::from_slice::<serde_json::Value>(&body).unwrap_or_default();
                format!(
                    "{}\n",
                    serde_json::to_string_pretty(&value).unwrap_or_default()
                )
            } else {
                let mut text = output::webhook_event(&event);
                let (first, rest) = text.split_once('\n').unwrap_or((&text, ""));
                let header = format!(
                    "{}",
                    first.if_supports_color(Stream::Stdout, |line| line.bold())
                );

                text = format!("{header}\n{rest}\n");
                text
            };

            write(&listener.out, &text);
            (StatusCode::NO_CONTENT, String::new())
        }
        Err(error) => {
            let reason = match &error {
                Error::WebhookVerification(reason) => reason.to_string(),
                other => other.to_string(),
            };

            let label = "rejected";
            let label = label.if_supports_color(Stream::Stderr, |label| label.red());
            write(&listener.err, &format!("{label}  {reason}\n"));
            (StatusCode::BAD_REQUEST, format!("{reason}\n"))
        }
    }
}

fn write(sink: &Sink, text: &str) {
    let mut sink = sink.lock().unwrap_or_else(PoisonError::into_inner);
    let _ = sink.write_all(text.as_bytes());
    let _ = sink.flush();
}

/// Serves until Ctrl-C
pub async fn serve(address: SocketAddr, webhook: Webhook, json: bool) -> Result<()> {
    let listener = tokio::net::TcpListener::bind(address)
        .await
        .with_context(|| format!("could not listen on {address}"))?;

    let address = listener.local_addr()?;
    let url = format!("http://{address}");
    eprintln!(
        "Listening for webhooks on {}",
        url.if_supports_color(Stream::Stderr, |url| url.bold())
    );

    eprintln!(
        "Expose it with a tunnel, such as `cloudflared tunnel --url {url}`, and set the tunnel's URL on your"
    );

    eprintln!(
        "endpoint in the developer dashboard. Send a test event from there. Press Ctrl-C to stop.\n"
    );

    let out: Sink = Arc::new(Mutex::new(std::io::stdout()));
    let err: Sink = Arc::new(Mutex::new(std::io::stderr()));
    axum::serve(listener, router(webhook, json, out, err))
        .with_graceful_shutdown(async {
            let _ = tokio::signal::ctrl_c().await;
        })
        .await
        .context("the webhook listener failed")
}

#[cfg(test)]
mod tests {
    use std::time::{SystemTime, UNIX_EPOCH};

    use base64::Engine;
    use base64::engine::general_purpose::STANDARD;
    use hmac::{Hmac, Mac};
    use sha2::Sha256;

    use super::*;

    const SECRET: &str = "whsec_MfKQ9r8GKYqrTwjUPD8ILPZIo2LaLaSw";
    const ID: &str = "evt_01jcq7w8zk5m3n4p6r8t0v2x4z";
    const BODY: &str = r#"{"id":"evt_01jcq7w8zk5m3n4p6r8t0v2x4z","type":"profile.updated","created_at":"2026-11-12T20:14:03Z","data":{"profile_id":"p1","username":"Nordwind","platform":"pc","level":312,"ranks":[],"updated_at":"2026-11-12T20:14:00Z"}}"#;

    fn signature(timestamp: u64, body: &str) -> String {
        let key = STANDARD
            .decode(SECRET.trim_start_matches("whsec_"))
            .unwrap();

        let mut mac = Hmac::<Sha256>::new_from_slice(&key).unwrap();
        mac.update(format!("{ID}.{timestamp}.{body}").as_bytes());
        format!("v1,{}", STANDARD.encode(mac.finalize().into_bytes()))
    }

    #[derive(Clone, Default)]
    struct Buffer(Arc<Mutex<Vec<u8>>>);

    impl Write for Buffer {
        fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
            self.0.lock().unwrap().extend_from_slice(bytes);
            Ok(bytes.len())
        }

        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }

    impl Buffer {
        fn text(&self) -> String {
            String::from_utf8(self.0.lock().unwrap().clone()).unwrap()
        }
    }

    async fn start(json: bool) -> (String, Buffer, Buffer) {
        let (out, err) = (Buffer::default(), Buffer::default());
        let app = router(
            Webhook::new(SECRET).unwrap(),
            json,
            Arc::new(Mutex::new(out.clone())),
            Arc::new(Mutex::new(err.clone())),
        );

        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://{}/webhooks", listener.local_addr().unwrap());
        tokio::spawn(async move { axum::serve(listener, app).await });
        (url, out, err)
    }

    async fn post(url: &str, signature: &str, timestamp: u64, body: &str) -> reqwest::Response {
        reqwest::Client::new()
            .post(url)
            .header("webhook-id", ID)
            .header("webhook-timestamp", timestamp.to_string())
            .header("webhook-signature", signature)
            .header("content-type", "application/json")
            .body(body.to_owned())
            .send()
            .await
            .unwrap()
    }

    fn now() -> u64 {
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_secs()
    }

    #[tokio::test]
    async fn prints_a_verified_event_and_answers_204() {
        let (url, out, err) = start(false).await;
        let timestamp = now();
        let response = post(&url, &signature(timestamp, BODY), timestamp, BODY).await;
        assert_eq!(response.status(), 204);
        let printed = out.text();
        assert!(
            printed.contains(&format!("profile.updated  {ID}")),
            "{printed}"
        );

        assert!(printed.contains("Nordwind (pc, p1)"), "{printed}");
        assert_eq!(err.text(), "");
    }

    #[tokio::test]
    async fn prints_the_raw_json_with_json() {
        let (url, out, _) = start(true).await;
        let timestamp = now();
        post(&url, &signature(timestamp, BODY), timestamp, BODY).await;
        let printed: serde_json::Value = serde_json::from_str(&out.text()).unwrap();
        assert_eq!(printed["data"]["username"], "Nordwind");
    }

    #[tokio::test]
    async fn rejects_a_bad_signature_with_400_and_says_why() {
        let (url, out, err) = start(false).await;
        let timestamp = now();
        let response = post(&url, &signature(timestamp, "{}"), timestamp, BODY).await;
        assert_eq!(response.status(), 400);
        assert_eq!(
            response.text().await.unwrap(),
            "no webhook signature matches the secret\n"
        );

        assert_eq!(out.text(), "");
        assert!(
            err.text()
                .contains("rejected  no webhook signature matches the secret"),
            "{}",
            err.text()
        );
    }

    #[tokio::test]
    async fn rejects_a_stale_request() {
        let (url, _, err) = start(false).await;
        let timestamp = now() - 3_600;
        let response = post(&url, &signature(timestamp, BODY), timestamp, BODY).await;
        assert_eq!(response.status(), 400);
        assert!(err.text().contains("too old"), "{}", err.text());
    }
}
