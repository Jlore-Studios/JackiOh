package tests

// #6047: a build, a revision or a plan starts only `start_headroom` under each cap, 10 points of the
// 5-hour window since #6047 (5 until then: 58 of the 60 runs that started within 5% of a cap in the 30
// days to 2026-12-08 were cut within ten minutes). A plan, which is short, keeps 5 points
// (`start_headroom.plan`, `Provider.ForPlan`); a review goes up to the cap as ever.

import (
	"path/filepath"
	"testing"
	"time"

	"github.com/Jlore-Studios/JackiOh/bot/go/internal/clock"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/fakes"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/herr"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/plan"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/providers"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/pyjson"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/runner"
	ts "github.com/Jlore-Studios/JackiOh/bot/go/internal/testsupport"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/work"
)

// Both bots' configs: 10 points of the 5-hour window for a build, 5 for a plan, the week as it was.
func TestStartHeadroom_BothConfigsHoldABuildTenPointsAndAPlanFiveUnderTheFiveHourCap(t *testing.T) {
	night := providers.Load(ts.Root).Get("claude-8")
	squishy := providers.Parse(providersLoad(filepath.Join(ts.Root, ".squishy", "providers.json"))).
		Get("claude-squishy")
	for _, c := range []struct {
		p                *providers.Provider
		cap5h, build, pl float64
	}{{night, 0.85, 0.75, 0.80}, {squishy, 0.95, 0.85, 0.90}} {
		assertEqual(t, c.p.Limits.PlanHeadroom, pyjson.New("five_hour", 0.05), c.p.ID)
		assertAlmostEqual(t, providers.StartUnder(c.p, "five_hour", c.cap5h), c.build)
		assertAlmostEqual(t, providers.StartUnder(c.p.ForPlan(), "five_hour", c.cap5h), c.pl)
		assertEqual(t, c.p.ForPlan().Limits.Headroom.Get("seven_day"), c.p.Limits.Headroom.Get("seven_day"))
	}
	// The provider itself is left as it was.
	assertEqual(t, night.Limits.Headroom, pyjson.New("five_hour", 0.1, "seven_day", 0.05))
}

// claude-8 (85% cap) at 77%: a build may not start, a plan may, a review may; at 81% only a review.
func TestStartHeadroom_APlanStartsBetweenFiveAndTenPointsUnderTheCapABuildDoesNot(t *testing.T) {
	claude8 := providers.Load(ts.Root).Get("claude-8")
	later := clock.ISO(ts.Day.Add(24 * time.Hour))
	why := func(p *providers.Provider, fiveHour float64, starting bool) string {
		return providers.Availability(p, providersState("claude-8", providersTwoWindows(fiveHour, 0.1, later)),
			ts.Day, providersZone, providersEveryone(), false, starting)
	}
	assertIn(t, "too close to its 85% cap to start a long run (it starts under 75%)", why(claude8, 0.77, true))
	assertIsNone(t, why(claude8.ForPlan(), 0.77, true))
	assertIsNone(t, why(claude8, 0.77, false))
	assertIn(t, "too close to its 85% cap to start a long run (it starts under 80%)",
		why(claude8.ForPlan(), 0.81, true))
	assertIsNone(t, why(claude8, 0.81, false))
}

// A plan's own headroom never holds it further from a cap than a build's: Muse's week has none, and
// a pool-wide plan headroom on the week leaves it none.
func TestStartHeadroom_APlansHeadroomIsNeverMoreThanABuilds(t *testing.T) {
	raw := providersRaw()
	raw.Set("start_headroom", pyjson.New("five_hour", 0.1, "seven_day", 0.05,
		"plan", pyjson.New("five_hour", 0.05, "seven_day", 0.02)))
	muse := providers.Parse(raw).Get("muse") // the tests' Muse, with no headroom on its week
	assertEqual(t, muse.Limits.Headroom, pyjson.New("five_hour", 0.1, "seven_day", 0.0))
	assertEqual(t, muse.ForPlan().Limits.Headroom, pyjson.New("five_hour", 0.05, "seven_day", 0.0))
	// With no `plan`, a plan keeps the build's headroom.
	raw.Set("start_headroom", pyjson.New("five_hour", 0.1))
	agy := providers.Parse(raw).Get("agy")
	assertEqual(t, agy.ForPlan().Limits.Headroom, agy.Limits.Headroom)
}

func TestStartHeadroom_APlansHeadroomIsChecked(t *testing.T) {
	for _, c := range []struct {
		bad     *pyjson.Object
		message string
	}{
		{pyjson.New("plan", pyjson.New("day", 0.1)), `start_headroom\.plan: unknown windows day`},
		{pyjson.New("plan", pyjson.New("five_hour", 1.0)), `start_headroom\.plan\.five_hour: 1(\.0)? is outside \[0, 1\)`},
		{pyjson.New("plan", pyjson.New("plan", pyjson.New("five_hour", 0.01))), `unknown windows plan`},
		{pyjson.New("plan", 0.05), `start_headroom\.plan: expected an object`},
	} {
		raw := providersRaw()
		providersOf(raw, "agy").Set("start_headroom", c.bad)
		assertRaisesRegex[*herr.ConfigError](t, c.message, func() { providers.Parse(raw) })
	}
}

// The worker's own reading before the run: claude-2 (90% cap) at 82% stops a build before any model
// work (it starts under 80%), and lets a plan go on (it starts under 85%).
func TestStartHeadroom_TheWorkersStartCheckLetsAPlanGoWhereItStopsABuild(t *testing.T) {
	reading := func() *pyjson.Object {
		return pyjson.New("status", "allowed", "five_hour", pyjson.New("utilization", 0.82,
			"resets_at", "2099-01-01T00:00:00Z"))
	}
	w := newWorkWorld(t)
	r := workFake(map[string]any{"build": workBuilder(map[string]any{"src/game.txt": "rules v2\n"}),
		"review": workReviewer(workApprove)})
	builder := w.worker(r, workWorkerOpts{Plan: workBuildPlan().Set("provider", "claude-2")})
	builder.StartUsage = reading()
	result := builder.Run()
	assertEqual(t, result.Get("interrupt"), "usage")
	assertIn(t, "stops before it starts: 5-hour usage is 82%, too close to its 90% cap to start a long "+
		"run (it starts under 80%)", result.Str("reason"))
	assertEqual(t, len(r.Calls), 0)

	root := crossMkdtemp(t)
	_, clone := fakes.MakeOrigin(root)
	cfg := ts.MakeConfig(ts.Config{Overrides: pyjson.New("gates", workGates,
		"install", pyjson.New("run", "true", "timeout_minutes", 1))})
	planned := 0
	planning := func(request *runner.RunRequest) *runner.RunResult {
		planned++
		return runner.NewRunResult(true, planDraftPlan)
	}
	p := pyjson.New("action", "plan", "provider", "claude-2", "number", 12, "title", "Rules v2",
		"branch", "bot/issue-12", "thread", "Please make the rules v2.")
	planner := work.NewWorker(cfg, p, workFake(map[string]runner.Handler{"plan": planning}), clone,
		filepath.Join(root, "work"), filepath.Join(root, "out"), nil, nil, nil, nil, nil, nil)
	planner.StartUsage = reading()
	result = planner.Run()
	assertEqual(t, result.Get("status"), "planned", result.Get("reason"))
	assertEqual(t, planned, 1)
}

// The planning lane takes claude-8 (85% cap) at 77%, where it may start no build; at 81% neither.
func TestStartHeadroom_ThePlanningLaneTakesASubscriptionABuildMayNotStartOn(t *testing.T) {
	planners := func(fiveHour float64) (bool, bool) {
		ctx := ts.MakeCtx(fakes.NewFakeGitHub(), ts.Ctx{Cfg: ts.MakeConfig(ts.Config{PlanLanes: 2,
			Env: map[string]string{"HARNESS_SECRETS_SET": "CLAUDE_CODE_OAUTH_TOKEN_8"}})})
		runCostReading(ctx, "claude-8", fiveHour, 4*time.Hour, 0, 0)
		state := ctx.Store.Load()
		lanes := plan.ReadLanes(ctx, state)
		found := false
		for _, seat := range plan.LanePlanners(ctx, state, lanes, false, plan.AnyQuiet) {
			found = found || seat.Provider.ID == "claude-8"
		}
		return found, plan.Usable(ctx, state, ctx.Cfg.Pool.Get("claude-8"), lanes, "build", false, plan.AnyQuiet)
	}
	plans, builds := planners(0.77)
	assertTrue(t, plans, "a plan starts at 77%")
	assertFalse(t, builds)
	plans, builds = planners(0.81)
	assertFalse(t, plans)
	assertFalse(t, builds)
	plans, builds = planners(0.5)
	assertTrue(t, plans, "a plan starts at 50%")
	assertTrue(t, builds, "a build starts at 50%")
}
