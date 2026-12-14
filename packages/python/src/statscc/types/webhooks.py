"""The bodies of the requests stats.cc sends to a webhook endpoint.

The OpenAPI document describes the API's routes, not these requests, so they are written by hand, and the samples the
tests verify pin their shape. The webhook subscription routes' models are generated, in `siege`.
"""

from __future__ import annotations

from datetime import datetime
from typing import Literal

from pydantic import BaseModel, ConfigDict

from .ids import WebhookEventId
from .slugs import (
    DatacenterSlug,
    EndGameReasonSlug,
    MapSlug,
    ModeSlug,
    PlatformSlug,
    PlaylistSlug,
    ProfileMatchOutcomeSlug,
    RankSlug,
    SeasonSlug,
)

__all__ = [
    "MatchEndedData",
    "MatchEndedEvent",
    "MatchEndedProfile",
    "ProfileUpdatedData",
    "ProfileUpdatedEvent",
    "ProfileUpdatedRank",
    "UnknownWebhookEvent",
    "WebhookEvent",
    "WebhookEventType",
]

WebhookEventType = Literal["match.ended", "profile.updated"]
"""The event types an endpoint can listen for."""


class _Model(BaseModel):
    model_config = ConfigDict(extra="allow")


class MatchEndedProfile(_Model):
    """A subscribed profile's part in an ended match."""

    profile_id: str
    team: int
    """0 or 1, an index into `scores`."""
    result: ProfileMatchOutcomeSlug
    kills: int
    deaths: int
    rank_points_change: int | None = None
    """Rank points gained or lost, present when the mode is ranked."""
    mode: ModeSlug | None = None
    """The mode the profile's game counted toward: `ranked-solo-bomb` for a Ranked Solo/Duo game in a `ranked-bomb`
    lobby."""

    playlist: PlaylistSlug | None = None
    """The playlist of the profile's `mode`."""
    rank: RankSlug | None = None
    """The profile's rank once the match counted, present when `rank_points_change` is."""
    rank_points: int | None = None
    """The profile's rank points once the match counted, present when `rank_points_change` is."""


class MatchEndedData(_Model):
    """A compact summary of the match. Fetch the rest with `matches.get(match_id)`."""

    match_id: str
    season: SeasonSlug
    mode: ModeSlug
    """The lobby's mode. A ranked lobby mixes queues, so each profile's `mode` says which one its game counted
    toward."""

    map: MapSlug
    datacenter: DatacenterSlug | None = None
    end_reason: EndGameReasonSlug | None = None
    started_at: datetime
    ended_at: datetime
    scores: list[int]
    """Each team's final score, indexed by team, so a profile's `team` picks its own."""
    profiles: list[MatchEndedProfile]
    """The subscribed profiles that played."""


class ProfileUpdatedRank(_Model):
    """A profile's current rank in one ranked playlist."""

    playlist: PlaylistSlug
    rank: RankSlug
    rank_points: int


class ProfileUpdatedData(_Model):
    """A profile's identity and current ranks after an update."""

    profile_id: str
    username: str
    platform: PlatformSlug
    level: int | None = None
    """Clearance level, left out while the game has reported none."""
    ranks: list[ProfileUpdatedRank]
    """The current rank per ranked playlist."""
    updated_at: datetime


class MatchEndedEvent(_Model):
    """A match with at least one subscribed profile in it was processed."""

    id: WebhookEventId
    """The same value as the `webhook-id` header, so a retry repeats it."""
    type: Literal["match.ended"]
    created_at: datetime
    data: MatchEndedData


class ProfileUpdatedEvent(_Model):
    """A subscribed profile's stats were updated."""

    id: WebhookEventId
    """The same value as the `webhook-id` header, so a retry repeats it."""
    type: Literal["profile.updated"]
    created_at: datetime
    data: ProfileUpdatedData


class UnknownWebhookEvent(_Model):
    """An event of a type this version does not know yet, returned as received rather than refused."""

    id: WebhookEventId
    """The same value as the `webhook-id` header, so a retry repeats it."""
    type: str
    created_at: datetime
    data: dict[str, object]


WebhookEvent = MatchEndedEvent | ProfileUpdatedEvent | UnknownWebhookEvent
"""Every event a webhook request carries. Narrow it with `isinstance`, and keep a branch for `UnknownWebhookEvent`."""
