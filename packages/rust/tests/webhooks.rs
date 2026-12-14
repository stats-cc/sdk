//! Webhook signature verification and the typed events

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    reason = "a test may panic"
)]

mod common;

use std::collections::HashMap;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use hmac::{Hmac, Mac};
use serde_json::{Value, json};
use sha2::Sha256;
use statscc::types::{DatacenterSlug, EndGameReasonSlug, ModeSlug, PlaylistSlug, RankSlug};
use statscc::webhooks::{Webhook, WebhookEventData, WebhookVerificationError};
use statscc::{Error, StatsCC};

const ID: &str = "evt_01jcq7w8zk5m3n4p6r8t0v2x4z";
const TIMESTAMP: u64 = 1_800_000_000;

fn now() -> SystemTime {
    UNIX_EPOCH + Duration::from_secs(TIMESTAMP)
}

fn match_event() -> Vec<u8> {
    common::webhook_body("match-ended")
}

fn profile_event() -> Vec<u8> {
    common::webhook_body("profile-updated")
}

fn as_json(body: &[u8]) -> Value {
    serde_json::from_slice(body).unwrap()
}

fn new_secret(seed: u8) -> String {
    format!("whsec_{}", STANDARD.encode([seed; 24]))
}

fn sign(secret: &str, id: &str, timestamp: u64, body: &[u8]) -> String {
    let key = STANDARD
        .decode(secret.trim_start_matches("whsec_"))
        .unwrap();

    let mut mac = Hmac::<Sha256>::new_from_slice(&key).unwrap();
    mac.update(format!("{id}.{timestamp}.").as_bytes());
    mac.update(body);
    format!("v1,{}", STANDARD.encode(mac.finalize().into_bytes()))
}

fn headers(secrets: &[&str], body: &[u8]) -> http::HeaderMap {
    let signature = secrets
        .iter()
        .map(|secret| sign(secret, ID, TIMESTAMP, body))
        .collect::<Vec<_>>()
        .join(" ");

    let mut headers = http::HeaderMap::new();
    headers.insert("webhook-id", ID.parse().unwrap());
    headers.insert("webhook-timestamp", TIMESTAMP.to_string().parse().unwrap());
    headers.insert("webhook-signature", signature.parse().unwrap());
    headers
}

fn verification_error(result: statscc::Result<impl std::fmt::Debug>) -> WebhookVerificationError {
    match result {
        Err(Error::WebhookVerification(error)) => error,
        other => panic!("expected a verification error, got {other:?}"),
    }
}

#[test]
fn passes_the_standard_webhooks_reference_vector() {
    let webhook = Webhook::new("whsec_MfKQ9r8GKYqrTwjUPD8ILPZIo2LaLaSw").unwrap();
    let headers = [
        ("webhook-id", "msg_p5jXN8AQM9LWM0D4loKWxJek"),
        ("webhook-timestamp", "1614265330"),
        (
            "webhook-signature",
            "v1,g0hM9SsE+OTPJTGt/tmIKtSyZlE3uFJELVlNIOLJ1OE=",
        ),
    ];

    let at = UNIX_EPOCH + Duration::from_secs(1_614_265_330);
    webhook
        .verify_signature_at(br#"{"test": 2432232314}"#, &headers, at)
        .unwrap();

    let tampered =
        verification_error(webhook.verify_signature_at(br#"{"test": 2432232315}"#, &headers, at));
    assert_eq!(tampered, WebhookVerificationError::NoMatchingSignature);
}

#[test]
fn returns_a_typed_match_ended_event() {
    let secret = new_secret(1);
    let body = match_event();
    let event = Webhook::new(&secret)
        .unwrap()
        .verify_at(&body, &headers(&[&secret], &body), now())
        .unwrap();

    assert_eq!(event.id, ID);
    assert_eq!(event.event_type(), "match.ended");
    let WebhookEventData::MatchEnded(data) = &event.data else {
        panic!("{event:?}")
    };

    assert_eq!(data.scores, [4, 2]);
    assert_eq!(data.profiles[0].rank_points_change, Some(46));
    assert_eq!(data.profiles[1].rank_points_change, None);
    assert_eq!(serde_json::to_value(&event).unwrap(), as_json(&body));
}

#[test]
fn reads_the_queue_and_rank_each_profiles_game_counted_toward() {
    let secret = new_secret(5);
    let body = common::webhook_body("match-ended-ranked-solo");
    let event = Webhook::new(&secret)
        .unwrap()
        .verify_at(&body, &headers(&[&secret], &body), now())
        .unwrap();

    let WebhookEventData::MatchEnded(data) = &event.data else {
        panic!("{event:?}")
    };

    assert_eq!(data.mode, ModeSlug::from("ranked-bomb"));
    assert_eq!(data.datacenter, Some(DatacenterSlug::from("east-us")));
    assert_eq!(data.end_reason, Some(EndGameReasonSlug::from("finished")));
    let solo = &data.profiles[0];
    assert_eq!(solo.mode, Some(ModeSlug::from("ranked-solo-bomb")));
    assert_eq!(solo.playlist, Some(PlaylistSlug::from("ranked-solo")));
    assert_eq!(solo.rank, Some(RankSlug::from("v7-gold-ii")));
    assert_eq!(solo.rank_points, Some(2840));
    assert_eq!(data.profiles[1].mode, Some(ModeSlug::from("ranked-bomb")));
    assert_eq!(serde_json::to_value(&event).unwrap(), as_json(&body));
}

#[test]
fn leaves_the_queue_fields_unset_in_an_event_sent_before_they_existed() {
    let secret = new_secret(6);
    let body = match_event();
    let event = Webhook::new(&secret)
        .unwrap()
        .verify_at(&body, &headers(&[&secret], &body), now())
        .unwrap();

    let WebhookEventData::MatchEnded(data) = &event.data else {
        panic!("{event:?}")
    };

    assert_eq!((&data.datacenter, &data.end_reason), (&None, &None));
    let profile = &data.profiles[0];
    assert_eq!(profile.mode, None);
    assert_eq!(profile.playlist, None);
    assert_eq!(profile.rank, None);
    assert_eq!(profile.rank_points, None);
}

#[test]
fn returns_a_typed_profile_updated_event() {
    let secret = new_secret(2);
    let body = profile_event();
    let event = Webhook::new(&secret)
        .unwrap()
        .verify_at(&body, &headers(&[&secret], &body), now())
        .unwrap();

    let WebhookEventData::ProfileUpdated(data) = &event.data else {
        panic!("{event:?}")
    };

    assert_eq!(data.username, "player-c");
    assert_eq!(data.ranks[0].rank_points, 4820);
    assert_eq!(data.ranks[1].playlist, PlaylistSlug::from("ranked-solo"));
    assert_eq!(data.ranks[1].rank, RankSlug::from("v7-diamond-iii"));
    assert_eq!(serde_json::to_value(&event).unwrap(), as_json(&body));
}

#[test]
fn leaves_level_unset_when_the_game_reported_none() {
    let secret = new_secret(4);
    let mut event = as_json(&profile_event());
    event["data"].as_object_mut().unwrap().remove("level");
    let body = serde_json::to_vec(&event).unwrap();
    let event = Webhook::new(&secret)
        .unwrap()
        .verify_at(&body, &headers(&[&secret], &body), now())
        .unwrap();

    let WebhookEventData::ProfileUpdated(data) = &event.data else {
        panic!("{event:?}")
    };

    assert_eq!(data.level, None);
}

#[test]
fn keeps_unknown_event_types_as_json() {
    let secret = new_secret(3);
    let body = br#"{"id":"evt_01jcq7w8zk5m3n4p6r8t0v2x4y","type":"profile.renamed","created_at":"2026-11-12T20:14:03Z","data":{"x":1}}"#;
    let event = Webhook::new(&secret)
        .unwrap()
        .verify_at(body, &headers(&[&secret], body), now())
        .unwrap();

    assert_eq!(event.event_type(), "profile.renamed");
    assert!(
        matches!(&event.data, WebhookEventData::Unknown { data, .. } if data == &json!({ "x": 1 }))
    );
}

#[test]
fn accepts_any_of_several_signatures_as_sent_during_a_secret_roll() {
    let (previous, current) = (new_secret(4), new_secret(5));
    let body = match_event();
    let both = headers(&[&previous, &current], &body);
    Webhook::new(&previous)
        .unwrap()
        .verify_at(&body, &both, now())
        .unwrap();

    Webhook::new(&current)
        .unwrap()
        .verify_at(&body, &both, now())
        .unwrap();
}

#[test]
fn accepts_several_secrets_on_the_receiving_side() {
    let current = new_secret(6);
    let body = match_event();
    let webhook = Webhook::with_secrets([new_secret(7), current.clone()]).unwrap();
    webhook
        .verify_at(&body, &headers(&[&current], &body), now())
        .unwrap();
}

#[test]
fn ignores_signature_versions_it_does_not_know() {
    let secret = new_secret(8);
    let body = match_event();
    let mut headers = headers(&[&secret], &body);
    let signature = format!(
        "v2,AAAA v1,!!notbase64 {}",
        sign(&secret, ID, TIMESTAMP, &body)
    );

    headers.insert("webhook-signature", signature.parse().unwrap());
    Webhook::new(&secret)
        .unwrap()
        .verify_at(&body, &headers, now())
        .unwrap();

    headers.insert(
        "webhook-signature",
        format!("v2,{}", &sign(&secret, ID, TIMESTAMP, &body)[3..])
            .parse()
            .unwrap(),
    );

    let error = verification_error(Webhook::new(&secret).unwrap().verify_at(
        &body,
        &headers,
        now(),
    ));

    assert_eq!(error, WebhookVerificationError::NoMatchingSignature);
}

#[test]
fn accepts_a_secret_without_the_prefix() {
    let secret = new_secret(9);
    let body = match_event();
    let bare = secret.trim_start_matches("whsec_");
    Webhook::new(bare)
        .unwrap()
        .verify_at(&body, &headers(&[&secret], &body), now())
        .unwrap();
}

#[test]
fn refuses_a_request_missing_a_header() {
    let secret = new_secret(10);
    let body = match_event();
    let webhook = Webhook::new(&secret).unwrap();

    for name in ["webhook-id", "webhook-timestamp", "webhook-signature"] {
        let mut headers = headers(&[&secret], &body);
        headers.remove(name);
        let error = verification_error(webhook.verify_at(&body, &headers, now()));
        assert_eq!(error, WebhookVerificationError::MissingHeader(name));
    }
}

#[test]
fn refuses_a_timestamp_outside_the_tolerance() {
    let secret = new_secret(11);
    let body = match_event();
    let headers = headers(&[&secret], &body);
    let webhook = Webhook::new(&secret).unwrap();

    webhook
        .verify_at(&body, &headers, now() + Duration::from_secs(300))
        .unwrap();

    webhook
        .verify_at(&body, &headers, now() - Duration::from_secs(300))
        .unwrap();

    let old =
        verification_error(webhook.verify_at(&body, &headers, now() + Duration::from_secs(301)));
    assert_eq!(old, WebhookVerificationError::TimestampTooOld);
    let future =
        verification_error(webhook.verify_at(&body, &headers, now() - Duration::from_secs(301)));
    assert_eq!(future, WebhookVerificationError::TimestampTooNew);

    let strict = webhook.tolerance(Duration::from_secs(10));
    let error =
        verification_error(strict.verify_at(&body, &headers, now() + Duration::from_secs(11)));
    assert_eq!(error, WebhookVerificationError::TimestampTooOld);
}

#[test]
fn refuses_a_signature_over_a_changed_timestamp() {
    let secret = new_secret(12);
    let body = match_event();
    let mut headers = headers(&[&secret], &body);
    headers.insert(
        "webhook-timestamp",
        (TIMESTAMP + 1).to_string().parse().unwrap(),
    );

    let error = verification_error(Webhook::new(&secret).unwrap().verify_at(
        &body,
        &headers,
        now(),
    ));

    assert_eq!(error, WebhookVerificationError::NoMatchingSignature);
}

#[test]
fn refuses_the_wrong_secret_and_a_changed_body() {
    let secret = new_secret(13);
    let body = match_event();
    let headers = headers(&[&secret], &body);
    let wrong = verification_error(Webhook::new(&new_secret(14)).unwrap().verify_at(
        &body,
        &headers,
        now(),
    ));

    assert_eq!(wrong, WebhookVerificationError::NoMatchingSignature);
    let mut changed = body.clone();
    changed.push(b' ');
    let changed = verification_error(Webhook::new(&secret).unwrap().verify_at(
        &changed,
        &headers,
        now(),
    ));

    assert_eq!(changed, WebhookVerificationError::NoMatchingSignature);
}

#[test]
fn reports_a_verified_body_that_is_not_an_event() {
    let secret = new_secret(15);
    let body = br#"{"test": 1}"#;
    let error = verification_error(Webhook::new(&secret).unwrap().verify_at(
        body,
        &headers(&[&secret], body),
        now(),
    ));

    assert!(
        matches!(error, WebhookVerificationError::InvalidPayload(_)),
        "{error:?}"
    );
}

#[test]
fn rejects_a_malformed_secret() {
    assert!(matches!(Webhook::new("whsec_!!!"), Err(Error::Config(_))));
    assert!(matches!(Webhook::new("whsec_"), Err(Error::Config(_))));
    assert!(matches!(
        Webhook::with_secrets(Vec::<String>::new()),
        Err(Error::Config(_))
    ));
}

#[test]
fn reads_headers_case_insensitively_from_any_shape() {
    let secret = new_secret(16);
    let body = match_event();
    let signature = sign(&secret, ID, TIMESTAMP, &body);
    let timestamp = TIMESTAMP.to_string();
    let webhook = Webhook::new(&secret).unwrap();

    let pairs = vec![
        ("Webhook-Id", ID),
        ("WEBHOOK-TIMESTAMP", timestamp.as_str()),
        ("Webhook-Signature", signature.as_str()),
    ];

    webhook.verify_at(&body, &pairs, now()).unwrap();

    let map: HashMap<String, String> = pairs
        .iter()
        .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
        .collect();

    webhook.verify_at(&body, &map, now()).unwrap();
}

#[test]
fn verifies_from_the_client_against_the_current_time() {
    let secret = new_secret(17);
    let body = match_event();
    let timestamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_secs();

    let signature = sign(&secret, ID, timestamp, &body);
    let timestamp = timestamp.to_string();
    let fresh = [
        ("webhook-id", ID),
        ("webhook-timestamp", timestamp.as_str()),
        ("webhook-signature", signature.as_str()),
    ];

    let client = StatsCC::builder().no_api_key().build().unwrap();
    let event = client.webhooks().verify(&body, &fresh, [&secret]).unwrap();
    assert_eq!(event.event_type(), "match.ended");

    let stale = headers(&[&secret], &body);
    let error = verification_error(client.webhooks().verify(&body, &stale, [&secret]));
    assert_eq!(error, WebhookVerificationError::TimestampTooNew);
}

#[test]
fn verifies_each_delivery_captured_from_the_webhooks_service() {
    for (name, event_type) in [
        ("match-ended", "match.ended"),
        ("profile-updated", "profile.updated"),
    ] {
        let sent = common::delivery(name);
        let webhook = Webhook::new(&sent.secret).unwrap();
        let event = webhook
            .verify_at(&sent.body, &sent.headers, sent.signed_at)
            .unwrap();

        assert_eq!(event.event_type(), event_type);
        assert_eq!(event.id, as_json(&sent.body)["id"].as_str().unwrap());
        webhook
            .verify_signature_at(&sent.body, &sent.headers, sent.signed_at)
            .unwrap();
    }
}

#[test]
fn leaves_rank_points_change_unset_in_a_captured_match_outside_ranked() {
    let sent = common::delivery("match-ended");
    let event = Webhook::new(&sent.secret)
        .unwrap()
        .verify_at(&sent.body, &sent.headers, sent.signed_at)
        .unwrap();

    let WebhookEventData::MatchEnded(data) = event.data else {
        panic!("{:?}", event.data)
    };

    assert_eq!(data.mode, ModeSlug::from("unranked-bomb"));
    assert!(
        data.profiles
            .iter()
            .all(|profile| profile.rank_points_change.is_none())
    );

    assert_eq!(data.scores[data.profiles[0].team as usize], 4);
}

#[test]
fn refuses_a_captured_delivery_once_its_body_changes() {
    let sent = common::delivery("profile-updated");
    let tampered = String::from_utf8(sent.body)
        .unwrap()
        .replace("\"level\":122", "\"level\":123");

    let result = Webhook::new(&sent.secret).unwrap().verify_at(
        tampered.as_bytes(),
        &sent.headers,
        sent.signed_at,
    );

    assert_eq!(
        verification_error(result),
        WebhookVerificationError::NoMatchingSignature
    );
}
