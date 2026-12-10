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

// What a run costs, and whether the 5-hour window it starts in can hold it (#5337). A hard plan on
// Opus spends about 22% of a window (75th percentile of November's runs alone, from `_bot-usage`);
// runs that started inside their window's last fifth were cut off at the cap and most lost their
// session (14% of November's Claude usage). `run_costs` says what each kind of run spends, and a run
// starts only where its window has that room before it resets (`Unfit`); near the reset a long run
// needs only what it spends before the window turns over. A survey takes only what no work would, and
// asks for as many suggestions as that room holds (`SurveyRoom`): `suggest.any` is a survey that opens
// none (reading the repository), `suggest.each` what one more suggestion and its judging add.

// RunCost is what one kind of run typically spends of its subscription's 5-hour window: Share of
// the window, over Minutes of model time.
type RunCost struct {
	Share   float64
	Minutes float64
}

// Need is the share of its 5-hour window a run of `x` should find free to start at `at`, in a
// window that resets at `resets`: all of Share when it should end before the reset, else what it
// spends until the reset at an even rate (the rest comes out of the next window). A zero `resets`
// (no window running, or one that reset since its reading) needs all of it.
func (x RunCost) Need(at, resets time.Time) float64 {
	if resets.IsZero() || !resets.After(at) || x.Minutes <= 0 {
		return x.Share
	}
	return x.Share * math.Min(1, resets.Sub(at).Minutes()/x.Minutes)
}

func (x RunCost) Describe() string {
	return fmt.Sprintf("%s of a 5-hour window over %s minutes", py.Percent(x.Share, 0), trimmed(x.Minutes))
}

func trimmed(v float64) string {
	return strings.TrimSuffix(strings.TrimRight(fmt.Sprintf("%.1f", v), "0"), ".")
}

// RunCosts is `run_costs` in providers.json (#5337): what each role's run spends of a 5-hour
// window on the subscriptions of one CLI (`cli`), by the item's difficulty or for every item
// (`any`, a survey's). Roles: `plan`, `build`, `revise`, `review` (the own review run's fixes
// included) and `suggest` (a survey, its judge included: `any` for the survey itself and, optionally,
// `each` for every suggestion it asks for).
type RunCosts struct {
	CLI   string
	Costs map[string]map[string]RunCost // role -> difficulty, or "any" -> its cost
}

var RunCostRoles = []string{"plan", "build", "revise", "review", "suggest"}

var RunCostAny = "any"

// RunCostEach is the key of what one more suggestion adds to a survey (`suggest.each`): a survey that asks
// for n spends `any` plus n times `each`.
var RunCostEach = "each"

func (x *RunCosts) Matches(provider *Provider) bool {
	return x != nil && provider != nil && provider.CLI == x.CLI
}

// Of is what a run of `role` on an item of `difficulty` costs on `provider`, and whether the table
// says: its difficulty's, else `any`'s, else, for an unrated item, the dearest it lists.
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

// fiveHour is `entry`'s 5-hour window as the planner reads it now: the cap in force (`CapsAt`;
// 100% where none), the share used, and when it resets. A window that reset since its reading, or
// never read, is all free with no reset known.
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
// the window resets (`RunCost.Need`). Caps, a refusal and `start_headroom` are `Refusal`'s.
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
// with nothing more spent: once what it would spend before the reset shrinks to the room left, at
// the reset at the latest. Zero when no reset is known.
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

// WeekPaceSlack is how far over the even pace of its week (weekly cap times the share of the week
// gone) weekly usage may be and still have room for a survey.
var WeekPaceSlack = 0.05

// SurveyRoom is how many suggestions a survey on `provider` may ask for on its excess compute now, at
// most `most`, and why it may not run at all when that is 0 (#5337, #PRNUM): what no work would use.
// The 5-hour window must hold the survey (`suggest.any`, plus `suggest.each` for every suggestion it asks
// for) and then `reserve` of the dearest run work could still need before the reset (`RunCosts.Dearest`);
// weekly usage, where read, must be at or under the week's even pace (plus `WeekPaceSlack`). Near the
// reset the shares shrink (`RunCost.Need`). With no `each`, a survey that fits asks for `most`. Lanes are
// the caller's: a survey runs only on a lane nothing queued can take (`plan.Spare`).
//
// `reserve` is the share of that dearest run the window keeps free (`suggestions.work_reserve`, #5841): 1
// keeps all of it, 0 none. The caller passes 0 when nothing queued could come to the window (#PRNUM).
func SurveyRoom(provider *Provider, entry *pyjson.Object, at time.Time, zoneName string, costs *RunCosts,
	reserve float64, most int) (int, string) {
	survey, ok := costs.Of(provider, "suggest", RunCostAny)
	if !ok {
		return most, "" // no cost known: the lanes alone decide, as before #5337
	}
	if until := clock.ParseISOValue(entry.Get("refused_until")); !until.IsZero() && until.After(at) {
		return 0, "it refused a call; its limit resets at " + clock.ISO(until)
	}
	limit, used, resets := fiveHour(provider, entry, at, zoneName)
	keep := costs.Dearest(provider, at, resets).Need(at, resets) * reserve
	base := survey.Need(at, resets)
	each, priced := costs.Costs["suggest"][RunCostEach]
	one := base
	what := "a survey"
	if priced {
		one += each.Need(at, resets)
		what = "a survey of one suggestion"
	}
	room := pyMax(0, limit-used)
	if room < one+keep {
		why := fmt.Sprintf("5-hour usage is %s of its %s cap: %s spends about %s", py.Percent(used, 0),
			py.Percent(limit, 0), what, py.Percent(one, 0))
		if keep > 0 {
			why += fmt.Sprintf(", and the work it may not crowd out about %s more before the reset, %s in all",
				py.Percent(keep, 0), py.Percent(one+keep, 0))
		}
		return 0, why
	}
	count := most
	if priced && each.Need(at, resets) > 0 {
		count = min(most, int(math.Floor((room-keep-base)/each.Need(at, resets)+1e-9)))
	}
	usage := CurrentUsage(provider, entry)
	reading, ok := mapping(usage.Get("seven_day"))
	if !ok {
		return count, ""
	}
	weekResets := clock.ParseISOValue(reading.Get("resets_at"))
	utilization, isNumber := py.Number(reading.Get("utilization"))
	if weekResets.IsZero() || !weekResets.After(at) || !isNumber {
		return count, ""
	}
	weekCap := py.MustFloat(provider.CapsAt(at, zoneName, usage, time.Time{}).GetOr("seven_day", 1.0))
	gone := 1 - weekResets.Sub(at).Hours()/Windows["seven_day"].Hours()
	pace := weekCap * pyMax(0, gone)
	if utilization > pace+WeekPaceSlack {
		return 0, fmt.Sprintf("weekly usage is %s, ahead of its week's even pace (%s, %s of the week "+
			"gone): the rest of the week needs it", py.Percent(utilization, 0), py.Percent(pace, 0),
			py.Percent(gone, 0))
	}
	return count, ""
}

var runCostKeys = []string{"medium", "hard", RunCostAny}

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
		keys := runCostKeys
		if role == "suggest" {
			keys = append(slices.Clone(runCostKeys), RunCostEach) // what one more suggestion adds (#PRNUM)
		}
		if unknown := unknownKeys(byDifficulty, keys); len(unknown) > 0 {
			configError("%s.%s: unknown keys %s", where, role, strings.Join(unknown, ", "))
		}
		costs[role] = map[string]RunCost{}
		for _, key := range byDifficulty.Keys() {
			costs[role][key] = runCost(byDifficulty.Get(key), fmt.Sprintf("%s.%s.%s", where, role, key))
		}
	}
	return &RunCosts{CLI: cli, Costs: costs}
}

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
