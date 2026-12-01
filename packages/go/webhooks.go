package statscc

import (
	"context"
	"iter"
	"net/http"
)

// WebhooksService lists the application's webhook endpoints and verifies the requests they receive. Listing and the
// subscription routes under Profiles need a secret key with the webhooks scope and never count against the quota.
// Verifying needs no key.
type WebhooksService struct {
	client *Client
	// Profiles manages the profiles subscribed to an endpoint.
	Profiles *WebhookProfilesService
}

// List calls GET /v2/webhooks: the application's endpoints.
func (s *WebhooksService) List(ctx context.Context, opts ...Option) ([]WebhookEntity, error) {
	return getList[WebhookEntity](ctx, s.client, get("v2", "webhooks"), nil, opts)
}

// Verify checks a webhook request's signature against one or more secrets, with the default 5 minute tolerance, and
// returns its event. Pass the raw body, before any JSON parsing, and every secret valid while rolling one. For
// another tolerance, use a [Webhook].
func (s *WebhooksService) Verify(payload []byte, header http.Header, secrets ...string) (*WebhookEvent, error) {
	return VerifyWebhook(payload, header, secrets...)
}

// WebhookProfilesService manages the profiles subscribed to a webhook endpoint, named by the [WebhookID] that
// [WebhooksService.List] gives it. No call counts against the quota. An id of another form returns an error matching
// [ErrValidation], with an invalid_id issue.
type WebhookProfilesService struct {
	client *Client
}

// WebhookProfilesPager walks an endpoint's subscriptions a page at a time.
type WebhookProfilesPager = Pager[*WebhookProfilesPageEntity, WebhookProfileEntity]

// List calls GET /v2/webhooks/{webhook_id}/profiles: one page of subscribed profiles, ordered by profile id. params
// may be nil.
func (s *WebhookProfilesService) List(
	ctx context.Context,
	webhookID WebhookID,
	params *ListWebhookProfilesParams,
	opts ...Option,
) (*WebhookProfilesPageEntity, error) {
	return s.ListPager(webhookID, params, opts...).NextPage(ctx)
}

// ListAll iterates every profile subscribed to an endpoint, following next_cursor until it is null.
func (s *WebhookProfilesService) ListAll(
	ctx context.Context,
	webhookID WebhookID,
	opts ...Option,
) iter.Seq2[WebhookProfileEntity, error] {
	return iterate(ctx, s.ListPager(webhookID, nil, opts...))
}

// ListPager walks an endpoint's subscriptions a page at a time, starting at params.Cursor when set.
func (s *WebhookProfilesService) ListPager(
	webhookID WebhookID,
	params *ListWebhookProfilesParams,
	opts ...Option,
) *WebhookProfilesPager {
	req, err := webhookProfilesPath(webhookID).withParams(params)
	return newPager(s.client, req, err, opts, nextWebhookProfilesPage, webhookProfilesOf)
}

// Add calls PUT /v2/webhooks/{webhook_id}/profiles: it subscribes 1 to 100 profiles. Passing the application's
// subscription cap returns an error matching [KindSubscriptionLimitReached] and adds none, and an endpoint the
// application does not own one matching [KindUnknownWebhook].
func (s *WebhookProfilesService) Add(
	ctx context.Context,
	webhookID WebhookID,
	body WebhookProfilesBody,
	opts ...Option,
) (*WebhookProfilesAddedEntity, error) {
	req := webhookProfilesPath(webhookID)
	req.method, req.body = http.MethodPut, body
	var out WebhookProfilesAddedEntity
	if err := s.client.do(ctx, req, &out, opts); err != nil {
		return nil, err
	}
	return &out, nil
}

// Remove calls DELETE /v2/webhooks/{webhook_id}/profiles: it unsubscribes 1 to 100 profiles.
func (s *WebhookProfilesService) Remove(
	ctx context.Context,
	webhookID WebhookID,
	body WebhookProfilesBody,
	opts ...Option,
) (*WebhookProfilesRemovedEntity, error) {
	req := webhookProfilesPath(webhookID)
	req.method, req.body = http.MethodDelete, body
	var out WebhookProfilesRemovedEntity
	if err := s.client.do(ctx, req, &out, opts); err != nil {
		return nil, err
	}
	return &out, nil
}

func webhookProfilesPath(webhookID WebhookID) request {
	return get("v2", "webhooks", string(webhookID), "profiles")
}

func webhookProfilesOf(page *WebhookProfilesPageEntity) []WebhookProfileEntity {
	if page == nil {
		return nil
	}
	return page.Profiles
}
