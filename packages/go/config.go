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
	var out ConfigEntity
	if err := s.client.do(ctx, params.apply(get("v2", "config")), &out, opts); err != nil {
		return nil, err
	}
	return &out, nil
}

// Objects calls GET /v2/config/objects: every weapon and gadget, keyed by game id. It is rate limited, and a key it
// may not take, such as a revoked application's, returns an error matching [ErrPermissionDenied]. params may be nil.
func (s *ConfigService) Objects(
	ctx context.Context,
	params *ConfigParams,
	opts ...Option,
) (*ConfigObjectsEntity, error) {
	var out ConfigObjectsEntity
	if err := s.client.do(ctx, params.apply(get("v2", "config", "objects")), &out, opts); err != nil {
		return nil, err
	}
	return &out, nil
}

func (p *ConfigParams) apply(req request) request {
	if p != nil && p.Locale != "" {
		req.header = http.Header{"X-Locale": {p.Locale}}
	}
	return req
}
