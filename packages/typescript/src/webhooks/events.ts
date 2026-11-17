// The OpenAPI document describes the API's routes, not the requests stats.cc sends, so these bodies are written by hand
// from docs/planning/developer-platform/SPEC.md §10 in stats-cc-backend.

/** The event types an endpoint can listen for. */
export type WebhookEventType = WebhookEvent["type"];

/**
 * Every event a webhook request carries. Narrow it on `type`. An event of a type this version does not know yet is
 * returned as received rather than refused, so keep a `default` branch.
 */
export type WebhookEvent = MatchCompletedEvent | ProfileUpdatedEvent;

/**
 * A webhook event's id: `evt_` and a 26-character ULID, such as `evt_01jcq7w8zk5m3n4p6r8t0v2x4z`. Every retry of an
 * event repeats it, in the body's `id` and the `webhook-id` header alike.
 */
export type WebhookEventId = string;

/** Fields every webhook event carries. */
export interface WebhookEventBase<TType extends string, TData> {
	/** The same value as the `webhook-id` header, so a retry repeats it. */
	id: WebhookEventId;
	type: TType;
	/** When the event happened, RFC 3339. */
	created_at: string;
	data: TData;
}

/** A match with at least one subscribed profile in it was processed. */
export type MatchCompletedEvent = WebhookEventBase<"match.completed", MatchCompletedData>;

/** A subscribed profile's stats were updated. */
export type ProfileUpdatedEvent = WebhookEventBase<"profile.updated", ProfileUpdatedData>;

/** A compact summary of the match. Fetch the rest with `matches.get(match_id)`. */
export interface MatchCompletedData {
	match_id: string;
	/** Key into `seasons` in `GET /v2/config`. */
	season: string;
	/** Key into `modes` in `GET /v2/config`. */
	mode: string;
	/** Key into `maps` in `GET /v2/config`. */
	map: string;
	/** RFC 3339. */
	started_at: string;
	/** RFC 3339. */
	ended_at: string;
	/** Each team's final score, indexed by team, so a profile's `team` picks its own. */
	scores: number[];
	/** The subscribed profiles that played. */
	profiles: MatchCompletedProfile[];
}

/** A subscribed profile's part in a completed match. */
export interface MatchCompletedProfile {
	profile_id: string;
	/** An index into `scores`. */
	team: number;
	/** Key into `profile_match_outcomes` in `GET /v2/config`. */
	result: string;
	kills: number;
	deaths: number;
	/** Rank points gained or lost, present when the mode is ranked. */
	rank_points_change?: number;
}

/** A profile's identity and current ranks after an update. */
export interface ProfileUpdatedData {
	profile_id: string;
	username: string;
	/** Key into `platforms` in `GET /v2/config`. */
	platform: string;
	/** Clearance level, left out while the game has reported none. */
	level?: number;
	/** The current rank per ranked playlist. */
	ranks: ProfileUpdatedRank[];
	/** RFC 3339. */
	updated_at: string;
}

/** A profile's current rank in one ranked playlist. */
export interface ProfileUpdatedRank {
	/** Key into `playlists` in `GET /v2/config`. */
	playlist: string;
	/** Key into `ranks` in `GET /v2/config`. */
	rank: string;
	rank_points: number;
}
