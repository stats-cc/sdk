package statscc

import (
	"context"
	"net/http"
)

// MatchesService reads matches. It needs a key with the matches scope.
type MatchesService struct {
	client *Client
}

// Get calls GET /v2/matches/{match_id}: one match with its rounds and every participating profile.
func (s *MatchesService) Get(ctx context.Context, matchID string, opts ...Option) (*MatchDetailsEntity, error) {
	var out MatchDetailsEntity
	if err := s.client.do(ctx, get("v2", "matches", matchID), &out, opts); err != nil {
		return nil, err
	}
	return &out, nil
}

// Batch calls POST /v2/matches/batch: a minimal view of up to 10 matches. It counts once against the quota, whatever
// the number of ids. An application restricted to certain profiles is refused the whole batch when any match has
// none of them.
func (s *MatchesService) Batch(
	ctx context.Context,
	body BatchMatchesBody,
	opts ...Option,
) ([]MinimalMatchEntity, error) {
	var out []MinimalMatchEntity
	req := request{method: http.MethodPost, path: []string{"v2", "matches", "batch"}, body: body}
	if err := s.client.do(ctx, req, &out, opts); err != nil {
		return nil, err
	}
	return out, nil
}

// ListRecent calls GET /v2/matches/recent: the most recent ranked and quick match games. An application restricted
// to certain profiles is refused.
func (s *MatchesService) ListRecent(ctx context.Context, opts ...Option) ([]MatchDetailsEntity, error) {
	var out []MatchDetailsEntity
	if err := s.client.do(ctx, get("v2", "matches", "recent"), &out, opts); err != nil {
		return nil, err
	}
	return out, nil
}
