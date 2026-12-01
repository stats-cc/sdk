package statscc

import (
	"net/http"
	"net/url"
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
		delays = append(delays, retryDelay(attempt, nil, 0, now))
	}
	want := []time.Duration{500 * time.Millisecond, time.Second, 2 * time.Second, 4 * time.Second, 8 * time.Second, 8 * time.Second}
	if !reflect.DeepEqual(delays, want) {
		t.Errorf("delays %v", delays)
	}
	if got := retryDelay(40, nil, 0, now); got != maxBackoff {
		t.Errorf("attempt 40: %v", got)
	}
}

func TestJittersDownByAtMostAQuarter(t *testing.T) {
	now := time.Now()
	if got := retryDelay(1, nil, 0.999999, now); got.Round(time.Millisecond) != 375*time.Millisecond {
		t.Errorf("got %v", got)
	}
	if got := retryDelay(3, nil, 0.5, now); got != 1750*time.Millisecond {
		t.Errorf("got %v", got)
	}
}

func retryAfter(value string) http.Header {
	return http.Header{"Retry-After": {value}}
}

func TestHonorsRetryAfterSeconds(t *testing.T) {
	now := time.Now()
	for value, want := range map[string]time.Duration{"3": 3 * time.Second, "0.25": 250 * time.Millisecond, "-4": 0} {
		if got := retryDelay(1, retryAfter(value), 0.5, now); got != want {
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
	if got := retryDelay(2, retryAfter("soon"), 0, now); got != time.Second {
		t.Errorf("got %v", got)
	}
	if got := retryDelay(2, http.Header{}, 0, now); got != time.Second {
		t.Errorf("got %v", got)
	}
}

func TestEncodesQueriesLikeTheOtherSDKs(t *testing.T) {
	type params struct {
		Name    *string  `form:"name,omitempty"`
		Tags    []string `form:"tags,omitempty"`
		Page    *int32   `form:"page,omitempty"`
		Flag    bool     `form:"flag"`
		Missing *int32   `form:"missing,omitempty"`
		Skipped string   `form:"-"`
	}
	name, page := "black ice", int32(2)
	got, err := encodeQuery(&params{Name: &name, Tags: []string{"Y8S3,Y8S4", "rarity_legendary"}, Page: &page})
	if err != nil {
		t.Fatal(err)
	}
	want := url.Values{"name": {"black ice"}, "tags": {"Y8S3,Y8S4", "rarity_legendary"}, "page": {"2"}, "flag": {"false"}}
	if !reflect.DeepEqual(got, want) {
		t.Errorf("got %v", got)
	}
	if got, err := encodeQuery((*params)(nil)); err != nil || len(got) != 0 {
		t.Errorf("nil params: %v %v", got, err)
	}
}

func TestEncodesPathSegments(t *testing.T) {
	got, err := buildURL("https://api.stats.cc/siege/", get("v2", "profiles", "pc", "Some Name/1"))
	if err != nil {
		t.Fatal(err)
	}
	if got != "https://api.stats.cc/siege/v2/profiles/pc/Some%20Name%2F1" {
		t.Errorf("got %s", got)
	}
}

func TestReadsRateLimitAndQuota(t *testing.T) {
	meta := newResponseMeta(200, http.Header{
		"X-Request-Id":        {"req_01jcq7w8zk5m3n4p6r8t0v2x4z"},
		"Ratelimit-Limit":     {"60"},
		"Ratelimit-Remaining": {"59"},
		"Ratelimit-Reset":     {"1"},
		"X-Quota-Limit":       {"10000"},
		"X-Quota-Remaining":   {"9000"},
		"X-Quota-Reset":       {"1800000000"},
	})
	if meta.RequestID != "req_01jcq7w8zk5m3n4p6r8t0v2x4z" {
		t.Errorf("request id %q", meta.RequestID)
	}
	if *meta.RateLimit != (RateLimit{Limit: 60, Remaining: 59, Reset: time.Second}) {
		t.Errorf("rate limit %+v", meta.RateLimit)
	}
	if *meta.Quota != (Quota{Limit: 10000, Remaining: 9000, ResetAt: time.Unix(1800000000, 0).UTC()}) {
		t.Errorf("quota %+v", meta.Quota)
	}
}

func TestLeavesStateOutWhenAHeaderIsMissingOrInvalid(t *testing.T) {
	meta := newResponseMeta(200, http.Header{
		"Ratelimit-Limit":     {"60"},
		"Ratelimit-Remaining": {"59"},
		"X-Quota-Limit":       {"abc"},
	})
	if meta.RequestID != "" || meta.RateLimit != nil || meta.Quota != nil {
		t.Errorf("got %+v", meta)
	}
}
