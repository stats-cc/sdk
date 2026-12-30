"""The resources a client groups its methods into, one module per tag of the OpenAPI document."""

from .bans import AsyncBans, AsyncBansWithResponse, Bans, BansWithResponse
from .config import AsyncConfig, AsyncConfigWithResponse, Config, ConfigWithResponse
from .distributions import AsyncDistributions, AsyncDistributionsWithResponse, Distributions, DistributionsWithResponse
from .items import AsyncItems, AsyncItemsWithResponse, Items, ItemsPage, ItemsWithResponse
from .leaderboards import (
    AsyncLeaderboards,
    AsyncLeaderboardsWithResponse,
    LeaderboardPage,
    Leaderboards,
    LeaderboardsWithResponse,
)
from .matches import AsyncMatches, AsyncMatchesWithResponse, Matches, MatchesWithResponse
from .profiles import AsyncProfiles, AsyncProfilesWithResponse, MatchHistoryPage, Profiles, ProfilesWithResponse
from .stats import AsyncStats, AsyncStatsWithResponse, Stats, StatsWithResponse
from .webhooks import (
    AsyncWebhookProfiles,
    AsyncWebhookProfilesWithResponse,
    AsyncWebhooks,
    AsyncWebhooksWithResponse,
    WebhookProfileListPage,
    WebhookProfiles,
    WebhookProfilesWithResponse,
    Webhooks,
    WebhooksWithResponse,
)

__all__ = [
    "AsyncBans",
    "AsyncBansWithResponse",
    "AsyncConfig",
    "AsyncConfigWithResponse",
    "AsyncDistributions",
    "AsyncDistributionsWithResponse",
    "AsyncItems",
    "AsyncItemsWithResponse",
    "AsyncLeaderboards",
    "AsyncLeaderboardsWithResponse",
    "AsyncMatches",
    "AsyncMatchesWithResponse",
    "AsyncProfiles",
    "AsyncProfilesWithResponse",
    "AsyncStats",
    "AsyncStatsWithResponse",
    "AsyncWebhookProfiles",
    "AsyncWebhookProfilesWithResponse",
    "AsyncWebhooks",
    "AsyncWebhooksWithResponse",
    "Bans",
    "BansWithResponse",
    "Config",
    "ConfigWithResponse",
    "Distributions",
    "DistributionsWithResponse",
    "Items",
    "ItemsPage",
    "ItemsWithResponse",
    "LeaderboardPage",
    "Leaderboards",
    "LeaderboardsWithResponse",
    "MatchHistoryPage",
    "Matches",
    "MatchesWithResponse",
    "Profiles",
    "ProfilesWithResponse",
    "Stats",
    "StatsWithResponse",
    "WebhookProfileListPage",
    "WebhookProfiles",
    "WebhookProfilesWithResponse",
    "Webhooks",
    "WebhooksWithResponse",
]
