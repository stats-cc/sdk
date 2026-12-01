package statscc

import "context"

// DistributionsService reads rank distributions. It needs a key with the leaderboards scope.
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
