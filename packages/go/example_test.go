package statscc_test

import (
	"context"
	"errors"
	"fmt"
	"log"
	"net/http"
	"net/http/httptest"
	"os"
	"time"

	statscc "github.com/stats-cc/sdk/packages/go"
)

// Placeholders the examples refer to.
var (
	profileID  = "f67508fb-fd32-414e-8c8c-e1dff7b2eb92"
	matchID    = "7d1faf77-1b21-4ad3-b6df-3368e087a9f4"
	webhookID  = statscc.WebhookID("wh_01jcq7w8zk5m3n4p6r8t0v2x4z")
	appVersion = "1.4.0"
	newSecret  = "whsec_MfKQ9r8GKYqrTwjUPD8ILPZIo2LaLaSw"
	oldSecret  = "whsec_C2FVsBQIhrscChlQIMV+b5sSYspob7oD"
	transport  = http.DefaultTransport
	queue      = jobQueue{}
)

type jobQueue struct{}

func (jobQueue) Push(context.Context, *statscc.WebhookEvent) error { return nil }

func ExampleNewClient() {
	client := statscc.NewClient(
		// empty reads the STATSCC_API_KEY environment variable
		"scc_...",
		// defaults to STATSCC_BASE_URL, then this
		statscc.WithBaseURL("https://api.stats.cc/siege"),
		// per attempt, and a timed-out attempt is retried
		statscc.WithTimeout(30*time.Second),
		// retries of a 429, a 5xx, a timeout or a connection failure
		statscc.WithMaxRetries(2),
		// the longest Retry-After worth waiting out
		statscc.WithMaxRetryDelay(60*time.Second),
		// sent with every request
		statscc.WithHeader("x-my-header", "value"),
		// defaults to stats-cc-sdk-go/<version>
		statscc.WithUserAgent("my-bot/1.0"),
		// defaults to http.DefaultClient
		statscc.WithHTTPClient(&http.Client{Transport: transport}),
	)

	_ = client
}

func ExampleConfigService_Cached() {
	ctx := context.Background()

	client := statscc.NewClient("scc_...", statscc.WithConfigCache(statscc.ConfigCacheOptions{
		RefreshInterval: 15 * time.Minute,
	}))

	stop, err := client.Config.StartBackgroundRefresh(ctx)
	if err != nil {
		log.Fatal(err)
	}

	defer stop()

	config, err := client.Config.Cached(ctx)
	if err != nil {
		log.Fatal(err)
	}

	profile, err := client.Profiles.Get(ctx, profileID, nil)
	if err != nil {
		log.Fatal(err)
	}

	season := config.Data.Constants.Slugs.CurrentSeason
	if record, ok := profile.RankedSeasonRecords[season]; ok {
		rank, _ := config.Rank(record.Rank)
		fmt.Println(profile.Username, "is", rank.Display, "this season")
	}
}

func ExampleProfilesService_Get() {
	ctx := context.Background()
	client := statscc.NewClient("scc_...")

	ctx, cancel := context.WithTimeout(ctx, 20*time.Second)
	defer cancel()

	profile, err := client.Profiles.Get(ctx, profileID, &statscc.GetProfileParams{IncrementViews: statscc.Ptr(false)},
		statscc.WithTimeout(5*time.Second),
		statscc.WithMaxRetries(0),
		statscc.WithHeader("x-app-version", appVersion),
	)

	_, _ = profile, err
}

func ExampleAPIError() {
	ctx := context.Background()
	client := statscc.NewClient("scc_...")

	profile, err := client.Profiles.Get(ctx, profileID, nil)

	var apiErr *statscc.APIError

	switch {
	case err == nil:
		fmt.Println(profile.Username)
	case errors.Is(err, statscc.ErrNotFound):
		fmt.Println("hidden:", errors.Is(err, statscc.KindHiddenProfile))
	case errors.Is(err, statscc.ErrQuotaExceeded) && errors.As(err, &apiErr):
		fmt.Println("quota resets in", apiErr.RetryAfter)
	case errors.As(err, &apiErr):
		log.Println(apiErr.Status, apiErr.Kind, apiErr.Message, apiErr.RequestID)
	default:
		log.Println(err)
	}
}

func ExampleClient_LastResponse() {
	ctx := context.Background()
	client := statscc.NewClient("scc_...")

	if _, err := client.Profiles.Get(ctx, profileID, nil); err != nil {
		log.Fatal(err)
	}

	if last := client.LastResponse(); last != nil && last.Quota != nil {
		fmt.Println(last.Quota.Remaining, "of", last.Quota.Limit, "left until", last.Quota.ResetAt)
	}

	var meta statscc.ResponseMeta

	profile, err := client.Profiles.Get(ctx, profileID, nil, statscc.WithResponse(&meta))
	_, _ = profile, err
}

func ExampleLeaderboardsService_GetRankedAll() {
	ctx := context.Background()
	client := statscc.NewClient("scc_...")

	params := statscc.GetRankedLeaderboardParams{Stat: "rp", Platform: "pc"}

	for entry, err := range client.Leaderboards.GetRankedAll(ctx, params) {
		if err != nil {
			log.Fatal(err)
		}

		fmt.Println(entry.Position, entry.Profile.Username)
	}

	pager := client.Items.SearchPager(&statscc.SearchItemsParams{Name: statscc.Ptr("black ice")})

	for pager.More() {
		page, err := pager.NextPage(ctx)
		if err != nil {
			log.Fatal(err)
		}

		fmt.Println(len(page.Items))
	}

	recent, err := statscc.Collect(client.Profiles.ListMatchesAll(ctx, profileID, nil), 100)
	_, _ = recent, err
}

func ExampleWebhook_Handler() {
	webhook, err := statscc.NewWebhook(os.Getenv("STATSCC_WEBHOOK_SECRET"))
	if err != nil {
		log.Fatal(err)
	}

	http.Handle("POST /webhooks/statscc", webhook.Handler(func(ctx context.Context, event *statscc.WebhookEvent) error {
		switch data := event.Data.(type) {
		case *statscc.MatchEndedData:
			fmt.Println(data.MatchID, data.Map, data.Scores)
		case *statscc.ProfileUpdatedData:
			fmt.Println(data.Username, data.Ranks)
		default:
			// an event type this version does not know yet, as *statscc.UnknownEventData
		}

		return nil
	}))
}

func ExampleNewWebhook() {
	webhook, err := statscc.NewWebhook(newSecret, oldSecret)
	_, _ = webhook, err
}

func ExampleWebhookProfilesService_Add() {
	ctx := context.Background()
	client := statscc.NewClient("scc_sk_...")

	endpoints, err := client.Webhooks.List(ctx)
	if err != nil {
		log.Fatal(err)
	}

	body := statscc.WebhookProfilesBody{ProfileIDs: []string{profileID}}

	added, err := client.Webhooks.Profiles.Add(ctx, endpoints[0].ID, body)
	if err != nil {
		log.Fatal(err)
	}

	fmt.Println(added.Added, "added,", added.AlreadySubscribed, "already subscribed")

	for subscription, err := range client.Webhooks.Profiles.ListAll(ctx, endpoints[0].ID) {
		if err != nil {
			log.Fatal(err)
		}

		fmt.Println(subscription.ProfileID, "since", subscription.CreatedAt)
	}
}

// ExampleWebhook_Verify runs: it signs a request the way stats.cc does and verifies it.
func ExampleWebhook_Verify() {
	payload := []byte(`{"id":"evt_01jcq7w8zk5m3n4p6r8t0v2x4z","type":"profile.updated",` +
		`"created_at":"2026-11-12T20:14:03Z","data":{"profile_id":"f67508fb-fd32-414e-8c8c-e1dff7b2eb92",` +
		`"username":"Nordwind","platform":"pc",` +
		`"ranks":[{"playlist":"ranked","rank":"champion","rank_points":5120}],"updated_at":"2026-11-12T20:14:00Z"}}`)

	header := http.Header{}
	header.Set("webhook-id", "evt_01jcq7w8zk5m3n4p6r8t0v2x4z")
	header.Set("webhook-timestamp", "1800000000")
	header.Set("webhook-signature", sign(newSecret, "evt_01jcq7w8zk5m3n4p6r8t0v2x4z", 1800000000, payload))

	webhook, err := statscc.NewWebhook(newSecret)
	if err != nil {
		log.Fatal(err)
	}

	event, err := webhook.VerifyAt(payload, header, time.Unix(1800000000, 0))
	if err != nil {
		log.Fatal(err)
	}

	if data, ok := event.Data.(*statscc.ProfileUpdatedData); ok {
		fmt.Println(event.Type, data.Username, data.Ranks[0].Rank, data.Level == nil)
	}

	_, err = webhook.VerifyAt([]byte(`{"tampered":true}`), header, time.Unix(1800000000, 0))
	fmt.Println(errors.Is(err, statscc.ErrWebhookNoMatchingSignature))
	// Output:
	// profile.updated Nordwind champion true
	// true
}

// ExampleCollect runs against a stand-in API answering one page of two items.
func ExampleCollect() {
	api := http.HandlerFunc(func(w http.ResponseWriter, _ *http.Request) {
		w.Header().Set("Content-Type", "application/json")
		_, _ = w.Write([]byte(`{"items":[{"name":"Black Ice"},{"name":"Glacier"}],` +
			`"pagination":{"page":1,"per_page":2,"total_items":2,"total_pages":1}}`))
	})

	server := httptest.NewServer(api)

	client := statscc.NewClient("scc_...", statscc.WithBaseURL(server.URL))
	items, err := statscc.Collect(client.Items.SearchAll(context.Background(), nil), 10)
	server.Close()
	if err != nil {
		log.Fatal(err)
	}

	for _, item := range items {
		fmt.Println(item.Name)
	}
	// Output:
	// Black Ice
	// Glacier
}
