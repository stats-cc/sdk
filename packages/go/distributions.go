package statscc

import "context"

// DistributionsService reads rank distributions and the Community Wrapped. It needs a key with the leaderboards scope.
type DistributionsService struct {
	client *Client
}

// GetRanks calls GET /v2/distributions/ranks: how many ranked players hold each rank in a season. params may be nil.
func (s *DistributionsService) GetRanks(
	ctx context.Context,
	params *GetRankDistributionParams,
	opts ...Option,
) (*RankDistributionEntity, error) {
	req := get("v2", "distributions", "ranks").withParams(params)
	return call[*RankDistributionEntity](ctx, s.client, req, opts)
}

// GetWrapped calls GET /v2/distributions/wrapped: the whole Siege community's stats.cc Wrapped, its year in review.
func (s *DistributionsService) GetWrapped(ctx context.Context, opts ...Option) (*WrappedCommunity, error) {
	return call[*WrappedCommunity](ctx, s.client, get("v2", "distributions", "wrapped"), opts)
}
