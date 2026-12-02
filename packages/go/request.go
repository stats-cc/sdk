package statscc

import (
	"bytes"
	"context"
	"encoding/json"
	"errors"
	"fmt"
	"maps"
	"math/rand/v2"
	"net/http"
	"net/url"
	"time"

	"github.com/stats-cc/sdk/packages/go/internal/retry"
	"github.com/stats-cc/sdk/packages/go/internal/transport"
)

// request is one API call before it is sent.
type request struct {
	method string
	path   []string
	query  url.Values
	header http.Header
	body   any
}

// queryParams is a generated <Operation>Params struct, which encodes itself. A nil pointer to one encodes nothing.
type queryParams interface {
	query() url.Values
}

func get(path ...string) request {
	return newRequest(http.MethodGet, path...)
}

func newRequest(method string, path ...string) request {
	return request{method: method, path: path}
}

func (r request) withParams(params queryParams) request {
	r.query = params.query()

	return r
}

func (r request) withBody(body any) request {
	r.body = body

	return r
}

// withQueryValue returns a copy of the request with one query parameter set, leaving the original's query untouched.
func (r request) withQueryValue(name, value string) request {
	query := maps.Clone(r.query)
	if query == nil {
		query = url.Values{}
	}

	query.Set(name, value)
	r.query = query

	return r
}

// call sends a request and decodes its body into a new T, returning T's zero value with the error.
func call[T any](ctx context.Context, c *Client, req request, opts []Option) (T, error) {
	var out T
	if err := c.do(ctx, req, &out, opts); err != nil {
		var zero T

		return zero, err
	}

	return out, nil
}

// do sends a request with retries and decodes a 2xx body into out, which may be nil to discard it.
func (c *Client) do(ctx context.Context, req request, out any, opts []Option) error {
	s := c.settings.with(opts)

	prepared, err := prepare(s, req)
	if err != nil {
		return err
	}

	for number := 1; ; number++ {
		delay, again, err := c.attempt(ctx, s, prepared, number, out)
		if !again {
			return err
		}

		if err := retry.Wait(ctx, delay); err != nil {
			return err
		}
	}
}

// prepare builds the request every attempt sends, refusing a misconfigured client or call with a [*ConfigError].
func prepare(s settings, req request) (transport.Request, error) {
	endpoint, err := transport.BuildURL(s.baseURL, req.path, req.query)
	if err != nil {
		return transport.Request{}, &ConfigError{Message: err.Error()}
	}

	header := buildHeader(s, req)
	if err := transport.CheckHeader(header); err != nil {
		return transport.Request{}, &ConfigError{Message: err.Error()}
	}

	var payload []byte

	if req.body != nil {
		if payload, err = json.Marshal(req.body); err != nil {
			return transport.Request{}, &ConfigError{Message: fmt.Sprintf("could not encode the body: %v", err)}
		}
	}

	return transport.Request{Method: req.method, URL: endpoint, Header: header, Body: payload}, nil
}

// buildHeader sets the SDK's headers, then the client's and the call's on top.
func buildHeader(s settings, req request) http.Header {
	header := http.Header{}
	header.Set("Accept", "application/json")
	header.Set("User-Agent", s.userAgent)

	if s.apiKey != "" && !s.noAPIKey {
		header.Set("X-Api-Key", s.apiKey)
	}

	if req.body != nil {
		header.Set("Content-Type", "application/json")
	}

	for _, source := range []http.Header{s.header, req.header} {
		for name, values := range source {
			header[http.CanonicalHeaderKey(name)] = values
		}
	}

	return header
}

// attempt sends try number of a call. It returns the call's outcome, or again with the delay before the next try.
func (c *Client) attempt(
	ctx context.Context,
	s settings,
	req transport.Request,
	number int,
	out any,
) (delay time.Duration, again bool, err error) {
	reply, err := transport.Send(ctx, s.httpClient, req, s.timeout)
	if err != nil {
		return failedAttempt(ctx, s, number, err)
	}

	meta := c.record(s, reply)
	if reply.Status >= 200 && reply.Status < 300 {
		return 0, false, decode(meta, reply.Body, out)
	}

	apiErr := newAPIError(meta, reply.Body)
	delay, asked := retry.Delay(number, reply.Header, rand.Float64(), time.Now())
	retryable := retry.Retryable(reply.Status, apiErr.Kind == KindQuotaExceeded)
	tooLong := asked && delay > s.maxRetryDelay

	return delay, number <= s.maxRetries && retryable && !tooLong, apiErr
}

// failedAttempt is the outcome of a try that got no response: the context's own error once it ends, a
// [*TimeoutError] or a [*ConnectionError] to retry, and a [*ConfigError] for a request net/http refused to build.
func failedAttempt(ctx context.Context, s settings, number int, err error) (time.Duration, bool, error) {
	if ctx.Err() != nil {
		return 0, false, ctx.Err()
	}

	var failure *transport.Failure
	if !errors.As(err, &failure) {
		return 0, false, &ConfigError{Message: err.Error()}
	}

	if failure.TimedOut {
		err = &TimeoutError{Duration: s.timeout}
	} else {
		err = &ConnectionError{Err: failure.Err}
	}

	delay, _ := retry.Delay(number, nil, rand.Float64(), time.Now())

	return delay, number <= s.maxRetries, err
}

// record keeps a response's meta as the client's latest, and in the call's [WithResponse] target.
func (c *Client) record(s settings, reply *transport.Reply) *ResponseMeta {
	meta := newResponseMeta(reply.Status, reply.Header)
	c.recordResponse(meta)

	if s.responseInto != nil {
		*s.responseInto = *meta
	}

	return meta
}

// decode reads a 2xx body into out. An empty body, as a 204 sends, leaves out as it was.
func decode(meta *ResponseMeta, body []byte, out any) error {
	if out == nil || len(bytes.TrimSpace(body)) == 0 {
		return nil
	}

	if err := json.Unmarshal(body, out); err != nil {
		return &DecodeError{Status: meta.Status, RequestID: meta.RequestID, Err: err}
	}

	return nil
}
