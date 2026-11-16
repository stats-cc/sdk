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

from .helpers import REQUEST_ID, MockAPI, api_error


@pytest.mark.parametrize(
    ("status", "kind", "error_class"),
    [
        (400, "malformed_body", BadRequestError),
        (400, "validation_failure", ValidationError),
        (401, "unauthorized", AuthenticationError),
        (403, "ip_not_allowed", PermissionDeniedError),
        (403, "missing_scope", MissingScopeError),
        (404, "unknown_profile", NotFoundError),
        (404, "unknown_webhook", NotFoundError),
        (409, "profile_update_too_soon", ConflictError),
        (413, "payload_too_large", APIError),
        (429, "rate_limited", RateLimitError),
        (429, "quota_exceeded", QuotaExceededError),
        (500, "internal", InternalServerError),
        (503, "overloaded", InternalServerError),
    ],
)
def test_maps_status_and_kind_to_an_error_class(status: int, kind: str, error_class: type[APIError]) -> None:
    client = MockAPI(lambda _: api_error(status, kind, {"retry-after": "0"})).client(max_retries=0)
    with pytest.raises(error_class) as caught:
        client.profiles.get("f67508fb-fd32-414e-8c8c-e1dff7b2eb92")
    error = caught.value
    assert type(error) is error_class
    assert isinstance(error, StatsCCError)
    assert error.status == status
    assert error.kind == kind
    assert error.message == f"{kind} message"
    assert error.request_id == REQUEST_ID


def test_subclasses_branch_as_their_parents() -> None:
    assert issubclass(MissingScopeError, PermissionDeniedError)
    assert issubclass(ValidationError, BadRequestError)
    assert issubclass(QuotaExceededError, APIError)
    assert not issubclass(QuotaExceededError, RateLimitError)


def test_takes_the_request_id_from_the_header_when_the_body_has_none() -> None:
    answer = httpx.Response(
        404,
        json={"kind": "unknown_match", "message": "No match"},
        headers={"x-request-id": "req_01JCQ7W8ZK5M3N4P6R8T0V2X4Y"},
    )
    with pytest.raises(NotFoundError) as caught:
        MockAPI([answer]).client().matches.get("x")
    assert caught.value.request_id == "req_01JCQ7W8ZK5M3N4P6R8T0V2X4Y"
    assert str(caught.value) == "404 unknown_match: No match (request id req_01JCQ7W8ZK5M3N4P6R8T0V2X4Y)"


def test_falls_back_when_the_body_is_not_the_api_shape() -> None:
    answer = httpx.Response(502, text="Bad Gateway", headers={"content-type": "text/html"})
    with pytest.raises(InternalServerError) as caught:
        MockAPI([answer]).client(max_retries=0).config.get()
    assert caught.value.kind == "internal"
    assert caught.value.message == "Bad Gateway"
    assert caught.value.body == "Bad Gateway"
    assert caught.value.request_id is None

    with pytest.raises(AuthenticationError) as empty:
        MockAPI([httpx.Response(401)]).client().config.get()
    assert empty.value.kind == "unauthorized"
    assert empty.value.message == "Request failed with status 401"


def test_validation_error_carries_its_issues() -> None:
    issues = [{"path": ["query", "limit"], "kind": "too_large", "message": "Value must be at most 100"}]
    with pytest.raises(ValidationError) as caught:
        MockAPI([api_error(400, "validation_failure", issues=issues)]).client().profiles.search(
            username="x", platform="pc", limit=500
        )
    [issue] = caught.value.issues
    assert issue.path == ["query", "limit"]
    assert issue.kind == "too_large"


def test_validation_error_carries_the_invalid_id_issue_of_a_webhook_id_in_another_form() -> None:
    issues = [
        {
            "path": ["path", "webhook_id"],
            "kind": "invalid_id",
            "message": "Value must be wh_ followed by a 26-character ULID",
        }
    ]
    api = MockAPI([api_error(400, "validation_failure", issues=issues)])
    with pytest.raises(ValidationError) as caught:
        api.client().webhooks.profiles.list("0193a1f2-0000-7000-8000-000000000001")
    assert len(api.requests) == 1
    [issue] = caught.value.issues
    assert issue.path == ["path", "webhook_id"]
    assert issue.kind == "invalid_id"


def test_rate_limit_error_carries_retry_after_and_state() -> None:
    headers = {"retry-after": "90", "ratelimit-limit": "50", "ratelimit-remaining": "0", "ratelimit-reset": "90"}
    with pytest.raises(RateLimitError) as caught:
        MockAPI([api_error(429, "rate_limited", headers)]).client().config.get()
    assert caught.value.retry_after == 90
    assert caught.value.rate_limit is not None
    assert caught.value.rate_limit.remaining == 0


def test_quota_exceeded_error_carries_the_quota() -> None:
    headers = {"x-quota-limit": "1000", "x-quota-remaining": "0", "x-quota-reset": "1767225600", "retry-after": "60"}
    with pytest.raises(QuotaExceededError) as caught:
        MockAPI([api_error(429, "quota_exceeded", headers)]).client().config.get()
    assert caught.value.quota is not None
    assert caught.value.quota.remaining == 0
    assert caught.value.retry_after == 60
    assert "QuotaExceededError(status=429, kind='quota_exceeded'" in repr(caught.value)
