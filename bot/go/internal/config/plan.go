package config

import (
	"slices"
	"sort"
	"strings"

	"github.com/Jlore-Studios/JackiOh/bot/go/internal/py"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/pyjson"
)

// The plan (#6046, #6086).
//
// `plan_and_build`: one run plans and builds when the same lane will build (#6046). An item that
// would be planned in a lane of its planner's own subscription, with its build to follow there on
// the same model (`plan.InLanePlanners`), is claimed as one build that plans first: the planner
// writes the plan and stops, the harness reads it (its rating, its **Files to touch** table, a
// `**Human required:**` line) and keeps it for the description, and the same session goes on to
// build (`work.Worker.chainFrom`), so the code is read once. A run still stops after its plan when
// the planner rates the item above its seat, when the plan leaves the bot nothing it may build, or
// when the item carries `LabelPlanFirst`. Off: a planning run, then a build in a fresh session.
func init() {
	optional.Set("plan_and_build", false)
}

// LabelPlanFirst is on an item whose plan a person wants to read before it is built (#6046): it is
// planned in a run that stops at the plan, never in one that goes on to build, and it is not built
// while the label is on (`queue.Candidates`).
var LabelPlanFirst = LabelPrefix + "plan-first"

// CallLimitDefault is the key of `call_timeout_minutes`' number for every call it does not name.
const CallLimitDefault = "default"

// CallLimitSplit is a split's call, which runs as the plan role but writes a tree, not a plan
// (`work.Worker.Split`): the plan's limit is not its limit.
const CallLimitSplit = "split"

// CallLimitKeys are the calls `call_timeout_minutes` may give a limit of their own (#6086): the roles
// (`max_turns`), a survey's judge, a split and the decision judge (`decide`, #8630).
var CallLimitKeys = append(slices.Clone(roles), "judge", CallLimitSplit, "decide")

// callTimeouts reads `call_timeout_minutes` (#6086): one number, every call's limit; or a number per
// call, `{"default": 150, "plan": 45}`, where `default` is the limit of every call not named. It
// returns the default and the named ones.
func callTimeouts(raw any) (int, map[string]int) {
	limits, ok := raw.(*pyjson.Object)
	if !ok {
		minutes := py.MustInt(raw)
		if minutes <= 0 {
			raiseConfig("call_timeout_minutes: must be above 0")
		}
		return minutes, map[string]int{}
	}
	if !limits.Has(CallLimitDefault) {
		raiseConfig("call_timeout_minutes: missing %s, the limit of every call it does not name", CallLimitDefault)
	}
	unknown := []string{}
	named := map[string]int{}
	for _, key := range limits.Keys() {
		if key != CallLimitDefault && !slices.Contains(CallLimitKeys, key) {
			unknown = append(unknown, key)
			continue
		}
		minutes, isInt := pyjson.AsInt(limits.Get(key))
		if whole, _ := pyjson.AsFloat(limits.Get(key)); whole != float64(minutes) {
			isInt = false // 1.5 minutes: `AsInt` would cut it to 1
		}
		if !isInt || minutes <= 0 {
			raiseConfig("call_timeout_minutes: %s must be a whole number of minutes above 0", key)
		}
		named[key] = minutes
	}
	if len(unknown) > 0 {
		sort.Strings(unknown)
		raiseConfig("call_timeout_minutes: unknown calls %s (it knows %s and %s)", strings.Join(unknown, ", "),
			strings.Join(CallLimitKeys, ", "), CallLimitDefault)
	}
	fallback := named[CallLimitDefault]
	delete(named, CallLimitDefault)
	return fallback, named
}

// CallTimeout is how many minutes one call of `role` may run (`call_timeout_minutes`, #6086): its own
// limit where the config names one, else the default.
func (x *Config) CallTimeout(role string) int {
	if minutes, ok := x.CallTimeouts[role]; ok {
		return minutes
	}
	return x.CallTimeoutMinutes
}
