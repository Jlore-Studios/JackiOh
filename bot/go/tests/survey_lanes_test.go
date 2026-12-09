// #6051: a suggestion survey runs where `suggestions.survey_on` says, with no fallback to another lane while
// those it names are busy, and on no subscription the queue holds work for, whatever its headroom; the usage
// issue gives a line a day of where the surveys ran, what they spent and what their judge approved.
package tests

import (
	"strings"
	"testing"

	"github.com/Jlore-Studios/JackiOh/bot/go/internal/hctx"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/plan"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/pyjson"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/queue"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/testsupport"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/usage"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/waiting"
)

// surveyLanesPick is the subscription an unforced survey runs on with `spare` lanes and the queue `q`, or "".
func surveyLanesPick(ctx *hctx.Context, q []*queue.Candidate, spare ...string) string {
	state := ctx.Store.Load()
	lanes := waiting.LanesOf(ctx, state, pyjson.New())
	var lanesOf []plan.SpareLanes
	for _, id := range spare {
		p := ctx.Cfg.Pool.Get(id)
		lanesOf = append(lanesOf, plan.SpareLanes{Provider: p, Lanes: 1,
			Hard: ctx.Cfg.Pool.BestSeat(p, "strong") != nil})
	}
	if p := plan.SurveyProvider(ctx, state, lanes, false, "", lanesOf, q); p != nil {
		return p.ID
	}
	return ""
}

// With Muse switched on and named in `survey_on`, an idle Claude lane runs no survey while Muse's lanes are
// busy: the survey waits for Muse. Once a Muse lane is spare, it goes there, before the Claude lane.
func TestSurveyLanes_SurveyOnNamesTheOnlyLanesASurveyRunsOn(t *testing.T) {
	ctx := spareNight(20, 6, "muse")
	assertEqual(t, ctx.Cfg.SuggestionsSurveyOn, []string{"muse"})
	assertEqual(t, surveyLanesPick(ctx, nil, "claude-3", "claude-2"), "")
	assertIn(t, "surveys run only on `muse` (`suggestions.survey_on`)",
		plan.SurveyNot(ctx, ctx.Store.Load(), ctx.Cfg.Pool.Get("claude-3"), nil))
	assertEqual(t, surveyLanesPick(ctx, nil, "claude-3", "muse"), "muse")
	// A person's `/harness suggest --force` still takes any lane.
	state := ctx.Store.Load()
	lanes := waiting.LanesOf(ctx, state, pyjson.New())
	forced := plan.SurveyProvider(ctx, state, lanes, true, "",
		[]plan.SpareLanes{{Provider: ctx.Cfg.Pool.Get("claude-3"), Lanes: 1, Hard: true}}, nil)
	assertEqual(t, forced.ID, "claude-3")
}

// With every subscription `survey_on` names switched off, it binds nothing: a strong seat with excess compute
// surveys, as with no `survey_on` at all (#5337).
func TestSurveyLanes_SurveyOnOfSwitchedOffLanesReadsAsEmpty(t *testing.T) {
	ctx := spareNight(20, 6)
	assertEqual(t, ctx.Cfg.Pool.Get("muse").Enabled, false)
	assertEqual(t, plan.SurveyOn(ctx.Cfg), []string(nil))
	assertEqual(t, surveyLanesPick(ctx, nil, "claude-3"), "claude-3")
}

// No survey starts on a subscription while the queue holds an item it could take, whatever its headroom: a
// medium build keeps Muse and the Claude accounts from surveying, a hard one only the Claude accounts (Muse
// has no strong seat to build it on), and an item held for its owner (`bot:waiting`) only that owner.
func TestSurveyLanes_WorkQueuedForALaneKeepsASurveyOffIt(t *testing.T) {
	ctx := spareNight(20, 6, "muse")
	medium := &queue.Candidate{Number: 7, Kind: "build", Difficulty: "medium", Rated: true}
	hard := &queue.Candidate{Number: 8, Kind: "build", Difficulty: "hard", Rated: true}
	held := &queue.Candidate{Number: 9, Kind: "build", Difficulty: "medium", Rated: true, Waiting: true,
		Owner: "claude-3"}

	assertEqual(t, surveyLanesPick(ctx, []*queue.Candidate{medium}, "muse"), "")
	assertIn(t, "#7 is queued to build, which it could take: work goes before a survey",
		plan.SurveyNot(ctx, ctx.Store.Load(), ctx.Cfg.Pool.Get("muse"), []*queue.Candidate{medium}))
	assertEqual(t, surveyLanesPick(ctx, []*queue.Candidate{hard}, "muse"), "muse")
	assertEqual(t, surveyLanesPick(ctx, []*queue.Candidate{held}, "muse"), "muse")

	ctx.Cfg.SuggestionsSurveyOn = nil // the Claude accounts survey on excess compute alone
	assertEqual(t, surveyLanesPick(ctx, nil, "claude-3"), "claude-3")
	assertEqual(t, surveyLanesPick(ctx, []*queue.Candidate{hard}, "claude-3"), "")
	assertEqual(t, surveyLanesPick(ctx, []*queue.Candidate{held}, "claude-3"), "")
	assertEqual(t, surveyLanesPick(ctx, []*queue.Candidate{held}, "claude-7"), "claude-7")
	// `build_last` orders the builders and keeps none out: claude-2 could take it all the same.
	assertTrue(t, ctx.Cfg.Pool.Get("claude-2").BuildLast, "claude-2 builds last")
	assertEqual(t, surveyLanesPick(ctx, []*queue.Candidate{medium}, "claude-2"), "")
}

// Through the planner: with a medium build queued that no lane may start now and Muse's lanes spare, no
// survey is claimed; with the queue empty, one is, on Muse.
func TestSurveyLanes_ThePlannerClaimsNoSurveyBesideWorkForItsLane(t *testing.T) {
	h := newFlowHarness(t, flowHarnessOpts{Env: crossAll, Machine: []string{"muse"}, Overrides: oneSurvey()})
	testsupport.IdleFor(h.ctx)
	state := h.ctx.Store.Load()
	lanes := waiting.LanesOf(h.ctx, state, pyjson.New())
	medium := &queue.Candidate{Number: 7, Kind: "build", Difficulty: "medium", Rated: true}
	assertTrue(t, plan.SuggestionPlan(h.ctx, lanes, false, "", []*queue.Candidate{medium}) == nil, "no survey")
	planned := plan.SuggestionPlan(h.ctx, lanes, false, "", nil)
	assertEqual(t, []any{planned.Get("action"), planned.Get("provider")}, []any{"suggest", "muse"})
}

// A survey's run row counts the suggestions its judge would approve, of those it opened and those it judged
// again; no other run's row has the count.
func TestSurveyLanes_ASurveysRunRowCountsWhatItsJudgeApproved(t *testing.T) {
	result := pyjson.New("status", "suggested", "minutes", 12.0, "cost_usd", 9.5,
		"suggestions", []any{
			pyjson.New("title", "A", "judge", pyjson.New("approve", true)),
			pyjson.New("title", "B", "judge", pyjson.New("approve", false)),
			pyjson.New("title", "C")},
		"rejudged", []any{pyjson.New("number", 40, "judge", pyjson.New("approve", true))})
	assertEqual(t, usage.JudgeApproved(result), 2)
	run := usage.RunOf(usage.RunFacts{At: usageAt, RunID: "901", Subscription: "muse",
		Plan: pyjson.New("action", "suggest"), Result: result})
	assertEqual(t, run.Approved, usage.N(2))
	build := usage.RunOf(usage.RunFacts{At: usageAt, RunID: "902", Subscription: "muse",
		Plan: pyjson.New("action", "build", "number", 7), Result: result})
	assertEqual(t, build.Approved.OK, false)
}

// The usage issue's Cost section gives one line a day of surveys: how many, on which subscriptions, their
// model minutes and reported USD, and how many suggestions their judge approved.
func TestSurveyLanes_TheUsageIssueGivesALineADayOfSurveys(t *testing.T) {
	_, ctx := usageIssueCtx(t)
	survey := func(id, sub string, minutes, usd, approved float64) *usage.Run {
		return &usage.Run{EndedAt: usageAt.Add(-3 * 60 * 60 * 1e9), RunID: id, Subscription: sub, Kind: "suggest",
			Outcome: "suggested", ModelMinutes: usage.N(minutes), USDReported: usage.N(usd),
			Approved: usage.N(approved)}
	}
	f := &usage.Facts{Now: usageAt, Runs: []*usage.Run{survey("1", "muse", 20, 0, 3),
		survey("2", "muse", 10, 0, 1), survey("3", "claude-3", 15, 10.44, 0),
		{EndedAt: usageAt.Add(-60 * 60 * 1e9), RunID: "4", Subscription: "claude-3", Kind: "build", Item: "7",
			ModelMinutes: usage.N(30), USDReported: usage.N(5)}}}
	body := usage.Render(ctx, f, usage.Shrinks[0], 0)
	assertIn(t, "**Surveys per day** (where they ran, what they spent, and the suggestions their judge "+
		"would approve):", body)
	line := ""
	for _, l := range strings.Split(body, "\n") {
		if strings.HasPrefix(l, "- ") && strings.Contains(l, "approved") && strings.Contains(l, "`muse` 2") {
			line = l
		}
	}
	assertIn(t, ": 3 on `muse` 2, `claude-3` 1; 45 model minutes, $10.44 reported; 4 approved", line)
	empty := usage.Render(ctx, &usage.Facts{Now: usageAt}, usage.Shrinks[0], 0)
	assertNotIn(t, "**Surveys per day**", empty)
}
