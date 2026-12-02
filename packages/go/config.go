package statscc

import (
	"context"
	"net/http"
	"time"
)

// ConfigService reads the game concepts every other response refers to by slug: seasons, ranks, operators, maps,
// modes and platforms. It takes a key with any scopes and never counts against the quota.
//
// [ConfigService.Get] always fetches. With the cache that [WithConfigCache] turns on, [ConfigService.Cached] keeps
// one copy and fetches only when it is missing or stale.
type ConfigService struct {
	client *Client
	// cache is nil while the config cache is off.
	cache *configCache
}

// ConfigParams are the options of the config routes.
type ConfigParams struct {
	// Locale is the language of the display strings, a Ubisoft locale code such as fr, sent as x-locale. English when
	// empty or unsupported.
	Locale string
}

// SiegeConfig is a fetched config with a lookup per collection, such as [SiegeConfig.Rank], each taking that
// collection's slug type. Treat it as read-only: it is shared by every caller of [ConfigService.Cached], and safe for
// concurrent reads.
type SiegeConfig struct {
	// Data is the config as the API sent it.
	Data *ConfigEntity
	// FetchedAt is when the config was fetched, or wrapped by [NewSiegeConfig].
	FetchedAt time.Time
}

// emptyConfig stands in for a nil config, so a lookup on one finds nothing rather than panicking.
var emptyConfig ConfigEntity

// Get calls GET /v2/config: every slug other responses use, with display strings. It is never rate limited or
// counted, and never reads or fills the cache. params may be nil.
func (s *ConfigService) Get(ctx context.Context, params *ConfigParams, opts ...Option) (*ConfigEntity, error) {
	return call[*ConfigEntity](ctx, s.client, params.apply(get("v2", "config")), opts)
}

// Objects calls GET /v2/config/objects: every weapon and gadget, keyed by game id. It is rate limited, and a key it
// may not take, such as a revoked application's, returns an error matching [ErrPermissionDenied]. params may be nil.
func (s *ConfigService) Objects(
	ctx context.Context,
	params *ConfigParams,
	opts ...Option,
) (*ConfigObjectsEntity, error) {
	return call[*ConfigObjectsEntity](ctx, s.client, params.apply(get("v2", "config", "objects")), opts)
}

// Cached returns the cached config. The first call fetches it, and later calls return the same copy without a
// request until it is older than [ConfigCacheOptions.RefreshInterval], when the next call fetches it again. Callers
// that ask while a fetch is in flight wait for that one fetch. When a refetch fails, Cached returns the old copy and
// passes the error to [ConfigCacheOptions.OnRefreshError], and with no copy yet it returns the error.
//
// It returns a [*ConfigError] when the client was built without [WithConfigCache].
func (s *ConfigService) Cached(ctx context.Context) (*SiegeConfig, error) {
	if s.cache == nil {
		return nil, errConfigCacheOff()
	}

	return s.cache.cached(ctx)
}

// Refresh fetches the config into the cache now, whatever the age of the cached copy, joining a fetch already in
// flight. It returns the fetch's error, leaving the old copy cached. It returns a [*ConfigError] when the client was
// built without [WithConfigCache].
func (s *ConfigService) Refresh(ctx context.Context) (*SiegeConfig, error) {
	if s.cache == nil {
		return nil, errConfigCacheOff()
	}

	return s.cache.refresh(ctx)
}

// StartBackgroundRefresh keeps the cache current from a goroutine of its own: it fetches at once when the cache holds
// no copy yet, then every [ConfigCacheOptions.RefreshInterval], and passes each failure to
// [ConfigCacheOptions.OnRefreshError]. It runs until ctx ends or stop is called, and stop returns once the goroutine
// has. stop is safe to call more than once.
//
//	stop, err := client.Config.StartBackgroundRefresh(ctx)
//	if err != nil {
//		return err
//	}
//	defer stop()
//
// It returns a [*ConfigError], and a stop that does nothing, when the client was built without [WithConfigCache].
func (s *ConfigService) StartBackgroundRefresh(ctx context.Context) (stop func(), err error) {
	if s.cache == nil {
		return func() {}, errConfigCacheOff()
	}

	return s.cache.startBackground(ctx), nil
}

// apply sends the locale as x-locale, which the document lists as a header parameter.
func (p *ConfigParams) apply(req request) request {
	if p != nil && p.Locale != "" {
		req.header = http.Header{"X-Locale": {p.Locale}}
	}

	return req
}

// NewSiegeConfig wraps a config fetched another way, such as by [ConfigService.Get], for its lookups. Its FetchedAt
// is now.
func NewSiegeConfig(entity *ConfigEntity) *SiegeConfig {
	return &SiegeConfig{Data: entity, FetchedAt: time.Now()}
}

// entity is the config the lookups read, empty for a nil SiegeConfig or Data.
func (c *SiegeConfig) entity() *ConfigEntity {
	if c == nil || c.Data == nil {
		return &emptyConfig
	}

	return c.Data
}
