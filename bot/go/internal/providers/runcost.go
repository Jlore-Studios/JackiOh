package providers

import (
	"fmt"
	"math"
	"slices"
	"strings"
	"time"

	"github.com/Jlore-Studios/JackiOh/bot/go/internal/clock"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/py"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/pyjson"
)

// What a run costs, and whether the 5-hour window it starts in can hold it (#5337). `start_headroom`
// (5%) was all a plan or a build needed under its cap to start, but a hard plan on Opus spends about
// 22% of a window and a survey about 47% (the 75th percentile of the runs that ran alone in
// November, from `_bot-usage`): the runs that started inside their window's last fifth were cut
// off at the cap, and most of them lost their session to whoever took the item next, 14% of
// November's Claude usage. `run_costs` says what each kind of run spends, and a run starts only
// where its window has that room before it resets (`Unfit`). Near the reset a long run needs only
// what it spends before the window turns over, so the end of a window still goes to a build that
// carries on in the next one. A survey takes only what no work would (`Excess`).

// RunCost is what one kind of run typically spends of its subscription's 5-hour window: Share of
// the window, over Minutes of model time.
type RunCost struct {
	Share   float64
	Minutes float64
}

// Need is the share of its 5-hour window a run of `x` should find free to start at `at`, in a
// window that resets at `resets`: all of Share when it should end before the reset, and what it
// spends until the reset, at an even rate, when it outlasts it (the rest comes out of the next
// window). The zero time for `resets` (no window running, or one that reset since its reading)
// needs all of it.
func (x RunCost) Need(at, resets time.Time) float64 {
	if resets.IsZero() || !resets.After(at) || x.Minutes <= 0 {
		return x.Share
	}
	return x.Share * math.Min(1, resets.Sub(at).Minutes()/x.Minutes)
}

// Describe is the cost in words: "22% of a 5-hour window over 25 minutes".
func (x RunCost) Describe() string {
	return fmt.Sprintf("%s of a 5-hour window over %s minutes", py.Percent(x.Share, 0), trimmed(x.Minutes))
}

// trimmed is a number of minutes with no trailing zeros: "25", "8.5".
func trimmed(v float64) string {
	return strings.TrimSuffix(strings.TrimRight(fmt.Sprintf("%.1f", v), "0"), ".")
}

// RunCosts is `run_costs` in providers.json (#5337): what each role's run spends of a 5-hour window
// on the subscriptions of one CLI (`cli`), by the item's difficulty (`medium`, `hard`) or for
// every item (`any`, a survey's). Roles: `plan`, `build`, `revise`, `review` (a review run, the own
// review run's fixes included) and `suggest` (a survey, its judge included).
type RunCosts struct {
	CLI   string
	Costs map[string]map[string]RunCost // role -> difficulty, or "any" -> its cost
}

// RunCostRoles are the roles `run_costs` may name.
var RunCostRoles = []string{"plan", "build", "revise", "review", "suggest"}

// RunCostAny is the key of a cost that holds for an item of any difficulty.
var RunCostAny = "any"

// Matches is: the costs hold for `provider`'s runs.
func (x *RunCosts) Matches(provider *Provider) bool {
	return x != nil && provider != nil && provider.CLI == x.CLI
}

// Of is what a run of `role` on an item of `difficulty` costs on `provider`, and whether the table
// says: its difficulty's, else `any`'s, else, for an item nobody rated yet, the dearest it lists,
// since it may turn out hard.
func (x *RunCosts) Of(provider *Provider, role, difficulty string) (RunCost, bool) {
	if !x.Matches(provider) {
		return RunCost{}, false
	}
	byDifficulty, ok := x.Costs[role]
	if !ok {
		return RunCost{}, false
	}
	if cost, ok := byDifficulty[difficulty]; ok {
		return cost, true
	}
	if cost, ok := byDifficulty[RunCostAny]; ok {
		return cost, true
	}
	if difficulty != "" {
		return RunCost{}, false // a difficulty the table leaves out costs nothing it knows of
	}
	var dearest RunCost
	for _, cost := range byDifficulty {
		if cost.Share > dearest.Share {
			dearest = cost
		}
	}
	return dearest, dearest.Share > 0
}

// Dearest is the dearest run of any role but a survey's on `provider`: the room a survey leaves
// for work that may come in before its window resets (`Excess`).
func (x *RunCosts) Dearest(provider *Provider, at, resets time.Time) RunCost {
	var dearest RunCost
	if !x.Matches(provider) {
		return dearest
	}
	need := 0.0
	for role, byDifficulty := range x.Costs {
		if role == "suggest" {
			continue
		}
		for _, cost := range byDifficulty {
			if n := cost.Need(at, resets); n > need {
				need, dearest = n, cost
			}
		}
	}
	return dearest
}

// fiveHour is `entry`'s 5-hour window as the planner reads it now: the cap in force (`CapsAt`, its
// last hour and late week included; 100% where it has none), the share used, and when it resets.
// A window that reset since its reading, or one never read, is all free with no reset known.
func fiveHour(provider *Provider, entry *pyjson.Object, at time.Time, zoneName string) (limit, used float64, resets time.Time) {
	usage := CurrentUsage(provider, entry)
	limit = py.MustFloat(provider.CapsAt(at, zoneName, usage, time.Time{}).GetOr("five_hour", 1.0))
	reading, ok := mapping(usage.Get("five_hour"))
	if !ok {
		return limit, 0, time.Time{}
	}
	resets = clock.ParseISOValue(reading.Get("resets_at"))
	if observed := clock.ParseISOValue(usage.Get("observed_at")); resets.IsZero() && !observed.IsZero() {
		resets = observed.Add(Windows["five_hour"])
	}
	utilization, isNumber := py.Number(reading.Get("utilization"))
	if resets.IsZero() || !resets.After(at) || !isNumber {
		return limit, 0, time.Time{}
	}
	return limit, utilization, resets
}

// Unfit is why a run of `cost` (`what`: "a hard plan") should not start on `provider` now, or ""
// when it fits: its 5-hour window has less room under the cap in force than the run needs before
// the window resets (`RunCost.Need`), so it would be cut off at the cap. The caps themselves, a
// refusal and `start_headroom` are `Refusal`'s.
func Unfit(provider *Provider, entry *pyjson.Object, at time.Time, zoneName string, cost RunCost, what string) string {
	if cost.Share <= 0 {
		return ""
	}
	limit, used, resets := fiveHour(provider, entry, at, zoneName)
	room := pyMax(0, limit-used)
	need := cost.Need(at, resets)
	if room >= need {
		return ""
	}
	when := "its window resets at " + clock.ISO(resets)
	if resets.IsZero() {
		when = "no window is running"
	}
	return fmt.Sprintf("5-hour usage is %s of its %s cap, and %s spends about %s, %s of it before "+
		"the reset (%s): it would be cut off at the cap", py.Percent(used, 0), py.Percent(limit, 0), what,
		cost.Describe(), py.Percent(need, 0), when)
}

// FitsAt is when a run of `cost` that does not fit `provider`'s 5-hour window now (`Unfit`) will,
// with nothing more spent: once what it would spend before the reset shrinks to the room left, and
// at the reset at the latest. The zero time when no reset is known, so waiting frees nothing.
func FitsAt(provider *Provider, entry *pyjson.Object, at time.Time, zoneName string, cost RunCost) time.Time {
	limit, used, resets := fiveHour(provider, entry, at, zoneName)
	if resets.IsZero() || cost.Share <= 0 {
		return time.Time{}
	}
	room := pyMax(0, limit-used)
	early := resets.Add(-time.Duration(cost.Minutes * pyMin(1, room/cost.Share) * float64(time.Minute))).
		Round(time.Second)
	if early.Before(at) {
		return at
	}
	return early
}

// WeekPaceSlack is how far over the even pace of its week (its weekly cap times the share of the
// week gone) a subscription's weekly usage may be and still have room to spare for a survey.
var WeekPaceSlack = 0.05

// Excess is why the excess compute on `provider` cannot hold a survey of `survey` now, or "" when
// it can (#5337): what no work would use. The 5-hour window must hold the survey and, after it, the
// dearest run any queued item could still need before the reset (`RunCosts.Dearest`), so a survey
// never takes room work could use; its weekly usage, where a reading has it, must be at or under
// the week's even pace (plus `WeekPaceSlack`), so it never spends what the rest of the week needs.
// Near the reset the work's share shrinks (`RunCost.Need`), and the end of a window that would go
// unused goes to a survey. Lanes are the caller's: a survey runs only on a lane nothing queued can
// take (`plan.Spare`).
func Excess(provider *Provider, entry *pyjson.Object, at time.Time, zoneName string, costs *RunCosts) string {
	survey, ok := costs.Of(provider, "suggest", RunCostAny)
	if !ok {
		return "" // no cost known: the lanes alone decide, as before #5337
	}
	if until := clock.ParseISOValue(entry.Get("refused_until")); !until.IsZero() && until.After(at) {
		return "it refused a call; its limit resets at " + clock.ISO(until)
	}
	limit, used, resets := fiveHour(provider, entry, at, zoneName)
	work := costs.Dearest(provider, at, resets)
	need := survey.Need(at, resets) + work.Need(at, resets)
	if room := pyMax(0, limit-used); room < need {
		return fmt.Sprintf("5-hour usage is %s of its %s cap: a survey spends about %s, and the "+
			"work it may not crowd out about %s more before the reset, %s in all", py.Percent(used, 0),
			py.Percent(limit, 0), py.Percent(survey.Need(at, resets), 0),
			py.Percent(work.Need(at, resets), 0), py.Percent(need, 0))
	}
	usage := CurrentUsage(provider, entry)
	reading, ok := mapping(usage.Get("seven_day"))
	if !ok {
		return ""
	}
	weekResets := clock.ParseISOValue(reading.Get("resets_at"))
	utilization, isNumber := py.Number(reading.Get("utilization"))
	if weekResets.IsZero() || !weekResets.After(at) || !isNumber {
		return ""
	}
	weekCap := py.MustFloat(provider.CapsAt(at, zoneName, usage, time.Time{}).GetOr("seven_day", 1.0))
	gone := 1 - weekResets.Sub(at).Hours()/Windows["seven_day"].Hours()
	pace := weekCap * pyMax(0, gone)
	if utilization > pace+WeekPaceSlack {
		return fmt.Sprintf("weekly usage is %s, ahead of its week's even pace (%s, %s of the week "+
			"gone): the rest of the week needs it", py.Percent(utilization, 0), py.Percent(pace, 0),
			py.Percent(gone, 0))
	}
	return ""
}

// runCostKeys are a role's keys in `run_costs`: the difficulties, and `any`.
var runCostKeys = []string{"medium", "hard", RunCostAny}

// runCosts reads `run_costs`: nil when providers.json has none.
func runCosts(raw any, where string) *RunCosts {
	if raw == nil {
		return nil
	}
	obj, ok := mapping(raw)
	if !ok {
		configError(`%s: expected an object such as {"cli": "claude", "plan": {"hard": {"share": 0.22, "minutes": 25}}}`, where)
	}
	if unknown := unknownKeys(obj, append([]string{"cli", "note"}, RunCostRoles...)); len(unknown) > 0 {
		configError("%s: unknown keys %s", where, strings.Join(unknown, ", "))
	}
	cli := py.Str(obj.Get("cli"))
	if !slices.Contains(Clis, cli) {
		configError("%s.cli: %s is not one of %s", where, py.Repr(cli), strings.Join(Clis, ", "))
	}
	costs := map[string]map[string]RunCost{}
	for _, role := range RunCostRoles {
		raw := obj.Get(role)
		if raw == nil {
			continue
		}
		byDifficulty, ok := mapping(raw)
		if !ok {
			configError("%s.%s: expected an object of difficulties", where, role)
		}
		if unknown := unknownKeys(byDifficulty, runCostKeys); len(unknown) > 0 {
			configError("%s.%s: unknown keys %s", where, role, strings.Join(unknown, ", "))
		}
		costs[role] = map[string]RunCost{}
		for _, key := range byDifficulty.Keys() {
			costs[role][key] = runCost(byDifficulty.Get(key), fmt.Sprintf("%s.%s.%s", where, role, key))
		}
	}
	return &RunCosts{CLI: cli, Costs: costs}
}

// runCost reads one cost, `{"share": 0.22, "minutes": 25}`.
func runCost(raw any, where string) RunCost {
	obj, ok := mapping(raw)
	if !ok {
		configError(`%s: expected {"share": <a share of the 5-hour window>, "minutes": <minutes>}`, where)
	}
	if unknown := unknownKeys(obj, []string{"share", "minutes"}); len(unknown) > 0 {
		configError("%s: unknown keys %s", where, strings.Join(unknown, ", "))
	}
	share := fraction(obj.Get("share"), where+".share")
	if share == nil {
		configError("%s.share: needs a share of the 5-hour window", where)
	}
	minutes, isNumber := py.Number(obj.Get("minutes"))
	if !isNumber || minutes <= 0 {
		configError("%s.minutes: needs a number of minutes over 0", where)
	}
	return RunCost{Share: *share, Minutes: minutes}
}
