package statscc_test

import (
	"context"
	"errors"
	"fmt"
	"net/http"
	"reflect"
	"strconv"
	"testing"

	statscc "github.com/stats-cc/sdk/packages/go"
)

func ranked() statscc.GetRankedLeaderboardParams {
	return statscc.GetRankedLeaderboardParams{Stat: "rp", Platform: "pc"}
}

func leaderboardPage(t *testing.T, page int, positions ...int) map[string]any {
	t.Helper()
	entry := exampleResponse(t, "get_ranked_leaderboard").(map[string]any)["entries"].([]any)[0].(map[string]any)
	var entries []any
	for _, position := range positions {
		copied := map[string]any{}
		for key, value := range entry {
			copied[key] = value
		}
		copied["position"] = position
		entries = append(entries, copied)
	}
	return map[string]any{
		"entries":    entries,
		"pagination": map[string]any{"page": page, "per_page": 2, "total_items": 5, "total_pages": 3},
	}
}

// leaderboardServer answers the page the query asks for, of three.
func leaderboardServer(t *testing.T) *server {
	t.Helper()
	s := newServer(t)
	pages := map[string]map[string]any{
		"":  leaderboardPage(t, 1, 1, 2),
		"2": leaderboardPage(t, 2, 3, 4),
		"3": leaderboardPage(t, 3, 5),
	}
	inner := s.Config.Handler
	s.Config.Handler = http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		s.mu.Lock()
		s.responses = []response{jsonResponse(200, pages[r.URL.Query().Get("page")])}
		s.mu.Unlock()
		inner.ServeHTTP(w, r)
	})
	return s
}

func positions(entries []statscc.LeaderboardEntryEntity) []int32 {
	var out []int32
	for _, entry := range entries {
		out = append(out, entry.Position)
	}
	return out
}

func TestAListCallGivesOnePage(t *testing.T) {
	s := leaderboardServer(t)
	page, err := s.client().Leaderboards.GetRanked(context.Background(), ranked())
	if err != nil {
		t.Fatal(err)
	}
	if got := positions(page.Entries); !reflect.DeepEqual(got, []int32{1, 2}) || len(s.received()) != 1 {
		t.Errorf("positions %v after %d requests", got, len(s.received()))
	}
}

func TestIteratesPageNumbersUntilTheLastPage(t *testing.T) {
	s := leaderboardServer(t)
	var entries []statscc.LeaderboardEntryEntity
	for entry, err := range s.client().Leaderboards.GetRankedAll(context.Background(), ranked()) {
		if err != nil {
			t.Fatal(err)
		}
		entries = append(entries, entry)
	}
	if got := positions(entries); !reflect.DeepEqual(got, []int32{1, 2, 3, 4, 5}) {
		t.Errorf("positions %v", got)
	}
	requests := s.received()
	var pages []string
	for _, r := range requests {
		pages = append(pages, r.Query["page"]...)
		if r.Query.Get("stat") != "rp" || r.Query.Get("platform") != "pc" {
			t.Errorf("lost the query: %v", r.Query)
		}
	}
	if !reflect.DeepEqual(pages, []string{"2", "3"}) {
		t.Errorf("pages %v", pages)
	}
}

func TestWalksWholePagesWithAPager(t *testing.T) {
	s := leaderboardServer(t)
	pager := s.client().Leaderboards.GetRankedPager(ranked())
	var sizes []int
	for pager.More() {
		page, err := pager.NextPage(context.Background())
		if err != nil {
			t.Fatal(err)
		}
		sizes = append(sizes, len(page.Entries))
	}
	if !reflect.DeepEqual(sizes, []int{2, 2, 1}) {
		t.Errorf("sizes %v", sizes)
	}
	var configErr *statscc.ConfigError
	if _, err := pager.NextPage(context.Background()); !errors.As(err, &configErr) {
		t.Errorf("NextPage past the end: %v", err)
	}
}

func TestStopsFetchingOnceItHasEnoughItems(t *testing.T) {
	s := leaderboardServer(t)
	entries, err := statscc.Collect(s.client().Leaderboards.GetRankedAll(context.Background(), ranked()), 3)
	if err != nil {
		t.Fatal(err)
	}
	if got := positions(entries); !reflect.DeepEqual(got, []int32{1, 2, 3}) || len(s.received()) != 2 {
		t.Errorf("positions %v after %d requests", got, len(s.received()))
	}
}

func TestStopsAtTheFirstError(t *testing.T) {
	s := newServer(t, jsonResponse(200, leaderboardPage(t, 1, 1, 2)), apiError(404, "unknown_season", nil))
	entries, err := statscc.Collect(s.client().Leaderboards.GetRankedAll(context.Background(), ranked()), 0)
	if !errors.Is(err, statscc.KindUnknownSeason) || len(entries) != 2 {
		t.Fatalf("got %d entries and %v", len(entries), err)
	}
}

func TestEachRangeStartsAgain(t *testing.T) {
	s := leaderboardServer(t)
	all := s.client().Leaderboards.GetRankedAll(context.Background(), ranked())
	for range 2 {
		entries, err := statscc.Collect(all, 0)
		if err != nil || len(entries) != 5 {
			t.Fatalf("got %d entries and %v", len(entries), err)
		}
	}
}

func TestWalksItemSearchPagesKeepingTheQuery(t *testing.T) {
	item := exampleResponse(t, "get_item")
	page := func(n int) response {
		return jsonResponse(200, map[string]any{
			"items":      []any{item},
			"pagination": map[string]any{"page": n, "per_page": 1, "total_items": 2, "total_pages": 2},
		})
	}
	s := newServer(t, page(1), page(2))
	params := &statscc.SearchItemsParams{Tags: []string{"rarity_legendary"}, PerPage: statscc.Ptr[int32](1)}
	items, err := statscc.Collect(s.client().Items.SearchAll(context.Background(), params), 0)
	if err != nil || len(items) != 2 {
		t.Fatalf("got %d items and %v", len(items), err)
	}
	last := s.received()[1].Query
	if last.Get("page") != "2" || last.Get("tags") != "rarity_legendary" || last.Get("per_page") != "1" {
		t.Errorf("query %v", last)
	}
}

func matchesPage(t *testing.T, first, count int) response {
	t.Helper()
	match := exampleResponse(t, "get_profile_matches").([]any)[0].(map[string]any)
	var page []any
	for i := first; i < first+count; i++ {
		copied := map[string]any{}
		for key, value := range match {
			copied[key] = value
		}
		copied["id"] = fmt.Sprintf("match-%d", i)
		page = append(page, copied)
	}
	return jsonResponse(200, page)
}

func TestWalksMatchHistoryBackThroughBeforeUntilAShortPage(t *testing.T) {
	s := newServer(t, matchesPage(t, 0, 2), matchesPage(t, 2, 2), matchesPage(t, 4, 1))
	params := &statscc.GetProfileMatchesParams{Playlist: statscc.Ptr("ranked"), Limit: statscc.Ptr[int32](2)}
	matches, err := statscc.Collect(s.client().Profiles.ListMatchesAll(context.Background(), testProfile, params), 0)
	if err != nil || len(matches) != 5 {
		t.Fatalf("got %d matches and %v", len(matches), err)
	}
	var before []string
	for _, r := range s.received() {
		before = append(before, r.Query.Get("before"))
		if r.Query.Get("playlist") != "ranked" || r.Query.Get("limit") != "2" {
			t.Errorf("lost the query: %v", r.Query)
		}
	}
	if !reflect.DeepEqual(before, []string{"", "match-1", "match-3"}) {
		t.Errorf("before %v", before)
	}
}

func TestMatchHistoryPagesByTheDefaultLimitOfTwenty(t *testing.T) {
	s := newServer(t, matchesPage(t, 0, 20), matchesPage(t, 20, 19))
	matches, err := statscc.Collect(s.client().Profiles.ListMatchesAll(context.Background(), testProfile, nil), 0)
	if err != nil || len(matches) != 39 || len(s.received()) != 2 {
		t.Fatalf("got %d matches, %d requests and %v", len(matches), len(s.received()), err)
	}
	if got := s.received()[1].Query.Get("before"); got != "match-19" {
		t.Errorf("before %q", got)
	}
}

func TestFollowsTheWebhookSubscriptionCursor(t *testing.T) {
	subscription := func(n int) map[string]any {
		return map[string]any{"profile_id": "profile-" + strconv.Itoa(n), "created_at": "2026-11-12T18:02:44Z"}
	}
	s := newServer(t,
		jsonResponse(200, map[string]any{"profiles": []any{subscription(1)}, "next_cursor": "c2"}),
		jsonResponse(200, map[string]any{"profiles": []any{subscription(2)}, "next_cursor": nil}),
	)
	var ids []string
	for subscription, err := range s.client().Webhooks.Profiles.ListAll(context.Background(), testWebhook) {
		if err != nil {
			t.Fatal(err)
		}
		ids = append(ids, subscription.ProfileID)
	}
	requests := s.received()
	if !reflect.DeepEqual(ids, []string{"profile-1", "profile-2"}) || len(requests) != 2 {
		t.Fatalf("ids %v after %d requests", ids, len(requests))
	}
	if _, sent := requests[0].Query["cursor"]; sent || requests[1].Query.Get("cursor") != "c2" {
		t.Errorf("cursors %v, %v", requests[0].Query, requests[1].Query)
	}
}

func TestStopsWhenTheServerIgnoresThePage(t *testing.T) {
	s := newServer(t, jsonResponse(200, leaderboardPage(t, 1, 1, 2)))
	entries, err := statscc.Collect(s.client().Leaderboards.GetRankedAll(context.Background(), ranked()), 0)
	if err != nil || len(entries) != 4 || len(s.received()) != 2 {
		t.Fatalf("got %d entries over %d requests and %v", len(entries), len(s.received()), err)
	}
}
