package statscc

import (
	"cmp"
	"net/http"
	"os"
	"strings"
	"time"
)

const (
	defaultTimeout       = 30 * time.Second
	defaultMaxRetries    = 2
	defaultMaxRetryDelay = 60 * time.Second
	defaultUserAgent     = "stats-cc-sdk-go/" + Version
)

// Option configures a [Client] when passed to [NewClient], or a single call when passed to a method, where it
// overrides the client's setting for that call only.
type Option func(*settings)

// settings are what the options set, for the client and then for each call.
type settings struct {
	apiKey        string
	noAPIKey      bool
	baseURL       string
	timeout       time.Duration
	maxRetries    int
	maxRetryDelay time.Duration
	header        http.Header
	userAgent     string
	httpClient    *http.Client
	responseInto  *ResponseMeta
	configCache   *ConfigCacheOptions
}

// WithAPIKey sets the API key, secret or publishable, in place of the one given to [NewClient].
func WithAPIKey(apiKey string) Option {
	return func(s *settings) {
		s.apiKey = apiKey
		s.noAPIKey = false
	}
}

// WithoutAPIKey sends no API key, even when STATSCC_API_KEY is set, as for a client used only to verify webhooks.
func WithoutAPIKey() Option {
	return func(s *settings) { s.noAPIKey = true }
}

// WithBaseURL sets the API's base URL. Defaults to STATSCC_BASE_URL, then [DefaultBaseURL].
func WithBaseURL(baseURL string) Option {
	return func(s *settings) { s.baseURL = baseURL }
}

// WithTimeout sets how long each attempt may take, reading the body included, before it is abandoned and retried.
// Defaults to 30 seconds, and zero or less sets no limit. A deadline on the call's context bounds the whole call,
// retries included.
func WithTimeout(timeout time.Duration) Option {
	return func(s *settings) { s.timeout = timeout }
}

// WithMaxRetries sets how many times a 429 rate_limited, a 5xx, a timeout or a connection failure is retried.
// Defaults to 2, and less than zero counts as zero.
func WithMaxRetries(maxRetries int) Option {
	return func(s *settings) { s.maxRetries = max(maxRetries, 0) }
}

// WithMaxRetryDelay sets the longest Retry-After the client waits out before retrying. A longer one returns the error
// at once. Defaults to 60 seconds.
func WithMaxRetryDelay(delay time.Duration) Option {
	return func(s *settings) { s.maxRetryDelay = delay }
}

// WithHeader sets a header sent with every request, replacing any value it had.
func WithHeader(name, value string) Option {
	return func(s *settings) {
		header := s.header.Clone()
		if header == nil {
			header = http.Header{}
		}

		header.Set(name, value)
		s.header = header
	}
}

// WithUserAgent sets the user-agent header. Defaults to stats-cc-sdk-go/ and the SDK's [Version].
func WithUserAgent(userAgent string) Option {
	return func(s *settings) { s.userAgent = userAgent }
}

// WithHTTPClient sets the HTTP client requests are sent with, to share a transport or set a proxy. Defaults to
// [http.DefaultClient], and nil keeps the default. Its own Timeout, if any, applies on top of [WithTimeout].
func WithHTTPClient(client *http.Client) Option {
	return func(s *settings) {
		if client != nil {
			s.httpClient = client
		}
	}
}

// WithResponse stores the call's status, request id, rate-limit and quota state in meta, whether the call succeeds or
// returns an [*APIError]. It applies to a call only, and [NewClient] ignores it.
func WithResponse(meta *ResponseMeta) Option {
	return func(s *settings) { s.responseInto = meta }
}

// WithConfigCache turns on the config cache that [ConfigService.Cached], [ConfigService.Refresh] and
// [ConfigService.StartBackgroundRefresh] use. Pass ConfigCacheOptions{} for the defaults. It applies to a client
// only, and a call ignores it.
func WithConfigCache(options ConfigCacheOptions) Option {
	return func(s *settings) { s.configCache = &options }
}

// defaultSettings are a client's settings before its options: the key given, else STATSCC_API_KEY, and
// STATSCC_BASE_URL, else production.
func defaultSettings(apiKey string) settings {
	return settings{
		apiKey:        cmp.Or(strings.TrimSpace(apiKey), readEnv("STATSCC_API_KEY")),
		baseURL:       cmp.Or(readEnv("STATSCC_BASE_URL"), DefaultBaseURL),
		timeout:       defaultTimeout,
		maxRetries:    defaultMaxRetries,
		maxRetryDelay: defaultMaxRetryDelay,
		userAgent:     defaultUserAgent,
		httpClient:    http.DefaultClient,
	}
}

// with returns a copy of the settings with opts applied, leaving s untouched.
func (s settings) with(opts []Option) settings {
	for _, opt := range opts {
		opt(&s)
	}

	return s
}

// readEnv reads an environment variable, trimmed of the whitespace a shell or an env file may leave.
func readEnv(name string) string {
	return strings.TrimSpace(os.Getenv(name))
}
