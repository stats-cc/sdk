import type { APIPromise } from "../core/api-promise.js";
import { nextPageNumber, PagePromise } from "../core/pagination.js";
import type { RequestOptions } from "../core/request.js";
import type { ItemEntity } from "../generated/siege.js";
import { APIResource, segment } from "./resource.js";
import type { QueryOf, ResponseOf } from "./types.js";

/** Query of `items.search`. */
export type ItemSearchParams = QueryOf<"search_items">;

/** Marketplace items. Open without a key; a request with a key needs the `items` scope. */
export class Items extends APIResource {
	/** `GET /v2/items`: a page of items by name, type and tag. Iterate with `for await` to walk every page. */
	search(
		params: ItemSearchParams = {},
		options?: RequestOptions,
	): PagePromise<ItemSearchParams, ResponseOf<"search_items">, ItemEntity> {
		return new PagePromise(params, {
			fetch: (query) =>
				this.request<ResponseOf<"search_items">>({ method: "GET", path: "/v2/items", query }, options),
			items: (page) => page.items,
			next: nextPageNumber,
		});
	}

	/** `GET /v2/items/{item_id}`: one item by Ubisoft's id for it. */
	get(itemId: string, options?: RequestOptions): APIPromise<ResponseOf<"get_item">> {
		return this.request({ method: "GET", path: `/v2/items/${segment(itemId)}` }, options);
	}
}
