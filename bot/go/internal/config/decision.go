package config

// A question a person answers and the bot carries out (#2986, section 2; #3009, section 1). A
// builder or reviser that stops to ask numbers its options with trade-offs and names its default.
// Setting `needs decision` assigns `decision_assignees`; a trusted person's reply revises it in a
// fresh session on the lane that asked, and with no trusted answer within `decision_wait_hours`
// that lane goes ahead on the default (`plan.SyncDecisions`). 0 never goes ahead.
func init() {
	optional.Set("decision_wait_hours", 0)
	optional.Set("decision_assignees", []any{})
}

// LabelNeedsDecision is a question a person answers and the bot carries out (#2986, section 3;
// #3009, section 1). Both bots share it, as `ready for merge`, beside `bot:blocked`. A hand-over
// (`human required`) never carries it. It comes off, and its assignees are unassigned, when a
// trusted person answers (`queue.SetStateLabel`), when the bot goes ahead on the default, and when
// the item closes (`plan.SyncDecisions`).
var LabelNeedsDecision = "needs decision"

// DecisionsGoAhead is: `decision_wait_hours` above 0.
func (x *Config) DecisionsGoAhead() bool { return x.DecisionWaitHours > 0 }
