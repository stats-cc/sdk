package statscc

import (
	"net/http"
	"reflect"
	"testing"
	"time"
)

func TestRetriesRateLimitsAndServerErrorsButNotQuota(t *testing.T) {
	cases := []struct {
		status int
		kind   ErrorKind
		want   bool
	}{
		{429, KindRateLimited, true},
		{429, KindQuotaExceeded, false},
		{500, KindInternal, true},
		{503, KindOverloaded, true},
		{503, KindTimeout, true},
		{404, KindUnknownProfile, false},
		{409, KindProfileUpdateTooSoon, false},
	}
	for _, c := range cases {
		if got := isRetryableStatus(c.status, c.kind); got != c.want {
			t.Errorf("%d %s: %v", c.status, c.kind, got)
		}
	}
}

func TestBacksOffExponentiallyUpToEightSeconds(t *testing.T) {
	now := time.Now()
	var delays []time.Duration
	for attempt := 1; attempt <= 6; attempt++ {
		delay, _ := retryDelay(attempt, nil, 0, now)
		delays = append(delays, delay)
	}
	want := []time.Duration{
		500 * time.Millisecond, time.Second, 2 * time.Second, 4 * time.Second, 8 * time.Second, 8 * time.Second,
	}
	if !reflect.DeepEqual(delays, want) {
		t.Errorf("delays %v", delays)
	}
	if got, _ := retryDelay(40, nil, 0, now); got != maxBackoff {
		t.Errorf("attempt 40: %v", got)
	}
}

func TestJittersDownByAtMostAQuarter(t *testing.T) {
	now := time.Now()
	if got, _ := retryDelay(1, nil, 0.999999, now); got.Round(time.Millisecond) != 375*time.Millisecond {
		t.Errorf("got %v", got)
	}
	if got, _ := retryDelay(3, nil, 0.5, now); got != 1750*time.Millisecond {
		t.Errorf("got %v", got)
	}
}

func retryAfter(value string) http.Header {
	return http.Header{"Retry-After": {value}}
}

func TestHonorsRetryAfterSeconds(t *testing.T) {
	now := time.Now()
	for value, want := range map[string]time.Duration{"3": 3 * time.Second, "0.25": 250 * time.Millisecond, "-4": 0} {
		if got, _ := retryDelay(1, retryAfter(value), 0.5, now); got != want {
			t.Errorf("%s: %v", value, got)
		}
	}
}

func TestHonorsRetryAfterDates(t *testing.T) {
	now := time.Date(2026, 10, 21, 7, 28, 0, 0, time.UTC)
	if got, _ := parseRetryAfter(retryAfter("Wed, 21 Oct 2026 07:28:30 GMT"), now); got != 30*time.Second {
		t.Errorf("future: %v", got)
	}
	if got, ok := parseRetryAfter(retryAfter("Wed, 21 Oct 2026 07:27:00 GMT"), now); got != 0 || !ok {
		t.Errorf("past: %v %v", got, ok)
	}
}

func TestFallsBackToBackoffOnAnUnreadableRetryAfter(t *testing.T) {
	now := time.Now()
	if got, _ := retryDelay(2, retryAfter("soon"), 0, now); got != time.Second {
		t.Errorf("got %v", got)
	}
	if got, _ := retryDelay(2, http.Header{}, 0, now); got != time.Second {
		t.Errorf("got %v", got)
	}
}
