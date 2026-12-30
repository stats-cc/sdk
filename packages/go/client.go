package statscc

import (
	"strings"
	"sync"
)

// Version is the SDK's version, sent in the user agent.
const Version = "0.1.2"

// DefaultBaseURL is the production Siege API.
const DefaultBaseURL = "https://api.stats.cc/siege"

// Client is the stats.cc Siege API client. Create one with [NewClient] and share it: it holds no per-call state
// beyond [Client.LastResponse], and is safe for concurrent use.
type Client struct {
	// Config holds the game concepts every other response refers to by slug.
	Config *ConfigService
	// Profiles looks profiles up and reads their stats and history.
	Profiles *ProfilesService
	// Matches reads matches.
	Matches *MatchesService
	// Leaderboards reads leaderboards.
	Leaderboards *LeaderboardsService
	// Distributions reads rank distributions and the Community Wrapped.
	Distributions *DistributionsService
	// Bans reads the bans timeline.
	Bans *BansService
	// Items searches marketplace items.
	Items *ItemsService
	// Stats reads site-wide stats.
	Stats *StatsService
	// Webhooks lists webhook endpoints, manages their profile subscriptions and verifies their requests.
	Webhooks *WebhooksService

	settings settings

	mu           sync.Mutex
	lastResponse *ResponseMeta
}

// NewClient returns a client sending apiKey, a secret key or a publishable one. An empty apiKey reads
// STATSCC_API_KEY. Every route needs a key. Only webhook verification works without one, and [WithoutAPIKey] sends
// none whatever the environment says.
//
// The options set the client's defaults, and every call takes the same options to override them for that call.
// Options are checked when a request is made, so a misconfigured client returns a [*ConfigError] from each call.
func NewClient(apiKey string, opts ...Option) *Client {
	s := defaultSettings(apiKey).with(opts)

	// WithResponse applies to one call: a meta shared by every call would be written by all of them at once
	s.responseInto = nil

	c := &Client{settings: s}
	c.Config = &ConfigService{client: c}
	c.Config.cache = newConfigCache(c.Config, s.configCache)
	c.Profiles = &ProfilesService{client: c}
	c.Matches = &MatchesService{client: c}
	c.Leaderboards = &LeaderboardsService{client: c}
	c.Distributions = &DistributionsService{client: c}
	c.Bans = &BansService{client: c}
	c.Items = &ItemsService{client: c}
	c.Stats = &StatsService{client: c}
	c.Webhooks = &WebhooksService{client: c, Profiles: &WebhookProfilesService{client: c}}

	return c
}

// LastResponse returns the status, request id, rate-limit and quota state of the latest response the client
// received, retries included, or nil before the first. With calls in flight at once, prefer [WithResponse] on the
// call itself: this is whichever response arrived last.
func (c *Client) LastResponse() *ResponseMeta {
	c.mu.Lock()
	defer c.mu.Unlock()

	if c.lastResponse == nil {
		return nil
	}

	meta := *c.lastResponse
	return &meta
}

// BaseURL returns the base URL requests go to.
func (c *Client) BaseURL() string {
	return strings.TrimRight(c.settings.baseURL, "/")
}

// recordResponse keeps meta as the latest response, for [Client.LastResponse].
func (c *Client) recordResponse(meta *ResponseMeta) {
	c.mu.Lock()
	defer c.mu.Unlock()

	c.lastResponse = meta
}
