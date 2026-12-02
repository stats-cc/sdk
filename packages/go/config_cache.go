package statscc

import (
	"context"
	"sync"
	"time"
)

// defaultConfigRefreshInterval is how old the cached config grows before it is fetched again, unless set otherwise.
const defaultConfigRefreshInterval = time.Hour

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
	// failed fetch.
	OnRefreshError func(error)
}

// configCache holds one copy of the config, fetched one request at a time.
type configCache struct {
	service *ConfigService
	options ConfigCacheOptions

	mu       sync.Mutex
	current  *SiegeConfig
	inflight *configFetch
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

func newConfigCache(service *ConfigService, options ConfigCacheOptions) *configCache {
	if options.RefreshInterval <= 0 {
		options.RefreshInterval = defaultConfigRefreshInterval
	}

	if options.Now == nil {
		options.Now = time.Now
	}

	return &configCache{service: service, options: options}
}

// cached returns the copy while it is fresh, and otherwise waits for a fetch, falling back to a stale copy when the
// fetch fails.
func (c *configCache) cached(ctx context.Context) (*SiegeConfig, error) {
	c.mu.Lock()
	previous := c.current

	if previous != nil && c.options.Now().Sub(previous.FetchedAt) <= c.options.RefreshInterval {
		c.mu.Unlock()

		return previous, nil
	}

	fetch := c.join(ctx)
	c.mu.Unlock()

	config, err := c.wait(ctx, fetch)
	if err != nil && previous != nil && ctx.Err() == nil {
		fetch.report(c.options.OnRefreshError)

		return previous, nil
	}

	return config, err
}

// refresh waits for a fetch whatever the copy's age.
func (c *configCache) refresh(ctx context.Context) (*SiegeConfig, error) {
	c.mu.Lock()
	fetch := c.join(ctx)
	c.mu.Unlock()

	return c.wait(ctx, fetch)
}

// join returns the fetch in flight, starting one when there is none, and counts the caller as waiting on it. The fetch
// runs on a context of its own, canceled once every caller waiting on it has given up, so one caller's cancellation
// never fails another's wait. c.mu must be held.
func (c *configCache) join(ctx context.Context) *configFetch {
	if c.inflight == nil {
		fetchCtx, cancel := context.WithCancel(context.WithoutCancel(ctx))
		c.inflight = &configFetch{done: make(chan struct{}), cancel: cancel}

		go c.run(fetchCtx, c.inflight)
	}

	c.inflight.waiters++

	return c.inflight
}

// run sends the fetch's request and keeps its config as the cached copy.
func (c *configCache) run(ctx context.Context, fetch *configFetch) {
	defer fetch.cancel()

	entity, err := c.service.Get(ctx, &ConfigParams{Locale: c.options.Locale})

	c.mu.Lock()

	if err == nil {
		fetch.config = &SiegeConfig{Data: entity, FetchedAt: c.options.Now()}
		c.current = fetch.config
	}

	fetch.err = err

	if c.inflight == fetch {
		c.inflight = nil
	}

	c.mu.Unlock()
	close(fetch.done)
}

// wait returns the fetch's outcome, or the context's error when it ends first. The last caller to give up cancels the
// fetch, and the next caller starts another.
func (c *configCache) wait(ctx context.Context, fetch *configFetch) (*SiegeConfig, error) {
	select {
	case <-fetch.done:
		return fetch.config, fetch.err
	case <-ctx.Done():
		c.mu.Lock()
		fetch.waiters--

		if fetch.waiters == 0 {
			fetch.cancel()

			if c.inflight == fetch {
				c.inflight = nil
			}
		}

		c.mu.Unlock()

		return nil, ctx.Err()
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
	c.mu.Lock()
	empty := c.current == nil
	c.mu.Unlock()

	if empty {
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

// refreshInBackground waits for a fetch and reports its failure, unless background refresh was stopped meanwhile.
func (c *configCache) refreshInBackground(ctx context.Context) {
	c.mu.Lock()
	fetch := c.join(ctx)
	c.mu.Unlock()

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
