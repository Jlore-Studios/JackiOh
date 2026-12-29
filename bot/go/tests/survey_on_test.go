// #5841: plans at the seat's effort and builds at `build_effort`; Muse (`suggestions.survey_on`) runs the
// surveys and owns what it suggests; a survey elsewhere keeps `suggestions.work_reserve` of the dearest run
// free; and the status issue says, lane by lane, whether a survey can use a spare lane.
package tests

import (
	"slices"
	"strings"
	"testing"
	"time"

	"github.com/Jlore-Studios/JackiOh/bot/go/internal/clock"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/config"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/dashboard"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/fakes"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/plan"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/prompts"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/providers"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/pyjson"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/testsupport"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/waiting"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/work"
)

// Every committed Claude account runs the table of `bot/README.md`, Claude models and efforts (#8718): Opus plans
// at `high`, builds, revises, fixes and reviews at `medium`, and surveys and judges at `high` (#9822); Sonnet
// builds, revises and fixes at `high`, or at `medium` on the accounts of its test, and neither plans nor reviews. Muse, with no `build_effort`, builds at its seat's.
func TestSurveyOn_SurveysAtTheSeatsEffortAndPlansAndBuildsAtTheirOwn(t *testing.T) {
	pool := config.Load("", map[string]string{}).Pool
	accounts := 0
	for _, p := range pool.Ordered() {
		if p.CLI != "claude" {
			continue
		}
		accounts++
		seats := pool.Seats(p)
		assertEqual(t, []string{seats[0].Model, seats[0].Tier, seats[1].Model, seats[1].Tier},
			[]string{"opus", "strong", "sonnet", "medium"}, p.ID)
		efforts := func(seat *providers.Seat) map[string]string {
			got := map[string]string{}
			for _, role := range []string{"plan", "suggest", "judge", "build", "revise", "fix", "review"} {
				if seat.Does(role) {
					got[role] = work.RoleEffort(p, seat, role)
				}
			}
			return got
		}
		assertEqual(t, efforts(seats[0]), map[string]string{"plan": "high", "suggest": "high", "judge": "high",
			"build": "medium", "revise": "medium", "fix": "medium", "review": "medium"}, p.ID)
		sonnet := "high"
		if slices.Contains([]string{"claude-1", "claude-3", "claude-7"}, p.ID) {
			sonnet = "medium"
		}
		assertEqual(t, efforts(seats[1]), map[string]string{"build": sonnet, "revise": sonnet, "fix": sonnet}, p.ID)
	}
	assertEqual(t, accounts, 8)
	muse := pool.Get("muse-1")
	assertEqual(t, work.RoleEffort(muse, pool.Seats(muse)[0], "build"), "xhigh")
}

// The committed config: Muse surveys, surveys pause while twenty suggestions await a verdict, one asks for
// up to four (#6293), a survey elsewhere keeps half of the dearest run free, and runs only after a day
// with no Muse survey (#6051).
func TestSurveyOn_TheCommittedConfig(t *testing.T) {
	cfg := config.Load("", map[string]string{})
	assertEqual(t, cfg.SuggestionsSurveyOn, []string{"muse-1", "muse-2", "muse-3", "muse-4"})
	assertEqual(t, cfg.SuggestionsMaxOpen, 20)
	assertEqual(t, cfg.SuggestionsPerSurvey, 4)
	assertEqual(t, cfg.SuggestionsWorkReserve, 0.5)
	assertEqual(t, cfg.SuggestionsFallbackHours, 24.0)
}

// #6051 (the owners' option b): an account `survey_on` does not name surveys only once no Muse survey has
// run for `fallback_hours`: not while one runs, nor within a day of the last one claimed; after that, or with
// no claim on record, its window decides as before. With no `fallback_hours` the wait is off.
func TestSurveyOn_ClaudeSurveysOnlyAfterADayWithoutAMuseSurvey(t *testing.T) {
	ctx := spareNight(20, 6)
	ctx.Cfg.SuggestionsFallbackHours = 24
	claude := ctx.Cfg.Pool.Get("claude-3")
	stamp := func(ago time.Duration, running string) {
		ctx.Store.Update(func(s *pyjson.Object) any {
			suggest := pyjson.Obj(s.SetDefault("suggest", pyjson.New()))
			suggest.Set("survey_on_at", clock.ISO(ctx.Now().Add(-ago)))
			held := pyjson.New()
			if running != "" {
				held.Set("1", pyjson.New("provider", running, "run_id", "9"))
			}
			suggest.Set("running", held)
			return nil
		}, "test")
	}
	assertEqual(t, plan.SurveyExcess(ctx, ctx.Store.Load(), claude, false), "")
	stamp(5*time.Hour, "")
	assertIn(t, "surveyed 5 hours ago; the rest survey only after 24 hours without one",
		plan.SurveyExcess(ctx, ctx.Store.Load(), claude, false))
	assertEqual(t, plan.SurveyCount(ctx, ctx.Store.Load(), claude, false, 4), 0)
	stamp(25*time.Hour, "")
	assertEqual(t, plan.SurveyExcess(ctx, ctx.Store.Load(), claude, false), "")
	stamp(25*time.Hour, ctx.Cfg.SuggestionsSurveyOn[0])
	assertIn(t, "is surveying now", plan.SurveyExcess(ctx, ctx.Store.Load(), claude, false))
	assertEqual(t, plan.SurveyExcess(ctx, ctx.Store.Load(), ctx.Cfg.Pool.Get(ctx.Cfg.SuggestionsSurveyOn[0]), false), "")
	ctx.Cfg.SuggestionsFallbackHours = 0
	assertEqual(t, plan.SurveyExcess(ctx, ctx.Store.Load(), claude, false), "")
}

// With Muse's lanes spare beside the Claude accounts', the survey goes to Muse, on its medium seat, and
// each suggestion it opens is Muse's: it builds it first.
func TestSurveyOn_MuseSurveysFirstAndOwnsWhatItSuggests(t *testing.T) {
	h := newFlowHarness(t, flowHarnessOpts{Env: crossAll, Machine: []string{"muse"}, Overrides: oneSurvey()})
	testsupport.IdleFor(h.ctx)
	planned, _ := h.night(suggestionPrioritySurvey(suggestionPriorityIdea("Idea A"), suggestionPriorityIdea("Idea B")))
	assertEqual(t, []any{planned.Get("action"), planned.Get("provider")}, []any{"suggest", "muse"})
	assertTrue(t, h.ctx.Store.Load().Obj("suggest").Truthy("survey_on_at"), "a Muse claim is stamped (#6051)")
	made := suggestionPriorityOpened(h)
	assertEqual(t, len(made), 2)
	for title, thread := range made {
		assertIn(t, "Owner: `muse`, which suggested it, builds it first", thread.Str("body"))
		assertEqual(t, ownershipRecord(h.ctx, thread.Int("number")).Str("owner"), "muse", title)
	}
}

// With no `survey_on`, the Opus rule holds again: the survey takes a strong seat, and owns nothing.
func TestSurveyOn_WithoutItAStrongSeatSurveysAndOwnsNothing(t *testing.T) {
	overrides := oneSurvey()
	overrides.Obj("suggestions").Set("survey_on", []any{})
	h := newFlowHarness(t, flowHarnessOpts{Env: crossAll, Machine: []string{"muse"}, Overrides: overrides})
	testsupport.IdleFor(h.ctx)
	planned, _ := h.night(suggestionPrioritySurvey(suggestionPriorityIdea("Idea A")))
	assertEqual(t, planned.Get("action"), "suggest")
	assertTrue(t, strings.HasPrefix(planned.Str("provider"), "claude-"), planned.Str("provider"))
	for title, thread := range suggestionPriorityOpened(h) {
		assertNotIn(t, "Owner:", thread.Str("body"))
		assertEqual(t, ownershipRecord(h.ctx, thread.Int("number")).Str("owner"), "", title)
	}
	assertIn(t, "its survey seat is not strong", plan.SurveyExcess(h.ctx, h.ctx.Store.Load(), h.cfg.Pool.Get("muse"), false))
}

// `work_reserve` is the share of the dearest run a survey keeps free while work that may start is queued:
// all of it at 1, half at 0.5, none at 0; with nothing such queued, none whatever it is (#6293).
func TestSurveyOn_TheWorkReserveScalesWhatASurveyKeepsFree(t *testing.T) {
	for reserve, want := range map[float64]string{1: "about 22% more before the reset, 54% in all",
		0.5: "about 11% more before the reset, 43% in all"} {
		ctx := scenarioCosts(spareNight(20, 6))
		ctx.Cfg.SuggestionsWorkReserve = reserve
		claudeReadings(ctx, 0.70, 90*time.Minute)
		assertIn(t, want, plan.SurveyExcess(ctx, ctx.Store.Load(), ctx.Cfg.Pool.Get("claude-3"), true))
	}
	ctx := scenarioCosts(spareNight(20, 6))
	ctx.Cfg.SuggestionsWorkReserve = 1
	claudeReadings(ctx, 0.70, 90*time.Minute)
	why := plan.SurveyExcess(ctx, ctx.Store.Load(), ctx.Cfg.Pool.Get("claude-3"), false)
	assertIn(t, "a survey of one suggestion spends about 32%", why)
	assertNotIn(t, "crowd out", why)
}

// Where no survey may use a spare lane, its row says why, and so does the verdict line; with the most
// suggestions awaiting a verdict, the verdict says that instead.
func TestSurveyOn_TheStatusSaysWhyNoSurveyUsesASpareLane(t *testing.T) {
	ctx := scenarioCosts(spareNight(20, 6))
	claudeReadings(ctx, 0.70, 90*time.Minute)
	section := strings.Join(excessSectionOf(ctx), "\n")
	assertIn(t, "| `claude-3` | 2 | 📭 **No issue it can pick up**: queue 2 more, 🔴 hard or "+
		"🟡 medium; "+dashboard.SurveyNot+": 5-hour usage is 70% of its 100% cap", section)
	assertIn(t, "(📭 nothing is queued). 🔍 **No survey either**: none of them may run one now "+
		"(`claude-3`: 5-hour usage is 70% of its 100% cap", section)

	gh := ctx.GH.(*fakes.FakeGitHub)
	issues := []*pyjson.Object{}
	for n := 20; n < 20+ctx.Cfg.SuggestionsMaxOpen; n++ {
		gh.AddIssue(n, fakes.Issue{Labels: []string{config.LabelSuggestion}})
		issues = append(issues, pyjson.New("number", n, "labels", []any{pyjson.New("name", config.LabelSuggestion)}))
	}
	state := ctx.Store.Load()
	section = strings.Join(dashboard.ExcessSection(ctx, state, waiting.Explain(ctx, state, pyjson.New(), nil, ""),
		nil, issues), "\n")
	assertIn(t, "🔍 **No survey either**: 20 suggestions await a verdict, the most (`suggestions.max_open`)", section)
}

// #5846: a survey runs on compute nothing else would use, so the judge approves unless a suggestion is
// wrong, already in flight, undoes a decision made on purpose, is the designer's call, or is accessibility
// work; the rest are the plan's to weigh (the shared rubric). The survey offers every sound improvement for the same reason.
func TestSurveyOn_TheJudgeLeansToApprove(t *testing.T) {
	judge, err := prompts.Load("judge", config.PromptsDir)
	if err != nil {
		t.Fatal(err)
	}
	assertIn(t, "**When in doubt, approve**", judge.Template)
	assertNotIn(t, "When in doubt, reject", judge.Template)
	assertIn(t, "give an `auto-rejected` one no weight", judge.Template)
	// The shared rubric (#5784) rejects nine things outright and leaves the rest to the plan. #6906 moved
	// guards with no bug behind them, reports nothing reads, and one-more-case repeats to the rejected list.
	rubric, err := prompts.Load("rubric", config.PromptsDir)
	if err != nil {
		t.Fatal(err)
	}
	rejected, weighed, found := strings.Cut(rubric.Template, "## What to weigh, and approve anyway")
	assertTrue(t, found, "the rubric's weigh section")
	assertEqual(t, strings.Count(rejected, "\n- **"), 9)
	for _, weigh := range []string{"nobody measured", "Upkeep for every future change", "Polish only the maintainer sees"} {
		assertIn(t, weigh, weighed)
		assertNotIn(t, weigh, rejected)
	}
	for _, reject := range []string{"hasn't happened", "nothing acts on yet", "One more case of something already built"} {
		assertIn(t, reject, rejected)
		assertNotIn(t, reject, weighed)
	}
	survey, err := prompts.Load("suggest", config.PromptsDir)
	if err != nil {
		t.Fatal(err)
	}
	assertIn(t, "small ones included, and don't hold one back", survey.Template)
}

// The CI, gather and card-history speed-ups (#9618, #9468, #9569) stay won: the survey offers nothing that
// gives one back and the judge rejects it, unless the trade is worth it.
func TestSurveyOn_TheRubricKeepsTheSpeedAlreadyWon(t *testing.T) {
	rubric, err := prompts.Load("rubric", config.PromptsDir)
	if err != nil {
		t.Fatal(err)
	}
	rejected, _, _ := strings.Cut(rubric.Template, "## What to weigh, and approve anyway")
	assertIn(t, "- **It gives back speed already won**", rejected)
	assertIn(t, "unless the trade is worth it", rejected)
	_, won, found := strings.Cut(rubric.Template, "## Speed already won")
	assertTrue(t, found, "the rubric's section of speed already won")
	assertIn(t, "**When the trade is worth it.**", won)
	for _, pull := range []string{"#9618", "#9468", "#9569"} {
		assertIn(t, pull, won)
	}
}
