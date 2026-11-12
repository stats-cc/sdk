from __future__ import annotations

from collections.abc import Iterable
from typing import Any

import httpx

from .helpers import MockAPI, json_response

PROFILE = "f67508fb-fd32-414e-8c8c-e1dff7b2eb92"
WEBHOOK = "0193a1f2-0000-7000-8000-000000000001"


def items_page(page: int, total_pages: int, names: list[str]) -> httpx.Response:
    items = [{"id": name, "name": name} for name in names]
    pagination = {"page": page, "per_page": 2, "total_items": 3, "total_pages": total_pages}
    return json_response({"items": items, "pagination": pagination})


def item_ids(items: Iterable[Any]) -> list[str]:
    return [item.id for item in items]


def match(n: int) -> dict[str, object]:
    return {"id": f"m{n}"}


def test_iterating_a_page_numbered_list_walks_every_page() -> None:
    api = MockAPI([items_page(1, 2, ["a", "b"]), items_page(2, 2, ["c"])])
    page = api.client().items.search(name="ice", per_page=2)
    assert item_ids(list(page.items)) == ["a", "b"]
    assert page.has_next_page()
    assert item_ids(list(page)) == ["a", "b", "c"]
    assert [r.url.params.get("page") for r in api.requests] == [None, "2"]
    assert all(r.url.params["name"] == "ice" for r in api.requests)


def test_iter_pages_and_get_next_page() -> None:
    api = MockAPI([items_page(1, 2, ["a", "b"]), items_page(2, 2, ["c"])])
    first = api.client().items.search()
    second = first.get_next_page()
    assert second is not None
    assert second.data.pagination.page == 2
    assert not second.has_next_page()
    assert second.get_next_page() is None
    assert len(api.requests) == 2


def test_an_empty_list_has_no_next_page() -> None:
    api = MockAPI([items_page(1, 0, [])])
    page = api.client().items.search()
    assert list(page) == []
    assert len(api.requests) == 1


def test_match_history_pages_by_the_last_match_id_until_a_short_page() -> None:
    api = MockAPI(
        [
            json_response([match(1), match(2)]),
            json_response([match(3), match(4)]),
            json_response([match(5)]),
        ]
    )
    page = api.client().profiles.list_matches(PROFILE, limit=2, season="system-override")
    assert item_ids(list(page)) == ["m1", "m2", "m3", "m4", "m5"]
    assert [r.url.params.get("before") for r in api.requests] == [None, "m2", "m4"]
    assert all(r.url.params["season"] == "system-override" for r in api.requests)


def test_match_history_uses_the_default_limit_of_20() -> None:
    api = MockAPI([json_response([match(n) for n in range(20)]), json_response([])])
    page = api.client().profiles.list_matches(PROFILE)
    assert len(list(page)) == 20
    assert len(api.requests) == 2
    assert api.requests[1].url.params["before"] == "m19"


def test_webhook_subscriptions_follow_next_cursor() -> None:
    subscription = {"profile_id": PROFILE, "created_at": "2026-11-12T20:00:00Z"}
    api = MockAPI(
        [
            json_response({"profiles": [subscription], "next_cursor": "c2"}),
            json_response({"profiles": [subscription], "next_cursor": None}),
        ]
    )
    page = api.client().webhooks.profiles.list(WEBHOOK)
    subscriptions = list(page)
    assert len(subscriptions) == 2
    assert subscriptions[0].created_at.year == 2026
    assert [r.url.params.multi_items() for r in api.requests] == [[], [("cursor", "c2")]]


def test_each_page_carries_its_response() -> None:
    api = MockAPI(
        [
            json_response([match(1)], headers={"x-request-id": "one"}),
        ]
    )
    page = api.client().profiles.list_matches(PROFILE)
    assert page.response.request_id == "one"


async def test_async_paginator_awaits_to_the_first_page() -> None:
    api = MockAPI([items_page(1, 2, ["a", "b"]), items_page(2, 2, ["c"])])
    page = await api.async_client().items.search()
    assert item_ids(list(page.items)) == ["a", "b"]
    assert len(api.requests) == 1
    following = await page.get_next_page()
    assert following is not None
    assert item_ids(list(following.items)) == ["c"]


async def test_async_for_over_a_list_call_walks_every_item() -> None:
    api = MockAPI([json_response([match(1), match(2)]), json_response([match(3)])])
    client = api.async_client()
    seen = [m.id async for m in client.profiles.list_matches(PROFILE, limit=2)]
    assert seen == ["m1", "m2", "m3"]


async def test_async_iter_pages() -> None:
    api = MockAPI([items_page(1, 2, ["a", "b"]), items_page(2, 2, ["c"]), items_page(2, 2, ["c"])])
    page = await api.async_client().items.search()
    numbers = [p.data.pagination.page async for p in page.iter_pages()]
    assert numbers == [1, 2]
    assert len([item async for item in page]) == 3
