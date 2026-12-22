// #5337: what a run costs (`run_costs`). A run starts only where its 5-hour window can hold
// what it spends before the reset, an item whose owner's window cannot waits for it near the
// reset, and a survey runs on excess compute alone: a strong seat, a window that holds it and,
// while work that may start is queued, the dearest run that work could still need, and a week on
// pace. It asks for as many suggestions as that room holds (#6293).
package tests

import (
	"fmt"
	"strings"
	"testing"
	"time"

	"github.com/Jlore-Studios/JackiOh/bot/go/internal/clock"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/config"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/dashboard"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/fakes"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/hctx"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/herr"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/plan"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/providers"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/pyjson"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/testsupport"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/usage"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/waiting"
)

// runCostReading puts subscription `id`'s 5-hour usage at `utilization`, resetting `resets`
// after now, read just now; `week` (with `weekResets`) adds its weekly reading when over 0.
func runCostReading(ctx *hctx.Context, id string, utilization float64, resets time.Duration, week float64,
	weekResets time.Duration) {
	reading := pyjson.New("five_hour", pyjson.New("utilization", utilization, "resets_at",
		clock.ISO(ctx.Now().Add(resets))), "observed_at", clock.ISO(ctx.Now()))
	if week > 0 {
		reading.Set("seven_day", pyjson.New("utilization", week, "resets_at", clock.ISO(ctx.Now().Add(weekResets))))
	}
	flowUpdate(ctx, func(s *pyjson.Object) { providers.Record(s, id).Set("usage", reading) }, "seed")
}

// claudeReadings puts every Claude account's 5-hour usage at `utilization`, resetting `resets`
// after now.
func claudeReadings(ctx *hctx.Context, utilization float64, resets time.Duration) {
	for _, p := range ctx.Cfg.Pool.Ordered() {
		if p.CLI == "claude" {
			runCostReading(ctx, p.ID, utilization, resets, 0, 0)
		}
	}
}

// scenarioTable is the `run_costs` the scenarios below were written against (#5337, November 2026's
// runs). The committed table moves as the usage issue suggests new figures; scenarioCosts keeps these
// scenarios on this one, so a re-tuning changes TestRunCosts_TheCommittedTable alone.
func scenarioTable() *pyjson.Object {
	cost := func(share float64, minutes int) *pyjson.Object { return pyjson.New("share", share, "minutes", minutes) }
	return pyjson.New("cli", "claude",
		"plan", pyjson.New("hard", cost(0.22, 25), "medium", cost(0.05, 9)),
		"build", pyjson.New("hard", cost(0.16, 96), "medium", cost(0.04, 36)),
		"revise", pyjson.New("hard", cost(0.08, 43), "medium", cost(0.05, 21)),
		"review", pyjson.New("hard", cost(0.06, 26), "medium", cost(0.04, 18)),
		"suggest", pyjson.New("any", cost(0.25, 13), "each", cost(0.07, 2)))
}

// scenarioCosts is `ctx` with the scenarios' table (scenarioTable) in place of the committed one.
func scenarioCosts(ctx *hctx.Context) *hctx.Context {
	raw := testsupport.RawProviders()
	raw.Set("run_costs", scenarioTable())
	ctx.Cfg.Pool.RunCosts = providers.Parse(raw).RunCosts
	return ctx
}

func excessSectionOf(ctx *hctx.Context) []string {
	state := ctx.Store.Load()
	return dashboard.ExcessSection(ctx, state, waiting.Explain(ctx, state, pyjson.New(), nil, ""), nil, nil)
}

// A long run outlasting its window needs only what it spends before the reset; with no window
// running, all of it.
func TestRunCosts_ARunNeedsWhatItSpendsBeforeTheReset(t *testing.T) {
	build := providers.RunCost{Share: 0.16, Minutes: 96}
	at := testsupport.Night
	assertEqual(t, build.Need(at, at.Add(2*time.Hour)), 0.16)
	assertEqual(t, build.Need(at, at.Add(48*time.Minute)), 0.08)
	assertEqual(t, build.Need(at, time.Time{}), 0.16)
	assertEqual(t, build.Need(at, at.Add(-time.Minute)), 0.16)
}

// The committed table holds for the Claude accounts alone; an unrated item costs the dearest of
// its role, since it may turn out hard, and a survey is `any`.
func TestRunCosts_TheCommittedTable(t *testing.T) {
	pool := testsupport.MakeConfig().Pool
	claude, gpt := pool.Get("claude-3"), pool.Get("gpt")
	cost, ok := pool.RunCosts.Of(claude, "plan", "hard")
	assertEqual(t, []any{cost, ok}, []any{providers.RunCost{Share: 0.12, Minutes: 21}, true})
	cost, _ = pool.RunCosts.Of(claude, "plan", "")
	assertEqual(t, cost, providers.RunCost{Share: 0.12, Minutes: 21})
	cost, _ = pool.RunCosts.Of(claude, "suggest", providers.RunCostAny)
	assertEqual(t, cost, providers.RunCost{Share: 0.083, Minutes: 8})
	cost, _ = pool.RunCosts.Of(claude, "suggest", providers.RunCostEach)
	assertEqual(t, cost, providers.RunCost{Share: 0.037, Minutes: 2})
	_, ok = pool.RunCosts.Of(gpt, "plan", "hard")
	assertFalse(t, ok)
	total, what := plan.RunCostOf(pool, claude, "hard", "plan", "build")
	assertEqual(t, []any{total.Share, total.Minutes, what}, []any{0.21, 104.0, "a hard plan and build"})
}

func TestRunCosts_ABadTableIsRefused(t *testing.T) {
	for _, bad := range []struct {
		costs *pyjson.Object
		words string
	}{
		{pyjson.New("cli", "claude", "deploy", pyjson.New()), "unknown keys deploy"},
		{pyjson.New("cli", "nobody"), "is not one of"},
		{pyjson.New("cli", "claude", "plan", pyjson.New("easy", pyjson.New("share", 0.1, "minutes", 5))), "unknown keys easy"},
		{pyjson.New("cli", "claude", "plan", pyjson.New("hard", pyjson.New("share", 1.5, "minutes", 5))), "outside"},
		{pyjson.New("cli", "claude", "plan", pyjson.New("hard", pyjson.New("share", 0.2, "minutes", 0))), "minutes"},
		// Only a survey is priced by its suggestions (#6293).
		{pyjson.New("cli", "claude", "plan", pyjson.New("each", pyjson.New("share", 0.1, "minutes", 5))), "unknown keys each"},
	} {
		raw := testsupport.RawProviders()
		raw.Set("run_costs", bad.costs)
		assertRaisesRegex[*herr.ConfigError](t, bad.words, func() { providers.Parse(raw) })
	}
}

// claude-4 is at 60% of its 70% cap, its window resetting in 100 minutes: its caps let a build
// start, but a hard one spends 16% of a window over 96 minutes, all before the reset, and it has
// 10%. A medium one (4%) fits now; the hard one fits once what it spends before the reset
// shrinks to 10%, 60 minutes before it.
func TestRunCosts_AHardBuildWaitsForRoomAMediumOneFitsNow(t *testing.T) {
	env := map[string]string{"HARNESS_SECRETS_SET": "CLAUDE_CODE_OAUTH_TOKEN_4"}
	_, ctx := ownershipWorld(env, nil)
	scenarioCosts(ctx)
	runCostReading(ctx, "claude-4", 0.60, 100*time.Minute, 0, 0)
	state := ctx.Store.Load()
	p := ctx.Cfg.Pool.Get("claude-4")
	assertTrue(t, plan.Fits(ctx, state, p, "medium", false, "build"), "a medium build fits")
	assertFalse(t, plan.Fits(ctx, state, p, "hard", false, "build"))
	assertTrue(t, plan.Fits(ctx, state, p, "hard", true, "build"), "forced, it starts")
	assertIn(t, "a hard build spends about 16% of a 5-hour window over 96 minutes, 16% of it before the "+
		"reset", plan.Unfit(ctx, state, p, "hard", "build"))
	cost, _ := plan.RunCostOf(ctx.Cfg.Pool, p, "hard", "build")
	entry := providers.PeekRecord(state, "claude-4")
	fits := providers.FitsAt(p, entry, ctx.Now(), ctx.Cfg.Timezone, cost)
	assertEqual(t, fits, ctx.Now().Add(40*time.Minute))
	assertEqual(t, providers.Unfit(p, entry, fits, ctx.Cfg.Timezone, cost, "a hard build"), "")
}

// An item its owner's window cannot hold now waits for it, near the reset, rather than go to a
// subscription that would start it afresh; one it could hold only past the hold goes now.
func TestRunCosts_AnOwnedItemWaitsUntilItsOwnersWindowHoldsIt(t *testing.T) {
	env := map[string]string{"HARNESS_SECRETS_SET": "CLAUDE_CODE_OAUTH_TOKEN_6 CLAUDE_CODE_OAUTH_TOKEN_3"}
	gh, ctx := ownershipWorld(env, nil)
	scenarioCosts(ctx)
	gh.AddIssue(12, fakes.Issue{Labels: flowLabels(config.LabelBuild, "difficulty:hard")})
	flowUpdateItem(ctx, 12, pyjson.New("planned_at", clock.ISO(testsupport.Day), "planned_tier", "strong",
		"owner", "claude-6", "owner_why", "it planned it"))
	runCostReading(ctx, "claude-6", 0.60, 100*time.Minute, 0, 0)
	planned := flowMake(ctx)
	assertEqual(t, planned.Get("action"), "none")
	assertEqual(t, dig(t, ownershipRecord(ctx, 12), "hold", "until"), clock.ISO(ctx.Now().Add(40*time.Minute)))
	assertIn(t, "would be cut off at the cap", planned.Str("reason"))
	// Its window resetting in four and a half hours, it would fit only past the two hours an item
	// waits: claude-3, with no cap and no reading, takes it, and says why.
	gh2, ctx2 := ownershipWorld(env, nil)
	scenarioCosts(ctx2)
	gh2.AddIssue(12, fakes.Issue{Labels: flowLabels(config.LabelBuild, "difficulty:hard")})
	flowUpdateItem(ctx2, 12, pyjson.New("planned_at", clock.ISO(testsupport.Day), "planned_tier", "strong",
		"owner", "claude-6", "owner_why", "it planned it"))
	runCostReading(ctx2, "claude-6", 0.60, 270*time.Minute, 0, 0)
	planned = flowMake(ctx2)
	assertEqual(t, []any{planned.Get("action"), planned.Get("provider")}, []any{"build", "claude-3"})
	assertIn(t, "would be cut off at the cap", ownershipRecord(ctx2, 12).Str("owner_why"))
}

// Every Claude account at 70% of its window with 90 minutes to go: a survey of one suggestion (25% and 7%)
// fits none, so no survey starts, though lanes are spare; with work queued that may start, half
// (`suggestions.work_reserve`, #5841) of the dearest run it could still need (a hard plan, 22%) is kept
// free too. Ten minutes from claude-3's reset, the survey spends 19% before it and its suggestion 7%: the
// end of that window would go unused, and a survey of one takes it, though not while work is queued that
// might want the 4% the plan would spend.
func TestRunCosts_ASurveyRunsOnExcessComputeAlone(t *testing.T) {
	ctx := scenarioCosts(spareNight(20, 6))
	claudeReadings(ctx, 0.70, 90*time.Minute)
	state := ctx.Store.Load()
	lanes := waiting.LanesOf(ctx, state, pyjson.New())
	spare := plan.Spare(ctx, state, lanes, false)
	assertTrue(t, plan.SpareTotal(spare) > 0, "lanes are spare")
	claude3 := ctx.Cfg.Pool.Get("claude-3")
	assertIn(t, "5-hour usage is 70% of its 100% cap: a survey of one suggestion spends about 32%, and the "+
		"work it may not crowd out about 11% more before the reset, 43% in all", plan.SurveyExcess(ctx, state, claude3, true))
	alone := plan.SurveyExcess(ctx, state, claude3, false)
	assertIn(t, "5-hour usage is 70% of its 100% cap: a survey of one suggestion spends about 32%", alone)
	assertNotIn(t, "crowd out", alone)
	assertTrue(t, plan.SurveyProvider(ctx, state, lanes, false, "", spare, false) == nil, "no survey")
	idleNow(ctx)
	assertEqual(t, surveyClaim(ctx, "101").Get("action"), "none")
	assertTrue(t, plan.SurveyProvider(ctx, state, lanes, true, "", spare, false) != nil, "a forced survey")

	runCostReading(ctx, "claude-3", 0.70, 10*time.Minute, 0, 0)
	state = ctx.Store.Load()
	assertEqual(t, plan.SurveyExcess(ctx, state, claude3, false), "")
	assertEqual(t, plan.SurveyCount(ctx, state, claude3, false, 4), 1)
	assertEqual(t, plan.SurveyCount(ctx, state, claude3, true, 4), 0)
	planned := surveyClaim(ctx, "102")
	assertEqual(t, []any{planned.Get("action"), planned.Get("provider"), planned.Get("count")},
		[]any{"suggest", "claude-3", 1})
}

// #6293: a survey asks for as many suggestions as its window's excess holds, at most
// `suggestions.per_survey` (4): with 90 minutes to go, a window 30% spent holds 4 (the survey's 25% and
// 7% each), 60% spent 2, 65% one and 70% none. A window with 40% left once held no survey at all, when
// one was priced at a flat 47%.
func TestRunCosts_ASurveyAsksForWhatItsWindowHolds(t *testing.T) {
	ctx := scenarioCosts(spareNight(20, 6))
	claude3 := ctx.Cfg.Pool.Get("claude-3")
	for used, want := range map[float64]int{0.30: 4, 0.60: 2, 0.65: 1, 0.70: 0} {
		runCostReading(ctx, "claude-3", used, 90*time.Minute, 0, 0)
		assertEqual(t, plan.SurveyCount(ctx, ctx.Store.Load(), claude3, false, 4), want, used)
	}
	// Queued work that may start keeps half a hard plan (11%) free: 30% spent holds 4 still, 50% only 2.
	runCostReading(ctx, "claude-3", 0.30, 90*time.Minute, 0, 0)
	assertEqual(t, plan.SurveyCount(ctx, ctx.Store.Load(), claude3, true, 4), 4)
	runCostReading(ctx, "claude-3", 0.50, 90*time.Minute, 0, 0)
	assertEqual(t, plan.SurveyCount(ctx, ctx.Store.Load(), claude3, true, 4), 2)
	assertEqual(t, plan.SurveyCount(ctx, ctx.Store.Load(), claude3, false, 4), 3)
	// The plan claims what the window holds: every account at 60%, a survey of 2.
	claudeReadings(ctx, 0.60, 90*time.Minute)
	idleNow(ctx)
	planned := surveyClaim(ctx, "101")
	assertEqual(t, []any{planned.Get("action"), planned.Get("count")}, []any{"suggest", 2})
}

// #6293: work on hold (`human`) waits for a person, not for a window, so it reserves nothing a survey
// may not take: every account at 50%, a survey of 3, where work that may start would leave it 2.
func TestRunCosts_HeldWorkReservesNothing(t *testing.T) {
	ctx := scenarioCosts(spareNight(20, 6))
	ctx.GH.(*fakes.FakeGitHub).AddIssue(12, fakes.Issue{Labels: flowLabels(config.LabelBuild, config.LabelHuman)})
	claudeReadings(ctx, 0.50, 90*time.Minute)
	state := ctx.Store.Load()
	assertFalse(t, dashboard.QueuedIn(waiting.Explain(ctx, state, pyjson.New(), nil, "")))
	idleNow(ctx)
	planned := surveyClaim(ctx, "101")
	assertEqual(t, []any{planned.Get("action"), planned.Get("count")}, []any{"suggest", 3})
	assertEqual(t, plan.SurveyCount(ctx, state, ctx.Cfg.Pool.Get("claude-3"), true, 4), 2)
	assertIn(t, dashboard.SurveyMay+", of 3 suggestions", strings.Join(excessSectionOf(ctx), "\n"))
}

// An account with no window running has all of one, but its week sets the pace: at 80% of its
// week with four of its seven days gone, the rest of the week needs what a survey would spend.
func TestRunCosts_ASurveyLeavesTheWeekOnPace(t *testing.T) {
	ctx := scenarioCosts(spareNight(20, 6))
	p := ctx.Cfg.Pool.Get("claude-8")
	assertEqual(t, plan.SurveyExcess(ctx, ctx.Store.Load(), p, false), "")
	runCostReading(ctx, "claude-8", 0.0, -time.Minute, 0.80, 72*time.Hour)
	assertIn(t, "weekly usage is 80%, ahead of its week's even pace (57%", plan.SurveyExcess(ctx, ctx.Store.Load(), p, false))
	runCostReading(ctx, "claude-8", 0.0, -time.Minute, 0.55, 72*time.Hour)
	assertEqual(t, plan.SurveyExcess(ctx, ctx.Store.Load(), p, false), "")
}

func TestRunCosts_TheExcessSectionSaysWhereASurveyMayRun(t *testing.T) {
	ctx := scenarioCosts(spareNight(20, 6))
	// At 70% with 90 minutes to go, a survey of one suggestion (32%) fits no window; at 60% it fits
	// claude-3's, and so it does ten minutes from the reset at 70%.
	claudeReadings(ctx, 0.70, 90*time.Minute)
	section := strings.Join(excessSectionOf(ctx), "\n")
	assertIn(t, "🔍 **No survey either**: none of them may run one now (`claude-3`: 5-hour usage is 70% "+
		"of its 100% cap", section)
	assertIn(t, "| `claude-3` | 2 | "+dashboard.NoIssue+": queue 2 more, 🔴 hard or 🟡 medium; "+
		dashboard.SurveyNot+": 5-hour usage is 70% of its 100% cap", section)
	runCostReading(ctx, "claude-3", 0.60, 90*time.Minute, 0, 0)
	assertIn(t, "🔍 **A survey may use them** at the next run, on `claude-3`:", strings.Join(excessSectionOf(ctx), "\n"))
	runCostReading(ctx, "claude-3", 0.70, 10*time.Minute, 0, 0)
	assertIn(t, "| `claude-3` | 2 | "+dashboard.NoIssue+": queue 2 more, 🔴 hard or 🟡 medium; "+
		dashboard.SurveyMay, strings.Join(excessSectionOf(ctx), "\n"))
}

func TestRunCosts_TheUsageIssueSuggestsANewCost(t *testing.T) {
	ctx := scenarioCosts(testsupport.MakeCtx(fakes.NewFakeGitHub()))
	n := usage.N
	f := &usage.Facts{Now: usageAt}
	for i := range 12 {
		end := usageAt.Add(-time.Duration(i) * 3 * time.Hour)
		f.Runs = append(f.Runs, &usage.Run{EndedAt: end, RunID: "r" + string(rune('a'+i)), Subscription: "claude-3",
			Kind: "plan", Difficulty: "hard", ModelMinutes: n(40), Util5hStart: n(10), Util5hEnd: n(40)})
	}
	var found *usage.Suggestion
	for _, s := range usage.Suggestions(ctx, f) {
		if s.Key == "run_costs.plan.hard" {
			found = s
		}
	}
	assertTrue(t, found != nil, "a suggestion for run_costs.plan.hard")
	assertEqual(t, []any{found.Now, found.Suggested}, []any{"22% over 25 min", "30% over 40 min"})
	assertIn(t, "the 12 runs of it that ran alone", found.Evidence)
	f2 := &usage.Facts{Now: usageAt, Runs: append([]*usage.Run{}, f.Runs...)}
	f2.Runs = append(f2.Runs, &usage.Run{EndedAt: usageAt.Add(-10 * time.Minute), RunID: "x",
		Subscription: "claude-3", Kind: "build", Difficulty: "hard", ModelMinutes: n(30), Util5hStart: n(0),
		Util5hEnd: n(90)})
	for _, s := range usage.Suggestions(ctx, f2) {
		assertTrue(t, s.Key != "run_costs.build.hard", "an overlapping run counts")
	}
}

func TestRunCosts_TheQueueSaysWhenAWindowWillHoldIt(t *testing.T) {
	env := map[string]string{"HARNESS_SECRETS_SET": "CLAUDE_CODE_OAUTH_TOKEN_4"}
	gh, ctx := ownershipWorld(env, nil)
	scenarioCosts(ctx)
	gh.AddIssue(12, fakes.Issue{Labels: flowLabels(config.LabelBuild, "difficulty:hard")})
	flowUpdateItem(ctx, 12, pyjson.New("planned_at", clock.ISO(testsupport.Day), "planned_tier", "strong"))
	runCostReading(ctx, "claude-4", 0.60, 100*time.Minute, 0, 0)
	assertEqual(t, flowMake(ctx).Get("action"), "none")
	explained := waiting.Explain(ctx, ctx.Store.Load(), pyjson.New(), nil, "")
	assertIn(t, "first free `claude-4` at "+plan.Clock(ctx, ctx.Now().Add(40*time.Minute)), explained.Rows[0].Waiting)
}

// surveyRuns are `len(asked)` surveys on claude-3, three hours apart so each ran alone, each asking for
// `asked[i]` and spending `share(asked[i])` points of its window over `minutes(asked[i])` model minutes.
func surveyRuns(asked []float64, share, minutes func(float64) float64) *usage.Facts {
	n := usage.N
	f := &usage.Facts{Now: usageAt}
	for i, a := range asked {
		end := usageAt.Add(-time.Duration(i) * 3 * time.Hour)
		f.Runs = append(f.Runs, &usage.Run{EndedAt: end, RunID: fmt.Sprint("s", i), Subscription: "claude-3",
			Kind: "suggest", ModelMinutes: n(minutes(a)), Util5hStart: n(10), Util5hEnd: n(10 + share(a)),
			Asked: n(a)})
	}
	return f
}

func runCostSuggestions(ctx *hctx.Context, f *usage.Facts) map[string]*usage.Suggestion {
	found := map[string]*usage.Suggestion{}
	for _, s := range usage.Suggestions(ctx, f) {
		if strings.HasPrefix(s.Key, "run_costs.suggest") {
			found[s.Key] = s
		}
	}
	return found
}

// #6294: with what each survey asked for recorded, the usage issue splits a survey's cost. Twelve surveys
// alone asking for 1 to 4, each spending 30 points plus 10 a suggestion over 13 minutes plus 2 a suggestion:
// `each` is the slope, 10% over 2 minutes (the table says 7%), and `any` what is left, 30% over 13 (it
// says 25%).
func TestRunCosts_TheUsageIssueSplitsASurveysCost(t *testing.T) {
	ctx := scenarioCosts(testsupport.MakeCtx(fakes.NewFakeGitHub()))
	asked := []float64{1, 2, 3, 4, 1, 2, 3, 4, 1, 2, 3, 4}
	found := runCostSuggestions(ctx, surveyRuns(asked, func(a float64) float64 { return 30 + 10*a },
		func(a float64) float64 { return 13 + 2*a }))
	assertEqual(t, len(found), 2)
	each, base := found["run_costs.suggest.each"], found["run_costs.suggest.any"]
	assertEqual(t, []any{each.Now, each.Suggested}, []any{"7% over 2 min", "10% over 2 min"})
	assertEqual(t, []any{base.Now, base.Suggested}, []any{"25% over 13 min", "30% over 13 min"})
	assertIn(t, "the 12 surveys that ran alone", base.Evidence)
	assertIn(t, "less 10% a suggestion", base.Evidence)
	// Spending what the table says (25 and 7 a suggestion), nothing moves.
	assertEqual(t, len(runCostSuggestions(ctx, surveyRuns(asked, func(a float64) float64 { return 25 + 7*a },
		func(a float64) float64 { return 13 + 2*a }))), 0)
}

// #6294: every survey asking for 4 gives no slope, so `any` is read against the table's `each` (7%): 60
// points less 28 is 32%, and `each` is left alone. Surveys that do not say what they asked for (delivered
// before the column) count for nothing, however much they spent.
func TestRunCosts_TheUsageIssueReadsAnyAgainstTheTablesEach(t *testing.T) {
	ctx := scenarioCosts(testsupport.MakeCtx(fakes.NewFakeGitHub()))
	same := make([]float64, 12)
	for i := range same {
		same[i] = 4
	}
	found := runCostSuggestions(ctx, surveyRuns(same, func(float64) float64 { return 60 },
		func(float64) float64 { return 20 }))
	assertEqual(t, len(found), 1)
	assertEqual(t, found["run_costs.suggest.any"].Suggested, "32% over 12 min")
	old := surveyRuns(same, func(float64) float64 { return 60 }, func(float64) float64 { return 20 })
	for _, r := range old.Runs {
		r.Asked = usage.Num{}
	}
	assertEqual(t, len(runCostSuggestions(ctx, old)), 0)
}

// #6293: a table with no `suggest.each` prices a survey as a whole, as before: one that fits asks for
// all it may, one that does not asks for none.
func TestRunCosts_ASurveyWithNoPricePerSuggestionAsksForAll(t *testing.T) {
	ctx := scenarioCosts(spareNight(20, 6))
	p := ctx.Cfg.Pool.Get("claude-3")
	costs := &providers.RunCosts{CLI: "claude", Costs: map[string]map[string]providers.RunCost{
		"suggest": {providers.RunCostAny: {Share: 0.47, Minutes: 21}}}}
	runCostReading(ctx, "claude-3", 0.50, 90*time.Minute, 0, 0)
	entry := providers.PeekRecord(ctx.Store.Load(), "claude-3")
	count, why := providers.SurveyRoom(p, entry, ctx.Now(), ctx.Cfg.Timezone, costs, 0, 4)
	assertEqual(t, []any{count, why}, []any{4, ""})
	runCostReading(ctx, "claude-3", 0.60, 90*time.Minute, 0, 0)
	entry = providers.PeekRecord(ctx.Store.Load(), "claude-3")
	count, why = providers.SurveyRoom(p, entry, ctx.Now(), ctx.Cfg.Timezone, costs, 0, 4)
	assertEqual(t, count, 0)
	assertIn(t, "a survey spends about 47%", why)
}
