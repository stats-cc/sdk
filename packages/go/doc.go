// Package statscc is the Go SDK for the stats.cc Rainbow Six Siege API: one client with a method per operation,
// typed errors, automatic retries, pagination as iterators and webhook signature verification.
//
// Its types are generated from the API's OpenAPI document, so every parameter and response field matches the API.
//
//	client := statscc.NewClient("scc_...")
//	profile, err := client.Profiles.GetByUsername(ctx, "pc", "Nordwind", nil)
//
// See the README at https://github.com/stats-cc/sdk/tree/main/packages/go for every feature.
package statscc

//go:generate go run -C codegen .
