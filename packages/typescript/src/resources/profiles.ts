import type { APIPromise } from "../core/api-promise.js";
import { PagePromise } from "../core/pagination.js";
import type { RequestOptions } from "../core/request.js";
import type { ProfileMatchEntity } from "../generated/siege.js";
import type { PlatformSlug, SlugParam } from "../generated/slugs.js";
import { APIResource, segment } from "./resource.js";
import type { BodyOf, QueryOf, ResponseOf } from "./types.js";

/** Matches the API returns per page when `limit` is not set */
const DEFAULT_MATCHES_LIMIT = 20;

/** Query of `profiles.listMatches` */
export type ProfileMatchesParams = QueryOf<"get_profile_matches">;

/** Profiles: lookups, search, and each profile's stats and history. Needs the `profiles` scope */
export class Profiles extends APIResource {
	/** `GET /v2/profiles/{profile_id}`: the full profile */
	get(
		profileId: string,
		params?: QueryOf<"get_profile">,
		options?: RequestOptions,
	): APIPromise<ResponseOf<"get_profile">> {
		return this.request({ method: "GET", path: `/v2/profiles/${segment(profileId)}`, query: params }, options);
	}

	/**
	 * `GET /v2/profiles/{platform_slug}/{username}`: the full profile by its current username on a platform, a key into
	 * `platforms` in `GET /v2/config`: `pc`, `xbox` or `playstation`
	 */
	getByUsername(
		platform: SlugParam<PlatformSlug>,
		username: string,
		params?: QueryOf<"get_profile_by_username">,
		options?: RequestOptions,
	): APIPromise<ResponseOf<"get_profile_by_username">> {
		return this.request(
			{ method: "GET", path: `/v2/profiles/${segment(platform)}/${segment(username)}`, query: params },
			options,
		);
	}

	/** `GET /v2/profiles/vanity/{name}`: the full profile by the vanity name its owner set */
	getByVanity(
		name: string,
		params?: QueryOf<"get_profile_by_vanity">,
		options?: RequestOptions,
	): APIPromise<ResponseOf<"get_profile_by_vanity">> {
		return this.request({ method: "GET", path: `/v2/profiles/vanity/${segment(name)}`, query: params }, options);
	}

	/** `GET /v2/profiles/search`: profiles whose username or a past alias matches */
	search(params: QueryOf<"search_profiles">, options?: RequestOptions): APIPromise<ResponseOf<"search_profiles">> {
		return this.request({ method: "GET", path: "/v2/profiles/search", query: params }, options);
	}

	/** `POST /v2/profiles/batch`: full profiles for up to 10 ids. Counts once against the quota, whatever the number of ids */
	batch(body: BodyOf<"batch_profiles">, options?: RequestOptions): APIPromise<ResponseOf<"batch_profiles">> {
		return this.request({ method: "POST", path: "/v2/profiles/batch", body }, options);
	}

	/** `GET /v2/profiles/{profile_id}/summary`: totals over a time window */
	getSummary(
		profileId: string,
		params?: QueryOf<"get_profile_summary">,
		options?: RequestOptions,
	): APIPromise<ResponseOf<"get_profile_summary">> {
		return this.request(
			{ method: "GET", path: `/v2/profiles/${segment(profileId)}/summary`, query: params },
			options,
		);
	}

	/**
	 * `GET /v2/profiles/{profile_id}/matches`: match history, most recent first. Needs the `matches` scope too
	 *
	 * Awaiting gives one page. Iterating with `for await` walks back through history, passing the last match's id as
	 * `before`, until a page comes back short
	 */
	listMatches(
		profileId: string,
		params: ProfileMatchesParams = {},
		options?: RequestOptions,
	): PagePromise<ProfileMatchesParams, ResponseOf<"get_profile_matches">, ProfileMatchEntity> {
		return new PagePromise(params, {
			fetch: (query) =>
				this.request<ResponseOf<"get_profile_matches">>(
					{ method: "GET", path: `/v2/profiles/${segment(profileId)}/matches`, query },
					options,
				),
			items: (page) => page,
			next: (page, query) => {
				const last = page.at(-1);
				if (last === undefined || page.length < (query.limit ?? DEFAULT_MATCHES_LIMIT)) return null;
				return last.id === query.before ? null : { ...query, before: last.id };
			},
		});
	}

	/** `GET /v2/profiles/{profile_id}/encounters`: profiles seen as teammates or opponents. Needs `matches` too */
	listEncounters(
		profileId: string,
		params?: QueryOf<"get_profile_encounters">,
		options?: RequestOptions,
	): APIPromise<ResponseOf<"get_profile_encounters">> {
		return this.request(
			{ method: "GET", path: `/v2/profiles/${segment(profileId)}/encounters`, query: params },
			options,
		);
	}

	/** `GET /v2/profiles/{profile_id}/maps`: the record on each map */
	listMaps(
		profileId: string,
		params?: QueryOf<"get_profile_maps">,
		options?: RequestOptions,
	): APIPromise<ResponseOf<"get_profile_maps">> {
		return this.request({ method: "GET", path: `/v2/profiles/${segment(profileId)}/maps`, query: params }, options);
	}

	/** `GET /v2/profiles/{profile_id}/operators`: the record on each operator */
	listOperators(
		profileId: string,
		params?: QueryOf<"get_profile_operators">,
		options?: RequestOptions,
	): APIPromise<ResponseOf<"get_profile_operators">> {
		return this.request(
			{ method: "GET", path: `/v2/profiles/${segment(profileId)}/operators`, query: params },
			options,
		);
	}

	/** `GET /v2/profiles/{profile_id}/datacenters`: matches played per datacenter in a season */
	listDatacenters(
		profileId: string,
		params?: QueryOf<"get_profile_datacenters">,
		options?: RequestOptions,
	): APIPromise<ResponseOf<"get_profile_datacenters">> {
		return this.request(
			{ method: "GET", path: `/v2/profiles/${segment(profileId)}/datacenters`, query: params },
			options,
		);
	}

	/**
	 * `GET /v2/profiles/{profile_id}/sessions`: a season's ranked play grouped into sessions, Ranked Flex unless
	 * `playlist` is `ranked-solo`
	 */
	listSessions(
		profileId: string,
		params?: QueryOf<"get_profile_sessions">,
		options?: RequestOptions,
	): APIPromise<ResponseOf<"get_profile_sessions">> {
		return this.request(
			{ method: "GET", path: `/v2/profiles/${segment(profileId)}/sessions`, query: params },
			options,
		);
	}

	/**
	 * `GET /v2/profiles/{profile_id}/wrapped`: the profile's stats.cc Wrapped, its Siege year in review. An unlisted,
	 * private or removed profile's throws `NotFoundError`
	 */
	getWrapped(profileId: string, options?: RequestOptions): APIPromise<ResponseOf<"get_profile_wrapped">> {
		return this.request({ method: "GET", path: `/v2/profiles/${segment(profileId)}/wrapped` }, options);
	}

	/**
	 * `GET /v2/profiles/{profile_id}/wrapped/platforms`: the Wrapped of each platform played under the profile's Ubisoft
	 * account, most matches first. An unlisted, private or removed profile's throws `NotFoundError`
	 */
	listWrappedPlatforms(
		profileId: string,
		options?: RequestOptions,
	): APIPromise<ResponseOf<"get_profile_wrapped_platforms">> {
		return this.request({ method: "GET", path: `/v2/profiles/${segment(profileId)}/wrapped/platforms` }, options);
	}

	/**
	 * `POST /v2/profiles/{profile_id}/update`: queues a fresh fetch from Ubisoft and a recompute. Resolves once queued,
	 * not once done. Needs the `profiles:update` scope, and throws `ConflictError` inside the profile's cooldown
	 */
	requestUpdate(profileId: string, options?: RequestOptions): APIPromise<void> {
		return this.request({ method: "POST", path: `/v2/profiles/${segment(profileId)}/update` }, options);
	}
}
