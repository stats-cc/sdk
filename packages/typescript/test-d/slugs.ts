// Compiles the slug types and the config cache as a consumer uses them from the built package: a lookup takes only its
// own kind of slug, a request parameter also takes a plain string, and a response field carries its slug type

import {
	ALL_PLATFORM_FAMILIES,
	MapSlug,
	RankSlug,
	SiegeConfig,
	StatsCC,
	type BackgroundRefresh,
	type ConfigEntity,
	type FullProfileEntity,
	type MatchEndedEvent,
	type PlatformSlug,
	type RankEntity,
	type SeasonSlug,
	type SlugParam,
} from "@stats-cc/sdk";

const client = new StatsCC("scc_...", {
	configCache: { refreshInterval: 15 * 60_000, locale: "fr", now: () => new Date(), onRefreshError: () => {} },
});

export const withDefaults = new StatsCC("scc_...", { configCache: true });
export const turnedOff = new StatsCC("scc_...", { configCache: false });
// @ts-expect-error the refresh interval is milliseconds, a number
export const badInterval = new StatsCC("scc_...", { configCache: { refreshInterval: "1h" } });

export async function lookups(profile: FullProfileEntity, event: MatchEndedEvent): Promise<void> {
	const config: SiegeConfig = await client.config.cached();
	const refreshed: SiegeConfig = await client.config.refresh();
	const entity: ConfigEntity = config.data;
	const fetchedAt: Date = config.fetchedAt;
	const season: SeasonSlug = entity.constants.slugs.current_season;
	const record = profile.ranked_season_records[season];
	const rank: RankEntity | undefined = record && config.rank(record.rank);
	const platform: PlatformSlug = profile.platform;
	const map = config.map(event.data.map);

	// @ts-expect-error a PlatformSlug is not a MapSlug
	config.map(profile.platform);
	// @ts-expect-error a lookup takes a slug, never a plain string
	config.rank("v7-gold-ii");
	// @ts-expect-error a map keyed by RankSlug is not read with a SeasonSlug
	const wrongKey = entity.ranks[season];

	const wrapped = SiegeConfig.from(await client.config.get());
	const made: RankEntity | undefined = wrapped.rank(RankSlug("v7-gold-ii"));
	void [refreshed, fetchedAt, rank, platform, map, made, wrongKey];
}

export async function parameters(season: SeasonSlug, map: MapSlug, name: string): Promise<void> {
	await client.profiles.listMatches("id", { season: "y11s4", map: "bank" });
	await client.profiles.listMatches("id", { season, map: name });
	await client.profiles.getByUsername("pc", "Nordwind");
	await client.leaderboards.getRanked({ stat: "rp", platform: ALL_PLATFORM_FAMILIES });
	await client.leaderboards.getMode("ranked-bomb", { stat: "rp", platform: "pc" });
	const param: SlugParam<SeasonSlug> = "y11s4";

	// @ts-expect-error a MapSlug is not a season
	await client.profiles.listMatches("id", { season: map });
	// @ts-expect-error a SeasonSlug is not a platform
	await client.profiles.getByUsername(season, "Nordwind");
	void [param, MapSlug("bank")];
}

export function background(): void {
	const refresh: BackgroundRefresh = client.config.startBackgroundRefresh();
	refresh.stop();

	{
		using disposed = client.config.startBackgroundRefresh();
		void disposed;
	}
}
