package tests

// #8032: every model call is told what it may spend, the reviewers choose whether to use subagents,
// and a split's sub-issue plans carry the **Files to touch** table the harness reads.

import (
	"encoding/json"
	"fmt"
	"os"
	"path/filepath"
	"regexp"
	"testing"

	"github.com/Jlore-Studios/JackiOh/bot/go/internal/config"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/issueplan"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/prompts"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/runner"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/work"
)

// A Claude call's prompt ends with its budget: the minutes and the turns the harness gives it.
func TestBudget_ACallIsToldItsMinutesAndTurns(t *testing.T) {
	h := planDraftHarness(t)
	r := newPlanDraftTrailRunner(map[string]runner.Handler{"plan": planDraftCutOffPlanner})
	h.night(r)
	call := r.Calls[0]
	assertIn(t, "## Your budget", call.Prompt)
	assertIn(t, fmt.Sprintf("up to %d minutes and %d turns", call.TimeoutS/60, call.MaxTurns), call.Prompt)
	assertIn(t, "Keep a draft as you go", call.Prompt) // the budget adds to the draft ask, it does not replace it
}

func TestBudget_ACLIThatCountsNoTurnsIsToldOnlyItsMinutes(t *testing.T) {
	text := work.BudgetAsk(150, 0, false)
	assertIn(t, "up to 150 minutes (its own limit)", text)
	assertNotIn(t, "turns", text)
	assertIn(t, "what is left of this run's time budget", work.BudgetAsk(40, 400, true))
	assertIn(t, "up to 40 minutes and 400 turns", work.BudgetAsk(40, 400, true))
}

// Every reviewer was told to use subagents on every change. A strong one chooses now; a medium one,
// whose approvals the spot-check finds weakest, keeps the lenses as a rule.
func TestBudget_AStrongReviewerChoosesSubagentsAndAMediumOneKeepsThem(t *testing.T) {
	for _, name := range []string{"review", "spotcheck"} {
		template, err := prompts.Load(name, config.PromptsDir)
		if err != nil {
			t.Fatal(err)
		}
		assertNotIn(t, "Use subagents", template.Template)
		assertIn(t, "- $subagents", template.Template)
	}
	assertEqual(t, work.ReviewSubagents("strong"), work.SubagentsOptional)
	assertEqual(t, work.ReviewSubagents("medium"), work.SubagentsRequired)
	assertIn(t, "Use subagents to review in parallel", work.SubagentsRequired)
}

// split.md's example plan is one the harness reads a **Files to touch** table from: a sub-issue is
// built from its plan without planning again, so a plan without the table escaped the overlap hold
// (`plan.WaitBehind`) and the forbidden-paths hand-over (`human.PlanNeeds`).
func TestBudget_TheSplitExamplePlanHasAFilesToTouchTable(t *testing.T) {
	raw, err := os.ReadFile(filepath.Join(config.PromptsDir, "split.md"))
	if err != nil {
		t.Fatal(err)
	}
	m := regexp.MustCompile("(?s)```json\n(.*?)\n```").FindSubmatch(raw)
	if m == nil {
		t.Fatal("split.md has no json example")
	}
	var tree struct {
		Issues []struct {
			Plan string `json:"plan"`
		} `json:"issues"`
	}
	if err := json.Unmarshal(m[1], &tree); err != nil {
		t.Fatal(err)
	}
	assertEqual(t, issueplan.FilesToTouch(tree.Issues[0].Plan), []string{"crates/engine/src/…"})
	assertNotIn(t, "the steps the builder should take", string(raw))
}
