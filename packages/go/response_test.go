package statscc_test

import (
	"context"
	"testing"
	"time"

	statscc "github.com/stats-cc/sdk/packages/go"
)

func TestReadsRateLimitAndQuotaFromTheResponse(t *testing.T) {
	s := newServer(t, captured(t, "unknown-profile"))
	var meta statscc.ResponseMeta
	_, _ = s.client().Profiles.Get(context.Background(), testProfile, nil, statscc.WithResponse(&meta))
	if meta.Status != 404 || meta.RequestID != "req_01m8str603298xp41e15vb6esd" {
		t.Errorf("status %d, request id %q", meta.Status, meta.RequestID)
	}

	if meta.RateLimit == nil || *meta.RateLimit != (statscc.RateLimit{Limit: 2, Remaining: 1, Reset: time.Second}) {
		t.Errorf("rate limit %+v", meta.RateLimit)
	}

	wantQuota := statscc.Quota{Limit: 250, Remaining: 149, ResetAt: time.Unix(1796169600, 0).UTC()}
	if meta.Quota == nil || *meta.Quota != wantQuota {
		t.Errorf("quota %+v", meta.Quota)
	}
}

func TestLeavesStateOutWhenTheResponseCarriesNone(t *testing.T) {
	s := newServer(t, captured(t, "unauthorized"))
	var meta statscc.ResponseMeta
	_, _ = s.client().Profiles.Get(context.Background(), testProfile, nil, statscc.WithResponse(&meta))
	if meta.RateLimit != nil || meta.Quota != nil {
		t.Errorf("got %+v", meta)
	}
}

func TestLeavesStateOutWhenAHeaderIsIncompleteOrUnreadable(t *testing.T) {
	answer := documented(t, "list_webhooks")
	answer.header = map[string]string{
		"RateLimit-Limit":     "60",
		"RateLimit-Remaining": "59",
		"X-Quota-Limit":       "abc",
		"X-Quota-Remaining":   "1",
		"X-Quota-Reset":       "1800000000",
	}

	s := newServer(t, answer)
	var meta statscc.ResponseMeta
	if _, err := s.client().Webhooks.List(context.Background(), statscc.WithResponse(&meta)); err != nil {
		t.Fatal(err)
	}

	if meta.RequestID != "" || meta.RateLimit != nil || meta.Quota != nil {
		t.Errorf("got %+v", meta)
	}
}
