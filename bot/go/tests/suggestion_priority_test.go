// #9620: a suggestion's class (#1409) sets no priority. It opens with no `priority:*` label, its footer
// names the class alone, and the judge's approval is what puts it at `priority:low`.
package tests

import (
	"slices"
	"strings"
	"testing"

	"github.com/Jlore-Studios/JackiOh/bot/go/internal/config"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/fakes"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/prompts"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/pyjson"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/runner"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/testsupport"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/verdicts"
)

func suggestionPrioritySurvey(entries ...*pyjson.Object) *runner.FakeRunner {
	parts := []string{}
	for _, e := range entries {
		parts = append(parts, pyjson.Dumps(e))
	}
	text := "<!-- suggestions: [" + strings.Join(parts, ",") + "] -->"
	return workFake(map[string]any{"suggest": workReviewer(text)})
}

func suggestionPriorityIdea(title string, kind ...any) *pyjson.Object {
	entry := pyjson.New("title", title, "body", "## Why\nx")
	if len(kind) > 0 && kind[0] != nil {
		entry.Set("class", kind[0])
	}
	return entry
}

func suggestionPriorityOpened(h *flowHarness) map[string]*pyjson.Object {
	made := map[string]*pyjson.Object{}
	for _, thread := range h.gh.Threads.Values() {
		if pyjson.Equal(thread.Get("user"), fakes.Bot) && flowThreadLabels(thread)[config.LabelSuggestion] {
			made[thread.Str("title")] = thread
		}
	}
	return made
}

// oneSurvey is config.json's `suggestions` with no areas (#4026): one survey at a time, of the
// whole repository, asking for up to 10 (`suggestions.per_survey`, #6293).
func oneSurvey() *pyjson.Object {
	return pyjson.New("suggestions", testsupport.RawConfig().Obj("suggestions").Copy().Set("areas", []any{}).
		Set("per_survey", 10))
}

func TestSuggestionPriority_NoClassSetsAPriority(t *testing.T) {
	h := newFlowHarness(t, flowHarnessOpts{Env: crossAll, Overrides: oneSurvey()})
	testsupport.IdleFor(h.ctx)
	entries := []*pyjson.Object{suggestionPriorityIdea("Unknown", "nonsense"), suggestionPriorityIdea("None"),
		suggestionPriorityIdea("Odd", 7)}
	for _, kind := range []string{"data", "security", "polish", "feature", "fuzz"} {
		entries = append(entries, suggestionPriorityIdea(kind, kind))
	}
	h.night(suggestionPrioritySurvey(entries...))
	made := suggestionPriorityOpened(h)
	assertEqual(t, len(made), len(entries))
	for title, thread := range made {
		assertEqual(t, flowThreadLabels(thread), setOf(config.LabelSuggestion), title)
		body := thread.Str("body")
		assertNotIn(t, "→ `priority:", body)
		if slices.Contains(config.SuggestionClasses, title) {
			assertIn(t, "\n\nClass: `"+title+"`.", body)
		} else {
			assertNotIn(t, "Class:", body)
		}
	}
}

// A table left in a config sets nothing.
func TestSuggestionPriority_ATableInTheConfigSetsNothing(t *testing.T) {
	assertFalse(t, testsupport.RawConfig().Obj("suggestions").Has("priorities"), "suggestions.priorities is back (#9620)")
	overrides := oneSurvey()
	overrides.Obj("suggestions").Set("priorities", pyjson.New("data", "high"))
	h := newFlowHarness(t, flowHarnessOpts{Env: crossAll, Overrides: overrides})
	testsupport.IdleFor(h.ctx)
	h.night(suggestionPrioritySurvey(suggestionPriorityIdea("Data", "data")))
	made := suggestionPriorityOpened(h)
	if made["Data"] == nil {
		t.Fatal("KeyError: the survey opened no Data")
	}
	assertEqual(t, flowThreadLabels(made["Data"]), setOf(config.LabelSuggestion))
}

func TestSuggestionPriority_ApprovingKeepsThePriority(t *testing.T) {
	h := newFlowHarness(t)
	h.ctx.Cfg.AutoApprove.Votes = true // a test of people's votes, which #5483 turned off
	h.gh.AddIssue(20, fakes.Issue{Labels: flowLabels(config.LabelSuggestion, "priority:low")})
	flowAsk(h, 20, "approve", 41)
	assertEqual(t, h.gh.LabelNames(20), setOf(config.LabelBuild, "priority:low"))
}

func TestSuggestionPriority_TheSurveyListsEveryClass(t *testing.T) {
	template, err := prompts.Load("suggest", config.PromptsDir)
	if err != nil {
		t.Fatal(err)
	}
	text := template.Template
	assertTrue(t, strings.HasPrefix(text, "<!-- version: 12 -->"), text[:min(len(text), 40)])
	for _, kind := range config.SuggestionClasses {
		assertIn(t, "- `"+kind+"`: ", text)
	}
	// The maintainer asked for no accessibility suggestions (#4384).
	assertIn(t, "- **Not accessibility**: ", text)
	names, err := prompts.Placeholders("suggest", config.PromptsDir)
	if err != nil {
		t.Fatal(err)
	}
	assertFalse(t, names["priorities"], names)
	assertNotIn(t, "`priority:", text)
}

func TestSuggestionPriority_TheClassIsRead(t *testing.T) {
	text := `<!-- suggestions: [{"title": "A", "body": "B", "class": " fuzz "}, ` +
		`{"title": "C", "body": "D", "class": ["x"]}, {"title": "E", "body": "F"}] -->`
	kinds := []string{}
	for _, s := range verdicts.Suggestions(text, 4) {
		kinds = append(kinds, s.Kind)
	}
	assertEqual(t, kinds, []string{"fuzz", "", ""})
}
