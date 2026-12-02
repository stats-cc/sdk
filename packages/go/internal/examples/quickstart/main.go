// Command quickstart looks a profile up and lists its latest ranked matches.
package main

import (
	"context"
	"fmt"
	"log"

	statscc "github.com/stats-cc/sdk/packages/go"
)

func main() {
	ctx := context.Background()
	client := statscc.NewClient("scc_...")

	profile, err := client.Profiles.GetByUsername(ctx, "pc", "Nordwind", nil)
	if err != nil {
		log.Fatal(err)
	}

	fmt.Println(profile.Username, "is level", profile.Level)

	params := &statscc.GetProfileMatchesParams{Playlist: "ranked", Limit: statscc.Ptr[int32](5)}

	matches, err := client.Profiles.ListMatches(ctx, profile.ID, params)
	if err != nil {
		log.Fatal(err)
	}

	for _, match := range matches {
		fmt.Println(match.Map, match.PlayerSummary.Kills, "kills")
	}
}
