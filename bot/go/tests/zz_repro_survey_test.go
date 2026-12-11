package tests

import (
	"testing"
	"time"

	"github.com/Jlore-Studios/JackiOh/bot/go/internal/config"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/fakes"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/pyjson"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/sweep"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/testsupport"
)

// Tonight's 23:20Z and 02:48Z: one tick sees the lanes spare and starts the clock; the next has a build
// to start. With lanes still spare beside that build, a survey starts on them in that tick.
func TestRepro_WorkOnOneLaneLeavesTheOthersSurveying(t *testing.T) {
	h := newFlowHarness(t, flowHarnessOpts{Overrides: pyjson.New("controller", true), Env: crossAll})
	cfg := *h.cfg
	cfg.ControllerLoop, cfg.RunID = true, "777"
	ctx := testsupport.MakeCtx(h.gh, testsupport.Ctx{At: testsupport.Night, Cfg: &cfg})
	controllerListing(h.gh)
	first := sweep.NightRun(ctx, time.Time{})
	t.Logf("tick 1: %q idle_since=%v", first, ctx.Store.Load().Obj("suggest").Get("idle_since"))
	assertEqual(t, len(controllerStarted(first)), 0)
	assertIsNotNone(t, ctx.Store.Load().Obj("suggest").Get("idle_since"))
	h.gh.AddIssue(12, fakes.Issue{Title: "Make the rules v2", Labels: []string{config.LabelBuild}})
	testsupport.ClockOf(ctx).At = testsupport.Night.Add(10 * time.Minute)
	second := controllerStarted(sweep.NightRun(ctx, time.Time{}))
	t.Logf("tick 2: %q", second)
	assertTrue(t, controllerAny(second, "started build #12"), "the build starts")
	assertTrue(t, controllerAny(second, "started suggest"), "a survey starts beside it")
}
