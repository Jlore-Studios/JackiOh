// #6051: whether a spare Claude lane keeps surveying once the lanes `suggestions.survey_on` names are busy is
// the owners' question, so the fallback stands as #5841 set it (surveys_test.go). What the answer can rest
// on is here: a survey's run row counts what it opened and what its judge approved, and the usage issue gives
// a line a day of where the surveys ran, what they spent and what came of them.
package tests

import (
	"strings"
	"testing"

	"github.com/Jlore-Studios/JackiOh/bot/go/internal/pyjson"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/usage"
)

// A survey's run row counts the issues its delivery opened and the suggestions its judge would approve, of
// those it found and those it judged again; no other run's row has either count.
func TestUsageSurveys_ASurveysRunRowCountsWhatItOpenedAndWhatItsJudgeApproved(t *testing.T) {
	result := pyjson.New("status", "suggested", "minutes", 12.0, "cost_usd", 9.5,
		"suggestions", []any{
			pyjson.New("title", "A", "judge", pyjson.New("approve", true)),
			pyjson.New("title", "B", "judge", pyjson.New("approve", false)),
			pyjson.New("title", "C")},
		"opened", []any{301, 302, 303},
		"rejudged", []any{pyjson.New("number", 40, "judge", pyjson.New("approve", true))})
	assertEqual(t, usage.JudgeApproved(result), 2)
	run := usage.RunOf(usage.RunFacts{At: usageAt, RunID: "901", Subscription: "muse",
		Plan: pyjson.New("action", "suggest"), Result: result})
	assertEqual(t, []any{run.Opened, run.Approved}, []any{usage.N(3), usage.N(2)})
	// A survey that opened nothing (every idea came to nothing before, or it was cut off) says 0, not blank.
	result.Delete("opened")
	none := usage.RunOf(usage.RunFacts{At: usageAt, RunID: "903", Subscription: "muse",
		Plan: pyjson.New("action", "suggest"), Result: result})
	assertEqual(t, none.Opened, usage.N(0))
	build := usage.RunOf(usage.RunFacts{At: usageAt, RunID: "902", Subscription: "muse",
		Plan: pyjson.New("action", "build", "number", 7), Result: result})
	assertEqual(t, []any{build.Opened.OK, build.Approved.OK, build.Asked.OK}, []any{false, false, false})
}

// #PRNUM: a survey's run row says how many suggestions its plan asked for (the plan's `count`), the last
// column of the runs CSV; a survey planned before it says nothing.
func TestUsageSurveys_ASurveysRunRowSaysWhatItAskedFor(t *testing.T) {
	result := pyjson.New("status", "suggested", "opened", []any{301})
	run := usage.RunOf(usage.RunFacts{At: usageAt, RunID: "911", Subscription: "claude-3",
		Plan: pyjson.New("action", "suggest", "count", 3), Result: result})
	assertEqual(t, []any{run.Asked, run.Opened}, []any{usage.N(3), usage.N(1)})
	old := usage.RunOf(usage.RunFacts{At: usageAt, RunID: "912", Subscription: "claude-3",
		Plan: pyjson.New("action", "suggest"), Result: result})
	assertFalse(t, old.Asked.OK)
	header := usage.KindOf(run).Header()
	assertEqual(t, header[len(header)-1], "asked")
	cells := usage.Encode(run)
	assertEqual(t, cells[len(cells)-1], "3")
}

// The usage issue's Cost section gives one line a day of surveys: how many, on which subscriptions, their
// model minutes and reported USD, the suggestions they opened and how many their judge approved.
func TestUsageSurveys_TheUsageIssueGivesALineADayOfSurveys(t *testing.T) {
	_, ctx := usageIssueCtx(t)
	survey := func(id, sub string, minutes, usd, opened, approved float64) *usage.Run {
		return &usage.Run{EndedAt: usageAt.Add(-3 * 60 * 60 * 1e9), RunID: id, Subscription: sub, Kind: "suggest",
			Outcome: "suggested", ModelMinutes: usage.N(minutes), USDReported: usage.N(usd),
			Opened: usage.N(opened), Approved: usage.N(approved)}
	}
	f := &usage.Facts{Now: usageAt, Runs: []*usage.Run{survey("1", "muse", 20, 0, 4, 3),
		survey("2", "muse", 10, 0, 2, 1), survey("3", "claude-3", 15, 10.44, 3, 0),
		{EndedAt: usageAt.Add(-60 * 60 * 1e9), RunID: "4", Subscription: "claude-3", Kind: "build", Item: "7",
			ModelMinutes: usage.N(30), USDReported: usage.N(5)}}}
	body := usage.Render(ctx, f, usage.Shrinks[0], 0)
	assertIn(t, "**Surveys per day** (where they ran, what they spent, the suggestions they opened and how "+
		"many their judge would approve):", body)
	line := ""
	for _, l := range strings.Split(body, "\n") {
		if strings.HasPrefix(l, "- ") && strings.Contains(l, "approved") && strings.Contains(l, "`muse` 2") {
			line = l
		}
	}
	assertIn(t, ": 3 on `muse` 2, `claude-3` 1; 45 model minutes, $10.44 reported; 9 opened, 4 approved", line)
	empty := usage.Render(ctx, &usage.Facts{Now: usageAt}, usage.Shrinks[0], 0)
	assertNotIn(t, "**Surveys per day**", empty)
}
