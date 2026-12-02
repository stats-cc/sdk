"""The error class, fields and message each failed response raises."""

from __future__ import annotations

import httpx
import pytest

from statscc import (
    APIError,
    AuthenticationError,
    BadRequestError,
    ConflictError,
    InternalServerError,
    MissingScopeError,
    NotFoundError,
    PermissionDeniedError,
    QuotaExceededError,
    RateLimitError,
    StatsCCError,
    ValidationError,
)

from .document import REQUEST_ID, example_error
from .helpers import FakeAPI, captured

PROFILE = "f67508fb-fd32-414e-8c8c-e1dff7b2eb92"


@pytest.mark.parametrize(
    ("operation", "status", "kind", "error_class"),
    [
        ("get_profile_summary", 400, "invalid_date_range", BadRequestError),
        ("get_ban_timeline", 400, "validation_failure", ValidationError),
        ("get_ban_timeline", 401, "unauthorized", AuthenticationError),
        ("get_config_objects", 403, "application_revoked", PermissionDeniedError),
        ("batch_matches", 403, "profile_not_allowed", PermissionDeniedError),
        ("get_ban_timeline", 403, "missing_scope", MissingScopeError),
        ("get_profile_by_vanity", 404, "unknown_profile", NotFoundError),
        ("remove_webhook_profiles", 404, "unknown_webhook", NotFoundError),
        ("update_profile", 409, "profile_update_too_soon", ConflictError),
        ("add_webhook_profiles", 409, "subscription_limit_reached", ConflictError),
        ("get_ban_timeline", 429, "rate_limited", RateLimitError),
        ("get_ban_timeline", 500, "internal", InternalServerError),
        ("get_ban_timeline", 503, "timeout", InternalServerError),
    ],
)
def test_raises_the_class_of_each_documented_error(
    operation: str, status: int, kind: str, error_class: type[APIError]
) -> None:
    answer = example_error(operation, status)
    client = FakeAPI([answer]).client(max_retries=0)
    with pytest.raises(error_class) as caught:
        client.profiles.get(PROFILE)
    error = caught.value
    assert type(error) is error_class
    assert isinstance(error, StatsCCError)
    assert error.status == status
    assert error.kind == kind
    assert error.message == answer.json()["message"]
    assert error.request_id == REQUEST_ID


@pytest.mark.parametrize(
    ("fixture", "error_class"),
    [
        ("malformed-body", BadRequestError),
        ("missing-scope", MissingScopeError),
        ("payload-too-large", APIError),
        ("quota-exceeded", QuotaExceededError),
    ],
)
def test_raises_the_class_of_each_captured_error(fixture: str, error_class: type[APIError]) -> None:
    answer = captured(fixture)
    with pytest.raises(error_class) as caught:
        FakeAPI([answer]).client().profiles.batch(profile_ids=[PROFILE])
    assert type(caught.value) is error_class
    assert caught.value.kind == answer.json()["kind"]
    assert caught.value.request_id == answer.json()["request_id"]


def test_subclasses_branch_as_their_parents() -> None:
    assert issubclass(MissingScopeError, PermissionDeniedError)
    assert issubclass(ValidationError, BadRequestError)
    assert issubclass(QuotaExceededError, APIError)
    assert not issubclass(QuotaExceededError, RateLimitError)


def test_takes_the_request_id_from_the_header_when_the_body_has_none() -> None:
    with pytest.raises(NotFoundError) as caught:
        FakeAPI([example_error("get_match", 404)]).client().matches.get("x")
    assert caught.value.request_id == REQUEST_ID
    assert str(caught.value) == f"404 unknown_match: {caught.value.message} (request id {REQUEST_ID})"


def test_falls_back_when_the_body_is_not_the_api_shape() -> None:
    answer = httpx.Response(502, text="Bad Gateway", headers={"content-type": "text/html"})
    with pytest.raises(InternalServerError) as caught:
        FakeAPI([answer]).client(max_retries=0).config.get()
    assert caught.value.kind == "internal"
    assert caught.value.message == "Bad Gateway"
    assert caught.value.body == "Bad Gateway"
    assert caught.value.request_id is None

    with pytest.raises(AuthenticationError) as empty:
        FakeAPI([httpx.Response(401)]).client().config.get()
    assert empty.value.kind == "unauthorized"
    assert empty.value.message == "Request failed with status 401"


def test_validation_error_carries_its_issues() -> None:
    with pytest.raises(ValidationError) as caught:
        FakeAPI([example_error("get_profile", 400)]).client().profiles.get("not-a-uuid")
    [issue] = caught.value.issues
    assert issue.path == ["path", "profile_id"]
    assert issue.kind == "invalid_uuid"


def test_rate_limit_error_carries_retry_after_and_state() -> None:
    with pytest.raises(RateLimitError) as caught:
        FakeAPI([captured("rate-limited")]).client(max_retries=0).config.get()
    assert caught.value.retry_after == 1
    assert caught.value.rate_limit is not None
    assert caught.value.rate_limit.remaining == 0


def test_quota_exceeded_error_carries_the_quota() -> None:
    with pytest.raises(QuotaExceededError) as caught:
        FakeAPI([captured("quota-exceeded")]).client().config.get()
    assert caught.value.quota is not None
    assert caught.value.quota.remaining == 0
    assert caught.value.quota.limit == 250
    assert caught.value.retry_after == 4503
    assert caught.value.request_id == "req_01m8swgp01fxjh2dqfsk398p6r"
    assert "QuotaExceededError(status=429, kind='quota_exceeded'" in repr(caught.value)
