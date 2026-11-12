import type { APIPromise } from "../core/api-promise.js";
import { PagePromise } from "../core/pagination.js";
import type { RequestOptions, Transport } from "../core/request.js";
import type { WebhookEvent, WebhookEventType } from "../webhooks/events.js";
import { verifyWebhook, type VerifyWebhookParams } from "../webhooks/verify.js";
import { APIResource, segment } from "./resource.js";

// The routes below are not in openapi/siege.json yet. These types follow docs/planning/developer-platform/SPEC.md
// §8.7 in stats-cc-backend, and give way to generated ones once the document carries the routes.

/** A webhook endpoint of the application. */
export interface WebhookEndpoint {
	id: string;
	url: string;
	/** The event types the endpoint listens for. */
	events: WebhookEventType[];
	status: "enabled" | "disabled";
	/** Profiles subscribed to the endpoint. */
	subscriptions: number;
}

/** A profile subscribed to an endpoint. */
export interface WebhookSubscription {
	profile_id: string;
	/** RFC 3339. */
	created_at: string;
}

/** A page of an endpoint's subscribed profiles. */
export interface WebhookSubscriptionPage {
	profiles: WebhookSubscription[];
	/** Pass as `cursor` for the next page, null on the last one. */
	next_cursor: string | null;
}

/** Query of `webhooks.profiles.list`. */
export interface WebhookSubscriptionListParams {
	cursor?: string | undefined;
}

/** Body of `webhooks.profiles.add` and `webhooks.profiles.remove`. */
export interface WebhookProfilesBody {
	/** At most 100 profile ids. */
	profile_ids: string[];
}

/** Result of `webhooks.profiles.add`. */
export interface WebhookProfilesAdded {
	added: number;
	already_subscribed: number;
}

/** Result of `webhooks.profiles.remove`. */
export interface WebhookProfilesRemoved {
	removed: number;
}

/** What `webhooks.verify` needs. */
export type WebhookVerifyParams = VerifyWebhookParams;

/**
 * Webhooks: the application's endpoints and their profile subscriptions, which need a secret key with the `webhooks`
 * scope, and signature verification of the requests they receive, which needs no key.
 */
export class Webhooks extends APIResource {
	/** Profile subscriptions of an endpoint. */
	readonly profiles: WebhookProfiles;

	constructor(transport: Transport) {
		super(transport);
		this.profiles = new WebhookProfiles(transport);
	}

	/** `GET /v2/webhooks`: the application's endpoints. */
	list(options?: RequestOptions): APIPromise<WebhookEndpoint[]> {
		return this.request({ method: "GET", path: "/v2/webhooks" }, options);
	}

	/**
	 * Verifies a webhook request by its Standard Webhooks signature and returns the typed event. Pass the raw body,
	 * before any JSON parsing. Throws `WebhookVerificationError` when it does not verify.
	 */
	verify(params: WebhookVerifyParams): Promise<WebhookEvent> {
		return verifyWebhook(params);
	}
}

/** Profile subscriptions of a webhook endpoint. Each call counts once against the quota. */
export class WebhookProfiles extends APIResource {
	/** `GET /v2/webhooks/{webhook_id}/profiles`: a page of subscribed profiles. Iterate with `for await` for all. */
	list(
		webhookId: string,
		params: WebhookSubscriptionListParams = {},
		options?: RequestOptions,
	): PagePromise<WebhookSubscriptionListParams, WebhookSubscriptionPage, WebhookSubscription> {
		return new PagePromise(params, {
			fetch: (query) =>
				this.request<WebhookSubscriptionPage>(
					{ method: "GET", path: `/v2/webhooks/${segment(webhookId)}/profiles`, query: { ...query } },
					options,
				),
			items: (page) => page.profiles,
			next: (page, query) => (page.next_cursor === null ? null : { ...query, cursor: page.next_cursor }),
		});
	}

	/**
	 * `PUT /v2/webhooks/{webhook_id}/profiles`: subscribes up to 100 profiles. Throws `ConflictError` with kind
	 * `subscription_limit_reached`, adding none, when the plan's cap would be passed.
	 */
	add(webhookId: string, body: WebhookProfilesBody, options?: RequestOptions): APIPromise<WebhookProfilesAdded> {
		return this.request({ method: "PUT", path: `/v2/webhooks/${segment(webhookId)}/profiles`, body }, options);
	}

	/** `DELETE /v2/webhooks/{webhook_id}/profiles`: unsubscribes up to 100 profiles. */
	remove(webhookId: string, body: WebhookProfilesBody, options?: RequestOptions): APIPromise<WebhookProfilesRemoved> {
		return this.request({ method: "DELETE", path: `/v2/webhooks/${segment(webhookId)}/profiles`, body }, options);
	}
}
