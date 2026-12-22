// #3659: the excess compute: the lanes spare on subscriptions that may start a build or a plan
// now (`plan.Spare`), the suggestion survey that waits for `suggestions.spare_lanes` of them,
// and the status issue's section that says how many more issues would fill them.
package tests

import (
	"strconv"
	"strings"
	"testing"
	"time"

	"github.com/Jlore-Studios/JackiOh/bot/go/internal/clock"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/config"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/dashboard"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/fakes"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/hctx"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/plan"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/providers"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/pyjson"
	hstate "github.com/Jlore-Studios/JackiOh/bot/go/internal/state"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/testsupport"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/waiting"
)

// spareOf is each subscription's spare lanes, by id in the pool's order, with "+hard" on those
// that may take a hard issue: what `plan.Spare` gives for the lanes `live` holds.
func spareOf(ctx *hctx.Context, live *pyjson.Object) []string {
	state := ctx.Store.Load()
	var found []string
	for _, s := range plan.Spare(ctx, state, waiting.LanesOf(ctx, state, live), false) {
		text := s.Provider.ID + " " + strconv.Itoa(s.Lanes)
		if s.Hard {
			text += " +hard"
		}
		found = append(found, text)
	}
	return found
}

// spareNight is the night with every account's secret set, and room for `maxParallel` runs on
// GitHub's runners and `machineParallel` on the AWS boxes, the subscriptions on `machine`
// switched on there.
func spareNight(maxParallel, machineParallel int, machine ...string) *hctx.Context {
	cfg := testsupport.MakeConfig(testsupport.Config{Env: crossAll, Machine: machine})
	return testsupport.MakeCtx(fakes.NewFakeGitHub(), testsupport.Ctx{At: testsupport.Night,
		Cfg: testsupport.WithLanes(cfg, maxParallel, machineParallel)})
}

// GitHub's runners have room for 8 of the bots' runs, so the 15 lanes the Claude accounts have
// at night count 8, in the pool's order; with room for all, each counts its lanes in force
// (`lanes_by_cap`), and a strong seat (Opus) takes hard work.
func TestSpare_TheRunnersRoomCapsTheSpareLanes(t *testing.T) {
	assertEqual(t, spareOf(spareNight(8, 6), pyjson.New()),
		[]string{"claude-3 2 +hard", "claude-7 2 +hard", "claude-8 2 +hard", "claude-1 2 +hard"})
	ctx := spareNight(20, 6)
	assertEqual(t, spareOf(ctx, pyjson.New()),
		[]string{"claude-3 2 +hard", "claude-7 2 +hard", "claude-8 2 +hard", "claude-1 2 +hard",
			"claude-4 2 +hard", "claude-6 2 +hard", "claude-5 1 +hard", "claude-2 2 +hard"})
	assertEqual(t, spareOf(ctx, pyjson.New("37", "claude-8")),
		[]string{"claude-3 2 +hard", "claude-7 2 +hard", "claude-8 1 +hard", "claude-1 2 +hard",
			"claude-4 2 +hard", "claude-6 2 +hard", "claude-5 1 +hard", "claude-2 2 +hard"})
}

// The 5% line: an account under its 40% cap (claude-5's) but inside its `start_headroom` of it
// starts no build or plan, so its lane is not spare; at 30% it is. Nor are the lanes of one
// backing off after a run that could not work, or outside its hours.
func TestSpare_AnAccountInsideItsStartHeadroomCountsNone(t *testing.T) {
	ctx := spareNight(20, 6)
	five := func(id string, utilization float64) {
		flowUpdate(ctx, func(s *pyjson.Object) {
			s.Obj("providers").Set(id, pyjson.New("usage", pyjson.New("five_hour",
				pyjson.New("utilization", utilization, "resets_at",
					clock.ISO(testsupport.Night.Add(90*time.Minute))))))
		}, "seed")
	}
	cap := ctx.Cfg.Pool.Get("claude-5").HeldCaps(ctx.Now(), ctx.Cfg.Timezone, nil).Get("five_hour")
	assertEqual(t, cap, 0.4)
	five("claude-5", 0.36)
	assertNotIn(t, "claude-5", strings.Join(spareOf(ctx, pyjson.New()), "; "))
	five("claude-5", 0.30)
	assertIn(t, "claude-5 1 +hard", strings.Join(spareOf(ctx, pyjson.New()), "; "))
	flowUpdate(ctx, func(s *pyjson.Object) {
		s.Obj("providers").Set("claude-3", pyjson.New("infra", pyjson.New(
			"at", clock.ISO(testsupport.Night.Add(-10*time.Minute)), "reason", "401", "streak", 2)))
	}, "seed")
	assertNotIn(t, "claude-3", strings.Join(spareOf(ctx, pyjson.New()), "; "))
	day := testsupport.MakeCtx(fakes.NewFakeGitHub(), testsupport.Ctx{At: testsupport.Day, Cfg: ctx.Cfg})
	assertEqual(t, len(spareOf(day, pyjson.New())), 0)
}

// The AWS boxes have room of their own. Their models are medium ones, which take no hard issue.
// Muse fills gpt's and agy's lanes on the night box while they cannot start work; a lane it
// fills counts once. The tests' own subscription, `lite`, counts its six.
func TestSpare_AFillInsLanesCountOnceAndTheBoxesTakeMediumWork(t *testing.T) {
	ctx := spareNight(0, 20, testsupport.AllMachine...)
	flowUpdate(ctx, func(s *pyjson.Object) {
		hstate.Item(s, 50).Update(pyjson.New("provider", "muse", "kind", "build", "run_id", "50",
			"runs_on", "night-vm-muse-fill"))
	}, "state")
	assertEqual(t, spareOf(ctx, pyjson.New("50", "muse")), []string{"muse 4", "agy 1", "lite 6"})
	assertEqual(t, spareOf(spareNight(0, 20, "muse"), pyjson.New()), []string{"muse 6"})
	assertEqual(t, spareOf(spareNight(0, 3, "muse"), pyjson.New()), []string{"muse 3"})
}

// A survey starts at `suggestions.spare_lanes` (1) spare lane, whatever the excess compute
// (#3740; it waited for 3 from #3659), and asks for up to `suggestions.per_survey` (4, #6293): with
// claude-1's two alone it starts once a tick has seen them (`suggestions.idle_minutes` is 0),
// and with none spare never.
func TestSpare_ASurveyStartsAtOneSpareLane(t *testing.T) {
	cfg := testsupport.MakeConfig()
	assertEqual(t, []int{cfg.SuggestionsSpareLanes, cfg.SuggestionsIdleMinutes, cfg.SuggestionsMaxOpen},
		[]int{1, 0, 20})
	one := testsupport.MakeCtx(fakes.NewFakeGitHub(), testsupport.Ctx{At: testsupport.Night})
	look := plan.Peek_(one, false, nil, "auto")
	assertEqual(t, []any{look.Work, look.Idle, look.Spare}, []any{false, true, 2})
	testsupport.IdleFor(one, 0)
	look = plan.Peek_(one, false, nil, "auto")
	assertTrue(t, look.Work)
	assertIn(t, "a suggestion survey is due", look.Reason)
	assertEqual(t, plan.SuggestionsDue(one, one.Store.Load(), false, 0), 0)
	assertEqual(t, plan.SuggestionsDue(one, one.Store.Load(), false, 1), 4)
	assertEqual(t, plan.SuggestionsDue(one, one.Store.Load(), true, 0), 4)
	every := spareNight(8, 6)
	look = plan.Peek_(every, false, nil, "auto")
	assertEqual(t, []any{look.Work, look.Idle, look.Spare}, []any{false, true, 8})
	testsupport.IdleFor(every, 0)
	look = plan.Peek_(every, false, nil, "auto")
	assertTrue(t, look.Work)
	assertIn(t, "a suggestion survey is due", look.Reason)
	every.GH.(*fakes.FakeGitHub).AddIssue(3, fakes.Issue{Labels: []string{config.LabelBuild}})
	look = plan.Peek_(every, false, nil, "auto")
	assertEqual(t, []any{look.Idle, look.Spare}, []any{false, 0})
	assertIn(t, "#3 (medium) is queued to build", look.Reason)
}

// The status issue opens with how many more issues of which difficulty would fill its spare lanes
// (#148), then, under the headline, its idle lanes and exactly why each is idle (#3659): a verdict,
// then a table by subscription. GitHub's runners are shared with Squishy, whose run there takes one
// of their room.
func TestSpare_TheStatusIssueOpensWithTheExcessCompute(t *testing.T) {
	gh := fakes.NewFakeGitHub()
	cfg := testsupport.MakeConfig(testsupport.Config{Env: providersSecrets(providers.SecretNames...),
		Machine: []string{"muse"}})
	// A pool of 8 on GitHub's runners (the Free plan's, #1455), fewer than the accounts' lanes; the
	// committed pool is larger since #3740.
	pool := *cfg.Pool
	pool.MaxParallel = 8
	cfg.Pool = &pool
	ctx := testsupport.MakeCtx(gh, testsupport.Ctx{At: testsupport.Night, Cfg: cfg})
	for _, r := range []struct {
		number   int
		provider string
	}{{37, "claude-8"}, {38, "claude-8"}, {49, "muse"}} {
		gh.AddIssue(r.number, fakes.Issue{Labels: []string{config.LabelWorking}})
		gh.Runs.Set(strconv.Itoa(r.number), pyjson.New("status", "in_progress"))
		flowUpdate(ctx, func(s *pyjson.Object) {
			hstate.Item(s, r.number).Update(pyjson.New("provider", r.provider, "kind", "build",
				"run_id", strconv.Itoa(r.number)))
		}, "state")
	}
	gh.AddIssue(60, fakes.Issue{Labels: []string{config.LabelSuggestion}})
	squishy := pyjson.New("id", "claude-squishy", "bot", "Squishy", "claude", true, "github", true,
		"where", "GitHub's runners", "lanes", 2, "used", 1, "runs", 1,
		"secret", "CLAUDE_CODE_OAUTH_TOKEN_SQUISHY", "startable", true)
	part := dashboard.SectionStart + "\n" + dashboard.LanesMark + pyjson.Dumps([]any{squishy}) + " -->\n" +
		"## 🫧 Squishy\n" + dashboard.SectionEnd
	body := dashboardRender(ctx, []string{part}, "")
	// First of all, under the time, in capitals: how many more hard and medium issues it wants (#148).
	assertTrue(t, strings.HasPrefix(dashboardAfter(t, body, "**\n\n"), "> [!IMPORTANT]\n"+
		"> ## 🔴 NIGHT-BOT NEEDS MORE HARD WORK: queue 5 more issues (`difficulty:hard`, for Opus)\n"+
		"> ## 🟡 NIGHT-BOT NEEDS MORE MEDIUM WORK: queue 5 more issues (`difficulty:medium`)\n"+
		"> Label each `bot:build` with its `difficulty:*`; **Idle lanes, and why** below says which lanes "+
		"stand idle.\n\n# 🤖 "), "the work it needs, first")
	excess := strIndex(t, body, dashboard.ExcessHeading)
	assertTrue(t, strIndex(t, body, "# 🤖 "+dashboard.Title) < excess, "under the title")
	assertTrue(t, excess < strIndex(t, body, "## ⚡ Working now"), "above what the lanes are doing")
	section := body[excess:strIndex(t, body, "## ⚡ Working now")]
	// 8 on GitHub's runners less claude-8's two runs and Squishy's one: 5, claude-3's two, claude-7's
	// two and claude-1's one; Muse's three on the night box and the Muse box and the two it fills
	// for gpt and agy, which are off. The verdict says why they stand idle and whether a survey may
	// fill them (#5841); how many issues of each difficulty to queue is the top line's.
	assertIn(t, "> ❌ **10 lanes idle for want of work** on `claude-3`, `claude-7`, `claude-1`, `muse`: "+
		"nothing queued can start on them (📭 nothing is queued). 🔍 **A survey may use them** at the "+
		"next run, on `claude-3`, `claude-7`, `claude-1`, `muse`: its suggestions are new work to fill "+
		"them.\n>\n> ⏸️ **Free but may not start**: 🚫 7 lanes (the table says why).\n", section)
	// Every subscription with a lane free, spare or not, and exactly why it is not working (#3675,
	// #5731): the accounts past GitHub's room have none. The ones switched off share one line.
	assertIn(t, "| Subscription | Free lanes | Why it is not working | What is queued, as it falls for it |\n"+
		"|---|---|---|---|\n"+
		"| `claude-3` | 2 | 📭 **No issue it can pick up**: queue 2 more, 🔴 hard or 🟡 medium; 🔍 a "+
		"survey may run here, of 4 suggestions | 📭 nothing queued |\n"+
		"| `claude-7` | 2 | 📭 **No issue it can pick up**: queue 2 more, 🔴 hard or 🟡 medium; 🔍 a "+
		"survey may run here, of 4 suggestions | 📭 nothing queued |\n"+
		"| `claude-1` | 2 | 📭 **No issue it can pick up**: queue 1 more, 🔴 hard or 🟡 medium; 🚫 no "+
		"runner room for its other 1; 🔍 a survey may run here, of 4 suggestions | 📭 nothing queued |\n"+
		"| `claude-4` | 2 | 🚫 **no runner room**: GitHub's runners have no room for it | — |\n", section)
	assertIn(t, "| `muse` | 5 | 📭 **No issue it can pick up**: queue 5 more, 🟡 medium; 🔍 a survey may "+
		"run here, of 4 suggestions | 📭 nothing queued |\n", section)
	// The tests' own subscription is a machine one this test leaves off.
	assertIn(t, "\n⚫ **off**: `agy`, `gpt`, `lite` (switched off).\n", section)
	assertNotIn(t, "| `agy` |", section)
	assertIn(t, "<sub>A lane is idle when it is free once the planner has handed out all it can start.", section)
	assertIn(t, "🪫 near a cap (inside its start headroom of a cap, 5% or 10%, or it refused a call)", section)

	day := testsupport.MakeCtx(gh, testsupport.Ctx{At: testsupport.Day,
		Cfg: testsupport.MakeConfig(testsupport.Config{Env: crossAll})})
	section = strings.Join(dashboard.ExcessSection(day, day.Store.Load(),
		waiting.Explain(day, day.Store.Load(), pyjson.New(), nil, ""), nil, nil), "\n")
	assertNotIn(t, "idle for want of work", section)
	assertIn(t, "> ⏸️ **Free but may not start**: 🌙 ", section)
	assertIn(t, "| `claude-3` | 2 | 🌙 **outside its hours**: opens ", section)
	assertEqual(t, dashboard.NeedsWork(day, day.Store.Load(), waiting.Explain(day, day.Store.Load(),
		pyjson.New(), nil, ""), nil), []string{dashboard.NeedsNone, ""})
	assertEqual(t, len(dashboard.NeedsWork(ctx, ctx.Store.Load(), waiting.Explain(ctx, ctx.Store.Load(),
		pyjson.New(), nil, "HALT is on main"), nil)), 0)
	section = strings.Join(dashboard.ExcessSection(ctx, ctx.Store.Load(),
		waiting.Explain(ctx, ctx.Store.Load(), pyjson.New(), nil, "HALT is on main"), nil, nil), "\n")
	assertIn(t, "> ⚪ **Every lane is idle**: the bot is halted.", section)
}

// #3675: a free lane that is not spare says why it may not start, as its subscription's box
// does: near a cap, backing off, off, or no runner room where it runs.
func TestSpare_AFreeLaneThatIsNotSpareSaysWhyItMayNotStart(t *testing.T) {
	ctx := spareNight(3, 6)
	flowUpdate(ctx, func(s *pyjson.Object) {
		s.Obj("providers").Set("claude-5", pyjson.New("usage", pyjson.New("five_hour",
			pyjson.New("utilization", 0.36, "resets_at", clock.ISO(testsupport.Night.Add(90*time.Minute))))))
		s.Obj("providers").Set("claude-7", pyjson.New("infra", pyjson.New(
			"at", clock.ISO(testsupport.Night.Add(-10*time.Minute)), "reason", "401", "streak", 2)))
	}, "seed")
	state := ctx.Store.Load()
	section := strings.Join(dashboard.ExcessSection(ctx, state,
		waiting.Explain(ctx, state, pyjson.New(), nil, ""), nil, nil), "\n")
	assertIn(t, "| `claude-5` | 1 | 🪫 **near a cap**: 5-hour 36% of its 40% cap", section)
	// Backing off says what its last run failed on, how many times, and when it tries again.
	assertIn(t, "| `claude-7` | 2 | ⛔ **backing off**: its last run could not work, 2 times in a row "+
		"(401); tries again 23:50 | — |", section)
	assertIn(t, "⚫ **off**: `muse`, `agy`, `gpt`, `lite` (switched off).", section)
	assertIn(t, "| `claude-8` | 2 | 📭 **No issue it can pick up**: queue 1 more, 🔴 hard "+
		"or 🟡 medium; 🚫 no runner room for its other 1; 🔍 a survey may run here, of 4 suggestions "+
		"| 📭 nothing queued |", section)
	assertIn(t, "| `claude-4` | 2 | 🚫 **no runner room**: GitHub's runners have no room for it | — |", section)
	assertIn(t, "> ⏸️ **Free but may not start**: ⛔ 2 lanes · 🚫 8 lanes · 🪫 1 lane (the table says why).", section)
}

// #3675: a spare lane's subscription counts how the queued items fall for it, each in the first
// state that fits: held back from the planner, held for the subscription that owns it, starting
// on another subscription at the next run, too hard for its best seat, a step it has no role for,
// or waiting on something else. #5731: whatever the queue holds, none of it starts on the lane, so
// it is not working and its diagnosis is that it has no issue it can pick up.
func TestSpare_ASpareLaneCountsHowTheQueueFallsForIt(t *testing.T) {
	ctx := spareNight(20, 6, "muse")
	state := ctx.Store.Load()
	explained := waiting.Explain(ctx, state, pyjson.New(), nil, "")
	pool := ctx.Cfg.Pool
	muse, claude1 := pool.Get("muse"), pool.Get("claude-1")
	explained.Rows = []*waiting.Row{
		{Number: 1, Step: "build", Held: true},
		{Number: 2, Step: "build", Tier: "medium", HeldFor: "claude-3", Able: []string{"muse", "claude-1", "claude-3"}},
		{Number: 3, Step: "build", Tier: "medium", Starts: &plan.Assignment{Provider: pool.Get("claude-7")}},
		{Number: 4, Step: "build", Tier: "strong", Able: []string{"claude-1", "claude-3"}},
		{Number: 5, Step: "nap", Tier: "medium"},
		{Number: 6, Step: "build", Tier: "medium", Able: []string{"muse", "claude-1", "claude-3"}},
	}
	why := map[string]string{}
	diagnosis := map[string]string{}
	for _, row := range dashboard.Idle(ctx, state, explained, explained.After,
		plan.Spare(ctx, state, explained.After, false)) {
		why[row.Provider.ID] = row.Why
		diagnosis[row.Provider.ID] = row.Diagnosis
	}
	assertTrue(t, muse != nil && claude1 != nil, "the pool's muse and claude-1")
	assertEqual(t, why["muse"], "✋ 1 on hold · 🔒 1 held for `claude-3` · ▶️ 1 starting on another "+
		"subscription · 🔴 1 too hard for it · 🧩 1 not its kind of work · ⏳ 1 waiting on something else")
	assertEqual(t, why["claude-1"], "✋ 1 on hold · 🔒 1 held for `claude-3` · ▶️ 1 starting on another "+
		"subscription · 🧩 1 not its kind of work · ⏳ 2 waiting on something else")
	assertEqual(t, why["claude-3"], "✋ 1 on hold · ▶️ 1 starting on another subscription · 🧩 1 not its "+
		"kind of work · ⏳ 3 waiting on something else")
	for _, id := range []string{"muse", "claude-1", "claude-3"} {
		assertTrue(t, strings.HasPrefix(diagnosis[id], dashboard.NoIssue+": queue "),
			id+" has no issue it can pick up: "+diagnosis[id])
	}
	section := strings.Join(dashboard.ExcessSection(ctx, state, explained, nil, nil), "\n")
	assertIn(t, "> ❌ **", section)
	assertNotIn(t, "🟢", section)
	assertNotIn(t, "NOT WORKING", section)
	assertEqual(t, dashboard.MostIdle(dashboard.Idle(ctx, state, &waiting.Explained{Now: explained.Now,
		After: explained.After}, explained.After, plan.Spare(ctx, state, explained.After, false))),
		dashboard.IdleNothingQueued)
}
