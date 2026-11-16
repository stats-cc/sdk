from __future__ import annotations

import base64
import hashlib
import hmac
import json
import secrets
from datetime import UTC, datetime

import httpx
import pytest

from statscc import (
    AsyncStatsCC,
    MatchCompletedEvent,
    ProfileUpdatedEvent,
    StatsCC,
    WebhookVerificationError,
    verify_signature,
    verify_webhook,
)
from statscc.types import UnknownWebhookEvent

NOW = datetime(2026, 11, 12, 20, 14, 3, tzinfo=UTC).timestamp()
TIMESTAMP = str(int(NOW))
ID = "evt_01JCQ7W8ZK5M3N4P6R8T0V2X4Z"

MATCH_EVENT = {
    "id": ID,
    "type": "match.completed",
    "created_at": "2026-11-12T20:14:03Z",
    "data": {
        "match_id": "7d1faf77-1b21-4ad3-b6df-3368e087a9f4",
        "season": "system-override",
        "mode": "ranked-bomb",
        "map": "club-house",
        "started_at": "2026-11-12T19:40:00Z",
        "ended_at": "2026-11-12T20:13:00Z",
        "scores": [4, 2],
        "profiles": [
            {
                "profile_id": "f67508fb-fd32-414e-8c8c-e1dff7b2eb92",
                "team": 0,
                "result": "win",
                "kills": 9,
                "deaths": 4,
                "rank_points_change": 24,
            }
        ],
    },
}
BODY = json.dumps(MATCH_EVENT)

PROFILE_EVENT = {
    "id": ID,
    "type": "profile.updated",
    "created_at": "2026-11-12T20:14:03Z",
    "data": {
        "profile_id": "f67508fb-fd32-414e-8c8c-e1dff7b2eb92",
        "username": "Beaulo",
        "platform": "pc",
        "level": 312,
        "ranks": [{"playlist": "ranked", "rank": "champion", "rank_points": 5200}],
        "updated_at": "2026-11-12T20:14:00Z",
    },
}


def new_secret() -> str:
    return "whsec_" + base64.b64encode(secrets.token_bytes(24)).decode()


def signature(secret: str, body: str, message_id: str = ID, timestamp: str = TIMESTAMP) -> str:
    """Sign as Standard Webhooks specifies, with hmac directly rather than the SDK's code."""
    key = base64.b64decode(secret.removeprefix("whsec_"))
    digest = hmac.new(key, f"{message_id}.{timestamp}.{body}".encode(), hashlib.sha256).digest()
    return "v1," + base64.b64encode(digest).decode()


def headers(secret: str | list[str], body: str = BODY, **overrides: str) -> dict[str, str]:
    signing = [secret] if isinstance(secret, str) else secret
    return {
        "webhook-id": ID,
        "webhook-timestamp": TIMESTAMP,
        "webhook-signature": " ".join(signature(s, body) for s in signing),
        "content-type": "application/json",
        **{key.replace("_", "-"): value for key, value in overrides.items()},
    }


def test_returns_the_typed_event_for_a_valid_request() -> None:
    secret = new_secret()
    event = verify_webhook(BODY, headers(secret), secret, now=NOW)
    assert isinstance(event, MatchCompletedEvent)
    assert event.data.scores == [4, 2]
    assert event.data.profiles[0].rank_points_change == 24
    assert event.created_at == datetime(2026, 11, 12, 20, 14, 3, tzinfo=UTC)


def test_returns_profile_updated_events() -> None:
    secret = new_secret()
    body = json.dumps(PROFILE_EVENT)
    event = verify_webhook(body, headers(secret, body), secret, now=NOW)
    assert isinstance(event, ProfileUpdatedEvent)
    assert event.type == "profile.updated"
    assert event.data.ranks[0].rank == "champion"


def test_passes_the_standard_webhooks_reference_vector() -> None:
    payload = '{"test": 2432232314}'
    vector = {
        "webhook-id": "msg_p5jXN8AQM9LWM0D4loKWxJek",
        "webhook-timestamp": "1614265330",
        "webhook-signature": "v1,g0hM9SsE+OTPJTGt/tmIKtSyZlE3uFJELVlNIOLJ1OE=",
    }
    secret = "whsec_MfKQ9r8GKYqrTwjUPD8ILPZIo2LaLaSw"
    assert verify_signature(payload, vector, secret, now=1614265330) == payload.encode()
    assert isinstance(verify_webhook(payload, vector, secret, now=1614265330), UnknownWebhookEvent)
    tampered = {**vector, "webhook-signature": "v1,g0hM9SsE+OTPJTGt/tmIKtSyZlE3uFJELVlNIOLJ1OE="}
    with pytest.raises(WebhookVerificationError):
        verify_signature('{"test": 2432232315}', tampered, secret, now=1614265330)


def test_accepts_any_of_several_signatures_as_sent_during_a_secret_roll() -> None:
    previous, current = new_secret(), new_secret()
    both = headers([previous, current])
    assert verify_webhook(BODY, both, previous, now=NOW).id == ID
    assert verify_webhook(BODY, both, current, now=NOW).id == ID


def test_accepts_several_secrets_on_the_receiving_side() -> None:
    current = new_secret()
    assert verify_webhook(BODY, headers(current), [new_secret(), current], now=NOW).id == ID


def test_ignores_signature_versions_it_does_not_know() -> None:
    secret = new_secret()
    header = f"v2,AAAA {signature(secret, BODY)}"
    assert verify_webhook(BODY, headers(secret, webhook_signature=header), secret, now=NOW).id == ID


def test_accepts_a_secret_without_the_whsec_prefix() -> None:
    secret = new_secret()
    assert verify_webhook(BODY, headers(secret), secret.removeprefix("whsec_"), now=NOW).id == ID


@pytest.mark.parametrize("encode", [str.encode, lambda s: bytearray(s.encode()), lambda s: memoryview(s.encode())])
def test_takes_the_body_as_bytes(encode: object) -> None:
    secret = new_secret()
    payload = encode(BODY)  # type: ignore[operator]
    assert verify_webhook(payload, headers(secret), secret, now=NOW).id == ID


def test_takes_headers_in_any_case_and_shape() -> None:
    secret = new_secret()
    upper = {key.upper(): value for key, value in headers(secret).items()}
    assert verify_webhook(BODY, upper, secret, now=NOW).id == ID
    assert verify_webhook(BODY, httpx.Headers(headers(secret)), secret, now=NOW).id == ID
    assert verify_webhook(BODY, list(headers(secret).items()), secret, now=NOW).id == ID


@pytest.mark.parametrize(
    ("label", "payload", "overrides"),
    [
        ("a tampered body", BODY.replace('"kills": 9', '"kills": 90'), {}),
        ("a changed id", BODY, {"webhook_id": "evt_01JCQ7W8ZK5M3N4P6R8T0V2X4Y"}),
        ("a changed timestamp", BODY, {"webhook_timestamp": str(int(NOW) + 1)}),
        ("an empty signature", BODY, {"webhook_signature": ""}),
        ("a malformed signature", BODY, {"webhook_signature": "v1"}),
        ("a non-ascii signature", BODY, {"webhook_signature": "v1,ü"}),
    ],
)
def test_rejects(label: str, payload: str, overrides: dict[str, str]) -> None:
    secret = new_secret()
    with pytest.raises(WebhookVerificationError):
        verify_webhook(payload, headers(secret, **overrides), secret, now=NOW)


def test_rejects_the_wrong_secret() -> None:
    with pytest.raises(WebhookVerificationError, match="No webhook signature"):
        verify_webhook(BODY, headers(new_secret()), new_secret(), now=NOW)


def test_rejects_a_missing_header() -> None:
    secret = new_secret()
    partial = {key: value for key, value in headers(secret).items() if key != "webhook-timestamp"}
    with pytest.raises(WebhookVerificationError, match="Missing webhook-id"):
        verify_webhook(BODY, partial, secret, now=NOW)


def test_enforces_the_timestamp_tolerance_in_both_directions() -> None:
    secret = new_secret()
    signed = headers(secret)
    assert verify_webhook(BODY, signed, secret, now=NOW + 300).id == ID
    with pytest.raises(WebhookVerificationError, match="too old"):
        verify_webhook(BODY, signed, secret, now=NOW + 301)
    with pytest.raises(WebhookVerificationError, match="in the future"):
        verify_webhook(BODY, signed, secret, now=NOW - 301)
    assert verify_webhook(BODY, signed, secret, now=NOW + 600, tolerance=900).id == ID
    assert verify_webhook(BODY, signed, secret, now=datetime.fromtimestamp(NOW, UTC)).id == ID


def test_rejects_a_timestamp_that_is_not_unix_seconds() -> None:
    secret = new_secret()
    with pytest.raises(WebhookVerificationError, match="Unix timestamp"):
        verify_webhook(BODY, headers(secret, webhook_timestamp="2026-11-12T20:14:03Z"), secret, now=NOW)


def test_rejects_a_body_that_is_not_json_once_the_signature_matches() -> None:
    secret = new_secret()
    with pytest.raises(WebhookVerificationError, match="not JSON"):
        verify_webhook("not json", headers(secret, "not json"), secret, now=NOW)


def test_refuses_a_parsed_object_in_place_of_the_raw_body() -> None:
    secret = new_secret()
    with pytest.raises(TypeError):
        verify_webhook(MATCH_EVENT, headers(secret), secret, now=NOW)  # type: ignore[arg-type]


def test_refuses_a_secret_that_is_not_base64_and_an_empty_secret_list() -> None:
    with pytest.raises(ValueError, match="base64"):
        verify_webhook(BODY, headers(new_secret()), "whsec_!!!", now=NOW)
    with pytest.raises(ValueError, match="at least one secret"):
        verify_webhook(BODY, headers(new_secret()), [], now=NOW)


def test_checks_the_current_time_by_default() -> None:
    secret = new_secret()
    signed = {**headers(secret), "webhook-timestamp": "1000000000"}
    signed["webhook-signature"] = signature(secret, BODY, timestamp="1000000000")
    with pytest.raises(WebhookVerificationError, match="too old"):
        verify_webhook(BODY, signed, secret)


def test_is_reachable_from_both_clients_without_an_api_key() -> None:
    secret = new_secret()
    assert isinstance(
        StatsCC(api_key=None).webhooks.verify(BODY, headers(secret), secret, now=NOW), MatchCompletedEvent
    )
    assert isinstance(
        AsyncStatsCC(api_key=None).webhooks.verify(BODY, headers(secret), secret, now=NOW), MatchCompletedEvent
    )


def test_returns_an_event_of_a_type_it_does_not_know_rather_than_refusing_it() -> None:
    secret = new_secret()
    body = json.dumps({"id": ID, "type": "profile.renamed", "created_at": "2026-11-12T20:14:03Z", "data": {"a": 1}})
    event = verify_webhook(body, headers(secret, body), secret, now=NOW)
    assert isinstance(event, UnknownWebhookEvent)
    assert event.type == "profile.renamed"
    assert event.data == {"a": 1}


def test_leaves_level_unset_when_the_game_reported_none() -> None:
    secret = new_secret()
    data = {key: value for key, value in PROFILE_EVENT["data"].items() if key != "level"}  # type: ignore[attr-defined]
    body = json.dumps({**PROFILE_EVENT, "data": data})
    event = verify_webhook(body, headers(secret, body), secret, now=NOW)
    assert isinstance(event, ProfileUpdatedEvent)
    assert event.data.level is None
