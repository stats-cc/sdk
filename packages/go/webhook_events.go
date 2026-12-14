package statscc

import (
	"encoding/json"
	"time"
)

// WebhookEventID is a webhook event's id: evt_ and a 26-character ULID, such as evt_01jcq7w8zk5m3n4p6r8t0v2x4z. Every
// retry of an event repeats it, in the body's id and the webhook-id header alike, so skip duplicates by it.
type WebhookEventID string

// WebhookEventType names an event. The API may add types, which a handler meets as [*UnknownEventData].
type WebhookEventType string

// The event types an endpoint can listen for.
const (
	// WebhookEventMatchEnded is sent when a match with at least one subscribed profile in it was processed.
	WebhookEventMatchEnded WebhookEventType = "match.ended"
	// WebhookEventProfileUpdated is sent when a subscribed profile's stats were updated.
	WebhookEventProfileUpdated WebhookEventType = "profile.updated"
)

// WebhookEvent is the body of a webhook request. The OpenAPI document describes the API's routes and not the requests
// stats.cc sends, so this type and its data types are written by hand rather than generated. Switch on Data's type:
//
//	switch data := event.Data.(type) {
//	case *statscc.MatchEndedData:
//		fmt.Println(data.MatchID, data.Scores)
//	case *statscc.ProfileUpdatedData:
//		fmt.Println(data.Username, data.Ranks)
//	default:
//		// an event type this version does not know yet, as *statscc.UnknownEventData
//	}
type WebhookEvent struct {
	// ID is the same value as the webhook-id header, so a retry repeats it.
	ID WebhookEventID
	// Type is the event type, such as match.ended.
	Type WebhookEventType
	// CreatedAt is when the event happened.
	CreatedAt time.Time
	// Data is the event's body: a [*MatchEndedData], a [*ProfileUpdatedData] or an [*UnknownEventData].
	Data WebhookEventData
}

// WebhookEventData is the body of an event, by its type.
type WebhookEventData interface {
	webhookEventData()
}

// MatchEndedData is a compact summary of an ended match. Fetch the rest with [MatchesService.Get].
type MatchEndedData struct {
	MatchID string     `json:"match_id"`
	Season  SeasonSlug `json:"season"`
	// Mode is the lobby's mode. A ranked lobby mixes queues, so each profile's Mode says which one its game counted
	// toward.
	Mode ModeSlug `json:"mode"`
	Map  MapSlug  `json:"map"`
	// Datacenter is the datacenter the match was played on, nil when unknown.
	Datacenter *DatacenterSlug `json:"datacenter,omitempty"`
	// EndReason is how the match ended, nil when unknown.
	EndReason *EndGameReasonSlug `json:"end_reason,omitempty"`
	StartedAt time.Time          `json:"started_at"`
	EndedAt   time.Time          `json:"ended_at"`
	// Scores holds each team's final score, indexed by a profile's Team.
	Scores []int `json:"scores"`
	// Profiles are the subscribed profiles that played.
	Profiles []MatchEndedProfile `json:"profiles"`
}

// MatchEndedProfile is a subscribed profile's part in an ended match.
type MatchEndedProfile struct {
	ProfileID string `json:"profile_id"`
	// Team is an index into Scores.
	Team   int                     `json:"team"`
	Result ProfileMatchOutcomeSlug `json:"result"`
	Kills  int                     `json:"kills"`
	Deaths int                     `json:"deaths"`
	// RankPointsChange is the rank points gained or lost, nil outside ranked.
	RankPointsChange *int `json:"rank_points_change,omitempty"`
	// Mode is the mode the profile's game counted toward: ranked-solo-bomb for a Ranked Solo/Duo game in a
	// ranked-bomb lobby.
	Mode *ModeSlug `json:"mode,omitempty"`
	// Playlist is the playlist of the profile's Mode.
	Playlist *PlaylistSlug `json:"playlist,omitempty"`
	// Rank is the profile's rank once the match counted, set when RankPointsChange is.
	Rank *RankSlug `json:"rank,omitempty"`
	// RankPoints is the profile's rank points once the match counted, set when RankPointsChange is.
	RankPoints *int `json:"rank_points,omitempty"`
}

// ProfileUpdatedData is a profile's identity and current ranks after an update.
type ProfileUpdatedData struct {
	ProfileID string       `json:"profile_id"`
	Username  string       `json:"username"`
	Platform  PlatformSlug `json:"platform"`
	// Level is the clearance level, nil while the game has reported none.
	Level *int `json:"level,omitempty"`
	// Ranks holds the current rank per ranked playlist.
	Ranks     []ProfileUpdatedRank `json:"ranks"`
	UpdatedAt time.Time            `json:"updated_at"`
}

// ProfileUpdatedRank is a profile's current rank in one ranked playlist.
type ProfileUpdatedRank struct {
	Playlist   PlaylistSlug `json:"playlist"`
	Rank       RankSlug     `json:"rank"`
	RankPoints int          `json:"rank_points"`
}

// UnknownEventData is the body of an event type this version of the SDK does not know, kept as JSON.
type UnknownEventData struct {
	// Type is the event's type.
	Type WebhookEventType
	// Raw is the event's data as sent.
	Raw json.RawMessage
}

func (*MatchEndedData) webhookEventData()     {}
func (*ProfileUpdatedData) webhookEventData() {}
func (*UnknownEventData) webhookEventData()   {}

// rawWebhookEvent is an event as sent, its data left undecoded until its type is known.
type rawWebhookEvent struct {
	ID        WebhookEventID   `json:"id"`
	Type      WebhookEventType `json:"type"`
	CreatedAt time.Time        `json:"created_at"`
	Data      json.RawMessage  `json:"data"`
}

// UnmarshalJSON decodes an event, its data by its type.
func (e *WebhookEvent) UnmarshalJSON(data []byte) error {
	var raw rawWebhookEvent
	if err := json.Unmarshal(data, &raw); err != nil {
		return err
	}

	var body WebhookEventData
	switch raw.Type {
	case WebhookEventMatchEnded:
		body = &MatchEndedData{}
	case WebhookEventProfileUpdated:
		body = &ProfileUpdatedData{}
	default:
		body = &UnknownEventData{Type: raw.Type, Raw: raw.Data}
	}

	if _, unknown := body.(*UnknownEventData); !unknown {
		if err := json.Unmarshal(raw.Data, body); err != nil {
			return err
		}
	}

	*e = WebhookEvent{ID: raw.ID, Type: raw.Type, CreatedAt: raw.CreatedAt, Data: body}
	return nil
}

// MarshalJSON encodes an event as the API sends it.
func (e WebhookEvent) MarshalJSON() ([]byte, error) {
	raw := rawWebhookEvent{ID: e.ID, Type: e.Type, CreatedAt: e.CreatedAt}
	if unknown, ok := e.Data.(*UnknownEventData); ok {
		raw.Data = unknown.Raw
	} else {
		data, err := json.Marshal(e.Data)
		if err != nil {
			return nil, err
		}

		raw.Data = data
	}

	return json.Marshal(raw)
}
