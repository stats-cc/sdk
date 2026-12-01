package statscc

import (
	"context"
	"iter"
)

// ItemsService searches marketplace items. It needs a key with the items scope.
type ItemsService struct {
	client *Client
}

// ItemsPager walks item search results a page at a time.
type ItemsPager = Pager[*ItemsEntity, ItemEntity]

// Search calls GET /v2/items: one page of items by name, type and tag. params may be nil.
func (s *ItemsService) Search(ctx context.Context, params *SearchItemsParams, opts ...Option) (*ItemsEntity, error) {
	return s.SearchPager(params, opts...).NextPage(ctx)
}

// SearchAll iterates every item the search matches, page by page.
func (s *ItemsService) SearchAll(
	ctx context.Context,
	params *SearchItemsParams,
	opts ...Option,
) iter.Seq2[ItemEntity, error] {
	return iterate(ctx, s.SearchPager(params, opts...))
}

// SearchPager walks the items a search matches a page at a time.
func (s *ItemsService) SearchPager(params *SearchItemsParams, opts ...Option) *ItemsPager {
	req, err := get("v2", "items").withParams(params)
	return newPager(s.client, req, err, opts, nextItemsPage, itemsOf)
}

// Get calls GET /v2/items/{item_id}: one item by Ubisoft's id for it.
func (s *ItemsService) Get(ctx context.Context, itemID string, opts ...Option) (*ItemEntity, error) {
	return getJSON[ItemEntity](ctx, s.client, get("v2", "items", itemID), nil, opts)
}

func nextItemsPage(page *ItemsEntity, req request) (request, bool) {
	if page == nil {
		return req, false
	}
	return nextPageNumber(page.Pagination, req)
}

func itemsOf(page *ItemsEntity) []ItemEntity {
	if page == nil {
		return nil
	}
	return page.Items
}
