package gates

// Counting the gates that run out of time (#6045).
//
// A gate that runs out of time blocks nothing (gates.go), so nothing else would show a limit no
// build can meet: the workspace's `cargo test` ran past its 30 minutes in 200 of 231 builds before
// anyone counted. The state file keeps, for each gate, whether it ran out of time in each of its
// last TimeoutWindow builds that ran it (`gate_timeouts`), and once that is most of them the delivery
// opens one issue for a person (`deliver.gateTimeouts`), whose number the record keeps so no second
// one opens. Back under that line the number moves to `asked`: a relapse while that issue is still open
// says so on it rather than open another (#6696, where 11 of 20 swung across the line three times in a day
// and left three issues open).

import (
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/py"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/pyjson"
)

// TimeoutWindow is how many of a gate's last builds the state keeps.
const TimeoutWindow = 20

// TimeoutMost is how many of them a gate must have run out of time in for a person to be asked: most.
const TimeoutMost = TimeoutWindow/2 + 1

// TimeoutsKey is the state's record of them, by gate name: `recent` (oldest first), `issue` and `asked`.
const TimeoutsKey = "gate_timeouts"

// NoteTimeouts records one build's gates in `state`: each gate that ran, and whether it ran out of
// time. A run left to CI after every group of the crates it touches passed (`LeftToCI`) did not run out
// of time in this sense (#6310). Returns the gates that have now run out of time in most of their last
// builds and have no issue yet, in the order given.
func NoteTimeouts(state *pyjson.Object, results []*GateResult) []string {
	var due []string
	for _, r := range results {
		if r.Skipped != "" || r.Name == "" {
			continue
		}
		record := pyjson.Obj(pyjson.Obj(state.SetDefault(TimeoutsKey, pyjson.New())).SetDefault(r.Name, pyjson.New()))
		recent := append(py.Each(record.Get("recent")), any(r.Inconclusive && !r.LeftToCI))
		recent = recent[max(0, len(recent)-TimeoutWindow):]
		record.Set("recent", recent)
		switch timedOut := count(recent); {
		case timedOut < TimeoutMost:
			if record.Truthy("issue") {
				record.Set("asked", record.Get("issue"))
			}
			record.Delete("issue")
		case !record.Truthy("issue"):
			due = append(due, r.Name)
		}
	}
	return due
}

// TimedOutIn is how many of gate `name`'s last builds it ran out of time in, and how many are kept.
func TimedOutIn(state *pyjson.Object, name string) (timedOut, builds int) {
	recent := py.Each(state.Obj(TimeoutsKey).Obj(name).Get("recent"))
	return count(recent), len(recent)
}

// AskedIssue is the issue that last asked a person about gate `name` and was dropped when the gate went
// back under the line, or 0.
func AskedIssue(state *pyjson.Object, name string) int {
	return py.MustInt(py.Or(state.Obj(TimeoutsKey).Obj(name).Get("asked"), 0))
}

// SetTimeoutIssue records the issue that asks a person about gate `name`.
func SetTimeoutIssue(state *pyjson.Object, name string, number int) {
	pyjson.Obj(pyjson.Obj(state.SetDefault(TimeoutsKey, pyjson.New())).SetDefault(name, pyjson.New())).Set("issue", number)
}

func count(recent []any) int {
	n := 0
	for _, v := range recent {
		if pyjson.Truthy(v) {
			n++
		}
	}
	return n
}
