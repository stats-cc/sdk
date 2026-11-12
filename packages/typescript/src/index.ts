export { StatsCC, DEFAULT_BASE_URL, type ClientOptions } from "./client.js";
export { VERSION } from "./version.js";

export { APIPromise } from "./core/api-promise.js";
export { PagePromise, type ToArrayOptions } from "./core/pagination.js";
export type { RequestOptions } from "./core/request.js";
export type { APIResponse, QuotaState, RateLimitState, ResponseMeta } from "./core/response.js";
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
	type ErrorKind,
} from "./core/errors.js";

export type { Bans } from "./resources/bans.js";
export type { Config, ConfigParams } from "./resources/config.js";
export type { Distributions } from "./resources/distributions.js";
export type { Items, ItemSearchParams } from "./resources/items.js";
export type { LeaderboardOperation, LeaderboardPagePromise, Leaderboards } from "./resources/leaderboards.js";
export type { Matches } from "./resources/matches.js";
export type { ProfileMatchesParams, Profiles } from "./resources/profiles.js";
export type { BodyOf, OperationId, QueryOf, ResponseOf } from "./resources/types.js";
export type {
	WebhookEndpoint,
	WebhookProfiles,
	WebhookProfilesAdded,
	WebhookProfilesBody,
	WebhookProfilesRemoved,
	Webhooks,
	WebhookSubscription,
	WebhookSubscriptionListParams,
	WebhookSubscriptionPage,
	WebhookVerifyParams,
} from "./resources/webhooks.js";

export { verifyWebhook, type VerifyWebhookParams, type WebhookHeaders } from "./webhooks/verify.js";
export type {
	MatchCompletedData,
	MatchCompletedEvent,
	MatchCompletedProfile,
	ProfileUpdatedData,
	ProfileUpdatedEvent,
	ProfileUpdatedRank,
	WebhookEvent,
	WebhookEventBase,
	WebhookEventType,
} from "./webhooks/events.js";

export type * from "./generated/siege.js";
