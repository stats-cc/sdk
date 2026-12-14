// The OpenAPI document describes the API's routes, not the requests stats.cc sends to an endpoint, so the event bodies
// are the one set of types written by hand, to the shape stats.cc sends

import type {
	DatacenterSlug,
	EndGameReasonSlug,
	MapSlug,
	ModeSlug,
	PlatformSlug,
	PlaylistSlug,
	ProfileMatchOutcomeSlug,
	RankSlug,
	SeasonSlug,
} from "../generated/slugs.js";

/** The event types an endpoint can listen for */
export type WebhookEventType = WebhookEvent["type"];

/**
 * Every event a webhook request carries. Narrow it on `type`. An event of a type this version does not know yet is
 * returned as received rather than refused, so keep a `default` branch
 */
export type WebhookEvent = MatchEndedEvent | ProfileUpdatedEvent;

/**
 * A webhook event's id: `evt_` and a 26-character ULID, such as `evt_01jcq7w8zk5m3n4p6r8t0v2x4z`. Every retry of an
 * event repeats it, in the body's `id` and the `webhook-id` header alike
 */
export type WebhookEventId = string;

/** Fields every webhook event carries */
export interface WebhookEventBase<TType extends string, TData> {
	/** The same value as the `webhook-id` header, so a retry repeats it */
	id: WebhookEventId;
	type: TType;
	/** When the event happened, RFC 3339 */
	created_at: string;
	data: TData;
}

/** A match with at least one subscribed profile in it was processed */
export type MatchEndedEvent = WebhookEventBase<"match.ended", MatchEndedData>;

/** A subscribed profile's stats were updated */
export type ProfileUpdatedEvent = WebhookEventBase<"profile.updated", ProfileUpdatedData>;

/** A compact summary of the match. Fetch the rest with `matches.get(match_id)` */
export interface MatchEndedData {
	match_id: string;
	season: SeasonSlug;
	/** The lobby's mode. A ranked lobby mixes queues, so each profile's `mode` says which one its game counted toward */
	mode: ModeSlug;
	map: MapSlug;
	datacenter?: DatacenterSlug;
	end_reason?: EndGameReasonSlug;
	/** RFC 3339 */
	started_at: string;
	/** RFC 3339 */
	ended_at: string;
	/** Each team's final score, indexed by team, so a profile's `team` picks its own */
	scores: number[];
	/** The subscribed profiles that played */
	profiles: MatchEndedProfile[];
}

/** A subscribed profile's part in an ended match */
export interface MatchEndedProfile {
	profile_id: string;
	/** An index into `scores` */
	team: number;
	result: ProfileMatchOutcomeSlug;
	kills: number;
	deaths: number;
	/** Rank points gained or lost, present when the mode is ranked */
	rank_points_change?: number;
	/** The mode the profile's game counted toward: `ranked-solo-bomb` for a Ranked Solo/Duo game in a `ranked-bomb` lobby */
	mode?: ModeSlug;
	/** The playlist of the profile's `mode` */
	playlist?: PlaylistSlug;
	/** The profile's rank once the match counted, present when `rank_points_change` is */
	rank?: RankSlug;
	/** The profile's rank points once the match counted, present when `rank_points_change` is */
	rank_points?: number;
}

/** A profile's identity and current ranks after an update */
export interface ProfileUpdatedData {
	profile_id: string;
	username: string;
	platform: PlatformSlug;
	/** Clearance level, left out while the game has reported none */
	level?: number;
	/** The current rank per ranked playlist */
	ranks: ProfileUpdatedRank[];
	/** RFC 3339 */
	updated_at: string;
}

/** A profile's current rank in one ranked playlist */
export interface ProfileUpdatedRank {
	playlist: PlaylistSlug;
	rank: RankSlug;
	rank_points: number;
}
