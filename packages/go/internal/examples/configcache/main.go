// Command configcache keeps the config cached and current, and prints a profile's rank this season.
package main

import (
	"context"
	"fmt"
	"log"
	"time"

	statscc "github.com/stats-cc/sdk/packages/go"
)

func main() {
	if err := printRank(context.Background(), "f67508fb-fd32-414e-8c8c-e1dff7b2eb92"); err != nil {
		log.Fatal(err)
	}
}

func printRank(ctx context.Context, profileID string) error {
	client := statscc.NewClient("scc_...", statscc.WithConfigCache(statscc.ConfigCacheOptions{
		RefreshInterval: 15 * time.Minute,
	}))

	stop, err := client.Config.StartBackgroundRefresh(ctx)
	if err != nil {
		return err
	}

	defer stop()

	config, err := client.Config.Cached(ctx)
	if err != nil {
		return err
	}

	profile, err := client.Profiles.Get(ctx, profileID, nil)
	if err != nil {
		return err
	}

	season := config.Data.Constants.Slugs.CurrentSeason
	if record, ok := profile.RankedSeasonRecords[season]; ok {
		rank, _ := config.Rank(record.Rank)
		fmt.Println(profile.Username, "is", rank.Display, "this season")
	}

	return nil
}
