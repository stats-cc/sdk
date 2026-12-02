package statscc_test

import (
	"encoding/json"
	"testing"

	statscc "github.com/stats-cc/sdk/packages/go"
)

func TestAStringEnumKeepsAValueItDoesNotKnow(t *testing.T) {
	var known, unknown statscc.SearchResultType
	err := json.Unmarshal([]byte(`"alias"`), &known)
	if err != nil || known != statscc.SearchResultTypeAlias || !known.Valid() {
		t.Errorf("known %q %v", known, err)
	}

	if err := json.Unmarshal([]byte(`"vanity"`), &unknown); err != nil || unknown != "vanity" || unknown.Valid() {
		t.Errorf("unknown %q %v", unknown, err)
	}

	encoded, _ := json.Marshal(unknown)
	if string(encoded) != `"vanity"` {
		t.Errorf("encoded %s", encoded)
	}
}

func TestAResponseWithANewEnumValueStillDecodes(t *testing.T) {
	var issue statscc.ValidationIssue
	body := `{"kind": "too_spicy", "message": "Too spicy", "path": ["query", "limit"]}`
	if err := json.Unmarshal([]byte(body), &issue); err != nil || issue.Kind != "too_spicy" {
		t.Errorf("issue %+v %v", issue, err)
	}
}

func TestAnExternalBanFromAProviderItDoesNotKnowStillDecodes(t *testing.T) {
	var known, unknown statscc.ExternalBanEntity
	body := `{"provider": "reputation", "reason": "cheating", "created_at": "2025-05-20T08:30:00Z", "source": null}`
	if err := json.Unmarshal([]byte(body), &known); err != nil {
		t.Fatal(err)
	}

	if known.Provider != "reputation" || known.Source != nil {
		t.Errorf("known %+v", known)
	}

	body = `{"provider": "fairfight", "reason": "aimbot", "created_at": "2025-05-20T08:30:00Z"}`
	if err := json.Unmarshal([]byte(body), &unknown); err != nil {
		t.Fatal(err)
	}

	if unknown.Provider != "fairfight" || unknown.Reason != "aimbot" {
		t.Errorf("unknown %+v", unknown)
	}
}

func TestALeaderboardValueIsACountOrARate(t *testing.T) {
	var entry statscc.LeaderboardEntryEntity
	if err := json.Unmarshal([]byte(`{"value": 4120}`), &entry); err != nil || entry.Value != 4120 {
		t.Errorf("count %v %v", entry.Value, err)
	}

	if err := json.Unmarshal([]byte(`{"value": 1.37}`), &entry); err != nil || entry.Value != 1.37 {
		t.Errorf("rate %v %v", entry.Value, err)
	}
}

func TestAWebhookIDIsTheStringTheAPISent(t *testing.T) {
	var endpoint statscc.WebhookEntity
	body := `{"id": "wh_01jcq7w8zk5m3n4p6r8t0v2x4z", "url": "https://example.com/hook", "events": ["match.ended"],` +
		` "status": "enabled", "subscriptions": 3}`
	if err := json.Unmarshal([]byte(body), &endpoint); err != nil {
		t.Fatal(err)
	}

	if endpoint.ID != testWebhook {
		t.Errorf("id %q", endpoint.ID)
	}

	var odd statscc.WebhookEntity
	err := json.Unmarshal([]byte(`{"id": "WH_01JCQ7W8ZK5M3N4P6R8T0V2X4Z"}`), &odd)
	if err != nil || odd.ID != "WH_01JCQ7W8ZK5M3N4P6R8T0V2X4Z" {
		t.Errorf("an id in another form: %q %v", odd.ID, err)
	}
}
