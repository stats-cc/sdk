import type { APIPromise } from "../core/api-promise.js";
import { PagePromise } from "../core/pagination.js";
import type { RequestOptions, Transport } from "../core/request.js";
import type { WebhookId, WebhookProfileEntity } from "../generated/siege.js";
import type { WebhookEvent } from "../webhooks/events.js";
import { verifyWebhook, verifyWebhookSignature, type VerifyWebhookParams } from "../webhooks/verify.js";
import { APIResource, segment } from "./resource.js";
import type { BodyOf, QueryOf, ResponseOf } from "./types.js";

/** Query of `webhooks.profiles.list` */
export type WebhookProfileListParams = QueryOf<"list_webhook_profiles">;

/**
 * Webhooks: the application's endpoints and their profile subscriptions, which need a secret key with the `webhooks`
 * scope, and signature verification of the requests they receive, which needs no key
 */
export class Webhooks extends APIResource {
	/** Profile subscriptions of an endpoint */
	readonly profiles: WebhookProfiles;

	constructor(transport: Transport) {
		super(transport);
		this.profiles = new WebhookProfiles(transport);
	}

	/** `GET /v2/webhooks`: the application's endpoints */
	list(options?: RequestOptions): APIPromise<ResponseOf<"list_webhooks">> {
		return this.request({ method: "GET", path: "/v2/webhooks" }, options);
	}

	/**
	 * Verifies a webhook request by its Standard Webhooks signature and returns the typed event. Pass the raw body,
	 * before any JSON parsing. Throws `WebhookVerificationError` when it does not verify
	 */
	verify(params: VerifyWebhookParams): Promise<WebhookEvent> {
		return verifyWebhook(params);
	}

	/**
	 * Verifies a webhook request's headers, timestamp and signature without parsing the body, and resolves to the raw
	 * body as bytes. Throws `WebhookVerificationError` when it does not verify
	 */
	verifySignature(params: VerifyWebhookParams): Promise<Uint8Array> {
		return verifyWebhookSignature(params);
	}
}

/**
 * Profile subscriptions of a webhook endpoint, named by the `wh_` id `webhooks.list` gives it. No call counts against
 * the quota. An id of another form throws `ValidationError` with an `invalid_id` issue
 */
export class WebhookProfiles extends APIResource {
	/**
	 * `GET /v2/webhooks/{webhook_id}/profiles`: a page of subscribed profiles, ordered by profile id. Iterate with
	 * `for await` to follow `next_cursor` through every page
	 */
	list(
		webhookId: WebhookId,
		params: WebhookProfileListParams = {},
		options?: RequestOptions,
	): PagePromise<WebhookProfileListParams, ResponseOf<"list_webhook_profiles">, WebhookProfileEntity> {
		return new PagePromise(params, {
			fetch: (query) =>
				this.request<ResponseOf<"list_webhook_profiles">>(
					{ method: "GET", path: `/v2/webhooks/${segment(webhookId)}/profiles`, query },
					options,
				),
			items: (page) => page.profiles,
			next: (page, query) => {
				const cursor = page.next_cursor;
				return cursor === undefined || cursor === null || cursor === query.cursor ? null : { ...query, cursor };
			},
		});
	}

	/**
	 * `PUT /v2/webhooks/{webhook_id}/profiles`: subscribes 1 to 100 profiles. Throws `ConflictError` with kind
	 * `subscription_limit_reached`, adding none, when the application's cap would be passed, and `NotFoundError` with
	 * kind `unknown_webhook` for an endpoint the application does not own
	 */
	add(
		webhookId: WebhookId,
		body: BodyOf<"add_webhook_profiles">,
		options?: RequestOptions,
	): APIPromise<ResponseOf<"add_webhook_profiles">> {
		return this.request({ method: "PUT", path: `/v2/webhooks/${segment(webhookId)}/profiles`, body }, options);
	}

	/** `DELETE /v2/webhooks/{webhook_id}/profiles`: unsubscribes 1 to 100 profiles */
	remove(
		webhookId: WebhookId,
		body: BodyOf<"remove_webhook_profiles">,
		options?: RequestOptions,
	): APIPromise<ResponseOf<"remove_webhook_profiles">> {
		return this.request({ method: "DELETE", path: `/v2/webhooks/${segment(webhookId)}/profiles`, body }, options);
	}
}
