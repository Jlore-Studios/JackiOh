package providers

import (
	"slices"
	"strings"
	"time"

	"github.com/Jlore-Studios/JackiOh/bot/go/internal/py"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/pyjson"
)

// LanesByCap is `lanes_by_cap` in providers.json (#2748, `{"cli": "claude", "line": 0.5, "low":
// 1, "high": 2}`): how many lanes a subscription on its CLI may hold, decided when a run starts
// from the 5-hour cap in force then (`Provider.CapsAt`): above `Line` up to `High`, at `Line` or
// under `Low`, and `High` with no 5-hour cap. It replaces the `lanes` of the subscriptions it
// matches (one that names its own is refused), whose `lanes` reads as `High`; every other keeps
// its own. A run already going is never stopped when the count drops: it holds its lane until it
// ends, and the subscription starts nothing more while its runs fill the lanes in force.
//
// `top` (`{"line": 0.65, "lanes": 3, "accounts": ["claude-8"]}`, #9822) gives the accounts it names,
// whose sessions end with room to spare, up to its `lanes` above its own, higher line.
type LanesByCap struct {
	CLI  string
	Line float64
	Low  int
	High int
	Top  *TopLanes // nil: no account goes past High
}

// TopLanes is `lanes_by_cap.top` (#9822): up to `Lanes` for each of `Accounts` while its 5-hour cap in
// force is above `Line`, or it has none.
type TopLanes struct {
	Line     float64
	Lanes    int
	Accounts []string
}

func (x *LanesByCap) Matches(provider *Provider) bool {
	return x != nil && provider.CLI == x.CLI
}

// Tops is: `top` names `provider`, so its most lanes are the top's.
func (x *LanesByCap) Tops(provider *Provider) bool {
	return x.Matches(provider) && x.Top != nil && slices.Contains(x.Top.Accounts, provider.ID)
}

// Most is the most lanes a subscription the rule matches may ever hold.
func (x *LanesByCap) Most(provider *Provider) int {
	if x.Tops(provider) {
		return x.Top.Lanes
	}
	return x.High
}

// LanesAt is how many lanes `provider` may hold for a run that starts at `at`: for one
// `lanes_by_cap` matches, the rule's by the 5-hour cap in force then, read with its stored reading
// as the planner reads its caps; for any other, its own `lanes`.
func (x *Pool) LanesAt(provider *Provider, state *pyjson.Object, at time.Time, zoneName string) int {
	rule := x.LanesByCap
	if !rule.Matches(provider) {
		return provider.Lanes
	}
	usage := CurrentUsage(provider, PeekRecord(state, provider.ID))
	limit, capped := provider.CapsAt(at, zoneName, usage, time.Time{}).Lookup("five_hour")
	if !capped || limit == nil {
		return rule.Most(provider)
	}
	switch share := py.MustFloat(limit); {
	case rule.Tops(provider) && share > rule.Top.Line:
		return rule.Top.Lanes
	case share > rule.Line:
		return rule.High
	}
	return rule.Low
}

var lanesByCapKeys = []string{"cli", "line", "low", "high", "top", "note"}

var topLanesKeys = []string{"line", "lanes", "accounts"}

func lanesByCap(raw any, where string) *LanesByCap {
	if raw == nil {
		return nil
	}
	obj, ok := mapping(raw)
	if !ok {
		configError(`%s: expected an object such as {"cli": "claude", "line": 0.5, "low": 1, "high": 2}`, where)
	}
	if unknown := unknownKeys(obj, lanesByCapKeys); len(unknown) > 0 {
		configError("%s: unknown keys %s", where, strings.Join(unknown, ", "))
	}
	for _, key := range []string{"cli", "line", "low", "high"} {
		if !obj.Has(key) {
			configError("%s: missing %s", where, key)
		}
	}
	cli := py.Str(obj.Get("cli"))
	if !slices.Contains(Clis, cli) {
		configError("%s.cli: %s is not one of %s", where, py.Repr(cli), strings.Join(Clis, ", "))
	}
	line := fraction(obj.Get("line"), where+".line")
	if line == nil {
		configError("%s.line: needs a share of the 5-hour window", where)
	}
	low, high := lanes(obj.Get("low"), where+".low"), lanes(obj.Get("high"), where+".high")
	if high < low {
		configError("%s: high (%d) is under low (%d)", where, high, low)
	}
	return &LanesByCap{CLI: cli, Line: *line, Low: low, High: high, Top: topLanes(obj.Get("top"), where+".top", *line, high)}
}

// topLanes reads `lanes_by_cap.top`: its line is past the rule's own `under`, and its lanes are more than the
// rule's `high`, else it would say nothing.
func topLanes(raw any, where string, under float64, high int) *TopLanes {
	if raw == nil {
		return nil
	}
	obj, ok := mapping(raw)
	if !ok {
		configError(`%s: expected an object such as {"line": 0.65, "lanes": 3, "accounts": ["claude-8"]}`, where)
	}
	if unknown := unknownKeys(obj, topLanesKeys); len(unknown) > 0 {
		configError("%s: unknown keys %s", where, strings.Join(unknown, ", "))
	}
	for _, key := range topLanesKeys {
		if !obj.Has(key) {
			configError("%s: missing %s", where, key)
		}
	}
	line := fraction(obj.Get("line"), where+".line")
	if line == nil || *line < under {
		configError("%s.line: needs a share of the 5-hour window, at least the rule's own line (%s)", where, py.Percent(under, 0))
	}
	most := lanes(obj.Get("lanes"), where+".lanes")
	if most <= high {
		configError("%s.lanes: %d is not over high (%d)", where, most, high)
	}
	accounts := []string{}
	for _, id := range pyjson.List(obj.Get("accounts")) {
		accounts = append(accounts, py.Str(id))
	}
	if len(accounts) == 0 {
		configError("%s.accounts: names no subscription", where)
	}
	return &TopLanes{Line: *line, Lanes: most, Accounts: accounts}
}
