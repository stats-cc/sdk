package statscc_test

import (
	"context"
	"errors"
	"net"
	"net/http"
	"sync/atomic"
	"testing"
	"time"

	statscc "github.com/stats-cc/sdk/packages/go"
)

// now is a Retry-After that does not hold a test up.
var now = map[string]string{"Retry-After": "0"}

func TestRetriesAServerErrorThenSucceeds(t *testing.T) {
	s := newServer(t, apiError(503, "overloaded", now), documented(t, "list_webhooks"))
	if _, err := s.client().Webhooks.List(context.Background()); err != nil {
		t.Fatal(err)
	}
	if len(s.received()) != 2 {
		t.Errorf("%d requests", len(s.received()))
	}
}

func TestBacksOffWithoutRetryAfter(t *testing.T) {
	s := newServer(t, apiError(500, "internal", nil), documented(t, "list_webhooks"))
	start := time.Now()
	if _, err := s.client().Webhooks.List(context.Background()); err != nil {
		t.Fatal(err)
	}
	if elapsed := time.Since(start); elapsed < 375*time.Millisecond {
		t.Errorf("retried after %v", elapsed)
	}
}

func TestWaitsForRetryAfterOnRateLimited(t *testing.T) {
	s := newServer(t, captured(t, "rate-limited"), documented(t, "list_webhooks"))
	start := time.Now()
	if _, err := s.client().Webhooks.List(context.Background()); err != nil {
		t.Fatal(err)
	}
	if elapsed := time.Since(start); elapsed < time.Second {
		t.Errorf("retried after %v", elapsed)
	}
}

func TestGivesUpOnRateLimitsOnceRetriesRunOut(t *testing.T) {
	s := newServer(t, apiError(429, "rate_limited", now))
	_, err := s.client().Webhooks.List(context.Background())
	if !errors.Is(err, statscc.ErrRateLimit) || !errors.Is(err, statscc.KindRateLimited) {
		t.Fatalf("got %v", err)
	}
	if len(s.received()) != 3 {
		t.Errorf("%d requests", len(s.received()))
	}
}

func TestNeverRetriesQuotaExceeded(t *testing.T) {
	s := newServer(t, apiError(429, "quota_exceeded", map[string]string{
		"Retry-After": "3600", "X-Quota-Limit": "100", "X-Quota-Remaining": "0", "X-Quota-Reset": "1800000000",
	}))
	_, err := s.client().Webhooks.List(context.Background())
	var apiErr *statscc.APIError
	if !errors.As(err, &apiErr) || !errors.Is(err, statscc.ErrQuotaExceeded) || errors.Is(err, statscc.ErrRateLimit) {
		t.Fatalf("got %v", err)
	}
	if apiErr.RetryAfter != time.Hour || apiErr.Quota == nil || apiErr.Quota.Remaining != 0 {
		t.Errorf("retry after %v, quota %+v", apiErr.RetryAfter, apiErr.Quota)
	}
	if len(s.received()) != 1 {
		t.Errorf("%d requests", len(s.received()))
	}
}

func TestReturnsAtOnceWhenRetryAfterIsPastTheMaxRetryDelay(t *testing.T) {
	s := newServer(t, apiError(429, "rate_limited", map[string]string{"Retry-After": "120"}))
	start := time.Now()
	_, err := s.client().Webhooks.List(context.Background())
	if !errors.Is(err, statscc.ErrRateLimit) || time.Since(start) > time.Second || len(s.received()) != 1 {
		t.Fatalf("got %v after %v and %d requests", err, time.Since(start), len(s.received()))
	}
}

func TestBacksOffEvenWhenTheMaxRetryDelayIsShorterThanTheBackoff(t *testing.T) {
	s := newServer(t, apiError(503, "overloaded", nil), documented(t, "list_webhooks"))
	client := s.client(statscc.WithMaxRetryDelay(time.Millisecond))
	if _, err := client.Webhooks.List(context.Background()); err != nil {
		t.Fatal(err)
	}
	if len(s.received()) != 2 {
		t.Errorf("%d requests", len(s.received()))
	}
}

func TestDoesNotRetryClientErrors(t *testing.T) {
	for _, kind := range []string{"unknown_profile", "missing_scope"} {
		status := map[string]int{"unknown_profile": 404, "missing_scope": 403}[kind]
		s := newServer(t, apiError(status, kind, now))
		if _, err := s.client().Profiles.Get(context.Background(), testProfile, nil); err == nil {
			t.Fatal("no error")
		}
		if len(s.received()) != 1 {
			t.Errorf("%s: %d requests", kind, len(s.received()))
		}
	}
}

func TestTakesMaxRetriesPerClientAndPerCall(t *testing.T) {
	s := newServer(t, apiError(503, "overloaded", now))
	client := s.client(statscc.WithMaxRetries(0))
	_, _ = client.Webhooks.List(context.Background())
	_, _ = client.Webhooks.List(context.Background(), statscc.WithMaxRetries(4))
	if len(s.received()) != 1+5 {
		t.Errorf("%d requests", len(s.received()))
	}
}

func TestRetriesATimedOutAttempt(t *testing.T) {
	var calls atomic.Int32
	s := newServer(t)
	s.Config.Handler = http.HandlerFunc(func(w http.ResponseWriter, _ *http.Request) {
		if calls.Add(1) == 1 {
			time.Sleep(300 * time.Millisecond)
		}
		w.Header().Set("Content-Type", "application/json")
		_, _ = w.Write([]byte("[]"))
	})
	if _, err := s.client(statscc.WithTimeout(100 * time.Millisecond)).Webhooks.List(context.Background()); err != nil {
		t.Fatal(err)
	}
	if calls.Load() != 2 {
		t.Errorf("%d calls", calls.Load())
	}
}

func TestReportsATimeoutOnceRetriesRunOut(t *testing.T) {
	s := newServer(t)
	s.Config.Handler = http.HandlerFunc(func(_ http.ResponseWriter, r *http.Request) {
		select {
		case <-r.Context().Done():
		case <-time.After(time.Second):
		}
	})
	client := s.client(statscc.WithTimeout(50*time.Millisecond), statscc.WithMaxRetries(0))
	_, err := client.Webhooks.List(context.Background())
	var timeout *statscc.TimeoutError
	if !errors.As(err, &timeout) || !errors.Is(err, statscc.ErrTimeout) || !errors.Is(err, statscc.ErrConnection) {
		t.Fatalf("got %v", err)
	}
	if timeout.Duration != 50*time.Millisecond || !timeout.Timeout() {
		t.Errorf("got %+v", timeout)
	}
}

func TestReportsAConnectionFailure(t *testing.T) {
	listener, err := net.Listen("tcp", "127.0.0.1:0")
	if err != nil {
		t.Fatal(err)
	}
	address := listener.Addr().String()
	_ = listener.Close()
	client := statscc.NewClient("scc_test", statscc.WithBaseURL("http://"+address), statscc.WithMaxRetries(0))
	_, err = client.Webhooks.List(context.Background())
	var connErr *statscc.ConnectionError
	if !errors.As(err, &connErr) || !errors.Is(err, statscc.ErrConnection) || errors.Is(err, statscc.ErrTimeout) {
		t.Fatalf("got %v", err)
	}
}

func TestStopsWaitingWhenTheContextEnds(t *testing.T) {
	s := newServer(t, apiError(503, "overloaded", map[string]string{"Retry-After": "30"}))
	ctx, cancel := context.WithTimeout(context.Background(), 100*time.Millisecond)
	defer cancel()
	_, err := s.client().Webhooks.List(ctx)
	if !errors.Is(err, context.DeadlineExceeded) {
		t.Fatalf("got %v", err)
	}
}

func rateHeaders(remaining string) map[string]string {
	return map[string]string{
		"X-Request-Id":        testRequestID,
		"RateLimit-Limit":     "60",
		"RateLimit-Remaining": remaining,
		"RateLimit-Reset":     "1",
		"X-Quota-Limit":       "1000",
		"X-Quota-Remaining":   remaining,
		"X-Quota-Reset":       "1800000000",
	}
}

func TestKeepsTheLatestResponseState(t *testing.T) {
	first := documented(t, "list_webhooks")
	first.header = rateHeaders("59")
	second := documented(t, "list_webhooks")
	second.header = rateHeaders("58")
	s := newServer(t, first, second)
	client := s.client()
	if client.LastResponse() != nil {
		t.Fatal("a response before any call")
	}
	if _, err := client.Webhooks.List(context.Background()); err != nil {
		t.Fatal(err)
	}
	if got := client.LastResponse(); got.Quota.Remaining != 59 || got.RateLimit.Remaining != 59 {
		t.Errorf("got %+v", got)
	}
	var meta statscc.ResponseMeta
	if _, err := client.Webhooks.List(context.Background(), statscc.WithResponse(&meta)); err != nil {
		t.Fatal(err)
	}
	last := client.LastResponse()
	if last.Quota.Remaining != 58 || meta.Quota.Remaining != 58 {
		t.Errorf("last %+v, call %+v", last, meta)
	}
	if meta.RequestID != testRequestID || meta.Status != 200 {
		t.Errorf("last %+v, call %+v", last, meta)
	}
}

func TestRecordsFailedResponsesAsTheLatestToo(t *testing.T) {
	failed := apiError(404, "unknown_profile", rateHeaders("10"))
	s := newServer(t, failed)
	client := s.client()
	var meta statscc.ResponseMeta
	if _, err := client.Profiles.Get(context.Background(), testProfile, nil, statscc.WithResponse(&meta)); err == nil {
		t.Fatal("no error")
	}
	if client.LastResponse().Status != 404 || meta.Status != 404 || meta.Quota.Remaining != 10 {
		t.Errorf("last %+v, call %+v", client.LastResponse(), meta)
	}
}

func TestIsSafeForConcurrentUse(t *testing.T) {
	s := newServer(t, documented(t, "list_webhooks"))
	client := s.client()
	errs := make(chan error, 16)
	for range 16 {
		go func() {
			_, err := client.Webhooks.List(context.Background(), statscc.WithHeader("x-n", "1"))
			errs <- err
		}()
	}
	for range 16 {
		if err := <-errs; err != nil {
			t.Error(err)
		}
	}
	if client.LastResponse() == nil {
		t.Error("no last response")
	}
}

func TestSetsNoAttemptTimeoutForZero(t *testing.T) {
	s := newServer(t)
	s.Config.Handler = http.HandlerFunc(func(w http.ResponseWriter, _ *http.Request) {
		time.Sleep(50 * time.Millisecond)
		w.Header().Set("Content-Type", "application/json")
		_, _ = w.Write([]byte("[]"))
	})
	client := s.client(statscc.WithTimeout(0), statscc.WithMaxRetries(0))
	if _, err := client.Webhooks.List(context.Background()); err != nil {
		t.Fatal(err)
	}
}

func TestFillsResponseMetaOnlyForTheCallGivenIt(t *testing.T) {
	ok := documented(t, "list_webhooks")
	ok.header = rateHeaders("59")
	s := newServer(t, ok)
	var clientWide statscc.ResponseMeta
	client := s.client(statscc.WithResponse(&clientWide))
	if _, err := client.Webhooks.List(context.Background()); err != nil {
		t.Fatal(err)
	}
	if clientWide.Status != 0 {
		t.Errorf("a client-wide WithResponse was filled: %+v", clientWide)
	}
}
