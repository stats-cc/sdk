package statscc

import (
	"context"
	"iter"
	"strconv"
)

// defaultMatchesLimit is how many matches the API returns per page when limit is not set.
const defaultMatchesLimit = 20

// Pager walks a list a page at a time:
//
//	pager := client.Items.SearchPager(&statscc.SearchItemsParams{Name: statscc.Ptr("black ice")})
//	for pager.More() {
//		page, err := pager.NextPage(ctx)
//		if err != nil {
//			return err
//		}
//		fmt.Println(len(page.Items))
//	}
//
// Each page is a request, and outside the webhook routes counts against the quota, so cap long walks. A Pager is
// not safe for concurrent use.
type Pager[Page, Item any] struct {
	client *Client
	req    request
	opts   []Option
	// next returns the request for the page after page, and whether there is one.
	next  func(page Page, req request) (request, bool)
	items func(page Page) []Item
	done  bool
}

func newPager[Page, Item any](
	client *Client,
	req request,
	opts []Option,
	next func(Page, request) (request, bool),
	items func(Page) []Item,
) *Pager[Page, Item] {
	return &Pager[Page, Item]{client: client, req: req, opts: opts, next: next, items: items}
}

// More reports whether there is a page left to fetch.
func (p *Pager[Page, Item]) More() bool {
	return !p.done
}

// NextPage fetches the next page. After an error, More reports false. Called once More reports false, it returns a
// [*ConfigError].
func (p *Pager[Page, Item]) NextPage(ctx context.Context) (Page, error) {
	var page Page
	if p.done {
		return page, &ConfigError{Message: "NextPage called after the last page"}
	}

	if err := p.client.do(ctx, p.req, &page, p.opts); err != nil {
		p.done = true
		return page, err
	}

	var more bool
	p.req, more = p.next(page, p.req)
	p.done = !more
	return page, nil
}

// iterate iterates every item across pages, fetching each page as the previous one runs out, and stops at the first
// error, which it yields. Each range over it starts again from the pager's first page.
func iterate[Page, Item any](ctx context.Context, p *Pager[Page, Item]) iter.Seq2[Item, error] {
	return func(yield func(Item, error) bool) {
		pager := *p

		for pager.More() {
			page, err := pager.NextPage(ctx)
			if err != nil {
				var zero Item
				yield(zero, err)
				return
			}

			for _, item := range pager.items(page) {
				if !yield(item, nil) {
					return
				}
			}
		}
	}
}

// Collect gathers up to maxItems items from an iterator such as [ItemsService.SearchAll], stopping as soon as it has
// them, or at the first error. A maxItems of 0 or less collects every item.
func Collect[T any](seq iter.Seq2[T, error], maxItems int) ([]T, error) {
	var out []T

	for item, err := range seq {
		if err != nil {
			return out, err
		}

		out = append(out, item)
		if maxItems > 0 && len(out) >= maxItems {
			break
		}
	}

	return out, nil
}

// nextPageNumber advances page until pagination.total_pages, for items and leaderboards. It also stops at a page
// behind the one asked for, so a server that ignores page cannot hold a walk in a loop.
func nextPageNumber(pagination PaginationEntity, req request) (request, bool) {
	asked, err := strconv.ParseInt(req.query.Get("page"), 10, 64)
	if err != nil {
		asked = 1
	}

	if int64(pagination.Page) >= pagination.TotalPages || int64(pagination.Page) < asked {
		return req, false
	}

	return req.withQueryValue("page", strconv.FormatInt(int64(pagination.Page)+1, 10)), true
}

// nextMatchesPage passes the last match's id as before, and stops at a page shorter than limit.
func nextMatchesPage(page []ProfileMatchEntity, req request) (request, bool) {
	limit := defaultMatchesLimit
	if value, err := strconv.Atoi(req.query.Get("limit")); err == nil {
		limit = value
	}

	if len(page) == 0 || len(page) < limit {
		return req, false
	}

	return req.withQueryValue("before", page[len(page)-1].ID), true
}

// nextWebhookProfilesPage follows next_cursor until it is null.
func nextWebhookProfilesPage(page *WebhookProfilesPageEntity, req request) (request, bool) {
	if page == nil || page.NextCursor == nil {
		return req, false
	}

	return req.withQueryValue("cursor", *page.NextCursor), true
}
