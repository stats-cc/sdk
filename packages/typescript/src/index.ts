export { StatsCC, DEFAULT_BASE_URL, type ClientOptions } from "./client.js";
export type { BackgroundRefresh, ConfigCacheOptions } from "./config/cache.js";
export { VERSION } from "./version.js";

export { APIPromise } from "./core/api-promise.js";
export { PagePromise, type ToArrayOptions } from "./core/pagination.js";
export type { RequestOptions } from "./core/request.js";
export type { APIResponse, Quota, RateLimit, ResponseMeta } from "./core/response.js";
export {
	APIConnectionError,
	APIError,
	APITimeoutError,
	APIUserAbortError,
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
	WebhookVerificationError,
	type APIErrorInit,
	type ErrorKind,
} from "./core/errors.js";

export type { Bans } from "./resources/bans.js";
export type { Config, ConfigParams } from "./resources/config.js";
export type { Distributions } from "./resources/distributions.js";
export type { Items, ItemSearchParams } from "./resources/items.js";
export type { LeaderboardOperation, LeaderboardPagePromise, Leaderboards } from "./resources/leaderboards.js";
export type { Matches } from "./resources/matches.js";
export type { ProfileMatchesParams, Profiles } from "./resources/profiles.js";
export type { Stats } from "./resources/stats.js";
export type { BodyOf, OperationId, QueryOf, ResponseOf } from "./resources/types.js";
export type { WebhookProfileListParams, WebhookProfiles, Webhooks } from "./resources/webhooks.js";

export {
	verifyWebhook,
	verifyWebhookSignature,
	type VerifyWebhookParams,
	type WebhookHeaders,
} from "./webhooks/verify.js";
export type {
	MatchEndedData,
	MatchEndedEvent,
	MatchEndedProfile,
	ProfileUpdatedData,
	ProfileUpdatedEvent,
	ProfileUpdatedRank,
	WebhookEvent,
	WebhookEventBase,
	WebhookEventId,
	WebhookEventType,
} from "./webhooks/events.js";

export { SiegeConfig } from "./generated/siege-config.js";
export type * from "./generated/siege.js";
export * from "./generated/slugs.js";
