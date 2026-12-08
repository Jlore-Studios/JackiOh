// #5337: what a run costs (`run_costs`). A run starts only where its 5-hour window can hold
// what it spends before the reset, an item whose owner's window cannot waits for it near the
// reset, and a survey runs on excess compute alone: a strong seat, a window that holds it and
// the dearest run work could still need, and a week on pace.
package tests

import (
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
	assertEqual(t, []any{cost, ok}, []any{providers.RunCost{Share: 0.22, Minutes: 25}, true})
	cost, _ = pool.RunCosts.Of(claude, "plan", "")
	assertEqual(t, cost, providers.RunCost{Share: 0.22, Minutes: 25})
	cost, _ = pool.RunCosts.Of(claude, "suggest", providers.RunCostAny)
	assertEqual(t, cost, providers.RunCost{Share: 0.47, Minutes: 21})
	_, ok = pool.RunCosts.Of(gpt, "plan", "hard")
	assertFalse(t, ok)
	total, what := plan.RunCostOf(pool, claude, "hard", "plan", "build")
	assertEqual(t, []any{total.Share, total.Minutes, what}, []any{0.38, 121.0, "a hard plan and build"})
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
	env := map[string]string{"HARNESS_SECRETS_SET": "CLAUDE_CODE_OAUTH_TOKEN_4 CLAUDE_CODE_OAUTH_TOKEN_3"}
	gh, ctx := ownershipWorld(env, nil)
	gh.AddIssue(12, fakes.Issue{Labels: flowLabels(config.LabelBuild, "difficulty:hard")})
	flowUpdateItem(ctx, 12, pyjson.New("planned_at", clock.ISO(testsupport.Day), "planned_tier", "strong",
		"owner", "claude-4", "owner_why", "it planned it"))
	runCostReading(ctx, "claude-4", 0.59, 100*time.Minute, 0, 0) // under its 70% cap less `start_headroom`
	planned := flowMake(ctx)
	assertEqual(t, planned.Get("action"), "none")
	assertEqual(t, dig(t, ownershipRecord(ctx, 12), "hold", "until"), clock.ISO(ctx.Now().Add(34*time.Minute)))
	assertIn(t, "would be cut off at the cap", planned.Str("reason"))
	// Its window resetting in four and a half hours, it would fit only past the two hours an item
	// waits: claude-3, with no cap and no reading, takes it, and says why.
	gh2, ctx2 := ownershipWorld(env, nil)
	gh2.AddIssue(12, fakes.Issue{Labels: flowLabels(config.LabelBuild, "difficulty:hard")})
	flowUpdateItem(ctx2, 12, pyjson.New("planned_at", clock.ISO(testsupport.Day), "planned_tier", "strong",
		"owner", "claude-4", "owner_why", "it planned it"))
	runCostReading(ctx2, "claude-4", 0.59, 270*time.Minute, 0, 0)
	planned = flowMake(ctx2)
	assertEqual(t, []any{planned.Get("action"), planned.Get("provider")}, []any{"build", "claude-3"})
	assertIn(t, "would be cut off at the cap", ownershipRecord(ctx2, 12).Str("owner_why"))
}

// Every Claude account at half its window with 90 minutes to go: a survey (47%) and half
// (`suggestions.work_reserve`, #5841) of the dearest run work could still need (a hard plan, 22%) fit
// none, so no survey starts, though lanes are spare. Ten minutes from claude-3's reset, the survey spends 22% before it and the plan 9%:
// the end of that window would go unused, and the survey takes it.
func TestRunCosts_ASurveyRunsOnExcessComputeAlone(t *testing.T) {
	ctx := spareNight(20, 6)
	claudeReadings(ctx, 0.50, 90*time.Minute)
	state := ctx.Store.Load()
	lanes := waiting.LanesOf(ctx, state, pyjson.New())
	spare := plan.Spare(ctx, state, lanes, false)
	assertTrue(t, plan.SpareTotal(spare) > 0, "lanes are spare")
	assertIn(t, "a survey spends about 47%, and the work it may not crowd out about 11% more before the "+
		"reset, 58% in all", plan.SurveyExcess(ctx, state, ctx.Cfg.Pool.Get("claude-3")))
	assertTrue(t, plan.SurveyProvider(ctx, state, lanes, false, "", spare, nil) == nil, "no survey")
	idleNow(ctx)
	assertEqual(t, surveyClaim(ctx, "101").Get("action"), "none")
	assertTrue(t, plan.SurveyProvider(ctx, state, lanes, true, "", spare, nil) != nil, "a forced survey")

	runCostReading(ctx, "claude-3", 0.50, 10*time.Minute, 0, 0)
	assertEqual(t, plan.SurveyExcess(ctx, ctx.Store.Load(), ctx.Cfg.Pool.Get("claude-3")), "")
	planned := surveyClaim(ctx, "102")
	assertEqual(t, []any{planned.Get("action"), planned.Get("provider")}, []any{"suggest", "claude-3"})
}

// An account with no window running has all of one, but its week sets the pace: at 80% of its
// week with four of its seven days gone, the rest of the week needs what a survey would spend.
func TestRunCosts_ASurveyLeavesTheWeekOnPace(t *testing.T) {
	ctx := spareNight(20, 6)
	p := ctx.Cfg.Pool.Get("claude-8")
	assertEqual(t, plan.SurveyExcess(ctx, ctx.Store.Load(), p), "")
	runCostReading(ctx, "claude-8", 0.0, -time.Minute, 0.80, 72*time.Hour)
	assertIn(t, "weekly usage is 80%, ahead of its week's even pace (57%", plan.SurveyExcess(ctx, ctx.Store.Load(), p))
	runCostReading(ctx, "claude-8", 0.0, -time.Minute, 0.55, 72*time.Hour)
	assertEqual(t, plan.SurveyExcess(ctx, ctx.Store.Load(), p), "")
}

func TestRunCosts_TheExcessSectionSaysWhereASurveyMayRun(t *testing.T) {
	ctx := spareNight(20, 6)
	ctx.Cfg.SuggestionsSurveyOn = nil // the excess rule, which `survey_on` would pass over (#6051)
	// At 45% with 90 minutes to go, the survey (47%) and half the dearest run (11%) fit no window; at 40%
	// they fit claude-3's (`suggestions.work_reserve`, #5841).
	claudeReadings(ctx, 0.45, 90*time.Minute)
	section := strings.Join(excessSectionOf(ctx), "\n")
	assertIn(t, "with none named, on excess compute alone (`run_costs`)", section)
	assertIn(t, "None has it now (`claude-3`: 5-hour usage is 45% of its 100% cap", section)
	runCostReading(ctx, "claude-3", 0.40, 90*time.Minute, 0, 0)
	assertIn(t, "Now on `claude-3`.", strings.Join(excessSectionOf(ctx), "\n"))
	runCostReading(ctx, "claude-3", 0.45, 10*time.Minute, 0, 0)
	assertIn(t, "Now on `claude-3`.", strings.Join(excessSectionOf(ctx), "\n"))
}

func TestRunCosts_TheUsageIssueSuggestsANewCost(t *testing.T) {
	ctx := testsupport.MakeCtx(fakes.NewFakeGitHub())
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
	gh.AddIssue(12, fakes.Issue{Labels: flowLabels(config.LabelBuild, "difficulty:hard")})
	flowUpdateItem(ctx, 12, pyjson.New("planned_at", clock.ISO(testsupport.Day), "planned_tier", "strong"))
	runCostReading(ctx, "claude-4", 0.60, 100*time.Minute, 0, 0)
	assertEqual(t, flowMake(ctx).Get("action"), "none")
	explained := waiting.Explain(ctx, ctx.Store.Load(), pyjson.New(), nil, "")
	assertIn(t, "first free `claude-4` at "+plan.Clock(ctx, ctx.Now().Add(40*time.Minute)), explained.Rows[0].Waiting)
}
