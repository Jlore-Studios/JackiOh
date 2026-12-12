package plan

import (
	"fmt"
	"slices"
	"sort"
	"strconv"
	"strings"
	"time"

	"github.com/Jlore-Studios/JackiOh/bot/go/internal/asks"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/clock"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/config"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/declined"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/hctx"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/prompts"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/py"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/pyjson"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/queue"
)

// OpenSuggestionCount is plan.open_suggestion_count.
func OpenSuggestionCount(ctx *hctx.Context) int {
	count := 0
	for _, issue := range ctx.GH.ListIssues(config.LabelSuggestion, "open", 300, "") {
		if !issue.Has("pull_request") {
			count++
		}
	}
	return count
}

// SuggestionsDue is the most suggestions a survey may ask for now (`suggestions.per_survey`): 0 when none is
// due. One is due when asked for, or while the excess compute stands at `suggestions.spare_lanes` or more
// (`SpareTotal`, #3659) and has for `suggestions.idle_minutes` (#797: `suggest.idle_since`, kept by
// `note_idle`), and fewer than `suggestions.max_open` suggestions await a verdict.
//
// Several run at once (#4026), one an area of `suggestions.areas`: one more starts while an area is free. How
// many a survey asks for is then what its subscription's excess compute holds (`SurveyCount`, #6293): the
// bot makes suggestions for as long as lanes stand idle, with no cap on how many in all.
func SuggestionsDue(ctx *hctx.Context, state *pyjson.Object, force bool /* = False */, spare int) int {
	cfg := ctx.Cfg
	if !cfg.SuggestionsEnabled {
		return 0
	}
	suggest := state.Obj("suggest")
	surveys := Surveys(state)
	if len(surveys) >= MaxSurveys(cfg) && !force {
		return 0 // every area has its survey (a dead one's claim is cleared by `housekeeping`)
	}
	if len(surveys) > 0 && surveys[0].Lane == 0 && !force {
		return 0 // a survey claimed before #4026 holds every area while it runs
	}
	idle := clock.ParseISOValue(suggest.Get("idle_since"))
	due := force || suggest.Truthy("requested") ||
		(spare >= cfg.SuggestionsSpareLanes && !idle.IsZero() &&
			ctx.Now().Sub(idle) >= time.Duration(cfg.SuggestionsIdleMinutes)*time.Minute)
	if !due {
		return 0
	}
	if !force && cfg.SuggestionsMaxOpen > 0 && OpenSuggestionCount(ctx) >= cfg.SuggestionsMaxOpen {
		return 0 // the judge has fallen behind: what is open waits for a verdict first
	}
	return cfg.SuggestionsPerSurvey
}

// NoteIdle keeps the clock a survey waits on (#797): `suggest.idle_since` is when the excess compute last
// reached `suggestions.spare_lanes`, the queue holding nothing a free lane could start (`Peek.idle`, #3659),
// and goes when it drops under that again. The sweep calls this every tick, writing only when it changes; a
// survey claimed restarts it. Under the status loop the tick decides it once the loop has started all it can
// (`SpareNow`): a run starting on one lane no longer stops the clock of the lanes left spare beside it.
func NoteIdle(ctx *hctx.Context, idle bool) {
	if !ctx.Cfg.SuggestionsEnabled {
		return
	}
	since := ctx.Store.Load().Obj("suggest").Get("idle_since")
	if idle == pyjson.Truthy(since) {
		return
	}
	var stamp any
	if idle {
		stamp = clock.ISO(ctx.Now())
	}
	ctx.Store.Update(func(s *pyjson.Object) any {
		pyjson.Obj(s.SetDefault("suggest", pyjson.New())).Set("idle_since", stamp)
		return nil
	}, "idle clock")
}

// SuggestionPlan is plan.suggestion_plan: claim a survey, on a spare lane (#4026) and the next free area, for
// as many suggestions as its subscription's excess compute holds (`SurveyCount`, #6293). `queued` is whether
// the queue holds work the planner may start (`Queued`).
func SuggestionPlan(ctx *hctx.Context, lanes *Lanes, force bool, quietOK string /* = "" */, queued bool) *pyjson.Object {
	cfg := ctx.Cfg
	state := ctx.Store.Load()
	spare := Spare(ctx, state, lanes, force)
	count := SuggestionsDue(ctx, state, force, SpareTotal(spare))
	if count <= 0 {
		return nil
	}
	provider := SurveyProvider(ctx, state, lanes, force, quietOK, spare, queued)
	if provider == nil {
		return nil
	}
	if !force {
		if count = SurveyCount(ctx, state, provider, queued, count); count <= 0 {
			return nil
		}
	}
	var lines []string
	for _, issue := range ctx.GH.ListIssues("", "all", 150, "") {
		kind := "issue"
		if issue.Has("pull_request") {
			kind = "PR"
		}
		names := make([]string, 0)
		for name := range queue.LabelNames(issue) {
			names = append(names, name)
		}
		sort.Strings(names)
		tags := strings.Join(names, ", ")
		line := fmt.Sprintf("- %s #%s [%s] %s", kind, py.Str(issue.Get("number")), py.Str(issue.Get("state")),
			py.Str(issue.GetOr("title", "")))
		if tags != "" {
			line += " (" + tags + ")"
		}
		lines = append(lines, line)
	}
	previous := state.Obj("suggest")
	wasRequested := previous.Truthy("requested")
	closed := filter(ctx.GH.ListIssues(config.LabelSuggestion, "closed", 300, ""),
		func(i *pyjson.Object) bool { return !i.Has("pull_request") })

	surveys := Surveys(state)
	slot := freeSlot(surveys)
	var area *config.SuggestionArea
	if free := freeAreas(cfg, state, surveys); len(free) > 0 {
		area = &free[0]
	}
	leftovers := Unjudged(ctx, RejudgeClaimed(surveys))
	claims := []any{}
	for _, l := range leftovers {
		claims = append(claims, l.Int("number"))
	}
	var taken []string
	state = ctx.Store.Update(func(s *pyjson.Object) any {
		declined.Sync(s, closed, clock.ISO(ctx.Now()))
		suggest := s.Obj("suggest")
		suggest.Update(pyjson.New("last_run", clock.ISO(ctx.Now()), "requested", false,
			"idle_since", clock.ISO(ctx.Now())))
		taken = asks.PopWaiting(suggest)
		record := pyjson.New("provider", provider.ID, "run_id", cfg.RunID, "count", count,
			"last_run", clock.ISO(ctx.Now()), "taken_asks", pyjson.ListOf(taken), "rejudge", claims)
		if area != nil {
			record.Set("area", area.ID)
			suggest.Set("last_area", area.ID)
		}
		if slices.Contains(cfg.SuggestionsSurveyOn, provider.ID) {
			suggest.Set("survey_on_at", clock.ISO(ctx.Now()))
		}
		pyjson.Obj(suggest.SetDefault("running", pyjson.New())).Set(strconv.Itoa(slot), record)
		what := "suggestions on " + provider.ID
		if area != nil {
			what = fmt.Sprintf("suggestions (%s) on %s", area.ID, provider.ID)
		}
		s.Set("last_run", pyjson.New("at", clock.ISO(ctx.Now()), "url", cfg.RunURL(), "what", what))
		return nil
	}, "claim suggestions")
	asks.React(ctx.GH, taken, asks.Working)
	existing := strings.Join(lines, "\n")
	if existing == "" {
		existing = "(none)"
	}
	planned := pyjson.New(
		"action", "suggest",
		"count", count,
		"slot", slot,
		"area", nil,
		"area_focus", nil,
		"existing", prompts.Data(existing, "Existing issues and pull requests"),
		"declined", prompts.Data(declined.Lines(state), "Suggestions that came to nothing"),
		"decided", prompts.Data(declined.DecidedLines(state, cfg.AutoApprove.Window), "Recent decisions on suggestions"),
		"salvage", prompts.Data(declined.SalvageLines(state), "Parts worth building alone"),
		"salvages", declined.Salvages(state),
		"rejudge", pyjson.ListOf(leftovers),
		"forced", force,
		"was_requested", wasRequested,
		"previous_last_run", previous.Get("last_run"),
		"previous_idle_since", previous.Get("idle_since"),
	)
	if area != nil {
		planned.Update(pyjson.New("area", area.ID, "area_focus", area.Focus))
	}
	return planned.Update(providerFields(ctx, provider))
}
