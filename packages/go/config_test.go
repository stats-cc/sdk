package statscc_test

import (
	"context"
	"errors"
	"net/http"
	"net/http/httptest"
	"runtime"
	"strings"
	"sync"
	"sync/atomic"
	"testing"
	"time"

	statscc "github.com/stats-cc/sdk/packages/go"
)

// waitLimit bounds every wait in these tests, so a broken cache fails rather than hangs.
const waitLimit = 5 * time.Second

// configServer answers GET /v2/config with the document's example, or with failures while failing is set. Each
// request is announced on arrived, and while hold is set each one waits for release before answering.
type configServer struct {
	*httptest.Server

	body     []byte
	requests atomic.Int32
	failing  atomic.Bool
	hold     atomic.Bool
	arrived  chan *http.Request
	release  chan struct{}
}

// clock is a time the test moves by hand.
type clock struct {
	mu  sync.Mutex
	now time.Time
}

func newConfigServer(t *testing.T, body []byte) *configServer {
	t.Helper()

	s := &configServer{body: body, arrived: make(chan *http.Request, 100), release: make(chan struct{})}
	s.Server = httptest.NewServer(http.HandlerFunc(s.serve))
	t.Cleanup(s.Close)

	return s
}

func (s *configServer) serve(w http.ResponseWriter, r *http.Request) {
	s.requests.Add(1)
	s.arrived <- r

	if s.hold.Load() {
		select {
		case <-s.release:
		case <-r.Context().Done():
			return
		}
	}

	if s.failing.Load() {
		w.WriteHeader(http.StatusInternalServerError)

		return
	}

	w.Header().Set("Content-Type", "application/json")
	_, _ = w.Write(s.body)
}

// client is a cached client of the server that never retries, so one failure is one request.
func (s *configServer) client(options statscc.ConfigCacheOptions) *statscc.Client {
	return statscc.NewClient(
		"scc_test",
		statscc.WithBaseURL(s.URL),
		statscc.WithMaxRetries(0),
		statscc.WithConfigCache(options),
	)
}

// waitForRequests waits until the server has received count requests in all.
func (s *configServer) waitForRequests(t *testing.T, count int32) {
	t.Helper()

	deadline := time.After(waitLimit)

	for s.requests.Load() < count {
		select {
		case <-s.arrived:
		case <-deadline:
			t.Fatalf("%d requests, want %d", s.requests.Load(), count)
		}
	}
}

func documentedConfig(t *testing.T) []byte {
	t.Helper()

	return []byte(documented(t, "get_config").body)
}

func (c *clock) Now() time.Time {
	c.mu.Lock()
	defer c.mu.Unlock()

	return c.now
}

func (c *clock) advance(d time.Duration) {
	c.mu.Lock()
	defer c.mu.Unlock()

	c.now = c.now.Add(d)
}

func TestCachedFetchesOnceForManyCalls(t *testing.T) {
	s := newConfigServer(t, documentedConfig(t))
	client := s.client(statscc.ConfigCacheOptions{})

	first, err := client.Config.Cached(context.Background())
	if err != nil {
		t.Fatal(err)
	}

	for range 5 {
		config, err := client.Config.Cached(context.Background())
		if err != nil || config != first {
			t.Fatalf("a later call returned %p %v, want the first copy", config, err)
		}
	}

	if got := s.requests.Load(); got != 1 {
		t.Errorf("%d requests", got)
	}
}

func TestConcurrentCallersShareOneFetch(t *testing.T) {
	s := newConfigServer(t, documentedConfig(t))
	s.hold.Store(true)
	client := s.client(statscc.ConfigCacheOptions{})
	results := make(chan *statscc.SiegeConfig, 10)

	for range 10 {
		go func() {
			config, err := client.Config.Cached(context.Background())
			if err != nil {
				t.Error(err)
			}

			results <- config
		}()
	}

	s.waitForRequests(t, 1)
	close(s.release)

	first := <-results

	for range 9 {
		if config := <-results; config != first {
			t.Error("callers got different copies")
		}
	}

	if got := s.requests.Load(); got != 1 {
		t.Errorf("%d requests", got)
	}
}

func TestRefetchesOnceTheCopyIsOlderThanTheInterval(t *testing.T) {
	s := newConfigServer(t, documentedConfig(t))
	now := &clock{now: time.Date(2026, 12, 2, 12, 0, 0, 0, time.UTC)}
	client := s.client(statscc.ConfigCacheOptions{RefreshInterval: time.Minute, Now: now.Now})

	first, err := client.Config.Cached(context.Background())
	if err != nil {
		t.Fatal(err)
	}

	now.advance(time.Minute)

	if config, _ := client.Config.Cached(context.Background()); config != first || s.requests.Load() != 1 {
		t.Fatalf("a copy exactly as old as the interval was refetched: %d requests", s.requests.Load())
	}

	now.advance(time.Second)

	second, err := client.Config.Cached(context.Background())
	if err != nil || second == first || s.requests.Load() != 2 {
		t.Fatalf("a stale copy was not refetched: %v, %d requests", err, s.requests.Load())
	}

	if !second.FetchedAt.Equal(now.Now()) {
		t.Errorf("fetched at %v, want %v", second.FetchedAt, now.Now())
	}
}

func TestAFailedRefetchReturnsTheOldCopyAndReportsIt(t *testing.T) {
	s := newConfigServer(t, documentedConfig(t))
	now := &clock{now: time.Date(2026, 12, 2, 12, 0, 0, 0, time.UTC)}

	var reported []error

	client := s.client(statscc.ConfigCacheOptions{
		Now:            now.Now,
		OnRefreshError: func(err error) { reported = append(reported, err) },
	})

	first, err := client.Config.Cached(context.Background())
	if err != nil {
		t.Fatal(err)
	}

	s.failing.Store(true)
	now.advance(2 * time.Hour)

	config, err := client.Config.Cached(context.Background())
	if err != nil || config != first {
		t.Fatalf("got %p %v, want the old copy", config, err)
	}

	if len(reported) != 1 || !errors.Is(reported[0], statscc.ErrInternalServer) {
		t.Errorf("reported %v", reported)
	}
}

func TestAFailedRefetchWaitsAMinuteBeforeTryingAgain(t *testing.T) {
	s := newConfigServer(t, documentedConfig(t))
	now := &clock{now: time.Date(2026, 12, 2, 12, 0, 0, 0, time.UTC)}

	var reported []error

	client := s.client(statscc.ConfigCacheOptions{
		Now:            now.Now,
		OnRefreshError: func(err error) { reported = append(reported, err) },
	})

	ctx := context.Background()

	first, err := client.Config.Cached(ctx)
	if err != nil {
		t.Fatal(err)
	}

	s.failing.Store(true)
	now.advance(2 * time.Hour)

	for _, step := range []time.Duration{0, time.Minute - time.Millisecond} {
		now.advance(step)

		if config, err := client.Config.Cached(ctx); err != nil || config != first {
			t.Fatalf("got %p %v, want the old copy", config, err)
		}
	}

	if got := s.requests.Load(); got != 2 {
		t.Fatalf("%d requests within a minute of the failure, want 2", got)
	}

	now.advance(time.Millisecond)

	if _, err := client.Config.Cached(ctx); err != nil {
		t.Fatal(err)
	}

	s.failing.Store(false)
	now.advance(time.Minute)

	config, err := client.Config.Cached(ctx)
	if err != nil || config == first {
		t.Fatalf("got %p %v, want a new copy", config, err)
	}

	if got := s.requests.Load(); got != 4 || len(reported) != 2 {
		t.Errorf("%d requests and %d reports, want 4 and 2", got, len(reported))
	}
}

func TestAFailedFirstFetchReturnsItsError(t *testing.T) {
	s := newConfigServer(t, documentedConfig(t))
	s.failing.Store(true)

	reports := 0
	client := s.client(statscc.ConfigCacheOptions{OnRefreshError: func(error) { reports++ }})

	if _, err := client.Config.Cached(context.Background()); !errors.Is(err, statscc.ErrInternalServer) {
		t.Errorf("err %v", err)
	}

	if reports != 0 {
		t.Errorf("an error returned to the caller was also reported %d times", reports)
	}
}

func TestRefreshFetchesWhateverTheAgeAndFailsWithTheError(t *testing.T) {
	s := newConfigServer(t, documentedConfig(t))
	client := s.client(statscc.ConfigCacheOptions{})

	first, err := client.Config.Cached(context.Background())
	if err != nil {
		t.Fatal(err)
	}

	second, err := client.Config.Refresh(context.Background())
	if err != nil || second == first || s.requests.Load() != 2 {
		t.Fatalf("refresh: %v, %d requests", err, s.requests.Load())
	}

	s.failing.Store(true)

	if _, err := client.Config.Refresh(context.Background()); !errors.Is(err, statscc.ErrInternalServer) {
		t.Errorf("err %v", err)
	}

	if config, err := client.Config.Cached(context.Background()); err != nil || config != second {
		t.Errorf("a failed refresh replaced the copy: %p %v", config, err)
	}
}

func TestACallerGivingUpDoesNotFailTheOthers(t *testing.T) {
	s := newConfigServer(t, documentedConfig(t))
	s.hold.Store(true)
	client := s.client(statscc.ConfigCacheOptions{})
	patient := make(chan error, 1)

	go func() {
		_, err := client.Config.Cached(context.Background())
		patient <- err
	}()

	s.waitForRequests(t, 1)

	canceled, cancel := context.WithCancel(context.Background())
	cancel()

	if _, err := client.Config.Cached(canceled); !errors.Is(err, context.Canceled) {
		t.Errorf("the canceled caller got %v", err)
	}

	close(s.release)

	if err := <-patient; err != nil {
		t.Errorf("the other caller got %v", err)
	}

	if got := s.requests.Load(); got != 1 {
		t.Errorf("%d requests", got)
	}
}

func TestTheCacheFetchesInItsLocale(t *testing.T) {
	s := newConfigServer(t, documentedConfig(t))

	if _, err := s.client(statscc.ConfigCacheOptions{Locale: "fr"}).Config.Cached(context.Background()); err != nil {
		t.Fatal(err)
	}

	if got := (<-s.arrived).Header.Get("X-Locale"); got != "fr" {
		t.Errorf("x-locale %q", got)
	}
}

func TestEveryCacheMethodNeedsTheCacheOn(t *testing.T) {
	client := statscc.NewClient("scc_test")

	_, cachedErr := client.Config.Cached(context.Background())
	_, refreshErr := client.Config.Refresh(context.Background())
	stop, startErr := client.Config.StartBackgroundRefresh(context.Background())

	stop()

	for _, err := range []error{cachedErr, refreshErr, startErr} {
		var configErr *statscc.ConfigError
		if !errors.As(err, &configErr) {
			t.Errorf("err %v, want a *ConfigError", err)
		}
	}
}

func TestBackgroundRefreshFetchesAtOnceThenEveryInterval(t *testing.T) {
	s := newConfigServer(t, documentedConfig(t))
	client := s.client(statscc.ConfigCacheOptions{RefreshInterval: 10 * time.Millisecond})

	stop, err := client.Config.StartBackgroundRefresh(context.Background())
	if err != nil {
		t.Fatal(err)
	}

	s.waitForRequests(t, 3)
	stop()
	stop()

	if _, err := client.Config.Cached(context.Background()); err != nil {
		t.Errorf("no copy after background refresh: %v", err)
	}

	waitForNoPackageGoroutines(t)
}

func TestBackgroundRefreshStopsWithItsContextMidFetch(t *testing.T) {
	s := newConfigServer(t, documentedConfig(t))
	s.hold.Store(true)
	client := s.client(statscc.ConfigCacheOptions{})
	ctx, cancel := context.WithCancel(context.Background())

	if _, err := client.Config.StartBackgroundRefresh(ctx); err != nil {
		t.Fatal(err)
	}

	s.waitForRequests(t, 1)
	cancel()
	waitForNoPackageGoroutines(t)
}

func TestBackgroundRefreshReportsEachFailure(t *testing.T) {
	s := newConfigServer(t, documentedConfig(t))
	s.failing.Store(true)

	reported := make(chan error, 100)
	client := s.client(statscc.ConfigCacheOptions{
		RefreshInterval: 10 * time.Millisecond,
		OnRefreshError:  func(err error) { reported <- err },
	})

	stop, err := client.Config.StartBackgroundRefresh(context.Background())
	if err != nil {
		t.Fatal(err)
	}

	defer stop()

	deadline := time.After(waitLimit)

	for range 2 {
		select {
		case err := <-reported:
			if !errors.Is(err, statscc.ErrInternalServer) {
				t.Errorf("reported %v", err)
			}

		case <-deadline:
			t.Fatal("no failure reported")
		}
	}
}

func TestTheCapturedConfigIsLookedUpBySlug(t *testing.T) {
	s := newConfigServer(t, []byte(captured(t, "config").body))

	config, err := s.client(statscc.ConfigCacheOptions{}).Config.Cached(context.Background())
	if err != nil {
		t.Fatal(err)
	}

	slugs := config.Data.Constants.Slugs

	season, ok := config.Season(slugs.CurrentSeason)
	if !ok || season.Display != "Vital Signal" {
		t.Fatalf("current season %+v %v", season, ok)
	}

	rank, ok := config.Rank(season.Ranks[len(season.Ranks)-1])
	if !ok || rank.Slug != slugs.ChampionRank {
		t.Fatalf("the season's last rank %+v %v", rank, ok)
	}

	if tier, ok := config.RankTier(rank.Tier); !ok || tier.Slug != rank.Tier {
		t.Errorf("the rank's tier %+v %v", tier, ok)
	}

	operator, _ := config.Operator("ram")
	if ctu, ok := config.CTU(operator.Ctu); !ok || ctu.Slug != operator.Ctu {
		t.Errorf("the operator's unit %+v %v", ctu, ok)
	}

	if _, ok := config.Map("no-such-map"); ok {
		t.Error("an unknown slug was found")
	}

	if _, ok := config.PlatformFamily(statscc.AllPlatformFamilies); ok {
		t.Error("all was found as a platform family")
	}
}

func TestALookupOnANilConfigFindsNothing(t *testing.T) {
	var missing *statscc.SiegeConfig

	if _, ok := missing.Rank("v7-gold-ii"); ok {
		t.Error("a nil config found a rank")
	}

	if _, ok := statscc.NewSiegeConfig(nil).Map("club-house"); ok {
		t.Error("a config without data found a map")
	}
}

func TestSlugParametersTakeAConstantAndAreLeftOutWhenEmpty(t *testing.T) {
	s := newServer(t, documented(t, "get_rank_distribution"), documented(t, "get_profile_matches"))
	client := s.client()
	ctx := context.Background()

	if _, err := client.Distributions.GetRanks(ctx, &statscc.GetRankDistributionParams{
		Platform: statscc.AllPlatformFamilies,
		Season:   "vital-signal",
	}); err != nil {
		t.Fatal(err)
	}

	matches := &statscc.GetProfileMatchesParams{Playlist: "ranked"}
	if _, err := client.Profiles.ListMatches(ctx, profileID, matches); err != nil {
		t.Fatal(err)
	}

	requests := s.received()

	if got := requests[0].Query.Encode(); got != "platform=all&season=vital-signal" {
		t.Errorf("rank distribution query %q", got)
	}

	if got := requests[1].Query.Encode(); got != "playlist=ranked" {
		t.Errorf("matches query %q", got)
	}
}

// waitForNoPackageGoroutines fails unless every goroutine running the package's code ends within the wait limit.
func waitForNoPackageGoroutines(t *testing.T) {
	t.Helper()

	deadline := time.Now().Add(waitLimit)

	for {
		stacks := packageGoroutines()
		if len(stacks) == 0 {
			return
		}

		if time.Now().After(deadline) {
			t.Fatalf("%d goroutines still run the package's code:\n%s", len(stacks), strings.Join(stacks, "\n\n"))
		}

		runtime.Gosched()
		time.Sleep(time.Millisecond)
	}
}

// packageGoroutines returns the stack of every goroutine with a frame in the package itself, the tests excluded.
func packageGoroutines() []string {
	buffer := make([]byte, 1<<20)
	all := string(buffer[:runtime.Stack(buffer, true)])

	var stacks []string

	for _, stack := range strings.Split(all, "\n\n") {
		if strings.Contains(stack, "github.com/stats-cc/sdk/packages/go.") {
			stacks = append(stacks, stack)
		}
	}

	return stacks
}
