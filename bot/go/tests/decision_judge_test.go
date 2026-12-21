// The decision judge (#8630, `decision_judge`): a builder's or reviser's question goes to the judge, which
// chooses an option at once from the past decisions nearest it, and the run goes on with no `bot:blocked`,
// `needs decision` or assignees; a trusted person's reply overrules it as a revision; a hand-over never
// reaches it; off, the question waits for a person as before. The precedents themselves: what the collector
// reads from a question's comment and the comments after it, and which the judge reads.
package tests

import (
	"fmt"
	"os"
	"path/filepath"
	"strings"
	"testing"
	"time"

	"github.com/Jlore-Studios/JackiOh/bot/go/internal/clock"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/config"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/dashboard"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/fakes"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/plan"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/precedents"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/pyjson"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/queue"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/runner"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/state"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/testsupport"
)

// judgePrecedents writes a small precedents file: a question on earning a maintainer answered with option 2,
// and one on CI nobody answered.
func judgePrecedents(t *testing.T) string {
	t.Helper()
	path := filepath.Join(t.TempDir(), "decisions.json")
	set := &precedents.Set{Repo: "jgoetzmann/JackiOh", CollectedAt: "2026-09-28T00:00:00Z", Decisions: []*precedents.Decision{
		{Thread: 7, Title: "Patch: Loss screen", Kind: "build", AskedAt: "2026-09-20T00:00:00Z",
			URL:        "https://github.com/jgoetzmann/JackiOh/issues/7#issuecomment-1",
			Problem:    "A loss could also cost Jlore; the economy is untouched by the issue.",
			Options:    []precedents.Option{{Change: "No Jlore change"}, {Change: "Lose 5 Jlore a loss"}},
			Suggestion: 1, Why: "it stays inside the issue", Outcome: precedents.Answered, Option: 2,
			By: "jgoetzmann", Answer: "2: the economy should feel it"},
		{Thread: 9, Title: "CI: a job ran over 7 minutes", Kind: "build", AskedAt: "2026-09-21T00:00:00Z",
			Problem:    "The e2e job's runtime is close to its limit.",
			Options:    []precedents.Option{{Change: "Split the job"}, {Change: "Raise the limit"}},
			Suggestion: 1, Outcome: precedents.Default, Option: 1},
	}}
	if err := os.WriteFile(path, []byte(set.Dumps()), 0o666); err != nil {
		t.Fatal(err)
	}
	return path
}

func judgeHarness(t *testing.T, enabled bool) *flowHarness {
	t.Helper()
	h := newFlowHarness(t, flowHarnessOpts{Overrides: pyjson.New("decision_judge", pyjson.New("enabled", enabled,
		"precedents", judgePrecedents(t), "read", 4, "overrule_hours", 72))})
	h.gh.AddIssue(12, fakes.Issue{Title: "Patch: Earning", Labels: flowLabels(config.LabelBuild, "patch",
		"difficulty:medium")})
	return h
}

const judgeChoosesTwo = `<!-- decision: {"choice": 2, "why": "P1 chose to let the economy feel a result, and option 2 is that here.", "precedents": ["P1"]} -->` +
	"\nP1 is the same trade-off."

func TestDecisionJudge_AQuestionGoesToTheJudgeAndTheRunGoesOn(t *testing.T) {
	h := judgeHarness(t, true)
	var judgePrompt string
	judge := func(request *runner.RunRequest) *runner.RunResult {
		judgePrompt = request.Prompt
		return runner.NewRunResult(true, judgeChoosesTwo)
	}
	fake := workFake(map[string]any{"build": workBuilder(map[string]any{}, decisionAsk),
		"decide": runner.Handler(judge), "review": workReviewer(workApprove)})
	planned, result := h.night(fake)
	assertEqual(t, result.Get("status"), "blocked")
	assertEqual(t, workRoles(fake), []string{"plan", "build", "decide"})
	// The judge read the question, its options and suggestion, and the nearest precedent and how it ended.
	assertIn(t, "Should a win earn Jlore?", judgePrompt)
	assertIn(t, "2. (B) Earn 10 Jlore a win (trade-off: It changes the economy the issue left alone)", judgePrompt)
	assertIn(t, "The asker suggested option 1, because it stays inside what the issue asks", judgePrompt)
	assertIn(t, "### P1: #7 (build), asked 2026-09-20: Patch: Loss screen", judgePrompt)
	assertIn(t, `@jgoetzmann replied choosing option 2: "2: the economy should feel it"`, judgePrompt)
	// The run goes on: queued again for the lane that asked, with no person in the way.
	labels := h.gh.LabelNames(12)
	assertIn(t, config.LabelBuild, labels)
	assertNotIn(t, config.LabelBlocked, labels)
	assertNotIn(t, config.LabelNeedsDecision, labels)
	assertEqual(t, decisionAssignees(h, 12), setOf())
	provider := planned.Str("provider")
	assertEqual(t, queue.OwnerOf(h.ctx.Store.Load(), 12), provider)
	decision := decisionOf(h, 12)
	assertEqual(t, []any{queue.Resumes(decision), queue.JudgedChoice(decision), decision.Get("answered_by")},
		[]any{"answer", 2, nil})
	judged := queue.JudgedOf(state.Item(h.ctx.Store.Load(), 12))
	assertEqual(t, []any{judged.Get("choice"), judged.Get("until"), judged.Get("provider")},
		[]any{2, clock.ISO(testsupport.Night.Add(72 * time.Hour)), provider})
	// One comment: the question, the judge's choice and why, the precedent it followed, how to overrule it.
	said := lastOf(t, h.gh.BotComments(12))
	assertTrue(t, strings.HasPrefix(said, "I need a decision before I can build this."), said)
	assertIn(t, "**My suggestion:** option 1, because it stays inside what the issue asks.", said)
	assertIn(t, "**The judge's choice:** option 2, because P1 chose to let the economy feel a result", said)
	assertIn(t, "**The precedents it followed:** [#7](https://github.com/jgoetzmann/JackiOh/issues/7#issuecomment-1) "+
		"(option 2, chosen by jgoetzmann).", said)
	assertIn(t, "⚖️ **Decided by the judge**", said)
	assertIn(t, "**To overrule it:** reply here with a plain comment", said)
	assertIn(t, precedents.JudgedMark, said)
	assertNotIn(t, "If nobody answers by", said)
	// The status issue shows it as decided by the judge, not waiting for anyone.
	section := strings.Join(dashboard.DecisionsSection(h.ctx, h.ctx.Store.Load(), h.gh.ListIssues("", "open", 300, "")), "\n")
	assertNotIn(t, dashboard.DecisionsTitle, section)
	assertIn(t, dashboard.JudgedTitle, section)
	assertIn(t, "| #12 Patch: Earning | option 2 of 2 | Fri 2 Oct 22:00 CDT |", section)
	// Its next run carries the judge's choice out, on the lane and model that asked, in a fresh session.
	var prompt, ranOn string
	builder := func(request *runner.RunRequest) *runner.RunResult {
		prompt, ranOn = request.Prompt, request.Model
		return workBuilder(map[string]any{"src/game.txt": "rules v2\n"})(request)
	}
	planned, result = h.night(workFake(map[string]any{"build": runner.Handler(builder),
		"review": workReviewer(workApprove)}))
	assertEqual(t, []any{planned.Get("number"), planned.Get("provider"), ranOn}, []any{12, provider, decision.Get("model")})
	assertTrue(t, planned.Truthy("on_answer"))
	assertFalse(t, planned.Has("session"))
	assertIn(t, "and the decision judge, reading the maintainers' past decisions on questions like it, chose option "+
		"2: (B) Earn 10 Jlore a win.", prompt)
	assertIn(t, "P1 chose to let the economy feel a result", prompt)
	assertEqual(t, result.Get("status"), "approved")
	assertTrue(t, decisionOf(h, 12) == nil, decisionOf(h, 12))
	assertTrue(t, queue.JudgedOf(state.Item(h.ctx.Store.Load(), 12)) != nil) // a person may still overrule it
}

func TestDecisionJudge_APersonsReplyOverrulesIt(t *testing.T) {
	h := judgeHarness(t, true)
	planned, _ := h.night(workFake(map[string]any{"build": workBuilder(map[string]any{}, decisionAsk),
		"decide": workReviewer(judgeChoosesTwo), "review": workReviewer(workApprove)}))
	provider := planned.Str("provider")
	assertEqual(t, plan.SyncDecisions(h.ctx), []string{}) // nobody replied: the judge's choice stands
	h.gh.AddComment(12, "Drive-by.", fakes.Comment{User: pyjson.New("login", "stranger", "id", 9),
		Association: "NONE", CreatedAt: "2026-09-30T04:00:00Z"})
	h.gh.AddComment(12, "/harness status", fakes.Comment{CreatedAt: "2026-09-30T04:10:00Z"})
	assertEqual(t, plan.SyncDecisions(h.ctx), []string{})
	decisionReply(h, 12, "1")
	assertEqual(t, plan.SyncDecisions(h.ctx),
		[]string{"#12: @jgoetzmann overruled the decision judge, so it is queued again with their answer"})
	decision := decisionOf(h, 12)
	assertEqual(t, []any{decision.Get("answered_by"), decision.Get("answer"), decision.Get("overrules"),
		queue.Resumes(decision)}, []any{"jgoetzmann", "1", 2, "answer"})
	assertTrue(t, queue.JudgedOf(state.Item(h.ctx.Store.Load(), 12)) == nil)
	assertIn(t, config.LabelBuild, h.gh.LabelNames(12))
	assertEqual(t, queue.OwnerOf(h.ctx.Store.Load(), 12), provider)
	said := lastOf(t, h.gh.BotComments(12))
	assertIn(t, "✅ **Overruled** (the decision judge's option 2): I take @jgoetzmann's reply above as the "+
		"decision instead", said)
	assertEqual(t, plan.SyncDecisions(h.ctx), []string{})
	var prompt string
	builder := func(request *runner.RunRequest) *runner.RunResult {
		prompt = request.Prompt
		return workBuilder(map[string]any{"src/game.txt": "rules v2\n"})(request)
	}
	_, result := h.night(workFake(map[string]any{"build": runner.Handler(builder), "review": workReviewer(workApprove)}))
	assertIn(t, "and @jgoetzmann answered it. Their answer is the decision", prompt)
	assertIn(t, "It names option 1: (A) No earning: already on the branch.", prompt)
	assertIn(t, "It overrules option 2, which the decision judge chose", prompt)
	assertEqual(t, result.Get("status"), "approved")
}

func TestDecisionJudge_AReplyAfterItsBuildOverrulesItAsARevision(t *testing.T) {
	h := judgeHarness(t, true)
	planned, _ := h.night(workFake(map[string]any{"build": workBuilder(map[string]any{}, decisionAsk),
		"decide": workReviewer(judgeChoosesTwo), "review": workReviewer(workApprove)}))
	provider := planned.Str("provider")
	_, result := h.night(workFake(map[string]any{"build": workBuilder(map[string]any{"src/game.txt": "rules v2\n"}),
		"review": workReviewer(workApprove)}))
	assertEqual(t, result.Get("status"), "approved")
	pull := py0(h.gh.ListPulls("open", "bot/issue-12", 200))
	number := pull.Int("number")
	h.gh.RemoveLabel(number, config.LabelMerging) // out of CI for the test: no run holds it
	decisionReply(h, 12, "Actually 1.")
	h.gh.AddLabels(number, []string{config.LabelRevising}) // a run holds it: the reply waits for it
	assertEqual(t, plan.SyncDecisions(h.ctx), []string{})
	assertTrue(t, queue.JudgedOf(state.Item(h.ctx.Store.Load(), 12)) != nil)
	h.gh.RemoveLabel(number, config.LabelRevising)
	assertEqual(t, plan.SyncDecisions(h.ctx),
		[]string{"#12: @jgoetzmann overruled the decision judge, so it is queued again with their answer"})
	assertIn(t, config.LabelRevise, h.gh.LabelNames(number))
	decision := decisionOf(h, number)
	assertEqual(t, []any{decision.Get("answered_by"), decision.Get("overrules"), queue.Resumes(decision)},
		[]any{"jgoetzmann", 2, "answer"})
	assertEqual(t, state.Item(h.ctx.Store.Load(), number).Get("source"), "decision")
	assertEqual(t, queue.OwnerOf(h.ctx.Store.Load(), number), provider)
	assertIn(t, fmt.Sprintf("revises it that way on #%d.", number), lastOf(t, h.gh.BotComments(12)))
}

func py0(pulls []*pyjson.Object) *pyjson.Object {
	if len(pulls) == 0 {
		panic("no pull request")
	}
	return pulls[0]
}

func TestDecisionJudge_AHandOverNeverReachesTheJudge(t *testing.T) {
	h := judgeHarness(t, true)
	handOver := `<!-- bot: {"status": "blocked", "human_required": true, "question": "Set the Worker's secret.", ` +
		`"problem": "It needs a secret.", "options": [{"change": "a"}, {"change": "b"}], "suggestion": 1} -->` + "\nStopped."
	fake := workFake(map[string]any{"build": workBuilder(map[string]any{}, handOver),
		"decide": workReviewer(judgeChoosesTwo), "review": workReviewer(workApprove)})
	_, result := h.night(fake)
	assertEqual(t, result.Get("status"), "blocked")
	assertEqual(t, workRoles(fake), []string{"plan", "build"}) // no call of the judge
	labels := h.gh.LabelNames(12)
	assertIn(t, config.LabelHumanRequired, labels)
	assertNotIn(t, config.LabelNeedsDecision, labels)
	assertNotIn(t, config.LabelBuild, labels)
	record := state.Item(h.ctx.Store.Load(), 12)
	assertTrue(t, queue.DecisionOf(record) == nil && queue.JudgedOf(record) == nil)
	assertNotIn(t, precedents.JudgedMark, strings.Join(h.gh.BotComments(12), "\n"))
}

func TestDecisionJudge_OffTheQuestionWaitsForAPersonAsBefore(t *testing.T) {
	h := judgeHarness(t, false)
	fake := workFake(map[string]any{"build": workBuilder(map[string]any{}, decisionAsk),
		"decide": workReviewer(judgeChoosesTwo), "review": workReviewer(workApprove)})
	h.night(fake)
	assertEqual(t, workRoles(fake), []string{"plan", "build"})
	labels := h.gh.LabelNames(12)
	assertIn(t, config.LabelBlocked, labels)
	assertIn(t, config.LabelNeedsDecision, labels)
	assertEqual(t, decisionAssignees(h, 12), setOf("jgoetzmann", "MaxGoetzmann"))
	said := lastOf(t, h.gh.BotComments(12))
	assertIn(t, "If nobody answers by Wed 30 Sep 22:00 CDT, I go ahead with option 1.", said)
	assertNotIn(t, "judge", said)
	assertTrue(t, queue.JudgedOf(state.Item(h.ctx.Store.Load(), 12)) == nil)
	// As committed, both bots ship it off.
	assertFalse(t, testsupport.MakeConfig(testsupport.Config{}).DecisionJudge.Enabled)
}

func TestDecisionJudge_AQuestionTheJudgeLeavesWaitsForAPerson(t *testing.T) {
	for _, answer := range []string{
		`<!-- decision: {"choice": 0, "why": "Every option needs a dashboard setting.", "precedents": []} -->`,
		"I cannot tell.",
	} {
		h := judgeHarness(t, true)
		h.night(workFake(map[string]any{"build": workBuilder(map[string]any{}, decisionAsk),
			"decide": workReviewer(answer), "review": workReviewer(workApprove)}))
		labels := h.gh.LabelNames(12)
		assertIn(t, config.LabelNeedsDecision, labels)
		assertIn(t, config.LabelBlocked, labels)
		said := lastOf(t, h.gh.BotComments(12))
		assertIn(t, "**The decision judge** (`decision_judge`) did not answer it: ", said)
		assertIn(t, "So it waits for a person, as below.", said)
		assertIn(t, "If nobody answers by", said)
		assertTrue(t, queue.JudgedOf(state.Item(h.ctx.Store.Load(), 12)) == nil)
	}
}

func TestDecisionJudge_TheCollectorReadsAQuestionAndHowItEnded(t *testing.T) {
	// The question exactly as delivery writes it (`deliver.decisionMd`), read back by the collector.
	h, _, said := decisionAsked(t, decisionAsk)
	_ = h
	d := precedents.ParseQuestion(said)
	assertEqual(t, []any{d.Kind, d.Question, d.Suggestion, d.Why},
		[]any{"build", "Should a win earn Jlore?", 1, "it stays inside what the issue asks."})
	assertIn(t, "The issue never says, and earning changes the economy", d.Problem)
	assertNotIn(t, "**The question:**", d.Problem)
	assertEqual(t, d.Options, []precedents.Option{
		{Change: "(A) No earning: already on the branch", Tradeoff: "Players earn nothing for a win yet."},
		{Change: "(B) Earn 10 Jlore a win", Tradeoff: "It changes the economy the issue left alone."}})
	older := precedents.ParseQuestion("I need a decision before I can revise this.\n\nKeep the old replays?\n\n" +
		"Answer here, then `/harness build` (or `@jgoetzmann-bot <your answer>`) queues it again.\n\n<!-- jackioh-bot -->")
	assertEqual(t, []any{older.Kind, older.Problem, len(older.Options)}, []any{"revise", "Keep the old replays?", 0})

	for answer, want := range map[string]int{"1": 1, "2.": 2, "Option 2: keep it": 2, "/harness revise 2": 2,
		"/revise 2": 2, "Go with 2, but make it 5.": 2, "**Decision: option 1.** Because.": 1, "3": 0,
		"Neither; do this instead.": 0, "1\n\n---\n_Generated by [Claude Code](https://claude.ai/code)_": 1,
		"Not now.\nSee option 1 and option 2 below.": 0} {
		assertEqual(t, precedents.ChosenOption(answer, 2), want, answer)
	}

	bots := []precedents.Bot{{Login: "jgoetzmann-bot", Marker: config.Marker, Slash: "/harness"},
		{Login: "squishy-squooby", Marker: "<!-- jackioh-squishy -->", Slash: "/squishy"}}
	person := func(login, body, at string) precedents.Comment {
		return precedents.Comment{Login: login, Association: "MEMBER", Body: body, At: at}
	}
	bot := func(body, at string) precedents.Comment {
		return precedents.Comment{Login: "jgoetzmann-bot", Association: "COLLABORATOR", Body: body + "\n\n" + config.Marker, At: at}
	}
	question := bot(said, "2026-09-30T03:00:00Z")
	outcome := func(comments ...precedents.Comment) *precedents.Decision {
		d := precedents.ParseQuestion(question.Body)
		precedents.Outcome(d, append([]precedents.Comment{question}, comments...), 0, bots)
		return d
	}
	got := outcome(person("squishy-squooby", "CI is red on main.", "2026-09-30T03:10:00Z"),
		person("MaxGoetzmann", "2", "2026-09-30T04:00:00Z"),
		bot("✅ **Answered** (`needs decision` off): I take @MaxGoetzmann's reply above as the decision", "2026-09-30T04:01:00Z"))
	assertEqual(t, []any{got.Outcome, got.Option, got.By, got.Answer}, []any{precedents.Answered, 2, "MaxGoetzmann", "2"})
	got = outcome(bot("⏭️ **Going ahead on its default** (`needs decision` off)", "2026-10-01T03:00:00Z"))
	assertEqual(t, []any{got.Outcome, got.Option, got.By}, []any{precedents.Default, 1, ""})
	got = outcome(person("jgoetzmann", "/harness revise use option 2", "2026-09-30T05:00:00Z"))
	assertEqual(t, []any{got.Outcome, got.Option}, []any{precedents.Command, 2})
	got = outcome(person("squishy-squooby", "1", "2026-09-30T05:00:00Z")) // a bot's account, unnamed
	assertEqual(t, got.Outcome, precedents.Open)
	got = outcome(bot("I need a decision before I can build this.\n\nAnother question.", "2026-09-30T05:00:00Z"),
		person("jgoetzmann", "1", "2026-09-30T06:00:00Z"))
	assertEqual(t, got.Outcome, precedents.Open) // the reply answers the next question, not this one
	judged := bot(said+"\n\n**The judge's choice:** option 2, because P1.\n\n"+precedents.JudgedMark, "2026-09-30T03:00:00Z")
	d = precedents.ParseQuestion(judged.Body)
	precedents.Outcome(d, []precedents.Comment{judged}, 0, bots)
	assertEqual(t, []any{d.Outcome, d.Option, d.By}, []any{precedents.Judged, 2, "judge"})
	precedents.Outcome(d, []precedents.Comment{judged, person("jgoetzmann", "1", "2026-09-30T04:00:00Z"),
		bot("✅ **Overruled** (the decision judge's option 2): I take @jgoetzmann's reply above as the decision "+
			"instead", "2026-09-30T04:01:00Z")}, 0, bots)
	assertEqual(t, []any{d.Outcome, d.Option, d.JudgeOption, d.By}, []any{precedents.Overruled, 1, 2, "jgoetzmann"})
}

func TestDecisionJudge_TheCollectorFindsEveryQuestionThroughSearch(t *testing.T) {
	h, _, said := decisionAsked(t, decisionAsk)
	decisionReply(h, 12, "2")
	plan.SyncDecisions(h.ctx)
	h.gh.AddIssue(30, fakes.Issue{Title: "Patch: Earning (option 2 of #40)"})
	h.gh.Threads.Item(30).Update(pyjson.New("state", "closed", "state_reason", "not_planned"))
	h.gh.AddIssue(40, fakes.Issue{Title: "Patch: Defaulted"})
	h.gh.AddComment(40, "I need a decision before I can build this.\n\nP?\n\n**My recommendations:**\n\n1. a\n2. b\n\n"+
		"**My suggestion:** option 1, because a.\n\n"+config.Marker, fakes.Comment{User: pyjson.New("login", "jgoetzmann-bot", "id", 1),
		CreatedAt: "2026-09-29T01:00:00Z"})
	h.gh.AddComment(40, "⏭️ **Going ahead on its default**\n\n"+config.Marker, fakes.Comment{
		User: pyjson.New("login", "jgoetzmann-bot", "id", 1), CreatedAt: "2026-09-30T01:00:00Z"})
	var queries []string
	h.gh.Patch.Paginate = func(path string, params *pyjson.Object, key string, limit int, cached bool) []any {
		assertEqual(t, []any{path, key}, []any{"/search/issues", "items"})
		q := params.Str("q")
		queries = append(queries, q)
		var out []any
		for _, n := range []int{12, 30, 40} {
			thread := h.gh.GetIssue(n)
			if strings.Contains(q, "in:title") == strings.Contains(thread.Str("title"), "(option") {
				out = append(out, thread)
			}
		}
		return out
	}
	found := precedents.Collect(h.gh, "jgoetzmann/JackiOh", []precedents.Bot{{Login: "jgoetzmann-bot",
		Marker: config.Marker, Slash: "/harness"}}, func(string) {})
	assertEqual(t, len(queries), 2*len(precedents.Searches))
	assertIn(t, `repo:jgoetzmann/JackiOh is:issue "need a decision before" in:comments`, queries)
	assertEqual(t, len(found), 2)
	byThread := map[int]*precedents.Decision{}
	for _, d := range found {
		byThread[d.Thread] = d
	}
	assertEqual(t, []any{byThread[12].Outcome, byThread[12].Option, byThread[12].Title, len(byThread[12].Options)},
		[]any{precedents.Answered, 2, "Patch: Earning", 2})
	assertIn(t, "Should a win earn Jlore?", said)
	assertEqual(t, []any{byThread[40].Outcome, byThread[40].Option}, []any{precedents.Default, 1})
	assertEqual(t, byThread[40].Filed, []precedents.Filed{{Number: 30, Option: 2, State: "closed", Reason: "not_planned"}})
	// The file reads back as written, and names no model it was told to scrub.
	set := &precedents.Set{Repo: "r", CollectedAt: "now", Decisions: found}
	back, err := precedents.Loads([]byte(set.Dumps()))
	assertTrue(t, err == nil, err)
	assertEqual(t, back.Dumps(), set.Dumps())
	scrubbed := &precedents.Decision{Problem: "Planned on ModelX, then modelx built it.", Answer: "fine"}
	scrubbed.Scrub([]string{"modelx"})
	assertEqual(t, scrubbed.Problem, "Planned on a model, then a model built it.")
}

func TestDecisionJudge_ItReadsTheNearestPrecedentsAndTheRulingsCited(t *testing.T) {
	set := &precedents.Set{Decisions: []*precedents.Decision{
		{Thread: 1, AskedAt: "2026-10-01T00:00:00Z", Title: "Fork screen of the AI's evolve share",
			Problem: "The fork screen ran out of time partway", Outcome: precedents.Answered, Option: 1},
		{Thread: 2, AskedAt: "2026-10-02T00:00:00Z", Title: "Card text pass", Problem: "Wording of a keyword",
			Outcome: precedents.Answered, Option: 2},
		{Thread: 3, AskedAt: "2026-10-03T00:00:00Z", Title: "Fork screen again", Problem: "The fork screen is unfinished",
			Outcome: precedents.Open},
	}}
	q := &precedents.Question{Title: "Fork-screen the slumber share", Problem: "The fork screen stopped partway; R58 says how."}
	picked := precedents.Pick(set, q, 5, nil)
	assertEqual(t, len(picked), 1) // the unanswered one teaches nothing, and the card text shares no word
	assertEqual(t, picked[0].Decision.Thread, 1)
	assertIn(t, "spec/rulings/R0058.md", precedents.Rulings(testsupport.Root, q.Problem))
	assertEqual(t, precedents.Rulings(testsupport.Root, "no ruling here"), "")
	v := precedents.ParseVerdict(`<!-- decision: {"choice": 3, "why": "x", "precedents": ["P1", "P9", "p1"]} -->`, 2)
	assertEqual(t, []any{v.Choice, v.Why, len(precedents.CitedOf(v, picked))}, []any{0, "x", 1})
	assertTrue(t, precedents.ParseVerdict("no header", 2) == nil)
}

func TestDecisionJudge_TheCommittedPrecedentsRead(t *testing.T) {
	set, missing := precedents.Load(testsupport.Root, config.DefaultPrecedents)
	assertEqual(t, missing, "")
	assertTrue(t, len(set.Decisions) > 0)
	for _, d := range set.Decisions {
		assertTrue(t, d.Thread > 0 && d.AskedAt != "" && d.Outcome != "", d.ID())
	}
	cfg := testsupport.MakeConfig(testsupport.Config{})
	assertEqual(t, cfg.DecisionJudge.Precedents, config.DefaultPrecedents)
}

func TestDecisionJudge_AReplyAfterItsWindowOrOnAClosedItemOverrulesNothing(t *testing.T) {
	h := judgeHarness(t, true)
	h.night(workFake(map[string]any{"build": workBuilder(map[string]any{}, decisionAsk),
		"decide": workReviewer(judgeChoosesTwo), "review": workReviewer(workApprove)}))
	decisionLater(h, 73)
	h.gh.AddComment(12, "1", fakes.Comment{CreatedAt: clock.ISO(testsupport.Night.Add(73 * time.Hour))})
	assertEqual(t, plan.SyncDecisions(h.ctx), []string{})
	assertTrue(t, queue.JudgedOf(state.Item(h.ctx.Store.Load(), 12)) == nil)
	assertNotIn(t, "Overruled", lastOf(t, h.gh.BotComments(12)))

	h = judgeHarness(t, true)
	h.night(workFake(map[string]any{"build": workBuilder(map[string]any{}, decisionAsk),
		"decide": workReviewer(judgeChoosesTwo), "review": workReviewer(workApprove)}))
	h.gh.Threads.Item(12).Set("state", "closed")
	decisionReply(h, 12, "1")
	assertEqual(t, plan.SyncDecisions(h.ctx), []string{"#12 closed, so it waits for no decision (`needs decision` off)"})
	assertTrue(t, decisionOf(h, 12) == nil)
	assertTrue(t, queue.JudgedOf(state.Item(h.ctx.Store.Load(), 12)) == nil)
}

func TestDecisionJudge_TheMeasurementHoldsOutWhatPeopleChose(t *testing.T) {
	two := []precedents.Option{{Change: "(A) Rerun"}, {Change: "(B) File it"}}
	set := &precedents.Set{Repo: "o/r", CollectedAt: "2026-12-01T00:00:00Z", Decisions: []*precedents.Decision{
		{Thread: 4, AskedAt: "2026-10-04T00:00:00Z", Options: two, Suggestion: 1, Outcome: precedents.Answered, Option: 2},
		{Thread: 1, AskedAt: "2026-10-01T00:00:00Z", Options: two, Suggestion: 1, Outcome: precedents.Answered, Option: 1},
		{Thread: 2, AskedAt: "2026-10-02T00:00:00Z", Options: two, Suggestion: 1, Outcome: precedents.Answered},
		{Thread: 3, AskedAt: "2026-10-03T00:00:00Z", Options: two, Suggestion: 1, Outcome: precedents.Default, Option: 1},
		{Thread: 5, AskedAt: "2026-10-05T00:00:00Z", Options: two[:1], Suggestion: 1, Outcome: precedents.Command, Option: 1},
		{Thread: 6, AskedAt: "2026-10-06T00:00:00Z", Options: two, Suggestion: 2, Outcome: precedents.Command, Option: 2},
	}}
	threads := func(ds []*precedents.Decision) []int {
		var out []int
		for _, d := range ds {
			out = append(out, d.Thread)
		}
		return out
	}
	// only a person's choice among two or more numbered options counts, oldest first; n keeps the latest
	assertEqual(t, threads(precedents.HoldOut(set, 0)), []int{1, 4, 6})
	assertEqual(t, threads(precedents.HoldOut(set, 2)), []int{4, 6})
	assertEqual(t, precedents.BaseRate(set, nil), "2 of the 3 past questions where a person chose one of its numbered options")
	before := func(d *precedents.Decision) bool { return d.AskedAt < "2026-10-02T00:00:00Z" }
	assertEqual(t, precedents.BaseRate(set, before), "1 of the 1 past questions where a person chose one of its numbered options")
	assertIn(t, "no past decision", precedents.BaseRate(&precedents.Set{}, nil))
	q := precedents.QuestionOf(set.Decisions[0])
	assertEqual(t, []any{q.Number, q.Suggestion, len(q.Options)}, []any{1, 1, 2})

	held := precedents.HoldOut(set, 0)
	trials := []*precedents.Trial{
		{Decision: held[0], Choice: 1, Cited: []int{7}},
		{Decision: held[1], Choice: 1, Why: "P1 is the same."},
		{Decision: held[2], Failed: "timed out"},
	}
	assertEqual(t, []bool{trials[0].Agrees(), trials[1].Agrees(), trials[2].Agrees()}, []bool{true, false, false})
	assertEqual(t, trials[1].Line(), "chose 1, the person 2, the asker suggested 1")
	assertEqual(t, trials[2].Line(), "failed: timed out")
	report := precedents.Report(set, trials, "`seat`", "2026-12-02T00:00:00Z")
	assertIn(t, "**The judge agreed with the person on 1 of 2 (50%)**", report)
	assertIn(t, "counting a failed call as a disagreement: 1 of 3 (33%)", report)
	assertIn(t, "**Baseline: the asker's own suggestion** matched the person on 2 of 3 (67%)", report)
	assertIn(t, "failed to answer 1; on 1 the person chose an option the asker had not suggested", report)
	assertIn(t, "| [#1]() 2026-10-01 | 2 | 1 | 1 | 1 | yes | #7 |", report)
	assertIn(t, "- #4 (2026-10-04): the person chose 2, the judge 1. P1 is the same.", report)
	assertIn(t, "- #6 (2026-10-06): the person chose 2, the judge 0. failed: timed out", report)
}
