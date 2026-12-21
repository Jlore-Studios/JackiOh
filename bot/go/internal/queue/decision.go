package queue

// A question a person answers and the bot carries out (#2986, sections 2 and 3; #3009, section 1).
//
// A builder or reviser that stops to ask leaves its question on the item's record (`question`),
// and deliver keeps what it asked beside it (`decision`): when, the problem, the options (change
// and trade-off), the suggested one (`default`) and why, the subscription and model that asked,
// the people assigned, and when it goes ahead (`ends`, `decision_wait_hours` after; none without a
// suggestion or for a bot that never goes ahead). It carries `needs decision` beside `bot:blocked`.
// `plan.SyncDecisions` takes it up again on the lane that asked once a trusted person replies
// (`answered_at`; the reply is the decision) or, past its end, on its default (`went_ahead`); it
// drops one a person queued or unblocked by hand, and takes the label off a closed thread. A
// hand-over (`human required`) is never a decision: the bot archives it (`archive.go`). A record
// from before #3009 keeps options as text and the default's trade-off in `gives_up`; `OptionsOf`
// reads both.

import (
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/py"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/pyjson"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/verdicts"
)

var DecisionKey = "decision"

// QuestionChars is how much of a question, problem or answer the stop keeps.
var QuestionChars = 4000

func DecisionOf(record *pyjson.Object) *pyjson.Object {
	found, ok := record.Get(DecisionKey).(*pyjson.Object)
	if !ok || found == nil || !found.Truthy("asked_at") {
		return nil
	}
	return found
}

// OptionsOf is the stop's options: each `{"change", "tradeoff"}` (#3009), or its text (#2986).
func OptionsOf(decision *pyjson.Object) []verdicts.Option {
	out := []verdicts.Option{}
	if decision == nil {
		return out
	}
	chosen := py.MustInt(py.Or(decision.Get("default"), 0))
	for i, raw := range pyjson.List(decision.Get("options")) {
		option := verdicts.Option{}
		if found, ok := raw.(*pyjson.Object); ok {
			option = verdicts.Option{Change: py.OrStr(found.Get("change"), ""), Tradeoff: py.OrStr(found.Get("tradeoff"), "")}
		} else {
			option.Change = py.Str(raw)
		}
		if option.Tradeoff == "" && i+1 == chosen {
			option.Tradeoff = py.OrStr(decision.Get("gives_up"), "")
		}
		out = append(out, option)
	}
	return out
}

func HasDefault(decision *pyjson.Object) bool {
	return decision != nil && !decision.Truthy("human_required") && py.MustInt(py.Or(decision.Get("default"), 0)) > 0
}

func DefaultOption(decision *pyjson.Object) string {
	if !HasDefault(decision) {
		return ""
	}
	options := OptionsOf(decision)
	chosen := py.MustInt(decision.Get("default"))
	if chosen > len(options) {
		return ""
	}
	return options[chosen-1].Change
}

// WentAhead is when the lane that asked took the default up again ("" for none).
func WentAhead(decision *pyjson.Object) string {
	if decision == nil {
		return ""
	}
	return py.OrStr(decision.Get("went_ahead"), "")
}

// AnsweredAt is when a trusted person's reply took the stop up again ("" for none): its claim
// carries the reply out as the decision (#3009).
func AnsweredAt(decision *pyjson.Object) string {
	if decision == nil {
		return ""
	}
	return py.OrStr(decision.Get("answered_at"), "")
}

// Resumes is how the lane that asked takes the stop up again: "answer", "default" or "" (waits).
func Resumes(decision *pyjson.Object) string {
	switch {
	case AnsweredAt(decision) != "":
		return "answer"
	case WentAhead(decision) != "":
		return "default"
	}
	return ""
}

// Assigned is the people the stop assigned, whom it unassigns once answered, gone ahead or closed.
func Assigned(decision *pyjson.Object) []string {
	if decision == nil {
		return nil
	}
	return pyjson.Strings(decision.Get("assigned"))
}

func Decisions(s *pyjson.Object) []int {
	items := s.Obj("items")
	var out []int
	for _, key := range items.Keys() {
		if !py.IsDecimal(key) {
			continue
		}
		if record, ok := items.Get(key).(*pyjson.Object); ok && DecisionOf(record) != nil {
			out = append(out, py.MustInt(key))
		}
	}
	return out
}

// JudgedKey is the record's decision the judge made (#8630, `decision_judge`), kept apart from `decision`
// (which the judged run's delivery forgets) so a trusted person's reply can overrule it until `until` (or,
// without one, until the item closes): the question, its options and suggestion, the judge's choice, why and
// the precedents it followed, when it chose (`judged_at`), and the subscription and model that asked.
var JudgedKey = "judged"

func JudgedOf(record *pyjson.Object) *pyjson.Object {
	found, ok := record.Get(JudgedKey).(*pyjson.Object)
	if !ok || found == nil || !found.Truthy("judged_at") {
		return nil
	}
	return found
}

// Judged is the items whose judged decision a person may still overrule.
func Judged(s *pyjson.Object) []int {
	items := s.Obj("items")
	var out []int
	for _, key := range items.Keys() {
		if !py.IsDecimal(key) {
			continue
		}
		if record, ok := items.Get(key).(*pyjson.Object); ok && JudgedOf(record) != nil {
			out = append(out, py.MustInt(key))
		}
	}
	return out
}

// JudgedChoice is the option the judge chose on `decision` (0 for none): the choice a run carries out when
// the judge, not a person, answered (#8630).
func JudgedChoice(decision *pyjson.Object) int {
	if decision == nil {
		return 0
	}
	return py.MustInt(py.Or(decision.Obj("judged").Get("choice"), 0))
}
