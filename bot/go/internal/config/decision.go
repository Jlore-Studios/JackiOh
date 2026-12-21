package config

import (
	"strings"

	"github.com/Jlore-Studios/JackiOh/bot/go/internal/py"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/pyjson"
)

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

// DecisionJudge is `decision_judge` (#8630): with `enabled`, a builder's or reviser's question goes to the
// decision judge (`prompts/decide.md`), which picks one of its options at once, reading the past decisions
// nearest it (`precedents`, collected by `harness precedents collect`), instead of waiting for a person. The
// lane that asked carries the choice out as it would a person's answer, with no `bot:blocked`, no `needs
// decision` and no assignees; a trusted person's reply within `overrule_hours` overrules it, as a revision. A
// hand-over (`human required`) never reaches the judge, and a question it leaves to a person (no choice, a
// failed call) waits as before. Off, or left out, everything is as before #8630.
type DecisionJudge struct {
	Enabled bool
	// Precedents is the collected file, under the repository root.
	Precedents string
	// Read is how many of the nearest precedents the judge reads.
	Read int
	// OverruleHours is how long after the judge's choice a trusted person's plain reply overrules it.
	OverruleHours int
}

// DefaultPrecedents is where `harness precedents collect` writes, and the judge reads, by default.
var DefaultPrecedents = "bot/precedents/decisions.json"

func init() {
	optional.Set("decision_judge", pyjson.New())
}

func decisionJudge(raw any) DecisionJudge {
	o, ok := raw.(*pyjson.Object)
	if !ok {
		raiseConfig("decision_judge: expected an object")
	}
	if unknown := unknownKeys(o, []string{"enabled", "precedents", "read", "overrule_hours"}); len(unknown) > 0 {
		raiseConfig("decision_judge: unknown keys %s", strings.Join(unknown, ", "))
	}
	out := DecisionJudge{
		Enabled:       pyjson.Truthy(o.GetOr("enabled", false)),
		Precedents:    py.OrStr(o.Get("precedents"), DefaultPrecedents),
		Read:          py.MustInt(o.GetOr("read", 8)),
		OverruleHours: py.MustInt(o.GetOr("overrule_hours", 72)),
	}
	if out.Read < 1 || out.OverruleHours < 0 {
		raiseConfig("decision_judge: read must be 1 or more, and overrule_hours 0 or more")
	}
	return out
}
