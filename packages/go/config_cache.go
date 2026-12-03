package statscc

import (
	"context"
	"sync"
	"time"
)

// defaultConfigRefreshInterval is how old the cached config grows before it is fetched again, unless set otherwise.
const defaultConfigRefreshInterval = time.Hour

// configRetryAfterFailure is how long [ConfigService.Cached] keeps returning a stale copy after a failed fetch before it
// tries again.
const configRetryAfterFailure = time.Minute

// ConfigCacheOptions configures the config cache that [WithConfigCache] turns on. The zero value of each field is its
// default.
type ConfigCacheOptions struct {
	// RefreshInterval is how old the cached config may grow before [ConfigService.Cached] fetches it again, and how
	// often background refresh fetches it. An hour when zero or less.
	RefreshInterval time.Duration
	// Locale is the language the cache fetches the config in, as [ConfigParams.Locale]. English when empty.
	Locale string
	// Now is the clock the cache's age is read from. [time.Now] when nil.
	Now func() time.Time
	// OnRefreshError receives each failed fetch that [ConfigService.Cached] covers by returning its old copy, and each
	// failure of background refresh. Nil drops them. It is called from the goroutine that saw the failure, once per
	// failed fetch. After a failure, Cached returns the old copy for a minute before it fetches again.
	OnRefreshError func(error)
}

// configCache holds one copy of the config, fetched one request at a time.
type configCache struct {
	service *ConfigService
	options ConfigCacheOptions

	mu       sync.Mutex
	current  *SiegeConfig
	inflight *configFetch
	// failedAt is when the latest fetch failed, zero once one succeeds.
	failedAt time.Time
}

// configFetch is one request for the config, shared by every caller waiting on it. Its config and err are set before
// done is closed.
type configFetch struct {
	done     chan struct{}
	cancel   context.CancelFunc
	waiters  int
	config   *SiegeConfig
	err      error
	reported sync.Once
}

// newConfigCache returns the cache options describe, with their defaults filled in, or nil while options is nil.
func newConfigCache(service *ConfigService, options *ConfigCacheOptions) *configCache {
	if options == nil {
		return nil
	}

	filled := *options
	if filled.RefreshInterval <= 0 {
		filled.RefreshInterval = defaultConfigRefreshInterval
	}

	if filled.Now == nil {
		filled.Now = time.Now
	}

	return &configCache{service: service, options: filled}
}

// cached returns the copy while it is fresh, and otherwise waits for a fetch, falling back to a stale copy when the
// fetch fails.
func (c *configCache) cached(ctx context.Context) (*SiegeConfig, error) {
	previous, fetch := c.freshOrJoin(ctx)
	if fetch == nil {
		return previous, nil
	}

	config, err := c.wait(ctx, fetch)
	if err != nil && previous != nil && ctx.Err() == nil {
		fetch.report(c.options.OnRefreshError)

		return previous, nil
	}

	return config, err
}

// refresh waits for a fetch whatever the copy's age.
func (c *configCache) refresh(ctx context.Context) (*SiegeConfig, error) {
	return c.wait(ctx, c.join(ctx))
}

// freshOrJoin returns the copy while it is fresh, or stale within a minute of a failed fetch. Otherwise it joins a fetch and returns it beside the stale copy, if
// there is one.
func (c *configCache) freshOrJoin(ctx context.Context) (*SiegeConfig, *configFetch) {
	c.mu.Lock()
	defer c.mu.Unlock()

	now := c.options.Now()
	if c.current != nil && now.Sub(c.current.FetchedAt) <= c.options.RefreshInterval {
		return c.current, nil
	}

	if c.current != nil && !c.failedAt.IsZero() && now.Sub(c.failedAt) < configRetryAfterFailure {
		return c.current, nil
	}

	return c.current, c.joinLocked(ctx)
}

// join returns the fetch in flight, or a new one, with the caller counted as waiting on it.
func (c *configCache) join(ctx context.Context) *configFetch {
	c.mu.Lock()
	defer c.mu.Unlock()

	return c.joinLocked(ctx)
}

// joinLocked is join with c.mu already held. The fetch runs on a context of its own, canceled once every caller
// waiting on it has given up, so one caller's cancellation never fails another's wait.
func (c *configCache) joinLocked(ctx context.Context) *configFetch {
	if c.inflight == nil {
		fetchCtx, cancel := context.WithCancel(context.WithoutCancel(ctx))
		c.inflight = &configFetch{done: make(chan struct{}), cancel: cancel}

		go c.run(fetchCtx, c.inflight)
	}

	c.inflight.waiters++

	return c.inflight
}

// run sends the fetch's request and records its outcome.
func (c *configCache) run(ctx context.Context, fetch *configFetch) {
	defer fetch.cancel()

	entity, err := c.service.Get(ctx, &ConfigParams{Locale: c.options.Locale})
	c.finish(fetch, entity, err, ctx.Err() != nil)
	close(fetch.done)
}

// finish records a fetch's outcome, keeping its config as the cached copy when it succeeded, and lets the next caller
// start a new fetch. A fetch every caller gave up on does not count as a failure.
func (c *configCache) finish(fetch *configFetch, entity *ConfigEntity, err error, canceled bool) {
	c.mu.Lock()
	defer c.mu.Unlock()

	fetch.err = err
	switch {
	case err == nil:
		fetch.config = &SiegeConfig{Data: entity, FetchedAt: c.options.Now()}
		c.current = fetch.config
		c.failedAt = time.Time{}

	case !canceled:
		c.failedAt = c.options.Now()
	}

	if c.inflight == fetch {
		c.inflight = nil
	}
}

// wait returns the fetch's outcome, or the context's error when it ends first.
func (c *configCache) wait(ctx context.Context, fetch *configFetch) (*SiegeConfig, error) {
	select {
	case <-fetch.done:
		return fetch.config, fetch.err
	case <-ctx.Done():
		c.leave(fetch)

		return nil, ctx.Err()
	}
}

// leave stops counting a caller as waiting on fetch. The last caller to leave cancels it, and the next caller starts
// another.
func (c *configCache) leave(fetch *configFetch) {
	c.mu.Lock()
	defer c.mu.Unlock()

	fetch.waiters--
	if fetch.waiters > 0 {
		return
	}

	fetch.cancel()

	if c.inflight == fetch {
		c.inflight = nil
	}
}

// startBackground starts background refresh and returns the function that stops it.
func (c *configCache) startBackground(ctx context.Context) func() {
	ctx, cancel := context.WithCancel(ctx)
	done := make(chan struct{})

	go func() {
		defer close(done)

		c.refreshEvery(ctx)
	}()

	return func() {
		cancel()
		<-done
	}
}

// refreshEvery fetches at once when there is no copy yet, then every refresh interval, until ctx ends.
func (c *configCache) refreshEvery(ctx context.Context) {
	if !c.hasCopy() {
		c.refreshInBackground(ctx)
	}

	ticker := time.NewTicker(c.options.RefreshInterval)
	defer ticker.Stop()

	for {
		select {
		case <-ctx.Done():
			return
		case <-ticker.C:
			c.refreshInBackground(ctx)
		}
	}
}

func (c *configCache) hasCopy() bool {
	c.mu.Lock()
	defer c.mu.Unlock()

	return c.current != nil
}

// refreshInBackground waits for a fetch and reports its failure, unless background refresh was stopped meanwhile.
func (c *configCache) refreshInBackground(ctx context.Context) {
	fetch := c.join(ctx)
	if _, err := c.wait(ctx, fetch); err != nil && ctx.Err() == nil {
		fetch.report(c.options.OnRefreshError)
	}
}

// report passes the fetch's error to handler, at most once however many callers saw it fail.
func (f *configFetch) report(handler func(error)) {
	if handler == nil {
		return
	}

	f.reported.Do(func() { handler(f.err) })
}

// errConfigCacheOff is what the cache's methods return on a client built without [WithConfigCache].
func errConfigCacheOff() error {
	return &ConfigError{Message: "the config cache is off, turn it on with WithConfigCache"}
}
