package statscc

import (
	"net/http"
	"testing"
	"time"
)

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
