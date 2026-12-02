package retry_test

import (
	"net/http"
	"reflect"
	"testing"
	"time"

	"github.com/stats-cc/sdk/packages/go/internal/retry"
)

func TestRetriesRateLimitsAndServerErrorsButNotQuota(t *testing.T) {
	cases := []struct {
		status        int
		quotaExceeded bool
		want          bool
	}{
		{429, false, true},
		{429, true, false},
		{500, false, true},
		{503, false, true},
		{404, false, false},
		{409, false, false},
	}

	for _, c := range cases {
		if got := retry.Retryable(c.status, c.quotaExceeded); got != c.want {
			t.Errorf("%d quota exceeded %v: %v", c.status, c.quotaExceeded, got)
		}
	}
}

func TestBacksOffExponentiallyUpToEightSeconds(t *testing.T) {
	now := time.Now()

	var delays []time.Duration

	for attempt := 1; attempt <= 6; attempt++ {
		delay, _ := retry.Delay(attempt, nil, 0, now)
		delays = append(delays, delay)
	}

	want := []time.Duration{
		500 * time.Millisecond, time.Second, 2 * time.Second, 4 * time.Second, 8 * time.Second, 8 * time.Second,
	}

	if !reflect.DeepEqual(delays, want) {
		t.Errorf("delays %v", delays)
	}

	if got, _ := retry.Delay(40, nil, 0, now); got != 8*time.Second {
		t.Errorf("attempt 40: %v", got)
	}
}

func TestJittersDownByAtMostAQuarter(t *testing.T) {
	now := time.Now()

	if got, _ := retry.Delay(1, nil, 0.999999, now); got.Round(time.Millisecond) != 375*time.Millisecond {
		t.Errorf("got %v", got)
	}

	if got, _ := retry.Delay(3, nil, 0.5, now); got != 1750*time.Millisecond {
		t.Errorf("got %v", got)
	}
}

func TestHonorsRetryAfterSeconds(t *testing.T) {
	now := time.Now()
	cases := map[string]time.Duration{"3": 3 * time.Second, "0.25": 250 * time.Millisecond, "-4": 0}

	for value, want := range cases {
		got, asked := retry.Delay(1, retryAfter(value), 0.5, now)
		if got != want || !asked {
			t.Errorf("%s: %v %v", value, got, asked)
		}
	}
}

func TestHonorsRetryAfterDates(t *testing.T) {
	now := time.Date(2026, 10, 21, 7, 28, 0, 0, time.UTC)

	if got, _ := retry.ParseRetryAfter(retryAfter("Wed, 21 Oct 2026 07:28:30 GMT"), now); got != 30*time.Second {
		t.Errorf("future: %v", got)
	}

	if got, ok := retry.ParseRetryAfter(retryAfter("Wed, 21 Oct 2026 07:27:00 GMT"), now); got != 0 || !ok {
		t.Errorf("past: %v %v", got, ok)
	}
}

func TestSaturatesAHugeRetryAfterAndRefusesNaN(t *testing.T) {
	if got, ok := retry.ParseRetryAfter(retryAfter("1e300"), time.Now()); !ok || got <= 0 {
		t.Errorf("huge: %v %v", got, ok)
	}

	if _, ok := retry.ParseRetryAfter(retryAfter("NaN"), time.Now()); ok {
		t.Error("NaN was read as a delay")
	}
}

func TestFallsBackToBackoffOnAnUnreadableRetryAfter(t *testing.T) {
	now := time.Now()

	if got, asked := retry.Delay(2, retryAfter("soon"), 0, now); got != time.Second || asked {
		t.Errorf("got %v %v", got, asked)
	}

	if got, asked := retry.Delay(2, http.Header{}, 0, now); got != time.Second || asked {
		t.Errorf("got %v %v", got, asked)
	}
}

func retryAfter(value string) http.Header {
	return http.Header{"Retry-After": {value}}
}
