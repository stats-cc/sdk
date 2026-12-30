package statscc_test

import (
	"context"
	"encoding/json"
	"errors"
	"net/http"
	"net/url"
	"reflect"
	"slices"
	"strings"
	"testing"
	"time"

	statscc "github.com/stats-cc/sdk/packages/go"
)

const (
	testProfile = "f67508fb-fd32-414e-8c8c-e1dff7b2eb92"
	testMatch   = "7d1faf77-1b21-4ad3-b6df-3368e087a9f4"
	testWebhook = statscc.WebhookID("wh_01jcq7w8zk5m3n4p6r8t0v2x4z")

	webhookProfilesPath = "/v2/webhooks/" + string(testWebhook) + "/profiles"
)

// resourceCase is one operation: how the SDK calls it, and the request it must send.
type resourceCase struct {
	operation string
	call      func(ctx context.Context, c *statscc.Client) error
	method    string
	path      string
	query     map[string][]string
	header    map[string]string
	body      string
}

func discard[T any](_ T, err error) error { return err }

// documentCases holds every operation in openapi/siege.json.
func documentCases() []resourceCase {
	profileBody := statscc.WebhookProfilesBody{ProfileIDs: []string{testProfile}}
	start := time.Date(2026, 11, 1, 1, 0, 0, 0, time.FixedZone("CET", 3600))
	return []resourceCase{
		{
			operation: "get_config", method: "GET", path: "/v2/config", header: map[string]string{"X-Locale": "fr"},
			call: func(ctx context.Context, c *statscc.Client) error {
				return discard(c.Config.Get(ctx, &statscc.ConfigParams{Locale: "fr"}))
			},
		},
		{
			operation: "get_config_objects", method: "GET", path: "/v2/config/objects",
			call: func(ctx context.Context, c *statscc.Client) error { return discard(c.Config.Objects(ctx, nil)) },
		},
		{
			operation: "get_profile", method: "GET", path: "/v2/profiles/" + testProfile,
			query: map[string][]string{"increment_views": {"false"}},
			call: func(ctx context.Context, c *statscc.Client) error {
				params := &statscc.GetProfileParams{IncrementViews: statscc.Ptr(false)}
				return discard(c.Profiles.Get(ctx, testProfile, params))
			},
		},
		{
			operation: "get_profile_by_username", method: "GET", path: "/v2/profiles/pc/Some%20Name%2F1",
			call: func(ctx context.Context, c *statscc.Client) error {
				return discard(c.Profiles.GetByUsername(ctx, "pc", "Some Name/1", nil))
			},
		},
		{
			operation: "get_profile_by_vanity", method: "GET", path: "/v2/profiles/vanity/nordwind",
			call: func(ctx context.Context, c *statscc.Client) error {
				return discard(c.Profiles.GetByVanity(ctx, "nordwind", nil))
			},
		},
		{
			operation: "search_profiles", method: "GET", path: "/v2/profiles/search",
			query: map[string][]string{"username": {"nordwind"}, "platform": {"pc"}, "limit": {"5"}},
			call: func(ctx context.Context, c *statscc.Client) error {
				params := statscc.SearchProfilesParams{
					Username: "nordwind",
					Platform: "pc",
					Limit:    statscc.Ptr[int32](5),
				}

				return discard(c.Profiles.Search(ctx, params))
			},
		},
		{
			operation: "batch_profiles", method: "POST", path: "/v2/profiles/batch",
			body: `{"profile_ids":["` + testProfile + `"]}`,
			call: func(ctx context.Context, c *statscc.Client) error {
				return discard(c.Profiles.Batch(ctx, statscc.BatchProfilesBody{ProfileIDs: []string{testProfile}}))
			},
		},
		{
			operation: "get_profile_summary", method: "GET", path: "/v2/profiles/" + testProfile + "/summary",
			query: map[string][]string{"playlist": {"ranked"}, "start_date": {"2026-11-01T01:00:00+01:00"}},
			call: func(ctx context.Context, c *statscc.Client) error {
				params := &statscc.GetProfileSummaryParams{Playlist: "ranked", StartDate: &start}
				return discard(c.Profiles.GetSummary(ctx, testProfile, params))
			},
		},
		{
			operation: "get_profile_matches", method: "GET", path: "/v2/profiles/" + testProfile + "/matches",
			query: map[string][]string{"season": {"system-override"}, "playlist": {"ranked"}, "limit": {"5"}},
			call: func(ctx context.Context, c *statscc.Client) error {
				params := &statscc.GetProfileMatchesParams{
					Season:   "system-override",
					Playlist: "ranked",
					Limit:    statscc.Ptr[int32](5),
				}

				return discard(c.Profiles.ListMatches(ctx, testProfile, params))
			},
		},
		{
			operation: "get_profile_encounters", method: "GET", path: "/v2/profiles/" + testProfile + "/encounters",
			query: map[string][]string{"type": {"enemy"}},
			call: func(ctx context.Context, c *statscc.Client) error {
				params := &statscc.GetProfileEncountersParams{Type: statscc.Ptr(statscc.EncounteredProfileTypeEnemy)}
				return discard(c.Profiles.ListEncounters(ctx, testProfile, params))
			},
		},
		{
			operation: "get_profile_maps", method: "GET", path: "/v2/profiles/" + testProfile + "/maps",
			call: func(ctx context.Context, c *statscc.Client) error {
				return discard(c.Profiles.ListMaps(ctx, testProfile, nil))
			},
		},
		{
			operation: "get_profile_operators", method: "GET", path: "/v2/profiles/" + testProfile + "/operators",
			query: map[string][]string{"map": {"club-house"}},
			call: func(ctx context.Context, c *statscc.Client) error {
				params := &statscc.GetProfileOperatorsParams{Map: "club-house"}
				return discard(c.Profiles.ListOperators(ctx, testProfile, params))
			},
		},
		{
			operation: "get_profile_datacenters", method: "GET", path: "/v2/profiles/" + testProfile + "/datacenters",
			call: func(ctx context.Context, c *statscc.Client) error {
				return discard(c.Profiles.ListDatacenters(ctx, testProfile, nil))
			},
		},
		{
			operation: "get_profile_sessions", method: "GET", path: "/v2/profiles/" + testProfile + "/sessions",
			query: map[string][]string{"playlist": {"ranked-solo"}},
			call: func(ctx context.Context, c *statscc.Client) error {
				params := &statscc.GetProfileSessionsParams{Playlist: "ranked-solo"}
				return discard(c.Profiles.ListSessions(ctx, testProfile, params))
			},
		},
		{
			operation: "get_profile_wrapped", method: "GET", path: "/v2/profiles/" + testProfile + "/wrapped",
			call: func(ctx context.Context, c *statscc.Client) error {
				return discard(c.Profiles.GetWrapped(ctx, testProfile))
			},
		},
		{
			operation: "get_profile_wrapped_platforms", method: "GET",
			path: "/v2/profiles/" + testProfile + "/wrapped/platforms",
			call: func(ctx context.Context, c *statscc.Client) error {
				return discard(c.Profiles.ListWrappedPlatforms(ctx, testProfile))
			},
		},
		{
			operation: "update_profile", method: "POST", path: "/v2/profiles/" + testProfile + "/update",
			call: func(ctx context.Context, c *statscc.Client) error {
				return c.Profiles.RequestUpdate(ctx, testProfile)
			},
		},
		{
			operation: "get_match", method: "GET", path: "/v2/matches/" + testMatch,
			call: func(ctx context.Context, c *statscc.Client) error { return discard(c.Matches.Get(ctx, testMatch)) },
		},
		{
			operation: "batch_matches", method: "POST", path: "/v2/matches/batch",
			body: `{"match_ids":["` + testMatch + `"]}`,
			call: func(ctx context.Context, c *statscc.Client) error {
				return discard(c.Matches.Batch(ctx, statscc.BatchMatchesBody{MatchIDs: []string{testMatch}}))
			},
		},
		{
			operation: "get_recent_matches", method: "GET", path: "/v2/matches/recent",
			call: func(ctx context.Context, c *statscc.Client) error { return discard(c.Matches.ListRecent(ctx)) },
		},
		{
			operation: "get_ranked_leaderboard", method: "GET", path: "/v2/leaderboards/ranked",
			query: map[string][]string{"stat": {"rp"}, "platform": {"pc"}, "season": {"y10s4"}},
			call: func(ctx context.Context, c *statscc.Client) error {
				params := statscc.GetRankedLeaderboardParams{Stat: "rp", Platform: "pc", Season: "y10s4"}
				return discard(c.Leaderboards.GetRanked(ctx, params))
			},
		},
		{
			operation: "get_level_leaderboard", method: "GET", path: "/v2/leaderboards/level",
			query: map[string][]string{"platform": {"pc"}, "per_page": {"50"}},
			call: func(ctx context.Context, c *statscc.Client) error {
				params := statscc.GetLevelLeaderboardParams{Platform: "pc", PerPage: statscc.Ptr[int32](50)}
				return discard(c.Leaderboards.GetLevel(ctx, params))
			},
		},
		{
			operation: "get_mode_leaderboard", method: "GET", path: "/v2/leaderboards/modes/ranked-bomb",
			query: map[string][]string{"stat": {"wins"}, "platform": {"pc"}},
			call: func(ctx context.Context, c *statscc.Client) error {
				params := statscc.GetModeLeaderboardParams{Stat: "wins", Platform: "pc"}
				return discard(c.Leaderboards.GetMode(ctx, "ranked-bomb", params))
			},
		},
		{
			operation: "get_playlist_leaderboard", method: "GET", path: "/v2/leaderboards/playlists/legend",
			query: map[string][]string{"stat": {"rp"}, "platform": {"pc"}, "region": {"emea"}},
			call: func(ctx context.Context, c *statscc.Client) error {
				params := statscc.GetPlaylistLeaderboardParams{Stat: "rp", Platform: "pc", Region: "emea"}
				return discard(c.Leaderboards.GetPlaylist(ctx, "legend", params))
			},
		},
		{
			operation: "get_rank_distribution", method: "GET", path: "/v2/distributions/ranks",
			query: map[string][]string{"platform": {"pc"}, "playlist": {"ranked-solo"}},
			call: func(ctx context.Context, c *statscc.Client) error {
				params := &statscc.GetRankDistributionParams{Platform: "pc", Playlist: "ranked-solo"}
				return discard(c.Distributions.GetRanks(ctx, params))
			},
		},
		{
			operation: "get_community_wrapped", method: "GET", path: "/v2/distributions/wrapped",
			call: func(ctx context.Context, c *statscc.Client) error {
				return discard(c.Distributions.GetWrapped(ctx))
			},
		},
		{
			operation: "get_stats", method: "GET", path: "/v2/stats",
			call: func(ctx context.Context, c *statscc.Client) error {
				return discard(c.Stats.Get(ctx))
			},
		},
		{
			operation: "get_ban_timeline", method: "GET", path: "/v2/bans/timeline",
			query: map[string][]string{"interval": {"day"}},
			call: func(ctx context.Context, c *statscc.Client) error {
				params := statscc.GetBanTimelineParams{Interval: statscc.BanTimelineIntervalDay}
				return discard(c.Bans.GetTimeline(ctx, params))
			},
		},
		{
			operation: "search_items", method: "GET", path: "/v2/items",
			query: map[string][]string{"tags": {"Y8S3,Y8S4", "rarity_legendary"}, "name": {"black ice"}},
			call: func(ctx context.Context, c *statscc.Client) error {
				params := &statscc.SearchItemsParams{
					Name: statscc.Ptr("black ice"),
					Tags: []string{"Y8S3,Y8S4", "rarity_legendary"},
				}

				return discard(c.Items.Search(ctx, params))
			},
		},
		{
			operation: "get_item", method: "GET", path: "/v2/items/abc",
			call: func(ctx context.Context, c *statscc.Client) error { return discard(c.Items.Get(ctx, "abc")) },
		},
		{
			operation: "list_webhooks", method: "GET", path: "/v2/webhooks",
			call: func(ctx context.Context, c *statscc.Client) error { return discard(c.Webhooks.List(ctx)) },
		},
		{
			operation: "list_webhook_profiles", method: "GET", path: webhookProfilesPath,
			query: map[string][]string{"cursor": {"abc"}},
			call: func(ctx context.Context, c *statscc.Client) error {
				params := &statscc.ListWebhookProfilesParams{Cursor: statscc.Ptr("abc")}
				return discard(c.Webhooks.Profiles.List(ctx, testWebhook, params))
			},
		},
		{
			operation: "add_webhook_profiles", method: "PUT", path: webhookProfilesPath,
			body: `{"profile_ids":["` + testProfile + `"]}`,
			call: func(ctx context.Context, c *statscc.Client) error {
				return discard(c.Webhooks.Profiles.Add(ctx, testWebhook, profileBody))
			},
		},
		{
			operation: "remove_webhook_profiles", method: "DELETE", path: webhookProfilesPath,
			body: `{"profile_ids":["` + testProfile + `"]}`,
			call: func(ctx context.Context, c *statscc.Client) error {
				return discard(c.Webhooks.Profiles.Remove(ctx, testWebhook, profileBody))
			},
		},
	}
}

func TestEveryOperationInTheDocumentHasAMethod(t *testing.T) {
	var documented, covered []string

	for _, op := range operations(t) {
		documented = append(documented, op.ID)
	}

	for _, c := range documentCases() {
		covered = append(covered, c.operation)
	}

	slices.Sort(documented)
	slices.Sort(covered)
	if !slices.Equal(documented, covered) {
		t.Fatalf("operations in openapi/siege.json %v, cases %v", documented, covered)
	}
}

func TestEachCaseMatchesItsDocumentedRoute(t *testing.T) {
	for _, c := range documentCases() {
		for _, op := range operations(t) {
			if op.ID != c.operation {
				continue
			}

			if op.Method != c.method {
				t.Errorf("%s: method %s, documented %s", c.operation, c.method, op.Method)
			}

			pattern, actual := strings.Split(op.Path, "/"), strings.Split(c.path, "/")
			matches := len(pattern) == len(actual)

			for i := range pattern {
				if matches && !strings.HasPrefix(pattern[i], "{") && pattern[i] != actual[i] {
					matches = false
				}
			}

			if !matches {
				t.Errorf("%s sends %s for %s", c.operation, c.path, op.Path)
			}
		}
	}
}

func TestEachOperationSendsItsRequestAndDecodesTheDocumentedResponse(t *testing.T) {
	for _, c := range documentCases() {
		t.Run(c.operation, func(t *testing.T) {
			answer := response{status: http.StatusNoContent}
			if body := exampleResponse(t, c.operation); body != nil {
				answer = jsonResponse(http.StatusOK, body)
			}

			s := newServer(t, answer)
			if err := c.call(context.Background(), s.client()); err != nil {
				t.Fatalf("call failed: %v", err)
			}

			requests := s.received()
			if len(requests) != 1 {
				t.Fatalf("%d requests", len(requests))
			}

			r := requests[0]
			if r.Method != c.method || r.Path != c.path {
				t.Errorf("sent %s %s, want %s %s", r.Method, r.Path, c.method, c.path)
			}

			want := url.Values(c.query)
			if want == nil {
				want = url.Values{}
			}

			if !reflect.DeepEqual(r.Query, want) {
				t.Errorf("query %v, want %v", r.Query, want)
			}

			if got := r.Header.Get("X-Api-Key"); got != "scc_test" {
				t.Errorf("x-api-key %q", got)
			}

			if got := r.Header.Get("Accept"); got != "application/json" {
				t.Errorf("accept %q", got)
			}

			if got := r.Header.Get("User-Agent"); got != "stats-cc-sdk-go/"+statscc.Version {
				t.Errorf("user-agent %q", got)
			}

			for name, value := range c.header {
				if got := r.Header.Get(name); got != value {
					t.Errorf("%s %q, want %q", name, got, value)
				}
			}

			if c.body == "" {
				if len(r.Body) != 0 || r.Header.Get("Content-Type") != "" {
					t.Errorf("sent a body %q with content-type %q", r.Body, r.Header.Get("Content-Type"))
				}
			} else {
				if !jsonEqual(t, r.Body, []byte(c.body)) {
					t.Errorf("body %s, want %s", r.Body, c.body)
				}

				if got := r.Header.Get("Content-Type"); got != "application/json" {
					t.Errorf("content-type %q", got)
				}
			}
		})
	}
}

func jsonEqual(t *testing.T, a, b []byte) bool {
	t.Helper()
	var x, y any
	if err := json.Unmarshal(a, &x); err != nil {
		return false
	}

	if err := json.Unmarshal(b, &y); err != nil {
		t.Fatal(err)
	}

	return reflect.DeepEqual(x, y)
}

func TestLeavesOutTheLocaleHeaderWhenNoneIsGiven(t *testing.T) {
	s := newServer(t, jsonResponse(http.StatusOK, exampleResponse(t, "get_config")))
	if _, err := s.client().Config.Get(context.Background(), nil); err != nil {
		t.Fatal(err)
	}

	if got := s.received()[0].Header.Get("X-Locale"); got != "" {
		t.Errorf("x-locale %q", got)
	}
}

func TestSendsNoKeyWhenToldNotTo(t *testing.T) {
	t.Setenv("STATSCC_API_KEY", "scc_from_env")
	s := newServer(t, documented(t, "list_webhooks"))
	client := statscc.NewClient("", statscc.WithBaseURL(s.URL), statscc.WithoutAPIKey())
	if _, err := client.Webhooks.List(context.Background()); err != nil {
		t.Fatal(err)
	}

	if got := s.received()[0].Header.Get("X-Api-Key"); got != "" {
		t.Errorf("x-api-key %q", got)
	}
}

func TestReadsTheKeyAndBaseURLFromTheEnvironment(t *testing.T) {
	s := newServer(t, documented(t, "list_webhooks"))
	t.Setenv("STATSCC_API_KEY", "scc_from_env")
	t.Setenv("STATSCC_BASE_URL", s.URL+"/")
	client := statscc.NewClient("")
	if client.BaseURL() != s.URL {
		t.Errorf("base URL %q", client.BaseURL())
	}

	if _, err := client.Webhooks.List(context.Background()); err != nil {
		t.Fatal(err)
	}

	if got := s.received()[0].Header.Get("X-Api-Key"); got != "scc_from_env" {
		t.Errorf("x-api-key %q", got)
	}
}

func TestDefaultsToTheProductionBaseURL(t *testing.T) {
	t.Setenv("STATSCC_BASE_URL", "")
	if got := statscc.NewClient("scc_test").BaseURL(); got != statscc.DefaultBaseURL {
		t.Errorf("base URL %q", got)
	}
}

func TestKeepsABaseURLPathPrefix(t *testing.T) {
	s := newServer(t, documented(t, "list_webhooks"))
	client := statscc.NewClient("scc_test", statscc.WithBaseURL(s.URL+"/siege/"))
	if _, err := client.Webhooks.List(context.Background()); err != nil {
		t.Fatal(err)
	}

	if got := s.received()[0].Path; got != "/siege/v2/webhooks" {
		t.Errorf("path %q", got)
	}
}

func TestSendsClientAndCallHeadersAndAUserAgent(t *testing.T) {
	s := newServer(t, documented(t, "list_webhooks"))
	client := s.client(statscc.WithHeader("x-app", "bot"), statscc.WithUserAgent("my-bot/1.0"))
	if _, err := client.Webhooks.List(context.Background(), statscc.WithHeader("x-call", "1")); err != nil {
		t.Fatal(err)
	}

	r := s.received()[0]
	if r.Header.Get("X-App") != "bot" || r.Header.Get("X-Call") != "1" || r.Header.Get("User-Agent") != "my-bot/1.0" {
		t.Errorf("headers %v", r.Header)
	}

	if _, err := client.Webhooks.List(context.Background()); err != nil {
		t.Fatal(err)
	}

	if got := s.received()[1].Header.Get("X-Call"); got != "" {
		t.Errorf("a call's header leaked into the next call: %q", got)
	}
}

func TestUsesTheGivenHTTPClient(t *testing.T) {
	s := newServer(t, documented(t, "list_webhooks"))
	var used bool
	httpClient := &http.Client{Transport: roundTripper(func(r *http.Request) (*http.Response, error) {
		used = true
		return http.DefaultTransport.RoundTrip(r)
	})}

	if _, err := s.client(statscc.WithHTTPClient(httpClient)).Webhooks.List(context.Background()); err != nil {
		t.Fatal(err)
	}

	if !used {
		t.Error("the custom HTTP client was not used")
	}
}

type roundTripper func(*http.Request) (*http.Response, error)

func (f roundTripper) RoundTrip(r *http.Request) (*http.Response, error) { return f(r) }

func TestReportsAnUndecodableSuccessBody(t *testing.T) {
	header := map[string]string{"x-request-id": testRequestID}
	s := newServer(t, response{status: http.StatusOK, body: "not json", header: header})
	_, err := s.client().Profiles.Get(context.Background(), testProfile, nil)
	var decodeErr *statscc.DecodeError
	if !errors.As(err, &decodeErr) || decodeErr.Status != http.StatusOK || decodeErr.RequestID != testRequestID {
		t.Fatalf("got %v", err)
	}
}

func TestRejectsAnInvalidBaseURLOrHeader(t *testing.T) {
	for _, opt := range []statscc.Option{
		statscc.WithBaseURL("not a url"),
		statscc.WithBaseURL("ftp://example.com"),
		statscc.WithHeader("x-bad", "line\nbreak"),
		statscc.WithAPIKey("scc_\r\n"),
	} {
		_, err := statscc.NewClient("scc_test", opt).Webhooks.List(context.Background())
		var configErr *statscc.ConfigError
		if !errors.As(err, &configErr) {
			t.Errorf("got %v", err)
		}
	}
}

func TestReturnsTheContextErrorWhenTheCallerCancels(t *testing.T) {
	s := newServer(t, apiError(http.StatusServiceUnavailable, "overloaded", nil))
	ctx, cancel := context.WithCancel(context.Background())
	cancel()
	_, err := s.client().Webhooks.List(ctx)
	if !errors.Is(err, context.Canceled) {
		t.Fatalf("got %v", err)
	}
}
