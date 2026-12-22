package tests

// The plan as a card (#6046), the planner that stops at its rating (#6087) and the plan call's own limit
// (#6086).
//
// A plan was 3,260 words at the median against a 508-word issue, written twice (the draft, then the final
// message), and read whole by every later pass; a medium planner that rated an item hard wrote the whole plan
// first, which a strong one then wrote again; and a plan call that ran away burned 150 minutes. Now the plan
// is a delta to the issue, written once into the draft; the review and the spot-check get its Goal,
// Decisions, Files to touch and Acceptance, and a conflict revision none of it (`threads.For`); with
// `plan_and_build` one run plans and builds in one session; a planner rates first and stops there when the
// rating is above its seat; and `call_timeout_minutes` names a limit per role.

import (
	"fmt"
	"path/filepath"
	"strings"
	"testing"

	"github.com/Jlore-Studios/JackiOh/bot/go/internal/config"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/events"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/fakes"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/issueplan"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/prompts"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/pyjson"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/runner"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/spotcheck"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/testsupport"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/threads"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/work"
)

// planCard is a plan as `plan.md` now asks for one; planCardOld is one under the template before it.
var planCard = "## Goal\n\nOnly the v2 rules: v1 saves are out of scope.\n\n" +
	"## Decisions\n\n- Keep the order of §4: the replay hash depends on it.\n\n" +
	"## Files to touch\n\n| Path | new/change | What |\n|---|---|---|\n| `src/game.txt` | change | the rules |\n\n" +
	"## Acceptance\n\n- `rules_v2_hold` in `tests/rules.rs`: `cargo test -p rules rules_v2_hold`.\n\n" +
	"## Open questions\n\nShould a v1 save still load?"

var planCardOld = "1. **Goal.** Rules v2.\n" +
	"2. **Files to touch.**\n\n| `src/game.txt` | change | the rules |\n\n" +
	"3. **Steps.**\n\n1. Edit src/game.txt line by line.\n\n" +
	"4. **Tests.** `rules_v2_hold` in `tests/rules.rs`.\n" +
	"5. **Done when.** Every check listed is green.\n" +
	"6. **Risks.** The replay hash moves.\n" +
	"7. **Open questions.** Should a v1 save still load?"

const (
	planCardRating  = "<!-- bot: {\"difficulty\": \"medium\", \"why\": \"one file, one test\"} -->"
	planCardHard    = "<!-- bot: {\"difficulty\": \"hard\", \"why\": \"engine rules\"} -->"
	planCardSession = "3c4d5e6f-7081-4c2d-9e3f-4a5b6c7d8e01"
	planCardTask    = "Make the rules v2."
)

// planCardPlanner is a planner as the prompt asks: it writes the plan once, into its draft, and ends with
// one line, `last`, in session `session`.
func planCardPlanner(card, last, session string) runner.Handler {
	return func(request *runner.RunRequest) *runner.RunResult {
		if card != "" {
			mustWriteText(filepath.Join(request.Cwd, work.PlanDraftFile), card+"\n")
		}
		result := runner.NewRunResult(true, last)
		result.SessionID, result.DurationS = session, 300
		return result
	}
}

func planCardCalls(r *runner.FakeRunner, role string) []*runner.RunRequest {
	var found []*runner.RunRequest
	for _, call := range r.Calls {
		if call.Role == role {
			found = append(found, call)
		}
	}
	return found
}

// --- one write (#6046, item 5) ---------------------------------------------------------------------------

func planCardRun(t *testing.T, planner runner.Handler, extra ...any) (*runner.FakeRunner, *pyjson.Object, string) {
	t.Helper()
	root := t.TempDir()
	_, clone := fakes.MakeOrigin(root)
	cfg := testsupport.MakeConfig(testsupport.Config{Overrides: pyjson.New("gates", workGates,
		"install", workInstall())})
	item := wastePlanItem()
	item.Update(pyjson.New(extra...))
	r := workFake(map[string]runner.Handler{"plan": planner})
	result := wasteWorker(cfg, item, r, clone, filepath.Join(root, "work"), filepath.Join(root, "out")).Run()
	return r, result, filepath.Join(root, "work", "item-12")
}

func TestPlanCard_TheDraftIsThePlanAndTheFinalMessageIsOneLine(t *testing.T) {
	r, result, worktree := planCardRun(t, planCardPlanner(planCard, planCardRating, ""))
	assertEqual(t, result.Get("status"), "planned", result.Get("reason"))
	assertEqual(t, dig(t, result, "plan", "text"), planCard)
	assertEqual(t, dig(t, result, "plan", "rating", "difficulty"), "medium")
	assertFalse(t, exists(filepath.Join(worktree, work.PlanDraftFile)))
	assertTrue(t, strings.HasPrefix(crossStr(t, result, "handoff", "notes"), "# Plan"))
	assertIn(t, "Keep the order of §4", crossStr(t, result, "handoff", "notes"))
	prompt := r.Calls[0].Prompt
	assertIn(t, "The plan is your draft file, `"+work.PlanDraftFile+"`, and you write it once, there.", prompt)
	assertIn(t, "One line, and never the plan again: your rating line", prompt)
	assertIn(t, "That file is the plan: the harness reads it when you stop.", prompt)
	// The card: its sections, and none of the template it replaces.
	for _, section := range []string{"**Goal.**", "**Decisions.**", "**Files to touch.**", "**Acceptance.**",
		"**Open questions.**", "`**Human required:**"} {
		assertIn(t, section, prompt)
	}
	for _, gone := range []string{"**Steps.**", "**Done when.**", "**Risks.**", "weaker"} {
		assertNotIn(t, gone, prompt)
	}
}

// A planner that put its rating line at the top of its draft and answered one word: the rating is read
// there, and the plan is the draft without it.
func TestPlanCard_ARatingAtTheTopOfTheDraftIsRead(t *testing.T) {
	_, result, _ := planCardRun(t, planCardPlanner(planCardRating+"\n"+planCard, "Planned.", ""))
	assertEqual(t, result.Get("status"), "planned", result.Get("reason"))
	assertEqual(t, dig(t, result, "plan", "text"), planCard)
	assertEqual(t, dig(t, result, "plan", "rating", "why"), "one file, one test")
}

// A person's rating stands: the planner is asked for one word, and one line with no draft is no plan.
func TestPlanCard_OneLineAndNoDraftIsNoPlan(t *testing.T) {
	rated := pyjson.New("difficulty", "medium", "source", "person")
	r, result, _ := planCardRun(t, planCardPlanner(planCard, "Planned.", ""), "rating", rated)
	assertEqual(t, result.Get("status"), "planned", result.Get("reason"))
	assertEqual(t, dig(t, result, "plan", "text"), planCard)
	assertIn(t, "One line, and never the plan again: `Planned.`", r.Calls[0].Prompt)
	for _, said := range []string{"Planned.", "`Planned.`", "planned"} {
		_, result, _ = planCardRun(t, planCardPlanner("", said, ""), "rating", rated)
		assertEqual(t, result.Get("status"), "failed", said)
		assertIn(t, "wrote no plan", crossStr(t, result, "reason"))
	}
	// Any other final message with no draft is the plan, as before the draft was: a short one too.
	_, result, _ = planCardRun(t, planCardPlanner("", "1. Edit src/game.txt.", ""), "rating", rated)
	assertEqual(t, []any{result.Get("status"), dig(t, result, "plan", "text")},
		[]any{"planned", "1. Edit src/game.txt."}, result.Get("reason"))
}

// --- the slice each prompt gets (#6046, item 4) -------------------------------------------------------------

func TestPlanCard_ThreadsCutsThePlanOnceForEachReader(t *testing.T) {
	body := issueplan.WithPlan(planCardTask, planCard, "`claude-3`", "run 7")
	assertEqual(t, threads.For(threads.Whole, body), body)
	review := threads.For(threads.Reviewer, body)
	for _, kept := range []string{planCardTask, "v1 saves are out of scope", "Keep the order of §4",
		"| `src/game.txt` | change | the rules |", "rules_v2_hold", issueplan.Start, issueplan.End,
		issueplan.SliceNote} {
		assertIn(t, kept, review)
	}
	assertNotIn(t, "Should a v1 save still load?", review)
	assertNotIn(t, "Open questions", review)
	assertEqual(t, issueplan.FilesToTouch(issueplan.PlanOf(review)), []string{"src/game.txt"})
	conflict := threads.For(threads.Conflict, body)
	assertIn(t, planCardTask, conflict)
	for _, gone := range []string{"Keep the order of §4", "src/game.txt", issueplan.Start, "Open questions"} {
		assertNotIn(t, gone, conflict)
	}
	// A plan under the older template: its steps, its checklist and its questions stay with the builder.
	old := threads.For(threads.Reviewer, issueplan.WithPlan(planCardTask, planCardOld, "`claude-3`", ""))
	for _, kept := range []string{"Rules v2.", "`src/game.txt`", "rules_v2_hold", "The replay hash moves."} {
		assertIn(t, kept, old)
	}
	for _, gone := range []string{"line by line", "Every check listed is green", "Should a v1 save still load?"} {
		assertNotIn(t, gone, old)
	}
	// Nothing to cut: a thread with no plan, and a description cut short inside its plan, stay as they are.
	assertEqual(t, threads.For(threads.Reviewer, planCardTask), planCardTask)
	short := strings.TrimSuffix(strings.TrimSpace(body), issueplan.End)
	assertEqual(t, threads.For(threads.Conflict, short), short)
	assertEqual(t, threads.For(threads.Reviewer, short), short)
}

// The builder and its fix pass read the whole plan; the review of the same run reads the slice.
func TestPlanCard_TheBuilderAndTheFixGetThePlanWholeAndTheReviewTheSlice(t *testing.T) {
	h := newFlowHarness(t)
	h.gh.AddIssue(12, fakes.Issue{Title: "Make the rules v2", Labels: []string{config.LabelBuild},
		Body: issueplan.WithPlan(planCardTask, planCard, "a person", "")})
	r := workFake(map[string]any{
		"build":  workBuilder(map[string]string{"src/game.txt": "rules v2\n"}),
		"fix":    workBuilder(map[string]string{"src/game.txt": "rules v2, fixed\n"}),
		"review": []runner.Handler{workReviewer(workChanges("It skips the replay check.")), workReviewer(workApprove)},
	})
	planned, result := h.night(r)
	assertEqual(t, planned.Get("action"), "build")
	assertEqual(t, workRoles(r), []string{"build", "review", "fix", "review"}, result.Get("reason"))
	for _, role := range []string{"build", "fix"} {
		prompt := planCardCalls(r, role)[0].Prompt
		assertIn(t, "Keep the order of §4", prompt, role)
		assertIn(t, "Should a v1 save still load?", prompt, role)
		assertNotIn(t, issueplan.SliceNote, prompt, role)
	}
	for _, call := range planCardCalls(r, "review") {
		for _, kept := range []string{planCardTask, "v1 saves are out of scope", "Keep the order of §4",
			"| `src/game.txt` | change | the rules |", "rules_v2_hold", issueplan.SliceNote} {
			assertIn(t, kept, call.Prompt)
		}
		assertNotIn(t, "Should a v1 save still load?", call.Prompt)
	}
}

// A review run of another subscription's and the after-merge spot-check read the issue beside the pull
// request: both get the slice.
func TestPlanCard_AReviewRunAndTheSpotCheckGetTheSlice(t *testing.T) {
	h := newFlowHarness(t, flowHarnessOpts{Env: crossAll, Machine: testsupport.Machine, At: testsupport.Day})
	pr, _ := crossBuildForAudit(t, h, "")
	h.gh.Threads.Item(12).Set("body", issueplan.WithPlan(planCardTask, planCard, "a person", ""))
	sliced := func(prompt string) {
		t.Helper()
		for _, kept := range []string{planCardTask, "Keep the order of §4", "| `src/game.txt` | change | the rules |",
			"rules_v2_hold", issueplan.SliceNote} {
			assertIn(t, kept, prompt)
		}
		assertNotIn(t, "Should a v1 save still load?", prompt)
	}
	crossNextRun(h, "778")
	r := workFake(map[string]runner.Handler{"review": workReviewer(workApprove)})
	planned, review := h.night(r)
	assertEqual(t, []any{planned.Get("action"), review.Get("verdict")}, []any{"review", "approve"})
	assertIn(t, "Should a v1 save still load?", crossStr(t, planned, "thread")) // the thread itself is whole
	sliced(r.Calls[0].Prompt)

	head := crossStr(t, h.ctx.Store.Load(), "items", fmt.Sprint(pr), "cleared", "sha")
	sha := fakes.PushBranch(h.origin, h.root, "main", map[string]string{"src/game.txt": "rules v2\n"})
	pull := h.gh.Threads.Item(pr)
	pull.Obj("head").Set("sha", head)
	pull.Update(pyjson.New("state", "closed", "merged", true, "merge_commit_sha", sha))
	flowUpdate(h.ctx, func(s *pyjson.Object) { spotcheck.Record(s).Set("count", 4) })
	events.Handle(h.ctx, "pull_request", pyjson.New("action", "closed", "sender", fakes.Bot,
		"pull_request", pull))
	testsupport.ClockOf(h.ctx).At = testsupport.Night
	crossNextRun(h, "779")
	r = workFake(map[string]runner.Handler{"review": workReviewer(workApprove)})
	planned, _ = h.night(r)
	assertEqual(t, []any{planned.Get("action"), planned.Get("spot_check")}, []any{"review", true})
	assertIn(t, fmt.Sprintf("# After-merge spot-check of #%d", pr), r.Calls[0].Prompt)
	sliced(r.Calls[0].Prompt)
}

// A conflict revision merges `main` and settles the conflict: it gets the issue and none of its plan. A
// revision for any other reason gets the plan whole.
func TestPlanCard_AConflictRevisionGetsNoneOfThePlan(t *testing.T) {
	issue := prompts.Data(issueplan.WithPlan(planCardTask, planCard, "`claude-3`", ""), "Issue #12")
	for _, source := range []string{"conflict", "request"} {
		w := newResolveWorld(t)
		w.diverge(map[string]string{resolveGame: "rules branch\n"}, map[string]string{resolveGame: "rules main\n"})
		revise := func(request *runner.RunRequest) *runner.RunResult {
			crossPut(filepath.Join(request.Cwd, resolveGame), "rules main and branch\n")
			return runner.NewRunResult(true, resolveDone)
		}
		r := workFake(map[string]runner.Handler{"revise": revise, "review": crossAnswer(resolveApprove)})
		result := w.runWorker(r, w.plan("", "source", source, "issue", issue, "thread", "p\n\n"+issue))
		assertEqual(t, result.Get("status"), "approved", result.Get("reason"))
		prompt := planCardCalls(r, "revise")[0].Prompt
		assertIn(t, planCardTask, prompt, source)
		if source == "conflict" {
			for _, gone := range []string{"Keep the order of §4", "rules_v2_hold", "Should a v1 save still load?",
				issueplan.Start} {
				assertNotIn(t, gone, prompt)
			}
		} else {
			assertIn(t, "Keep the order of §4", prompt)
			assertIn(t, "Should a v1 save still load?", prompt)
		}
		// Its reviewer, either way, reads the slice.
		reviewed := planCardCalls(r, "review")[0].Prompt
		assertIn(t, "Keep the order of §4", reviewed, source)
		assertNotIn(t, "Should a v1 save still load?", reviewed, source)
	}
}

// --- one run plans and builds (#6046, item 3) ------------------------------------------------------------

// planCardWorld is claude-3 alone at night, with the committed chain and planning lanes, and
// `plan_and_build` set to `chained` whatever the committed config says.
func planCardWorld(t *testing.T, chained bool) *oneLaneWorld {
	t.Helper()
	opts := flowHarnessOpts{Env: map[string]string{"HARNESS_SECRETS_SET": "CLAUDE_CODE_OAUTH_TOKEN_3"},
		Chain: true, CommittedPlanLanes: true, Overrides: pyjson.New("plan_and_build", chained)}
	return &oneLaneWorld{t: t, h: newFlowHarness(t, opts)}
}

func (w *oneLaneWorld) issue(labels ...string) {
	w.h.gh.AddIssue(12, fakes.Issue{Title: "Make the rules v2", Body: planCardTask,
		Labels: append([]string{config.LabelBuild}, labels...)})
}

func (w *oneLaneWorld) description() string {
	return crossStr(w.t, w.h.gh.Threads.Item(12), "body")
}

// The key is on as the night bot commits it (#6046, turned on 2026-12-18 for the two-week comparison) and
// absent from Squishy's config, so off there: the night bot's committed config reads it as on.
func TestPlanCard_PlanAndBuildIsOnForTheNightBotAndOffForSquishy(t *testing.T) {
	for home, on := range map[string]bool{".harness": true, ".squishy": false} {
		raw := loadsObject(t, readText(t, filepath.Join(config.RepoRoot, home, "config.json")))
		assertEqual(t, raw.Has("plan_and_build") && pyjson.Truthy(raw.Get("plan_and_build")), on, home)
	}
	assertTrue(t, testsupport.MakeConfig().PlanAndBuild)
}

// With the key off, the plan is a run of its own, and its build a fresh session after it.
func TestPlanCard_WithPlanAndBuildOffThePlanIsARunOfItsOwn(t *testing.T) {
	w := planCardWorld(t, false)
	assertFalse(t, w.h.cfg.PlanAndBuild)
	w.issue("difficulty:medium")
	r := workFake(map[string]runner.Handler{"plan": planCardPlanner(planCard, "Planned.", planCardSession),
		"build": workBuilder(map[string]string{"src/game.txt": "rules v2\n"})})
	planned, result := w.night(r, nil)
	assertEqual(t, []any{planned.Get("action"), planned.Get("build_next"), result.Get("status")},
		[]any{"plan", true, "planned"})
	assertEqual(t, workRoles(r), []string{"plan"})
	assertEqual(t, issueplan.PlanOf(w.description()), planCard)
}

// With it on, the item its planner's lane would build next is planned and built by one run: the planner
// writes the card and stops, the harness reads it and keeps it, and the same session builds, told to build
// and not handed the task or the checks again.
func TestPlanCard_OneRunPlansAndBuildsInOneSession(t *testing.T) {
	w := planCardWorld(t, true)
	w.sonnetDoesAll()
	w.issue("difficulty:medium")
	r := workFake(map[string]runner.Handler{"plan": planCardPlanner(planCard, "Planned.", planCardSession),
		"build": workBuilder(map[string]string{"src/game.txt": "rules v2\n"})})
	planned, result := w.night(r, nil)
	assertEqual(t, []any{planned.Get("action"), planned.Get("provider"), dig(t, planned, "seats", "plan", "model"),
		dig(t, planned, "seats", "build", "model"), planned.Has("build_next")},
		[]any{"build", "claude-3", "sonnet", "sonnet", false})
	assertIn(t, "builds it in the same run and session", strings.Join(stringsOf(planned.List("routing")), "\n"))
	assertEqual(t, oneLaneCalls(r), [][3]string{{"plan", "sonnet", ""}, {"build", "sonnet", planCardSession}})
	assertEqual(t, []any{result.Get("status"), dig(t, result, "plan", "chained"), dig(t, result, "plan", "text")},
		[]any{"built", true, planCard}, result.Get("reason"))
	build := r.Calls[1].Prompt
	assertTrue(t, strings.HasPrefix(build, work.ChainHead), build[:min(len(build), 200)])
	assertIn(t, "# Build issue #12", build)
	assertIn(t, work.ChainThread, build)
	assertIn(t, work.ChainGates, build)
	for _, again := range []string{planCardTask, "Keep the order of §4", "## The plan"} {
		assertNotIn(t, again, build) // the session holds the task and its own plan already
	}
	assertIn(t, planCardTask, r.Calls[0].Prompt)
	// The plan is kept as any plan is: in the description, for the people and for the review run.
	assertEqual(t, issueplan.PlanOf(w.description()), planCard)
	assertIn(t, config.LabelPlanned, w.h.gh.LabelNames(12))
	crossPullOf(t, w.h.gh, "bot/issue-12")
}

// On the committed pool (#8718) Opus plans the medium item and Sonnet builds it, in the one run: a session holds
// one model, so Sonnet starts fresh, from the plan.
func TestPlanCard_OpusPlansAndSonnetBuildsAMediumItemInOneRun(t *testing.T) {
	w := planCardWorld(t, true)
	w.issue("difficulty:medium")
	r := workFake(map[string]runner.Handler{"plan": planCardPlanner(planCard, "Planned.", planCardSession),
		"build": workBuilder(map[string]string{"src/game.txt": "rules v2\n"})})
	planned, result := w.night(r, nil)
	assertEqual(t, []any{planned.Get("action"), dig(t, planned, "seats", "plan", "model"),
		dig(t, planned, "seats", "build", "model"), result.Get("status")}, []any{"build", "opus", "sonnet", "built"})
	assertEqual(t, oneLaneCalls(r), [][3]string{{"plan", "opus", ""}, {"build", "sonnet", ""}})
	assertEqual(t, []string{r.Calls[0].Effort, r.Calls[1].Effort}, []string{"high", "high"})
	assertIn(t, "Keep the order of §4", r.Calls[1].Prompt)
	assertEqual(t, issueplan.PlanOf(w.description()), planCard)
}

// A CLI that cannot go on in the planner's session builds in a fresh one, from the whole prompt.
func TestPlanCard_ASessionThatCannotBeGoneOnInBuildsInAFreshOne(t *testing.T) {
	w := planCardWorld(t, true)
	w.sonnetDoesAll()
	w.issue("difficulty:medium")
	builder := workBuilder(map[string]string{"src/game.txt": "rules v2\n"})
	build := func(request *runner.RunRequest) *runner.RunResult {
		if request.Resume != "" {
			refused := runner.NewRunResult(false, "")
			refused.ExitCode, refused.Error = 1, "No conversation found with session ID "+request.Resume
			return refused
		}
		return builder(request)
	}
	r := workFake(map[string]runner.Handler{"plan": planCardPlanner(planCard, "Planned.", planCardSession),
		"build": build})
	_, result := w.night(r, nil)
	assertEqual(t, oneLaneCalls(r), [][3]string{{"plan", "sonnet", ""}, {"build", "sonnet", planCardSession},
		{"build", "sonnet", ""}})
	assertEqual(t, []any{result.Get("status"), dig(t, result, "plan", "chained")}, []any{"built", false},
		result.Get("reason"))
	assertIn(t, "No conversation found", crossStr(t, result, "plan", "chain_failed"))
	fresh := r.Calls[2].Prompt
	assertFalse(t, strings.HasPrefix(fresh, work.ChainHead))
	assertIn(t, planCardTask, fresh)
	assertIn(t, "Keep the order of §4", fresh)
}

// The stops of the chained run. Each ends at the plan, with no builder spent.

func TestPlanCard_TheChainedRunStopsWhenItsPlannerRatesTheItemAboveItsSeat(t *testing.T) {
	w := planCardWorld(t, true)
	w.sonnetDoesAll()
	w.issue() // unrated: a medium model rates and plans it
	r := workFake(map[string]runner.Handler{"plan": planCardPlanner("", planCardHard, planCardSession),
		"build": workBuilder(map[string]string{"src/game.txt": "rules v2\n"})})
	planned, result := w.night(r, nil)
	assertEqual(t, []any{planned.Get("action"), dig(t, planned, "seats", "plan", "model")}, []any{"build", "sonnet"})
	assertEqual(t, workRoles(r), []string{"plan"})
	assertEqual(t, []any{result.Get("status"), dig(t, result, "plan", "rated_only"), dig(t, result, "plan", "text")},
		[]any{"planned", true, ""}, result.Get("reason"))
	assertEqual(t, issueplan.PlanOf(w.description()), "")
	labels := w.h.gh.LabelNames(12)
	assertTrue(t, labels["difficulty:hard"] && labels[config.LabelBuild] && labels[config.LabelNeedsPlan], labels)
	assertFalse(t, labels[config.LabelPlanned])
	said := lastOf(t, w.h.gh.BotComments(12))
	assertIn(t, "stopped at the rating and wrote no plan", said)
	assertIn(t, "a strong model plans `difficulty:hard` work, so one plans it next", said)
	assertFalse(t, w.record(12).Has("planned_at"))
	assertEqual(t, w.h.originSHA("bot/issue-12"), "")
	// A strong model plans it next, and builds it.
	r = workFake(map[string]runner.Handler{"plan": planCardPlanner(planCard, planCardHard, planCardSession),
		"build": workBuilder(map[string]string{"src/game.txt": "rules v2\n"})})
	planned, result = w.night(r, nil)
	assertEqual(t, []any{planned.Get("action"), dig(t, planned, "seats", "plan", "model")}, []any{"build", "opus"})
	assertEqual(t, oneLaneCalls(r), [][3]string{{"plan", "opus", ""}, {"build", "opus", planCardSession}})
	assertEqual(t, result.Get("status"), "built", result.Get("reason"))
}

func TestPlanCard_TheChainedRunStopsAtAPlanThatTouchesOnlyForbiddenPaths(t *testing.T) {
	w := planCardWorld(t, true)
	w.issue("difficulty:medium")
	card := strings.ReplaceAll(planCard, "`src/game.txt`", "`bot/go/internal/work/item.go`")
	r := workFake(map[string]runner.Handler{"plan": planCardPlanner(card, "Planned.", planCardSession),
		"build": workBuilder(map[string]string{"src/game.txt": "rules v2\n"})})
	planned, result := w.night(r, nil)
	assertEqual(t, planned.Get("action"), "build")
	assertEqual(t, workRoles(r), []string{"plan"})
	assertEqual(t, []any{result.Get("status"), result.Get("human_required")}, []any{"blocked", true},
		result.Get("reason"))
	assertEqual(t, issueplan.PlanOf(w.description()), card) // for the person who builds it
	assertFalse(t, config.IsLive(w.h.gh.LabelNames(12)))
	assertEqual(t, w.h.originSHA("bot/issue-12"), "")
}

func TestPlanCard_TheChainedRunStopsAtAHumanRequiredLine(t *testing.T) {
	w := planCardWorld(t, true)
	w.issue("difficulty:medium")
	card := "**Human required:** add the `DEPLOY_TOKEN` secret in the repository's settings.\n\n" + planCard
	r := workFake(map[string]runner.Handler{"plan": planCardPlanner(card, "Planned.", planCardSession),
		"build": workBuilder(map[string]string{"src/game.txt": "rules v2\n"})})
	_, result := w.night(r, nil)
	assertEqual(t, workRoles(r), []string{"plan"})
	assertEqual(t, []any{result.Get("status"), result.Get("human_required")}, []any{"blocked", true},
		result.Get("reason"))
	assertIn(t, "DEPLOY_TOKEN", crossStr(t, result, "question"))
	assertEqual(t, issueplan.PlanOf(w.description()), card)
	assertEqual(t, w.h.originSHA("bot/issue-12"), "")
}

// `bot:plan-first`: a person reads the plan before it is built. The run that plans it stops at the plan, and
// nothing builds it until the label comes off.
func TestPlanCard_AnItemAPersonReadsFirstIsPlannedAndThenWaitsForThem(t *testing.T) {
	for _, chained := range []bool{true, false} {
		w := planCardWorld(t, chained)
		w.issue("difficulty:medium", config.LabelPlanFirst)
		r := workFake(map[string]runner.Handler{"plan": planCardPlanner(planCard, "Planned.", planCardSession),
			"build": workBuilder(map[string]string{"src/game.txt": "rules v2\n"})})
		planned, result := w.night(r, nil)
		assertEqual(t, planned.Get("plan_first"), true)
		assertEqual(t, workRoles(r), []string{"plan"}, chained)
		assertEqual(t, result.Get("status"), "planned", result.Get("reason"))
		assertEqual(t, issueplan.PlanOf(w.description()), planCard)
		said := lastOf(t, w.h.gh.BotComments(12))
		assertIn(t, "it carries `"+config.LabelPlanFirst+"`, so a person reads the plan first", said)
		assertFalse(t, w.record(12).Has("build_next")) // no lane is kept for a build that waits on a person
		waiting := flowMake(w.h.ctx)
		assertEqual(t, waiting.Get("action"), "none", chained)
		assertIn(t, "a person reads its plan", strings.Join(stringsOf(waiting.List("skipped")), "\n"))
		w.h.gh.RemoveLabel(12, config.LabelPlanFirst)
		r = workFake(map[string]runner.Handler{"build": workBuilder(map[string]string{"src/game.txt": "rules v2\n"})})
		planned, result = w.night(r, nil)
		assertEqual(t, []any{planned.Get("action"), result.Get("status")}, []any{"build", "built"}, chained)
		assertEqual(t, workRoles(r), []string{"build"})
		assertIn(t, "Keep the order of §4", r.Calls[0].Prompt) // from the plan in the description
	}
}

// --- a planner that rates an item hard stops at the rating (#6087) ---------------------------------------

// The planning run of its own, the path most items take today: a medium planner told to rate first rates the
// item hard in one line and writes nothing more; the strong planner after it is not told to stop.
func TestPlanCard_AMediumPlannerThatRatesAnItemHardStopsAtTheRating(t *testing.T) {
	w := planCardWorld(t, false)
	w.sonnetDoesAll()
	w.issue()
	r := workFake(map[string]runner.Handler{"plan": planCardPlanner("", planCardHard, "")})
	planned, result := w.night(r, nil)
	assertEqual(t, []any{planned.Get("action"), dig(t, planned, "seats", "plan", "model")}, []any{"plan", "sonnet"})
	asked := r.Calls[0].Prompt
	assertIn(t, "## How hard it is, first", asked)
	assertIn(t, "**If you rate it hard, stop there.**", asked)
	assertTrue(t, strings.Index(asked, "## How hard it is, first") < strings.Index(asked, "## The plan"))
	assertEqual(t, []any{result.Get("status"), dig(t, result, "plan", "rated_only"), dig(t, result, "plan", "text")},
		[]any{"planned", true, ""})
	assertIn(t, "it stopped at the rating", crossStr(t, result, "reason"))
	assertEqual(t, issueplan.PlanOf(w.description()), "")
	assertFalse(t, w.record(12).Has("planned_at"))
	assertFalse(t, w.record(12).Has("build_next"))
	assertIn(t, "stopped at the rating and wrote no plan", lastOf(t, w.h.gh.BotComments(12)))
	labels := w.h.gh.LabelNames(12)
	assertTrue(t, labels["difficulty:hard"] && labels[config.LabelBuild] && labels[config.LabelNeedsPlan], labels)

	r = workFake(map[string]runner.Handler{"plan": planCardPlanner(planCard, planCardHard, "")})
	planned, result = w.night(r, nil)
	assertEqual(t, []any{planned.Get("action"), dig(t, planned, "seats", "plan", "model"), result.Get("status")},
		[]any{"plan", "opus", "planned"}, result.Get("reason"))
	assertNotIn(t, "If you rate it hard, stop there", r.Calls[0].Prompt)
	assertNotIn(t, "## An earlier plan", r.Calls[0].Prompt)
	assertEqual(t, issueplan.PlanOf(w.description()), planCard)
	labels = w.h.gh.LabelNames(12)
	assertTrue(t, labels[config.LabelPlanned] && !labels[config.LabelNeedsPlan], labels)
}

// A medium planner that rates the item medium plans it, as before.
func TestPlanCard_AMediumPlannerThatRatesAnItemMediumPlansIt(t *testing.T) {
	w := planCardWorld(t, false)
	w.sonnetDoesAll()
	w.issue()
	r := workFake(map[string]runner.Handler{"plan": planCardPlanner(planCard, planCardRating, "")})
	_, result := w.night(r, nil)
	assertEqual(t, []any{result.Get("status"), dig(t, result, "plan", "text")}, []any{"planned", planCard})
	assertFalse(t, result.Obj("plan").Has("rated_only"))
	assertEqual(t, issueplan.PlanOf(w.description()), planCard)
	assertIn(t, "Its build is next, in this lane", lastOf(t, w.h.gh.BotComments(12)))
}

// A medium planner that wrote the whole plan all the same and rated it hard: its plan is kept, as it was, and
// the strong planner after it is handed that plan as its draft, to correct, not to write again (#6087, item 1).
func TestPlanCard_TheSecondPlannerCorrectsTheFirstPlanAsItsDraft(t *testing.T) {
	w := planCardWorld(t, false)
	w.sonnetDoesAll()
	w.issue()
	r := workFake(map[string]runner.Handler{"plan": planCardPlanner(planCardOld, planCardHard, "")})
	_, result := w.night(r, nil)
	assertEqual(t, result.Get("status"), "planned", result.Get("reason"))
	assertFalse(t, result.Obj("plan").Has("rated_only"))
	assertEqual(t, issueplan.PlanOf(w.description()), planCardOld)
	assertIn(t, "A strong model plans `difficulty:hard` work, so one plans it next", lastOf(t, w.h.gh.BotComments(12)))

	seen := map[string]string{}
	second := func(request *runner.RunRequest) *runner.RunResult {
		seen["draft"] = strings.TrimSpace(mustReadText(filepath.Join(request.Cwd, work.PlanDraftFile)))
		return planCardPlanner(planCard, planCardHard, "")(request)
	}
	r = workFake(map[string]runner.Handler{"plan": second})
	planned, result := w.night(r, nil)
	assertEqual(t, []any{dig(t, planned, "seats", "plan", "model"), result.Get("status")}, []any{"opus", "planned"},
		result.Get("reason"))
	assertEqual(t, seen["draft"], planCardOld)
	asked := r.Calls[0].Prompt
	assertIn(t, "## An earlier plan", asked)
	assertIn(t, "it is your draft: `"+work.PlanDraftFile+"` at the top of your worktree holds it. Correct it "+
		"rather than write one from nothing", asked)
	assertNotIn(t, "Follow it unless the code shows it is wrong", asked) // the builder's words, not a planner's
	assertEqual(t, issueplan.PlanOf(w.description()), planCard)
}

// --- a plan call's own limit (#6086) ---------------------------------------------------------------------

func TestPlanCard_ThePlanCallHasItsOwnLimit(t *testing.T) {
	// The night bot's committed limits: a plan stops at 45 minutes, every other call at 150.
	night := testsupport.MakeConfig()
	assertEqual(t, []any{night.CallTimeout("plan"), night.CallTimeout("build"), night.CallTimeout("fix"),
		night.CallTimeout("revise"), night.CallTimeout("review"), night.CallTimeout(config.CallLimitSplit),
		night.CallTimeoutMinutes}, []any{45, 150, 150, 150, 150, 150, 150})
	// Squishy's committed limits: its plan stops at 45 minutes too, every other call at its 300.
	squishy := loadJSON(t, filepath.Join(testsupport.Root, ".squishy", "config.json"))
	its := testsupport.MakeConfig(testsupport.Config{Overrides: pyjson.New("call_timeout_minutes",
		squishy.Get("call_timeout_minutes"))})
	assertEqual(t, []any{its.CallTimeout("plan"), its.CallTimeout("build"), its.CallTimeout("review"),
		its.CallTimeoutMinutes}, []any{45, 300, 300, 300})
	// One number is every call's limit, as before.
	one := testsupport.MakeConfig(testsupport.Config{Overrides: pyjson.New("call_timeout_minutes", 150)})
	assertEqual(t, []any{one.CallTimeout("plan"), one.CallTimeout("build")}, []any{150, 150})

	h := newFlowHarness(t, flowHarnessOpts{Overrides: pyjson.New("call_timeout_minutes",
		pyjson.New("default", 100, "plan", 30, "review", 20))})
	h.gh.AddIssue(12, fakes.Issue{Title: "Make the rules v2", Labels: []string{config.LabelBuild}, Body: planCardTask})
	r := workFake(map[string]runner.Handler{"plan": planCardPlanner(planCard, planCardRating, ""),
		"build": workBuilder(map[string]string{"src/game.txt": "rules v2\n"}), "review": workReviewer(workApprove)})
	_, result := h.night(r)
	assertEqual(t, workRoles(r), []string{"plan", "build", "review"}, result.Get("reason"))
	assertEqual(t, []int{r.Calls[0].TimeoutS, r.Calls[1].TimeoutS, r.Calls[2].TimeoutS},
		[]int{30 * 60, 100 * 60, 20 * 60})
}

// A plan call stopped by its limit keeps its draft, and says it was the call's limit: from outside it reads
// like a usage cap, and #6086's eight runaway plans were recorded as nothing in particular.
func TestPlanCard_APlanCallStoppedByItsLimitKeepsItsDraftAndSaysSo(t *testing.T) {
	h := newFlowHarness(t, flowHarnessOpts{Env: providersSecrets("CLAUDE_CODE_OAUTH_TOKEN_2"),
		Machine: testsupport.Machine, At: testsupport.Day, CommittedPlanLanes: true})
	h.committedHours()
	h.gh.AddIssue(12, fakes.Issue{Labels: []string{config.LabelBuild}, Body: planCardTask})
	limit := h.cfg.CallTimeout("plan")
	stopped := func(request *runner.RunRequest) *runner.RunResult {
		mustWriteText(filepath.Join(request.Cwd, work.PlanDraftFile), planDraftDraft+"\n")
		result := runner.NewRunResult(false, "")
		result.ExitCode, result.TimedOut, result.DurationS = 1, true, float64(request.TimeoutS)
		result.Error = fmt.Sprintf("timed out after %d seconds", request.TimeoutS)
		return result
	}
	r := workFake(map[string]runner.Handler{"plan": stopped})
	planned, first := h.night(r)
	assertEqual(t, []any{planned.Get("action"), r.Calls[0].TimeoutS}, []any{"plan", limit * 60})
	assertEqual(t, first.Get("status"), "failed")
	reason := crossStr(t, first, "reason")
	assertIn(t, fmt.Sprintf("its call stopped at its call limit of %d minutes (`call_timeout_minutes`), not at a "+
		"usage cap", limit), reason)
	assertIn(t, "its draft is kept for the next planner", reason)
	assertEqual(t, dig(t, first, "handoff", "draft"), planDraftDraft)
	record := crossObj(t, h.ctx.Store.Load(), "items", "12")
	assertEqual(t, []any{dig(t, record, "handoff", "kind"), dig(t, record, "handoff", "draft")},
		[]any{"draft", planDraftDraft})
	said := false
	for _, step := range pyjson.Objs(first.Get("steps")) {
		said = said || strings.Contains(fmt.Sprint(step.Get("outcome")), "not at a usage cap")
	}
	assertTrue(t, said, "no step of the run's journal names the call limit")
	// The next planner goes on from the draft.
	seen := ""
	finishing := func(request *runner.RunRequest) *runner.RunResult {
		seen = strings.TrimSpace(mustReadText(filepath.Join(request.Cwd, work.PlanDraftFile)))
		return planCardPlanner(planCard, planCardRating, "")(request)
	}
	_, second := h.night(workFake(map[string]runner.Handler{"plan": finishing}))
	assertEqual(t, []any{second.Get("status"), seen}, []any{"planned", planDraftDraft}, second.Get("reason"))
}
