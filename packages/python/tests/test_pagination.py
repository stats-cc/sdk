"""Walking pages by page number, by the last match's id and by cursor, sync and async."""

from __future__ import annotations

from collections.abc import Iterable
from typing import Any

import httpx

from .document import example_body
from .helpers import FakeAPI, json_response

PROFILE = "f67508fb-fd32-414e-8c8c-e1dff7b2eb92"
WEBHOOK = "wh_01jcq7w8zk5m3n4p6r8t0v2x4z"


def items_page(page: int, total_pages: int, ids: list[str]) -> httpx.Response:
    """The document's items page, holding `ids` as page `page` of `total_pages`."""
    body = example_body("search_items")
    body["items"] = [{**body["items"][0], "id": item_id} for item_id in ids]
    body["pagination"] = {**body["pagination"], "page": page, "total_pages": total_pages}
    return json_response(body)


def matches_page(*numbers: int) -> httpx.Response:
    """The document's match history entry, once per number, with ids `m<number>`."""
    entry = example_body("get_profile_matches")[0]
    return json_response([{**entry, "id": f"m{number}"} for number in numbers])


def subscriptions_page(next_cursor: str | None) -> httpx.Response:
    body = example_body("list_webhook_profiles")
    return json_response({**body, "next_cursor": next_cursor})


def item_ids(items: Iterable[Any]) -> list[str]:
    return [item.id for item in items]


def test_iterating_a_page_numbered_list_walks_every_page() -> None:
    api = FakeAPI([items_page(1, 2, ["a", "b"]), items_page(2, 2, ["c"])])
    page = api.client().items.search(name="ice", per_page=2)
    assert item_ids(list(page.items)) == ["a", "b"]
    assert page.has_next_page()
    assert item_ids(list(page)) == ["a", "b", "c"]
    assert [r.url.params.get("page") for r in api.requests] == [None, "2"]
    assert all(r.url.params["name"] == "ice" for r in api.requests)


def test_iter_pages_and_get_next_page() -> None:
    api = FakeAPI([items_page(1, 2, ["a", "b"]), items_page(2, 2, ["c"])])
    first = api.client().items.search()
    second = first.get_next_page()
    assert second is not None
    assert second.data.pagination.page == 2
    assert not second.has_next_page()
    assert second.get_next_page() is None
    assert len(api.requests) == 2


def test_an_empty_list_has_no_next_page() -> None:
    api = FakeAPI([items_page(1, 0, [])])
    page = api.client().items.search()
    assert list(page) == []
    assert len(api.requests) == 1


def test_match_history_pages_by_the_last_match_id_until_a_short_page() -> None:
    api = FakeAPI(
        [
            matches_page(1, 2),
            matches_page(3, 4),
            matches_page(5),
        ]
    )

    page = api.client().profiles.list_matches(PROFILE, limit=2, season="system-override")
    assert item_ids(list(page)) == ["m1", "m2", "m3", "m4", "m5"]
    assert [r.url.params.get("before") for r in api.requests] == [None, "m2", "m4"]
    assert all(r.url.params["season"] == "system-override" for r in api.requests)


def test_match_history_uses_the_default_limit_of_20() -> None:
    api = FakeAPI([matches_page(*range(20)), json_response([])])
    page = api.client().profiles.list_matches(PROFILE)
    assert len(list(page)) == 20
    assert len(api.requests) == 2
    assert api.requests[1].url.params["before"] == "m19"


def test_webhook_subscriptions_follow_next_cursor() -> None:
    api = FakeAPI([subscriptions_page("c2"), subscriptions_page(None)])
    page = api.client().webhooks.profiles.list(WEBHOOK)
    subscriptions = list(page)
    assert len(subscriptions) == 2 * len(page.items)
    assert subscriptions[0].profile_id == page.items[0].profile_id
    assert [r.url.params.multi_items() for r in api.requests] == [[], [("cursor", "c2")]]


def test_each_page_carries_its_response() -> None:
    entry = example_body("get_profile_matches")
    api = FakeAPI([json_response(entry, {"x-request-id": "one"})])
    page = api.client().profiles.list_matches(PROFILE)
    assert page.response.request_id == "one"


async def test_async_paginator_awaits_to_the_first_page() -> None:
    api = FakeAPI([items_page(1, 2, ["a", "b"]), items_page(2, 2, ["c"])])
    page = await api.async_client().items.search()
    assert item_ids(list(page.items)) == ["a", "b"]
    assert len(api.requests) == 1
    following = await page.get_next_page()
    assert following is not None
    assert item_ids(list(following.items)) == ["c"]


async def test_async_for_over_a_list_call_walks_every_item() -> None:
    api = FakeAPI([matches_page(1, 2), matches_page(3)])
    client = api.async_client()
    seen = [m.id async for m in client.profiles.list_matches(PROFILE, limit=2)]
    assert seen == ["m1", "m2", "m3"]


async def test_async_iter_pages() -> None:
    api = FakeAPI([items_page(1, 2, ["a", "b"]), items_page(2, 2, ["c"]), items_page(2, 2, ["c"])])
    page = await api.async_client().items.search()
    numbers = [p.data.pagination.page async for p in page.iter_pages()]
    assert numbers == [1, 2]
    assert len([item async for item in page]) == 3
