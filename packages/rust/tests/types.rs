//! The generated types decode a value the API adds after this version instead of failing the response

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    reason = "a test may panic"
)]

use serde_json::json;
use statscc::types::{
    EncounteredProfileType, ExternalBanEntity, SearchResultType, ValidationIssue, ValidationKind,
    WebhookEntity, WebhookId,
};

#[test]
fn a_string_enum_keeps_a_value_it_does_not_know() {
    let known: SearchResultType = serde_json::from_value(json!("alias")).unwrap();
    assert_eq!(known, SearchResultType::Alias);
    let unknown: SearchResultType = serde_json::from_value(json!("vanity")).unwrap();
    assert_eq!(unknown, SearchResultType::Unknown("vanity".into()));
    assert_eq!(serde_json::to_value(&unknown).unwrap(), json!("vanity"));
    assert_eq!(unknown.to_string(), "vanity");
}

#[test]
fn a_string_enum_round_trips_its_known_values() {
    for value in ["team", "enemy"] {
        let parsed: EncounteredProfileType = value.parse().unwrap();
        assert!(
            !matches!(parsed, EncounteredProfileType::Unknown(_)),
            "{value}"
        );

        assert_eq!(parsed.as_str(), value);
        assert_eq!(serde_json::to_value(&parsed).unwrap(), json!(value));
    }
}

#[test]
fn a_response_with_a_new_enum_value_still_decodes() {
    let issue: ValidationIssue = serde_json::from_value(
        json!({ "kind": "too_spicy", "message": "Too spicy", "path": ["query", "limit"] }),
    )
    .unwrap();

    assert_eq!(issue.kind, ValidationKind::Unknown("too_spicy".into()));
}

#[test]
fn a_tagged_union_keeps_a_variant_it_does_not_know() {
    let known: ExternalBanEntity = serde_json::from_value(json!({
        "provider": "reputation",
        "reason": "cheating",
        "created_at": "2025-05-20T08:30:00Z",
        "source": null,
    }))
    .unwrap();

    assert!(matches!(known, ExternalBanEntity::Reputation { .. }));
    let unknown: ExternalBanEntity = serde_json::from_value(
		json!({ "provider": "fairfight", "reason": "aimbot", "created_at": "2025-05-20T08:30:00Z" }),
	)
	.unwrap();

    assert_eq!(unknown, ExternalBanEntity::Unknown);
}

#[test]
fn a_webhook_id_is_the_string_the_api_sent() {
    let endpoint: WebhookEntity = serde_json::from_value(json!({
        "id": "wh_01jcq7w8zk5m3n4p6r8t0v2x4z",
        "url": "https://example.com/hook",
        "events": ["match.ended"],
        "status": "enabled",
        "subscriptions": 0,
    }))
    .unwrap();

    assert_eq!(
        endpoint.id,
        WebhookId::from("wh_01jcq7w8zk5m3n4p6r8t0v2x4z")
    );

    assert_eq!(endpoint.id.to_string(), "wh_01jcq7w8zk5m3n4p6r8t0v2x4z");
    assert_eq!(
        serde_json::to_value(&endpoint.id).unwrap(),
        json!("wh_01jcq7w8zk5m3n4p6r8t0v2x4z")
    );
}

#[test]
fn an_id_in_another_form_still_decodes() {
    let lowercase: WebhookId =
        serde_json::from_value(json!("wh_01jcq7w8zk5m3n4p6r8t0v2x4z")).unwrap();
    assert_eq!(lowercase.as_str(), "wh_01jcq7w8zk5m3n4p6r8t0v2x4z");
}
