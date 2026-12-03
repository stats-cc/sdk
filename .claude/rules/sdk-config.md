# Config cache and typed slugs

Every SDK caches `GET /v2/config` the same way and types every slug by the config collection it indexes. The names below
are fixed: each language changes only the casing its style rule asks for, and nothing here is left to an implementer's
taste. `openapi/slugs.json` lists which fields and parameters carry which slug, and each generator reads it.

## Slug types

One type per config collection, 23 in all, named in `openapi/slugs.json` under `type`: `SeasonSlug`, `RankSlug`,
`MapSlug` and so on, with Go's `CTUSlug` the one spelling that differs.

| Language   | Form                                                                                                                                                                                        | Made from a plain string         |
| ---------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | -------------------------------- |
| TypeScript | `type RankSlug = string & { readonly [slugKind]: "rank" }`, over a `unique symbol` that is never exported, plus a function of the same name that casts                                      | `RankSlug("v7-gold-ii")`         |
| Python     | `RankSlug = NewType("RankSlug", str)`                                                                                                                                                       | `RankSlug("v7-gold-ii")`         |
| Rust       | `pub struct RankSlug(pub String)`, `#[serde(transparent)]`, deriving what the generator gives `RequestId`, with `From<&str>`, `From<String>`, `From<&RankSlug>`, `AsRef<str>` and `Display` | `RankSlug::from("v7-gold-ii")`   |
| Go         | `type RankSlug string`                                                                                                                                                                      | `statscc.RankSlug("v7-gold-ii")` |

- The generator emits the slug types from `openapi/slugs.json` and uses them for every field and parameter it lists: the
  value itself (`value`), the elements of an array (`items`), the keys of a map (`keys`), and the keys of a map's inner
  maps (`values.keys`). That includes `ConfigEntity`'s own maps, so `ranks` is a map keyed by `RankSlug`, and the
  hand-written webhook event types, for the paths listed under `webhook_fields`
- `upcoming_seasons` is keyed by `SeasonSlug`, and `next_season` is one, because a season keeps its slug when it moves
  into `seasons`. It has no slug type or lookup of its own, so `config.season(next_season)` finds nothing until the
  season starts, and `config.data.upcoming_seasons` is read directly
- Nothing converts one kind into another. Rust implements no `Borrow<str>`, so a map keyed by `RankSlug` cannot be read
  with a bare `&str`
- An SDK never checks a slug's value. An unknown slug is sent as given, and a lookup of one returns nothing
- A field or parameter with `also` takes those extra values too, which name no entry, such as `all` for every platform
  family. Each gets a constant: `ALL_PLATFORM_FAMILIES` in TypeScript and Python, `PlatformFamilySlug::all()` in Rust
  and `statscc.AllPlatformFamilies` in Go
- A request parameter takes a plain string as well as the slug type, in every language, so a quickstart can write
  `season: "y11s4"`: a union with `string` in TypeScript, `SeasonSlug | str` in Python, `impl Into<SeasonSlug>` in Rust,
  and an untyped constant in Go. Response fields and the config lookups take only the slug type, though Go, as the
  language does for any defined string type, also accepts an untyped string literal there: `config.Rank("v7-gold-ii")`

## The config and its lookups

`client.config.get()` stays as it is: it always fetches, needs no option, and never reads or fills the cache.
`SiegeConfig` wraps one `ConfigEntity`, from the cache or from `SiegeConfig.from(entity)`, and has one lookup per
collection, named in `openapi/slugs.json` under `lookup` and generated from it. A lookup takes that collection's slug
type and returns the entry or nothing.

## The cache

Off by default. A client option turns it on when the client is built: `true` or the options in TypeScript and Python,
the options alone in Rust and Go. Once on:

- The first `cached()` fetches, and later calls return the cached copy without a request
- A call that finds the copy older than `refreshInterval` (default one hour) refetches before returning. A copy exactly
  `refreshInterval` old is still served
- A `refreshInterval` of zero or less is refused when the client is built: a `RangeError` in TypeScript, a `ValueError`
  from `ConfigCacheOptions` in Python, `Error::Config` from `build()` in Rust. Go's zero value means the default, so Go
  uses an hour for zero or less
- One fetch runs at a time: every caller that asks while one is in flight waits for that fetch, and takes its result.
  Rust's errors are not `Clone`, so there a caller that waited on a failed fetch fetches again and fails with its own
  error, while a successful fetch is shared as everywhere else
- `refresh()` forces a fetch, joining one already in flight, and fails with the fetch's error
- When a refetch of a stale copy fails, `cached()` returns the old copy and passes the error to `onRefreshError`. With
  no copy yet, it fails with the error
- After any failed fetch, `cached()` serves the stale copy without fetching for one minute, read from `now`, and fetches
  again on the first call after that. A fixed constant, not an option, named `RETRY_AFTER_FAILURE_MS` in TypeScript,
  `RETRY_AFTER_FAILURE` in Python and Rust, and `configRetryAfterFailure` in Go. It holds back only `cached()`:
  `refresh()` and background refresh fetch when asked, and with no copy yet every `cached()` fetches
- `onRefreshError` hears of each failed fetch once, however many callers, background refresh included, waited on it
- The cache fetches in `locale` when set, else in English, and holds that one locale
- Staleness is read from `now`, which defaults to the system clock, so a test fixes it as webhook verification's `now`
  is fixed
- Single flight uses the language's own primitive: a shared promise in TypeScript, a `threading.Lock` on `StatsCC` and
  an `asyncio.Lock` on `AsyncStatsCC`, a `tokio::sync::Mutex` in Rust, and a mutex with a shared result in Go
- `cached()`, `refresh()` and background refresh fail with the SDK's configuration error when the cache is off

Background refresh is a second opt-in, started by its own call, never by the client option. It fetches at once when
there is no copy yet, then every `refreshInterval`, sends each failure to `onRefreshError`, and stops when told. Rust
needs a Tokio runtime to start it. A process that exits or a function that returns is never kept alive by it: TypeScript
calls `unref()` on its timer where one exists, Python's sync client uses a daemon thread, Rust aborts its task when the
handle drops, and Go stops when the context ends.

Stopping waits for nothing it does not have to, and never fails another caller waiting on the same fetch:

| Language     | What stopping does to a fetch in flight                                                                   |
| ------------ | --------------------------------------------------------------------------------------------------------- |
| TypeScript   | clears the timer, and a fetch in flight still completes and fills the cache                               |
| Python sync  | waits for a fetch in flight to finish, since a thread cannot be interrupted, unless called from inside it |
| Python async | cancels the task and a fetch in flight with it                                                            |
| Rust         | aborts the task and a fetch in flight with it; a caller waiting on the lock then fetches itself           |
| Go           | cancels the fetch when no other caller waits on it, and `stop()` returns once the goroutine has ended     |

Only Python's clients have a `close()`, for their connection pool, and closing one also stops every background refresh
it started. Elsewhere background refresh runs until it is stopped: in Rust its task holds a clone of the client, so the
client lives as long as the handle.

## Names

| Concept                  | TypeScript                                                  | Python                                                                                             | Rust                                                                      | Go                                                                   |
| ------------------------ | ----------------------------------------------------------- | -------------------------------------------------------------------------------------------------- | ------------------------------------------------------------------------- | -------------------------------------------------------------------- |
| Turn the cache on        | `configCache: true \| ConfigCacheOptions`                   | `config_cache: bool \| ConfigCacheOptions = False`                                                 | `StatsCC::builder().config_cache(ConfigCacheOptions::default())`          | `statscc.WithConfigCache(statscc.ConfigCacheOptions{})`              |
| Options type             | `ConfigCacheOptions`, an interface                          | `ConfigCacheOptions`, a frozen dataclass                                                           | `ConfigCacheOptions`, a struct with `Default` and setters                 | `ConfigCacheOptions`, a struct, zero values meaning default          |
| Refresh interval         | `refreshInterval`, ms, `3_600_000`                          | `refresh_interval`, seconds, `3600.0`                                                              | `refresh_interval`, `Duration::from_secs(3600)`                           | `RefreshInterval`, `time.Hour`                                       |
| Locale                   | `locale?: string`                                           | `locale: str \| None`                                                                              | `locale: Option<String>`                                                  | `Locale string`                                                      |
| Clock                    | `now?: () => Date`                                          | `now: Callable[[], datetime] \| None`                                                              | `now: Option<Arc<dyn Fn() -> SystemTime + Send + Sync>>`                  | `Now func() time.Time`                                               |
| Failure callback         | `onRefreshError?: (error: StatsCCError) => void`            | `on_refresh_error: Callable[[StatsCCError], None] \| None`                                         | `on_refresh_error: Option<Arc<dyn Fn(&Error) + Send + Sync>>`             | `OnRefreshError func(error)`                                         |
| Cached config            | `client.config.cached(): Promise<SiegeConfig>`              | `client.config.cached() -> SiegeConfig`, awaited on `AsyncStatsCC`                                 | `client.config().cached().await -> Result<SiegeConfig>`                   | `client.Config.Cached(ctx) (*SiegeConfig, error)`                    |
| Forced refresh           | `client.config.refresh(): Promise<SiegeConfig>`             | `client.config.refresh() -> SiegeConfig`                                                           | `client.config().refresh().await -> Result<SiegeConfig>`                  | `client.Config.Refresh(ctx) (*SiegeConfig, error)`                   |
| Start background refresh | `client.config.startBackgroundRefresh(): BackgroundRefresh` | `client.config.start_background_refresh() -> BackgroundRefresh`, `AsyncBackgroundRefresh` on async | `client.config().start_background_refresh() -> Result<BackgroundRefresh>` | `client.Config.StartBackgroundRefresh(ctx) (stop func(), err error)` |
| Stop it                  | `refresh.stop()`, and `[Symbol.dispose]`                    | `refresh.stop()` and `with`, `await refresh.stop()` and `async with`                               | `refresh.stop()`, or drop the handle                                      | `stop()`, or cancel `ctx`                                            |
| Cache off error          | `StatsCCError`                                              | `StatsCCError`                                                                                     | `Error::Config`                                                           | `*ConfigError`                                                       |
| Config wrapper           | `class SiegeConfig`                                         | `class SiegeConfig`, frozen                                                                        | `struct SiegeConfig`, `Clone` over an `Arc`                               | `type SiegeConfig struct`                                            |
| Wrap an entity           | `SiegeConfig.from(entity)`                                  | `SiegeConfig.from_entity(entity)`                                                                  | `SiegeConfig::from(entity)`                                               | `statscc.NewSiegeConfig(entity)`                                     |
| The entity               | `config.data: ConfigEntity`                                 | `config.data: ConfigEntity`                                                                        | `config.data() -> &ConfigEntity`                                          | `config.Data *ConfigEntity`                                          |
| When it was fetched      | `config.fetchedAt: Date`                                    | `config.fetched_at: datetime`, UTC                                                                 | `config.fetched_at() -> SystemTime`                                       | `config.FetchedAt time.Time`                                         |
| A lookup                 | `config.rank(slug: RankSlug): RankEntity \| undefined`      | `config.rank(slug: RankSlug) -> RankEntity \| None`                                                | `config.rank(&self, slug: &RankSlug) -> Option<&RankEntity>`              | `config.Rank(slug RankSlug) (RankEntity, bool)`                      |

The other 22 lookups follow `rank`, with the names in `openapi/slugs.json`, such as `rankTier`, `rank_tier` and
`RankTier`.

## Usage

```ts
const client = new StatsCC("scc_...", { configCache: { refreshInterval: 15 * 60_000 } });
const config = await client.config.cached();
const profile = await client.profiles.get(id);
const record = profile.ranked_season_records[config.data.constants.slugs.current_season];
const rank = record && config.rank(record.rank);
config.map(profile.platform); // type error: a PlatformSlug is not a MapSlug
```

```python
client = StatsCC("scc_...", config_cache=ConfigCacheOptions(refresh_interval=900))
config = client.config.cached()
with client.config.start_background_refresh():
    rank = config.rank(RankSlug("v7-gold-ii"))
    tier = config.rank_tier(rank.tier) if rank else None
```

```rust
let client = StatsCC::builder().config_cache(ConfigCacheOptions::default()).build()?;
let config = client.config().cached().await?;
let season = &config.data().constants.slugs.current_season;
let record = profile.ranked_season_records.get(season);
let rank = record.and_then(|record| config.rank(&record.rank));
```

```go
client := statscc.NewClient("scc_...", statscc.WithConfigCache(statscc.ConfigCacheOptions{}))
config, err := client.Config.Cached(ctx)
if err != nil {
	return err
}
rank, ok := config.Rank(record.Rank)
```

## The CLI

The CLI turns the cache on with the defaults and never starts background refresh, since one run is one process. It reads
the config at most once a run, only when a summary needs it, such as the current season or a rank's display name in
place of its slug. `--json` prints the API's response as it came and reads no config for it.

## Tests

Each SDK tests the cache's own logic against the config example the document carries, served by the test's local server
or transport: one request for many `cached()` calls, one fetch for concurrent callers, a refetch once the copy is older
than the interval by a fixed `now`, a failed refetch returning the old copy and reaching `onRefreshError`, no second
fetch until a minute after that failure, and `refresh()` failing with the error. Background refresh is tested with the
language's fake timers where it has them, such as Vitest's and `tokio::time::pause`, and otherwise with a short interval
and a bounded wait, never a bare sleep. A type test proves a slug of the wrong kind is refused, in the language's own
type test form.
