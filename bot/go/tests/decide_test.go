// No run asks a person to decide: one that stops on a question is told, in the same session, to decide it and
// go on, and nothing of it reaches GitHub. A build that finds nothing to change closes its issue. The sweep
// queues again what older runs left waiting on a question, and `needs decision` is gone.
package tests

import (
	"path/filepath"
	"strings"
	"testing"

	"github.com/Jlore-Studios/JackiOh/bot/go/internal/config"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/dashboard"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/fakes"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/pyjson"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/queue"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/runner"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/state"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/sweep"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/testsupport"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/work"
)

// decideAsk is a builder's report that stops on a question, as the older prompts had it asked.
var decideAsk = humanBlocked("Should a win earn Jlore?", false)

// decideAsking is a builder that asks in the session `sessionsID`, having written `edits`.
func decideAsking(edits map[string]string) runner.Handler {
	build := workBuilder(edits, decideAsk)
	return func(request *runner.RunRequest) *runner.RunResult {
		result := build(request)
		result.SessionID = sessionsID
		return result
	}
}

func decideHarness(t *testing.T) *flowHarness {
	t.Helper()
	h := newFlowHarness(t)
	h.gh.AddIssue(12, fakes.Issue{Title: "Patch: Earning", Labels: flowLabels(config.LabelBuild, "difficulty:medium")})
	return h
}

func TestDecide_AQuestionIsDecidedInTheSessionThatAskedIt(t *testing.T) {
	h := decideHarness(t)
	r := workFake(map[string]any{
		"build": []runner.Handler{decideAsking(map[string]string{"src/game.txt": "half\n"}),
			workBuilder(map[string]string{"src/game.txt": "whole\n"})},
		"review": workReviewer(workApprove)})
	_, result := h.night(r)
	builds := sessionsBuilds(r)
	assertEqual(t, len(builds), 2)
	assertEqual(t, []any{builds[0].Resume, builds[1].Resume}, []any{"", sessionsID})
	// Told only to decide: what it read is in the session, so nothing of it is sent, or paid for, again.
	assertTrue(t, strings.HasPrefix(builds[1].Prompt, work.DecideNow), builds[1].Prompt)
	assertNotIn(t, "## The task", builds[1].Prompt)
	assertTrue(t, result.Get("status") == "approved" || result.Get("status") == "built", result.Get("status"))
	labels := h.gh.LabelNames(12)
	assertNotIn(t, config.LabelBlocked, labels)
	assertNotIn(t, config.LabelNeedsDecision, labels)
	for _, said := range h.gh.BotComments(12) {
		assertNotIn(t, "Should a win earn Jlore?", said)
	}
	assertEqual(t, len(h.gh.ListPulls("open", "", 200)), 1)
}

func TestDecide_ASessionThatCannotBeGoneOnInIsAskedAfresh(t *testing.T) {
	h := decideHarness(t)
	refused := func(request *runner.RunRequest) *runner.RunResult {
		result := runner.NewRunResult(false, "")
		result.Error, result.DurationS = "No conversation found with session ID: "+request.Resume, 120
		return result
	}
	r := workFake(map[string]any{
		"build":  []runner.Handler{decideAsking(nil), refused, workBuilder(map[string]string{"src/game.txt": "whole\n"})},
		"review": workReviewer(workApprove)})
	h.night(r)
	builds := sessionsBuilds(r)
	assertEqual(t, len(builds), 3)
	assertEqual(t, []any{builds[1].Resume, builds[2].Resume}, []any{sessionsID, ""})
	for _, want := range []string{"## The task", work.DecideNow, "Should a win earn Jlore?"} {
		assertIn(t, want, builds[2].Prompt)
	}
	assertEqual(t, len(h.gh.ListPulls("open", "", 200)), 1)
}

func TestDecide_OneThatAsksAgainGoesOnWithWhatItHas(t *testing.T) {
	h := decideHarness(t)
	r := workFake(map[string]any{
		"build":  []runner.Handler{decideAsking(map[string]string{"src/game.txt": "whole\n"}), decideAsking(nil)},
		"review": workReviewer(workApprove)})
	h.night(r)
	assertEqual(t, len(sessionsBuilds(r)), 2) // told once, never in a loop
	assertNotIn(t, config.LabelBlocked, h.gh.LabelNames(12))
	assertEqual(t, len(h.gh.ListPulls("open", "", 200)), 1)
}

func TestDecide_ABuildWithNothingToChangeClosesItsIssue(t *testing.T) {
	h := decideHarness(t)
	const nothing = `<!-- bot: {"status": "close"} -->` + "\nIt no longer reproduces: 200 seeds, 0 hits."
	r := workFake(map[string]any{"build": workBuilder(map[string]string{}, nothing),
		"review": workReviewer(workApprove)})
	_, result := h.night(r)
	assertEqual(t, result.Get("status"), "close")
	for _, call := range r.Calls {
		assertTrue(t, call.Role != "review", call.Role) // no review of an empty branch
	}
	issue := h.gh.Threads.Item(12)
	assertEqual(t, []any{pyjson.Obj(issue).Get("state"), pyjson.Obj(issue).Get("state_reason")}, []any{"closed", "completed"})
	assertIn(t, "It no longer reproduces: 200 seeds, 0 hits.", lastOf(t, h.gh.BotComments(12)))
	assertNotIn(t, config.LabelBuild, h.gh.LabelNames(12))
}

func TestDecide_ACloseWithAChangeOnTheBranchIsABuild(t *testing.T) {
	h := decideHarness(t)
	h.night(workFake(map[string]any{
		"build":  workBuilder(map[string]string{"src/game.txt": "whole\n"}, `<!-- bot: {"status": "close"} -->`+"\nDone."),
		"review": workReviewer(workApprove)}))
	assertEqual(t, pyjson.Obj(h.gh.Threads.Item(12)).Get("state"), "open")
	assertEqual(t, len(h.gh.ListPulls("open", "", 200)), 1)
}

func TestDecide_TheSweepQueuesWhatWaitedAndDeletesTheLabel(t *testing.T) {
	gh := fakes.NewFakeGitHub()
	ctx := testsupport.MakeCtx(gh, testsupport.Ctx{At: testsupport.Day})
	gh.Labels.Set(config.LabelNeedsDecision, pyjson.New("name", config.LabelNeedsDecision))
	gh.AddIssue(12, fakes.Issue{Labels: []string{config.LabelBlocked, config.LabelNeedsDecision}})
	gh.AddAssignees(12, []string{"MaxGoetzmann"})
	gh.AddPull(40, "bot/issue-39", fakes.Pull{Labels: []string{config.LabelPR, config.LabelBlocked, config.LabelNeedsDecision}})
	gh.AddIssue(13, fakes.Issue{Labels: []string{config.LabelHuman, config.LabelBlocked, config.LabelNeedsDecision}})
	gh.AddIssue(14, fakes.Issue{Labels: []string{"squishy:blocked", config.LabelNeedsDecision}})
	ctx.Store.Update(func(s *pyjson.Object) any {
		state.Item(s, 12).Update(pyjson.New("question", "Should a win earn Jlore?", "decision",
			pyjson.New("asked_at", "2026-09-29T06:00:00Z", "assigned", []any{"MaxGoetzmann"})))
		return nil
	}, "asked")

	sweep.Labels(ctx, testsupport.Day)
	assertEqual(t, gh.LabelNames(12), setOf(config.LabelBuild))
	assertEqual(t, gh.LabelNames(40), setOf(config.LabelPR, config.LabelRevise))
	assertEqual(t, gh.LabelNames(13), setOf(config.LabelHuman, config.LabelBlocked)) // people's: only the label goes
	assertEqual(t, pyjson.List(pyjson.Obj(gh.Threads.Item(12)).Get("assignees")), []any{})
	record := state.Item(ctx.Store.Load(), 12)
	assertEqual(t, []any{record.Get("kind"), record.Has("decision"), record.Get("question")},
		[]any{"build", false, "Should a win earn Jlore?"}) // the next run reads what it stopped on
	// Squishy's own sweep queues its item, so the label waits for it.
	assertIn(t, config.LabelNeedsDecision, gh.LabelNames(14))
	assertTrue(t, gh.Labels.Has(config.LabelNeedsDecision))
	gh.RemoveLabel(14, config.LabelNeedsDecision)
	sweep.Labels(ctx, testsupport.Day)
	assertFalse(t, gh.Labels.Has(config.LabelNeedsDecision))
}

func TestDecide_ThePromptsAskNoQuestion(t *testing.T) {
	system := readText(t, filepath.Join(testsupport.Root, "bot", "prompts", "system.md"))
	assertIn(t, "## Decide for yourself", system)
	for _, name := range []string{"build", "fix", "revise", "plan"} {
		text := readText(t, filepath.Join(testsupport.Root, "bot", "prompts", name+".md"))
		assertIn(t, "Decide for yourself", text, name)
		for _, gone := range []string{`"options"`, `"suggestion"`, "**Open questions.**", "person must decide"} {
			assertNotIn(t, gone, text, name)
		}
	}
}

func TestDecide_TheStatusIssueListsHandOversOnly(t *testing.T) {
	h := decideHarness(t)
	h.night(workFake(map[string]any{"build": workBuilder(map[string]any{},
		humanBlocked("Set `SUPABASE_SECRET_KEY` in the Worker's secrets.", true)), "review": workReviewer(workApprove)}))
	assertTrue(t, queue.ArchivedOf(state.Item(h.ctx.Store.Load(), 12)) != nil)
	section := func() string {
		return strings.Join(dashboard.PeopleSection(h.ctx, h.ctx.Store.Load(), h.gh.ListIssues("", "open", 300, "")), "\n")
	}
	assertIn(t, dashboard.HandedTitle, section())
	assertIn(t, "| #12 Patch: Earning | Tue 29 Sep 22:00 CDT | now |", section())
	assertIn(t, dashboard.PeopleHeading, dashboard.Render(h.ctx, nil, "", nil, true))
	assertEqual(t, len(dashboard.PeopleSection(h.ctx, h.ctx.Store.Load(), nil)), 0)
}
