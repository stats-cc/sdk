package statscc

import (
	"context"
	"net/http"
)

// ConfigService reads the game concepts every other response refers to by slug: seasons, ranks, operators, maps,
// modes and platforms. It takes a key with any scopes and never counts against the quota.
type ConfigService struct {
	client *Client
}

// ConfigParams are the options of the config routes.
type ConfigParams struct {
	// Locale is the language of the display strings, a Ubisoft locale code such as fr, sent as x-locale. English when
	// empty or unsupported.
	Locale string
}

// Get calls GET /v2/config: every slug other responses use, with display strings. It is never rate limited or
// counted. params may be nil.
func (s *ConfigService) Get(ctx context.Context, params *ConfigParams, opts ...Option) (*ConfigEntity, error) {
	return call[*ConfigEntity](ctx, s.client, params.apply(get("v2", "config")), opts)
}

// Objects calls GET /v2/config/objects: every weapon and gadget, keyed by game id. It is rate limited, and a key it
// may not take, such as a revoked application's, returns an error matching [ErrPermissionDenied]. params may be nil.
func (s *ConfigService) Objects(
	ctx context.Context,
	params *ConfigParams,
	opts ...Option,
) (*ConfigObjectsEntity, error) {
	return call[*ConfigObjectsEntity](ctx, s.client, params.apply(get("v2", "config", "objects")), opts)
}

// apply sends the locale as x-locale, which the document lists as a header parameter.
func (p *ConfigParams) apply(req request) request {
	if p != nil && p.Locale != "" {
		req.header = http.Header{"X-Locale": {p.Locale}}
	}
	return req
}
