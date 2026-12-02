package statscc

import (
	"context"
	"errors"
	"io"
	"net/http"
)

// maxWebhookBody bounds the body a webhook handler reads. Events are a few kilobytes.
const maxWebhookBody = 1 << 20

// Handler returns an [http.Handler] for a webhook endpoint. It verifies each request and passes the event to handle,
// then answers 204 when handle returns nil, 400 when the request does not verify, and 500 when handle fails, so
// stats.cc retries the event later with the same ID. Answer quickly: a request that takes longer than 10 seconds is
// retried.
//
//	handler := webhook.Handler(func(ctx context.Context, event *statscc.WebhookEvent) error {
//		return queue.Push(ctx, event)
//	})
//	http.Handle("POST /webhooks/statscc", handler)
func (w *Webhook) Handler(handle func(ctx context.Context, event *WebhookEvent) error) http.Handler {
	return http.HandlerFunc(func(rw http.ResponseWriter, r *http.Request) {
		payload, err := io.ReadAll(http.MaxBytesReader(rw, r.Body, maxWebhookBody))
		if err != nil {
			var tooLarge *http.MaxBytesError
			if errors.As(err, &tooLarge) {
				rw.WriteHeader(http.StatusRequestEntityTooLarge)
				return
			}

			rw.WriteHeader(http.StatusBadRequest)
			return
		}

		event, err := w.Verify(payload, r.Header)
		if err != nil {
			rw.WriteHeader(http.StatusBadRequest)
			return
		}

		if err := handle(r.Context(), event); err != nil {
			rw.WriteHeader(http.StatusInternalServerError)
			return
		}

		rw.WriteHeader(http.StatusNoContent)
	})
}
