"""Webhook verification against captured deliveries and the Standard Webhooks rules."""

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
    MatchEndedEvent,
    ProfileUpdatedEvent,
    StatsCC,
    StatsCCError,
    WebhookVerificationError,
    verify_signature,
    verify_webhook,
)
from statscc.types import UnknownWebhookEvent

from .helpers import delivery, webhook_body

NOW = datetime(2026, 11, 12, 20, 14, 3, tzinfo=UTC).timestamp()
TIMESTAMP = str(int(NOW))

BODY = webhook_body("match-ended")
PROFILE_BODY = webhook_body("profile-updated")
ID = json.loads(BODY)["id"]
PROFILE_ID = json.loads(PROFILE_BODY)["id"]


def new_secret() -> str:
    return "whsec_" + base64.b64encode(secrets.token_bytes(24)).decode()


def signature(secret: str, body: str, message_id: str = ID, timestamp: str = TIMESTAMP) -> str:
    """Sign as Standard Webhooks specifies, with hmac directly rather than the SDK's code."""
    key = base64.b64decode(secret.removeprefix("whsec_"))
    digest = hmac.new(key, f"{message_id}.{timestamp}.{body}".encode(), hashlib.sha256).digest()
    return "v1," + base64.b64encode(digest).decode()


def headers(secret: str | list[str], body: str = BODY, message_id: str = ID, **overrides: str) -> dict[str, str]:
    signing = [secret] if isinstance(secret, str) else secret
    return {
        "webhook-id": message_id,
        "webhook-timestamp": TIMESTAMP,
        "webhook-signature": " ".join(signature(s, body, message_id) for s in signing),
        "content-type": "application/json",
        **{key.replace("_", "-"): value for key, value in overrides.items()},
    }


def test_returns_the_typed_event_for_a_valid_request() -> None:
    secret = new_secret()
    event = verify_webhook(BODY, headers(secret), secret, now=NOW)
    assert isinstance(event, MatchEndedEvent)
    assert event.id == ID
    assert event.data.scores == [4, 2]
    assert event.data.profiles[0].rank_points_change == 46
    assert event.data.profiles[1].rank_points_change is None
    assert event.created_at == datetime(2026, 11, 12, 20, 14, 3, tzinfo=UTC)


def test_reads_the_queue_and_rank_each_profiles_game_counted_toward() -> None:
    secret = new_secret()
    body = webhook_body("match-ended-ranked-solo")
    message_id = json.loads(body)["id"]
    event = verify_webhook(body, headers(secret, body, message_id), secret, now=NOW)
    assert isinstance(event, MatchEndedEvent)
    assert (event.data.mode, event.data.datacenter, event.data.end_reason) == ("ranked-bomb", "east-us", "finished")
    assert [(p.mode, p.playlist, p.rank, p.rank_points) for p in event.data.profiles] == [
        ("ranked-solo-bomb", "ranked-solo", "v7-gold-ii", 2840),
        ("ranked-bomb", "ranked", "v7-platinum-iv", 3175),
    ]

    assert event.data.model_extra == {}
    assert [profile.model_extra for profile in event.data.profiles] == [{}, {}]


def test_leaves_the_queue_fields_unset_in_an_event_sent_before_they_existed() -> None:
    secret = new_secret()
    event = verify_webhook(BODY, headers(secret), secret, now=NOW)
    assert isinstance(event, MatchEndedEvent)
    assert (event.data.datacenter, event.data.end_reason) == (None, None)
    profile = event.data.profiles[0]
    assert (profile.mode, profile.playlist, profile.rank, profile.rank_points) == (None, None, None, None)


def test_returns_profile_updated_events() -> None:
    secret = new_secret()
    event = verify_webhook(PROFILE_BODY, headers(secret, PROFILE_BODY, PROFILE_ID), secret, now=NOW)
    assert isinstance(event, ProfileUpdatedEvent)
    assert event.type == "profile.updated"
    assert event.data.level == 312
    assert [rank.playlist for rank in event.data.ranks] == ["ranked", "ranked-solo", "legend-division"]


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


@pytest.mark.parametrize("payload", [BODY.encode(), bytearray(BODY.encode()), memoryview(BODY.encode())])
def test_takes_the_body_as_bytes(payload: bytes | bytearray | memoryview) -> None:
    secret = new_secret()
    assert verify_webhook(payload, headers(secret), secret, now=NOW).id == ID


def test_takes_headers_in_any_case_and_shape() -> None:
    secret = new_secret()
    upper = {key.upper(): value for key, value in headers(secret).items()}
    assert verify_webhook(BODY, upper, secret, now=NOW).id == ID
    assert verify_webhook(BODY, httpx.Headers(headers(secret)), secret, now=NOW).id == ID
    assert verify_webhook(BODY, list(headers(secret).items()), secret, now=NOW).id == ID


@pytest.mark.parametrize(
    ("payload", "overrides"),
    [
        pytest.param(BODY.replace('"kills": 3', '"kills": 30'), {}, id="a tampered body"),
        pytest.param(BODY, {"webhook_id": "evt_01jcq7w8zk5m3n4p6r8t0v2x4y"}, id="a changed id"),
        pytest.param(BODY, {"webhook_timestamp": str(int(NOW) + 1)}, id="a changed timestamp"),
        pytest.param(BODY, {"webhook_signature": ""}, id="an empty signature"),
        pytest.param(BODY, {"webhook_signature": "v1"}, id="a malformed signature"),
        pytest.param(BODY, {"webhook_signature": "v1,ü"}, id="a non-ascii signature"),
    ],
)
def test_rejects(payload: str, overrides: dict[str, str]) -> None:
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
    with pytest.raises(StatsCCError):
        verify_webhook(json.loads(BODY), headers(secret), secret, now=NOW)


@pytest.mark.parametrize("secret", ["whsec_...", "whsec_!!!", "whsec_", "", []])
@pytest.mark.parametrize("sent", ["signed", "unsigned"])
def test_refuses_a_malformed_secret_or_none_as_a_configuration_error(secret: str | list[str], sent: str) -> None:
    request = headers(new_secret()) if sent == "signed" else {}
    with pytest.raises(StatsCCError, match=r"base64|at least one secret") as raised:
        verify_webhook(BODY, request, secret, now=NOW)
    assert not isinstance(raised.value, WebhookVerificationError)


def test_accepts_a_secret_without_its_prefix() -> None:
    secret = new_secret()
    assert verify_webhook(BODY, headers(secret), secret.removeprefix("whsec_"), now=NOW).id == ID


def test_checks_the_current_time_by_default() -> None:
    secret = new_secret()
    signed = {**headers(secret), "webhook-timestamp": "1000000000"}
    signed["webhook-signature"] = signature(secret, BODY, timestamp="1000000000")
    with pytest.raises(WebhookVerificationError, match="too old"):
        verify_webhook(BODY, signed, secret)


def test_is_reachable_from_both_clients_without_an_api_key() -> None:
    secret = new_secret()
    assert isinstance(StatsCC(None).webhooks.verify(BODY, headers(secret), secret, now=NOW), MatchEndedEvent)
    assert isinstance(AsyncStatsCC(None).webhooks.verify(BODY, headers(secret), secret, now=NOW), MatchEndedEvent)


def test_returns_an_event_of_a_type_it_does_not_know_rather_than_refusing_it() -> None:
    secret = new_secret()
    body = json.dumps({"id": ID, "type": "profile.renamed", "created_at": "2026-11-12T20:14:03Z", "data": {"a": 1}})
    event = verify_webhook(body, headers(secret, body), secret, now=NOW)
    assert isinstance(event, UnknownWebhookEvent)
    assert event.type == "profile.renamed"
    assert event.data == {"a": 1}


def test_leaves_level_unset_when_the_game_reported_none() -> None:
    secret = new_secret()
    event_body = json.loads(PROFILE_BODY)
    del event_body["data"]["level"]
    body = json.dumps(event_body)
    event = verify_webhook(body, headers(secret, body, PROFILE_ID), secret, now=NOW)
    assert isinstance(event, ProfileUpdatedEvent)
    assert event.data.level is None


@pytest.mark.parametrize("name", ["match-ended", "profile-updated"])
def test_verifies_a_delivery_captured_from_the_webhooks_service(name: str) -> None:
    sent = delivery(name)
    now = float(sent["headers"]["webhook-timestamp"])
    event = verify_webhook(sent["body"], sent["headers"], sent["secret"], now=now)
    assert event.id == sent["headers"]["webhook-id"]
    sent_body = json.loads(sent["body"])
    assert event.type == sent_body["type"]
    assert event.created_at == datetime.fromisoformat(sent_body["created_at"])
    assert verify_signature(sent["body"], sent["headers"], sent["secret"], now=now) == sent["body"].encode()


def test_leaves_rank_points_change_unset_in_a_captured_match_outside_ranked() -> None:
    sent = delivery("match-ended")
    event = verify_webhook(
        sent["body"], sent["headers"], sent["secret"], now=float(sent["headers"]["webhook-timestamp"])
    )

    assert isinstance(event, MatchEndedEvent)
    assert event.data.mode == "unranked-bomb"
    assert [profile.rank_points_change for profile in event.data.profiles] == [None, None]
    assert event.data.scores[event.data.profiles[0].team] == 4


def test_refuses_a_captured_delivery_once_its_body_changes() -> None:
    sent = delivery("profile-updated")
    tampered = sent["body"].replace('"level":122', '"level":123')
    with pytest.raises(WebhookVerificationError):
        verify_webhook(tampered, sent["headers"], sent["secret"], now=float(sent["headers"]["webhook-timestamp"]))
