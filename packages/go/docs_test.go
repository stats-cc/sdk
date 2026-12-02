package statscc_test

// The Go snippets of the developer site's docs (developers.stats.cc/docs), one function each, so they keep compiling.
// The body of each function between its "snippet" comments is the page's code block. TestTheDocsSnippetsRun runs
// them all against a stand-in API that answers every route with the document's examples.

import (
	"context"
	"encoding/json"
	"errors"
	"fmt"
	"log"
	"net/http"
	"net/http/httptest"
	"os"
	"slices"
	"strings"
	"testing"
	"time"

	statscc "github.com/stats-cc/sdk/packages/go"
)

// docs/quickstart: look a profile up, then list its matches.
func docsQuickstart(ctx context.Context) {
	// snippet
	client := statscc.NewClient("scc_sk_...")

	profile, err := client.Profiles.GetByUsername(ctx, "pc", "Nordwind", nil)
	if err != nil {
		log.Fatal(err)
	}

	fmt.Println(profile.Username, profile.Level)
	// snippet

	// snippet
	params := &statscc.GetProfileMatchesParams{Playlist: "ranked", Limit: statscc.Ptr[int32](5)}
	matches, err := client.Profiles.ListMatches(ctx, profile.ID, params)
	if err != nil {
		log.Fatal(err)
	}

	for _, m := range matches {
		fmt.Println(m.Map, m.PlayerSummary.Kills, m.PlayerSummary.Outcome)
	}
	// snippet
}

// docs/sdks: the client.
func docsSDKsClient() *statscc.Client {
	// snippet
	client := statscc.NewClient("scc_sk_...",
		statscc.WithTimeout(30*time.Second),
		statscc.WithMaxRetries(2),
	)

	// snippet
	return client
}

// docs/sdks: config and slugs.
func docsSDKsConfig(ctx context.Context) {
	// snippet
	client := statscc.NewClient("scc_sk_...", statscc.WithConfigCache(statscc.ConfigCacheOptions{}))

	config, err := client.Config.Cached(ctx)
	if err != nil {
		log.Fatal(err)
	}

	profile, err := client.Profiles.Get(ctx, profileID, nil)
	if err != nil {
		log.Fatal(err)
	}

	if record, ok := profile.RankedSeasonRecords[config.Data.Constants.Slugs.CurrentSeason]; ok {
		if rank, ok := config.Rank(record.Rank); ok {
			fmt.Println(rank.Display)
		}
	}

	gold, ok := config.Rank(statscc.RankSlug("v7-gold-ii"))
	// snippet
	fmt.Println(gold.Display, ok)
}

// docs/sdks: rate limits and quota.
func docsSDKsRateLimits(ctx context.Context, client *statscc.Client) {
	// snippet
	if _, err := client.Profiles.Get(ctx, profileID, nil); err != nil {
		log.Fatal(err)
	}

	if quota := client.LastResponse().Quota; quota != nil {
		fmt.Println(quota.Remaining, "of", quota.Limit, "left until", quota.ResetAt)
	}

	var meta statscc.ResponseMeta
	profile, err := client.Profiles.Get(ctx, profileID, nil, statscc.WithResponse(&meta))
	if err != nil {
		log.Fatal(err)
	}

	fmt.Println(profile.Username, meta.RequestID)
	// snippet
}

// docs/sdks: pagination.
func docsSDKsPagination(ctx context.Context, client *statscc.Client) {
	// snippet
	params := statscc.GetRankedLeaderboardParams{Stat: "rp", Platform: "pc"}

	for entry, err := range client.Leaderboards.GetRankedAll(ctx, params) {
		if err != nil {
			log.Fatal(err)
		}

		fmt.Println(entry.Position, entry.Profile.Username)
	}

	recent, err := statscc.Collect(client.Profiles.ListMatchesAll(ctx, profileID, nil), 100)
	// snippet
	fmt.Println(len(recent), err)
}

// docs/errors: handling errors with an SDK.
func docsErrors(ctx context.Context, client *statscc.Client) {
	// snippet
	_, err := client.Profiles.Get(ctx, profileID, nil)
	var apiErr *statscc.APIError
	switch {
	case errors.Is(err, statscc.ErrNotFound):
		// the kind is unknown_profile
	case errors.Is(err, statscc.ErrQuotaExceeded) && errors.As(err, &apiErr):
		fmt.Println("quota resets in", apiErr.RetryAfter)
	case errors.As(err, &apiErr):
		log.Println(apiErr.Status, apiErr.Kind, apiErr.Message, apiErr.RequestID)
	case err != nil:
		log.Fatal(err)
	}
	// snippet
}

// docs/slugs: resolve a match's map slug to its name.
func docsSlugs(ctx context.Context, client *statscc.Client) {
	// snippet
	config, err := client.Config.Get(ctx, nil)
	if err != nil {
		log.Fatal(err)
	}

	game, err := client.Matches.Get(ctx, matchID)
	if err != nil {
		log.Fatal(err)
	}

	name := string(game.Map)
	if m, ok := config.Maps[game.Map]; ok {
		name = m.Display
	}

	fmt.Println(name)
	// snippet
}

// docs/webhooks/subscriptions: list endpoints, subscribe, unsubscribe and list subscriptions.
func docsSubscriptions(ctx context.Context, client *statscc.Client) {
	// snippet
	endpoints, err := client.Webhooks.List(ctx)
	if err != nil {
		log.Fatal(err)
	}

	endpoint := endpoints[0]

	fmt.Println(endpoint.ID, endpoint.URL, endpoint.Subscriptions)
	// snippet

	{
		// snippet
		body := statscc.WebhookProfilesBody{ProfileIDs: []string{"f67508fb-fd32-414e-8c8c-e1dff7b2eb92"}}
		result, err := client.Webhooks.Profiles.Add(ctx, webhookID, body)
		if err != nil {
			log.Fatal(err)
		}

		fmt.Println(result.Added, result.AlreadySubscribed)
		// snippet
	}

	{
		// snippet
		body := statscc.WebhookProfilesBody{ProfileIDs: []string{"f67508fb-fd32-414e-8c8c-e1dff7b2eb92"}}
		result, err := client.Webhooks.Profiles.Remove(ctx, webhookID, body)
		// snippet
		fmt.Println(result, err)
	}

	// snippet
	for subscription, err := range client.Webhooks.Profiles.ListAll(ctx, webhookID) {
		if err != nil {
			log.Fatal(err)
		}

		fmt.Println(subscription.ProfileID, subscription.CreatedAt)
	}
	// snippet
}

// docs/webhooks/verifying: a net/http route that verifies each request.
func docsVerifying(mux *http.ServeMux) {
	http := struct{ Handle func(string, http.Handler) }{mux.Handle}
	// snippet
	webhook, err := statscc.NewWebhook(os.Getenv("STATSCC_WEBHOOK_SECRET"))
	if err != nil {
		log.Fatal(err)
	}

	// answers 204 once your function returns nil, and 400 to a request that fails verification
	http.Handle("POST /webhooks/statscc", webhook.Handler(func(ctx context.Context, event *statscc.WebhookEvent) error {
		return queue.Push(ctx, event)
	}))
	// snippet
}

func TestTheDocsSnippetsRun(t *testing.T) {
	api := standInAPI(t)
	t.Setenv("STATSCC_BASE_URL", api.URL)
	t.Setenv("STATSCC_WEBHOOK_SECRET", newSecret)
	ctx := context.Background()
	client := docsSDKsClient()

	docsQuickstart(ctx)
	docsSDKsConfig(ctx)
	docsSDKsRateLimits(ctx, client)
	docsSDKsPagination(ctx, client)
	docsErrors(ctx, client)
	docsSlugs(ctx, client)
	docsSubscriptions(ctx, client)

	mux := http.NewServeMux()
	docsVerifying(mux)
	request := httptest.NewRequest(http.MethodPost, "/webhooks/statscc", strings.NewReader("{}"))
	recorder := httptest.NewRecorder()
	mux.ServeHTTP(recorder, request)
	if recorder.Code != http.StatusBadRequest {
		t.Errorf("an unsigned request got %d", recorder.Code)
	}
}

// standInAPI answers each documented route with its example response. Webhook subscriptions answer one page.
func standInAPI(t *testing.T) *httptest.Server {
	t.Helper()
	ops := operations(t)
	slices.SortFunc(ops, func(a, b operation) int { return literals(b.Path) - literals(a.Path) })
	server := httptest.NewServer(http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		for _, op := range ops {
			if op.Method != r.Method || !routeMatches(op.Path, r.URL.Path) {
				continue
			}

			body := exampleResponse(t, op.ID)
			if page, ok := body.(map[string]any); ok && op.ID == "list_webhook_profiles" {
				page["next_cursor"] = nil
			}

			if body == nil {
				w.WriteHeader(http.StatusNoContent)
				return
			}

			w.Header().Set("Content-Type", "application/json")
			w.Header().Set("X-Request-Id", testRequestID)
			w.Header().Set("X-Quota-Limit", "100")
			w.Header().Set("X-Quota-Remaining", "99")
			w.Header().Set("X-Quota-Reset", "1800000000")
			_ = json.NewEncoder(w).Encode(body)
			return
		}

		http.NotFound(w, r)
	}))

	t.Cleanup(server.Close)
	return server
}

// routeMatches reports whether path fits pattern. The stand-in tries routes with more literal segments first, so
// /v2/profiles/search is never read as /v2/profiles/{profile_id}.
func routeMatches(pattern, path string) bool {
	want, got := strings.Split(pattern, "/"), strings.Split(path, "/")
	if len(want) != len(got) {
		return false
	}

	for i := range want {
		if !strings.HasPrefix(want[i], "{") && want[i] != got[i] {
			return false
		}
	}

	return true
}

func literals(pattern string) int {
	count := 0

	for _, segment := range strings.Split(pattern, "/") {
		if !strings.HasPrefix(segment, "{") {
			count++
		}
	}

	return count
}
