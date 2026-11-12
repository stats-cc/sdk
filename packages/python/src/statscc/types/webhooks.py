"""Webhook event types.

The OpenAPI document describes the API's routes, not the requests stats.cc sends to a webhook endpoint, so these are
written by hand from the developer platform spec in stats-cc-backend, docs/planning/developer-platform/SPEC.md §10.
The webhook subscription routes' models are generated, in `siege`.
"""

from __future__ import annotations

from datetime import datetime
from typing import Any, Literal

from pydantic import BaseModel, ConfigDict

__all__ = [
    "MatchCompletedData",
    "MatchCompletedEvent",
    "MatchCompletedProfile",
    "ProfileUpdatedData",
    "ProfileUpdatedEvent",
    "ProfileUpdatedRank",
    "UnknownWebhookEvent",
    "WebhookEvent",
    "WebhookEventType",
]

WebhookEventType = Literal["match.completed", "profile.updated"]
"""The event types an endpoint can listen for."""


class _Model(BaseModel):
    model_config = ConfigDict(extra="allow")


class MatchCompletedProfile(_Model):
    """A subscribed profile's part in a completed match."""

    profile_id: str
    team: int
    """0 or 1, an index into `scores`."""
    result: str
    """Key into `profile_match_outcomes` in `GET /v2/config`."""
    kills: int
    deaths: int
    rank_points_change: int | None = None
    """Rank points gained or lost, present when the mode is ranked."""


class MatchCompletedData(_Model):
    """A compact summary of the match. Fetch the rest with `matches.get(match_id)`."""

    match_id: str
    season: str
    """Key into `seasons` in `GET /v2/config`."""
    mode: str
    """Key into `modes` in `GET /v2/config`."""
    map: str
    """Key into `maps` in `GET /v2/config`."""
    started_at: datetime
    ended_at: datetime
    scores: list[int]
    """Each team's final score, indexed by team, so a profile's `team` picks its own."""
    profiles: list[MatchCompletedProfile]
    """The subscribed profiles that played."""


class ProfileUpdatedRank(_Model):
    """A profile's current rank in one ranked playlist."""

    playlist: str
    """Key into `playlists` in `GET /v2/config`."""
    rank: str
    """Key into `ranks` in `GET /v2/config`."""
    rank_points: int


class ProfileUpdatedData(_Model):
    """A profile's identity and current ranks after an update."""

    profile_id: str
    username: str
    platform: str
    """Key into `platforms` in `GET /v2/config`."""
    level: int | None = None
    """Clearance level, left out while the game has reported none."""
    ranks: list[ProfileUpdatedRank]
    """The current rank per ranked playlist."""
    updated_at: datetime


class MatchCompletedEvent(_Model):
    """A match with at least one subscribed profile in it was processed."""

    id: str
    """Event id, `evt_` plus a UUID. The same value as the `webhook-id` header, so a retry repeats it."""
    type: Literal["match.completed"]
    created_at: datetime
    data: MatchCompletedData


class ProfileUpdatedEvent(_Model):
    """A subscribed profile's stats were updated."""

    id: str
    """Event id, `evt_` plus a UUID. The same value as the `webhook-id` header, so a retry repeats it."""
    type: Literal["profile.updated"]
    created_at: datetime
    data: ProfileUpdatedData


class UnknownWebhookEvent(_Model):
    """An event of a type this version does not know yet, returned as received rather than refused."""

    id: str
    """Event id, `evt_` plus a UUID. The same value as the `webhook-id` header, so a retry repeats it."""
    type: str
    created_at: datetime
    data: dict[str, Any]


WebhookEvent = MatchCompletedEvent | ProfileUpdatedEvent | UnknownWebhookEvent
"""Every event a webhook request carries. Narrow it with `isinstance`, and keep a branch for `UnknownWebhookEvent`."""
