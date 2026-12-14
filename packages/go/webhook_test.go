package statscc_test

import (
	"bytes"
	"context"
	"crypto/hmac"
	"crypto/sha256"
	"encoding/base64"
	"encoding/json"
	"errors"
	"io"
	"net/http"
	"net/http/httptest"
	"strconv"
	"strings"
	"testing"
	"time"

	statscc "github.com/stats-cc/sdk/packages/go"
)

const (
	eventID   = "evt_01k7ddbv88astb5ehs3ajegjxr"
	timestamp = int64(1_800_000_000)
)

var at = time.Unix(timestamp, 0)

func secretFor(seed byte) string {
	return "whsec_" + base64.StdEncoding.EncodeToString(bytes.Repeat([]byte{seed}, 24))
}

func sign(secret, id string, ts int64, body []byte) string {
	key, _ := base64.StdEncoding.DecodeString(strings.TrimPrefix(secret, "whsec_"))
	mac := hmac.New(sha256.New, key)
	mac.Write([]byte(id + "." + strconv.FormatInt(ts, 10) + "."))
	mac.Write(body)
	return "v1," + base64.StdEncoding.EncodeToString(mac.Sum(nil))
}

func signedHeader(body []byte, secrets ...string) http.Header {
	var signatures []string

	for _, secret := range secrets {
		signatures = append(signatures, sign(secret, eventID, timestamp, body))
	}

	header := http.Header{}
	header.Set("webhook-id", eventID)
	header.Set("webhook-timestamp", strconv.FormatInt(timestamp, 10))
	header.Set("webhook-signature", strings.Join(signatures, " "))
	return header
}

func mustWebhook(t *testing.T, secrets ...string) *statscc.Webhook {
	t.Helper()
	webhook, err := statscc.NewWebhook(secrets...)
	if err != nil {
		t.Fatal(err)
	}

	return webhook
}

func verificationReason(t *testing.T, err, reason error) {
	t.Helper()
	var verifyErr *statscc.WebhookVerificationError
	if !errors.As(err, &verifyErr) || !errors.Is(err, reason) {
		t.Fatalf("got %v, want %v", err, reason)
	}
}

func TestPassesTheStandardWebhooksReferenceVector(t *testing.T) {
	webhook := mustWebhook(t, "whsec_MfKQ9r8GKYqrTwjUPD8ILPZIo2LaLaSw")
	header := http.Header{
		"Webhook-Id":        {"msg_p5jXN8AQM9LWM0D4loKWxJek"},
		"Webhook-Timestamp": {"1614265330"},
		"Webhook-Signature": {"v1,g0hM9SsE+OTPJTGt/tmIKtSyZlE3uFJELVlNIOLJ1OE="},
	}

	when := time.Unix(1614265330, 0)
	if err := webhook.VerifySignatureAt([]byte(`{"test": 2432232314}`), header, when); err != nil {
		t.Fatal(err)
	}

	err := webhook.VerifySignatureAt([]byte(`{"test": 2432232315}`), header, when)
	verificationReason(t, err, statscc.ErrWebhookNoMatchingSignature)
}

func TestReturnsATypedMatchEndedEvent(t *testing.T) {
	secret := secretFor(1)
	body := webhookBody(t, "match-ended")
	event, err := mustWebhook(t, secret).VerifyAt(body, signedHeader(body, secret), at)
	if err != nil {
		t.Fatal(err)
	}

	data, ok := event.Data.(*statscc.MatchEndedData)
	if !ok || event.ID != eventID || event.Type != statscc.WebhookEventMatchEnded {
		t.Fatalf("got %+v", event)
	}

	if data.Map != "club-house" || data.Scores[0] != 4 || *data.Profiles[0].RankPointsChange != 46 {
		t.Errorf("got %+v", data)
	}

	if !event.CreatedAt.Equal(time.Date(2026, 11, 12, 20, 14, 3, 0, time.UTC)) {
		t.Errorf("created at %v", event.CreatedAt)
	}
}

func TestReadsTheQueueAndRankEachProfilesGameCountedToward(t *testing.T) {
	secret := secretFor(1)
	body := webhookBody(t, "match-ended-ranked-solo")
	event, err := mustWebhook(t, secret).VerifyAt(body, signedHeader(body, secret), at)
	if err != nil {
		t.Fatal(err)
	}

	data, ok := event.Data.(*statscc.MatchEndedData)
	if !ok || data.Mode != "ranked-bomb" || *data.Datacenter != "east-us" || *data.EndReason != "finished" {
		t.Fatalf("got %+v", event.Data)
	}

	solo := data.Profiles[0]
	if *solo.Mode != "ranked-solo-bomb" || *solo.Playlist != "ranked-solo" || *solo.Rank != "v7-gold-ii" ||
		*solo.RankPoints != 2840 {
		t.Errorf("the Ranked Solo/Duo entry decoded as %+v", solo)
	}

	if *data.Profiles[1].Mode != "ranked-bomb" || *data.Profiles[1].Playlist != "ranked" {
		t.Errorf("the Ranked entry decoded as %+v", data.Profiles[1])
	}
}

func TestLeavesTheQueueFieldsUnsetInAnEventSentBeforeTheyExisted(t *testing.T) {
	var event statscc.WebhookEvent
	if err := json.Unmarshal(webhookBody(t, "match-ended"), &event); err != nil {
		t.Fatal(err)
	}

	data := event.Data.(*statscc.MatchEndedData)
	if data.Datacenter != nil || data.EndReason != nil {
		t.Errorf("got %+v", data)
	}

	if played := data.Profiles[0]; played.Mode != nil || played.Playlist != nil || played.Rank != nil ||
		played.RankPoints != nil {
		t.Errorf("got %+v", played)
	}
}

func TestReturnsATypedProfileUpdatedEvent(t *testing.T) {
	secret := secretFor(1)
	body := webhookBody(t, "profile-updated")
	event, err := mustWebhook(t, secret).VerifyAt(body, signedHeader(body, secret), at)
	if err != nil {
		t.Fatal(err)
	}

	data, ok := event.Data.(*statscc.ProfileUpdatedData)
	if !ok || data.Username != "player-c" || *data.Level != 312 || data.Ranks[0].RankPoints != 4820 {
		t.Fatalf("got %+v", event.Data)
	}

	if solo := data.Ranks[1]; solo.Playlist != "ranked-solo" || solo.Rank != "v7-diamond-iii" {
		t.Errorf("the Ranked Solo/Duo entry decoded as %+v", solo)
	}
}

func TestLeavesLevelAndRankPointsChangeUnsetWhenAbsent(t *testing.T) {
	var profile statscc.WebhookEvent
	body := bytes.Replace(webhookBody(t, "profile-updated"), []byte(`"level": 312,`), nil, 1)
	if err := json.Unmarshal(body, &profile); err != nil {
		t.Fatal(err)
	}

	if level := profile.Data.(*statscc.ProfileUpdatedData).Level; level != nil {
		t.Errorf("level %v", *level)
	}

	var ended statscc.WebhookEvent
	if err := json.Unmarshal([]byte(delivery(t, "match-ended").Body), &ended); err != nil {
		t.Fatal(err)
	}

	data := ended.Data.(*statscc.MatchEndedData)
	if data.Mode != "unranked-bomb" || data.Scores[data.Profiles[0].Team] != 4 {
		t.Errorf("got %+v", data)
	}

	for _, played := range data.Profiles {
		if played.RankPointsChange != nil {
			t.Errorf("rank points change %v", *played.RankPointsChange)
		}
	}
}

func TestKeepsUnknownEventTypesAsJSON(t *testing.T) {
	secret := secretFor(1)
	body := []byte(`{"id":"` + eventID + `","type":"match.started","created_at":"2026-11-12T20:14:03Z","data":{"x":1}}`)
	event, err := mustWebhook(t, secret).VerifyAt(body, signedHeader(body, secret), at)
	if err != nil {
		t.Fatal(err)
	}

	unknown, ok := event.Data.(*statscc.UnknownEventData)
	if !ok || unknown.Type != "match.started" || string(unknown.Raw) != `{"x":1}` {
		t.Fatalf("got %+v", event.Data)
	}

	encoded, err := json.Marshal(event)
	if err != nil || !jsonEqual(t, encoded, body) {
		t.Errorf("round trip %s, %v", encoded, err)
	}
}

func TestAcceptsAnyOfSeveralSignaturesAsSentDuringASecretRoll(t *testing.T) {
	oldSecret, newSecret := secretFor(1), secretFor(2)
	body := webhookBody(t, "match-ended")
	header := signedHeader(body, newSecret, oldSecret)

	for _, secret := range []string{oldSecret, newSecret} {
		if _, err := mustWebhook(t, secret).VerifyAt(body, header, at); err != nil {
			t.Errorf("%s: %v", secret, err)
		}
	}
}

func TestAcceptsSeveralSecretsOnTheReceivingSide(t *testing.T) {
	oldSecret, newSecret := secretFor(1), secretFor(2)
	body := webhookBody(t, "match-ended")

	for _, signer := range []string{oldSecret, newSecret} {
		if _, err := mustWebhook(t, newSecret, oldSecret).VerifyAt(body, signedHeader(body, signer), at); err != nil {
			t.Errorf("signed with %s: %v", signer, err)
		}
	}
}

func TestIgnoresSignatureVersionsItDoesNotKnow(t *testing.T) {
	secret := secretFor(1)
	body := webhookBody(t, "match-ended")
	header := signedHeader(body, secret)
	valid := header.Get("webhook-signature")
	header.Set("webhook-signature", "v2,"+strings.TrimPrefix(valid, "v1,")+" v1,bm90IGl0 "+valid)
	if _, err := mustWebhook(t, secret).VerifyAt(body, header, at); err != nil {
		t.Fatal(err)
	}

	header.Set("webhook-signature", "v2,"+strings.TrimPrefix(valid, "v1,"))
	_, err := mustWebhook(t, secret).VerifyAt(body, header, at)
	verificationReason(t, err, statscc.ErrWebhookNoMatchingSignature)
}

func TestAcceptsASecretWithoutThePrefix(t *testing.T) {
	secret := secretFor(1)
	body := webhookBody(t, "match-ended")
	webhook := mustWebhook(t, strings.TrimPrefix(secret, "whsec_"))
	if _, err := webhook.VerifyAt(body, signedHeader(body, secret), at); err != nil {
		t.Fatal(err)
	}
}

func TestRefusesARequestMissingAHeader(t *testing.T) {
	secret := secretFor(1)
	body := webhookBody(t, "match-ended")

	for _, name := range []string{"webhook-id", "webhook-timestamp", "webhook-signature"} {
		header := signedHeader(body, secret)
		header.Del(name)
		_, err := mustWebhook(t, secret).VerifyAt(body, header, at)
		verificationReason(t, err, statscc.ErrWebhookMissingHeader)
		var verifyErr *statscc.WebhookVerificationError
		if errors.As(err, &verifyErr); verifyErr.Header != name {
			t.Errorf("header %q, want %q", verifyErr.Header, name)
		}
	}
}

func TestRefusesATimestampOutsideTheTolerance(t *testing.T) {
	secret := secretFor(1)
	body := webhookBody(t, "match-ended")
	header := signedHeader(body, secret)
	webhook := mustWebhook(t, secret)
	if _, err := webhook.VerifyAt(body, header, at.Add(5*time.Minute)); err != nil {
		t.Errorf("at the edge of the tolerance: %v", err)
	}

	_, err := webhook.VerifyAt(body, header, at.Add(5*time.Minute+time.Second))
	verificationReason(t, err, statscc.ErrWebhookTimestampTooOld)
	_, err = webhook.VerifyAt(body, header, at.Add(-5*time.Minute-time.Second))
	verificationReason(t, err, statscc.ErrWebhookTimestampTooNew)
	if _, err := webhook.WithTolerance(time.Hour).VerifyAt(body, header, at.Add(30*time.Minute)); err != nil {
		t.Errorf("with an hour of tolerance: %v", err)
	}

	header.Set("webhook-timestamp", "soon")
	_, err = webhook.VerifyAt(body, header, at)
	verificationReason(t, err, statscc.ErrWebhookInvalidTimestamp)
}

func TestRefusesASignatureOverAChangedTimestamp(t *testing.T) {
	secret := secretFor(1)
	body := webhookBody(t, "match-ended")
	header := signedHeader(body, secret)
	header.Set("webhook-timestamp", strconv.FormatInt(timestamp+1, 10))
	_, err := mustWebhook(t, secret).VerifyAt(body, header, at)
	verificationReason(t, err, statscc.ErrWebhookNoMatchingSignature)
}

func TestRefusesTheWrongSecretAndAChangedBody(t *testing.T) {
	secret := secretFor(1)
	body := webhookBody(t, "match-ended")
	_, err := mustWebhook(t, secretFor(2)).VerifyAt(body, signedHeader(body, secret), at)
	verificationReason(t, err, statscc.ErrWebhookNoMatchingSignature)
	tampered := bytes.Replace(body, []byte(`"kills": 3`), []byte(`"kills": 30`), 1)
	_, err = mustWebhook(t, secret).VerifyAt(tampered, signedHeader(body, secret), at)
	verificationReason(t, err, statscc.ErrWebhookNoMatchingSignature)
}

func TestReportsAVerifiedBodyThatIsNotAnEvent(t *testing.T) {
	secret := secretFor(1)
	body := []byte("not json")
	_, err := mustWebhook(t, secret).VerifyAt(body, signedHeader(body, secret), at)
	verificationReason(t, err, statscc.ErrWebhookInvalidPayload)
}

func TestRejectsAMalformedSecret(t *testing.T) {
	for _, secrets := range [][]string{nil, {"whsec_not base64!"}, {"whsec_"}} {
		var configErr *statscc.ConfigError
		if _, err := statscc.NewWebhook(secrets...); !errors.As(err, &configErr) {
			t.Errorf("%v: %v", secrets, err)
		}
	}
}

func TestReadsHeadersCaseInsensitivelyFromAHandBuiltMap(t *testing.T) {
	secret := secretFor(1)
	body := webhookBody(t, "match-ended")
	signed := signedHeader(body, secret)
	header := http.Header{
		"webhook-id":        {signed.Get("Webhook-Id")},
		"WEBHOOK-TIMESTAMP": {signed.Get("Webhook-Timestamp")},
		"webhook-signature": {signed.Get("Webhook-Signature")},
	}

	if _, err := mustWebhook(t, secret).VerifyAt(body, header, at); err != nil {
		t.Fatal(err)
	}
}

func TestVerifiesFromTheClientAgainstTheCurrentTime(t *testing.T) {
	secret := secretFor(1)
	body := webhookBody(t, "match-ended")
	header := http.Header{}
	header.Set("webhook-id", eventID)
	header.Set("webhook-timestamp", strconv.FormatInt(time.Now().Unix(), 10))
	header.Set("webhook-signature", sign(secret, eventID, time.Now().Unix(), body))
	client := statscc.NewClient("", statscc.WithoutAPIKey())
	if _, err := client.Webhooks.Verify(body, header, secret); err != nil {
		t.Fatal(err)
	}

	header.Set("webhook-timestamp", strconv.FormatInt(time.Now().Add(-time.Hour).Unix(), 10))
	if _, err := statscc.VerifyWebhook(body, header, secret); !errors.Is(err, statscc.ErrWebhookTimestampTooOld) {
		t.Errorf("a stale request: %v", err)
	}
}

func TestTheHandlerAnswersEachOutcome(t *testing.T) {
	secret := secretFor(1)
	body := webhookBody(t, "match-ended")
	now := time.Now().Unix()
	signed := func(payload []byte) *http.Request {
		r := httptest.NewRequest(http.MethodPost, "/webhooks/statscc", bytes.NewReader(payload))
		r.Header.Set("webhook-id", eventID)
		r.Header.Set("webhook-timestamp", strconv.FormatInt(now, 10))
		r.Header.Set("webhook-signature", sign(secret, eventID, now, payload))
		return r
	}

	var received []*statscc.WebhookEvent
	failing := false
	handler := mustWebhook(t, secret).Handler(func(_ context.Context, event *statscc.WebhookEvent) error {
		if failing {
			return errors.New("queue is down")
		}

		received = append(received, event)
		return nil
	})

	cases := []struct {
		name    string
		request *http.Request
		failing bool
		want    int
	}{
		{"verified", signed(body), false, http.StatusNoContent},
		{"tampered", func() *http.Request {
			r := signed(body)
			r.Body = io.NopCloser(bytes.NewReader(bytes.Replace(body, []byte("9"), []byte("8"), 1)))
			return r
		}(), false, http.StatusBadRequest},
		{"unsigned", httptest.NewRequest(http.MethodPost, "/", bytes.NewReader(body)), false, http.StatusBadRequest},
		{"handler failed", signed(body), true, http.StatusInternalServerError},
		{"too large", signed(bytes.Repeat([]byte(" "), 2<<20)), false, http.StatusRequestEntityTooLarge},
	}

	for _, c := range cases {
		failing = c.failing
		recorder := httptest.NewRecorder()
		handler.ServeHTTP(recorder, c.request)
		if recorder.Code != c.want {
			t.Errorf("%s: %d, want %d", c.name, recorder.Code, c.want)
		}
	}

	if len(received) != 1 || received[0].ID != eventID {
		t.Errorf("received %v", received)
	}
}

func TestVerifiesEachDeliveryCapturedFromTheWebhooksService(t *testing.T) {
	for name, eventType := range map[string]statscc.WebhookEventType{
		"match-ended":     statscc.WebhookEventMatchEnded,
		"profile-updated": statscc.WebhookEventProfileUpdated,
	} {
		sent := delivery(t, name)
		webhook := mustWebhook(t, sent.Secret)
		event, err := webhook.VerifyAt([]byte(sent.Body), sent.Header, sent.SignedAt)
		if err != nil {
			t.Fatalf("%s: %v", name, err)
		}

		if event.Type != eventType || string(event.ID) != sent.Header.Get("webhook-id") {
			t.Errorf("%s: got %+v", name, event)
		}

		if err := webhook.VerifySignatureAt([]byte(sent.Body), sent.Header, sent.SignedAt); err != nil {
			t.Errorf("%s: %v", name, err)
		}
	}
}

func TestRefusesACapturedDeliveryOnceItsBodyChanges(t *testing.T) {
	sent := delivery(t, "profile-updated")
	body := strings.Replace(sent.Body, `"level":122`, `"level":123`, 1)
	_, err := mustWebhook(t, sent.Secret).VerifyAt([]byte(body), sent.Header, sent.SignedAt)
	verificationReason(t, err, statscc.ErrWebhookNoMatchingSignature)
}
