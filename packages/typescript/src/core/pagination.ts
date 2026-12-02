import { APIPromise } from "./api-promise.js";

/** How a list operation pages: the items on a page, and the params of the next one */
export interface Paginator<TParams, TPage, TItem> {
	fetch: (params: TParams) => APIPromise<TPage>;
	items: (page: TPage) => readonly TItem[];
	/** The params of the page after `page`, or null on the last page */
	next: (page: TPage, params: TParams) => TParams | null;
}

/** Options for collecting items across pages */
export interface ToArrayOptions {
	/** Stop once this many items are collected. Defaults to every item */
	maxItems?: number | undefined;
}

/** The `pagination` block page-numbered lists carry */
interface Pagination {
	page: number;
	total_pages: number;
}

/**
 * The promise a list method returns. Awaiting it gives the first page. Iterating it with `for await` walks every item
 * across pages, fetching each page as the previous one runs out, and `pages()` walks the pages themselves
 */
export class PagePromise<TParams, TPage, TItem> extends APIPromise<TPage> implements AsyncIterable<TItem> {
	readonly #params: TParams;
	readonly #paginator: Paginator<TParams, TPage, TItem>;

	constructor(params: TParams, paginator: Paginator<TParams, TPage, TItem>) {
		super(paginator.fetch(params).withResponse());
		this.#params = params;
		this.#paginator = paginator;
	}

	/** Every page, starting with this one */
	async *pages(): AsyncGenerator<TPage, void, undefined> {
		let params: TParams | null = this.#params;
		let page: TPage = await this;

		for (;;) {
			yield page;
			params = this.#paginator.next(page, params);
			if (params === null) return;
			page = await this.#paginator.fetch(params);
		}
	}

	async *[Symbol.asyncIterator](): AsyncGenerator<TItem, void, undefined> {
		for await (const page of this.pages()) {
			yield* this.#paginator.items(page);
		}
	}

	/** Collects items across pages into an array */
	async toArray(options: ToArrayOptions = {}): Promise<TItem[]> {
		const max = options.maxItems ?? Number.POSITIVE_INFINITY;
		const items: TItem[] = [];
		if (max <= 0) return items;

		for await (const item of this) {
			items.push(item);
			if (items.length >= max) break;
		}

		return items;
	}
}

/**
 * Next params for a page-numbered list: the page after the one asked for, until `total_pages`. Counting from the
 * request rather than the page number a response repeats back keeps every walk moving towards its end
 */
export function nextPageNumber<TParams extends { page?: number }>(
	page: { pagination: Pagination },
	params: TParams,
): TParams | null {
	const current = params.page ?? page.pagination.page;
	return current < page.pagination.total_pages ? { ...params, page: current + 1 } : null;
}
