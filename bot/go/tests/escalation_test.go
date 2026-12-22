package tests

// What three failures of an item's own lead to (#8718): its difficulty stands, a strong model is consulted at
// `config.ConsultEffort` and plans it anew, a strong model builds that plan at `config.EscalatedEffort`, and the
// next failure blocks it for a person.

import (
	"fmt"
	"path/filepath"
	"regexp"
	"strconv"
	"testing"

	"github.com/Jlore-Studios/JackiOh/bot/go/internal/clock"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/config"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/fakes"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/hctx"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/providers"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/pyjson"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/queue"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/runner"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/stepup"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/testsupport"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/work"
)

func escalationRecord(ctx *hctx.Context, number int) *pyjson.Object {
	return ctx.Store.Load().Obj("items").Obj(strconv.Itoa(number))
}

// escalationStrikes strikes `number` `n` times and returns what the last strike answered.
func escalationStrikes(ctx *hctx.Context, number, n int) bool {
	ended := false
	for i := range n {
		ended = stepup.Strike(ctx, number, fmt.Sprintf("failure %d", i+1), "")
	}
	return ended
}

func escalationBroken(*runner.RunRequest) *runner.RunResult {
	r := runner.NewRunResult(false, "I cannot build this.")
	r.ExitCode, r.Error, r.DurationS = 1, "the model gave up", 120.0
	return r
}

// The configuration never pins a Claude model to a version: the aliases are always the newest release.
func TestEfforts_NoClaudeModelIsPinned(t *testing.T) {
	pinned := regexp.MustCompile(`"(claude-)?(opus|sonnet|haiku|fable)-[0-9][^"]*"`)
	version := regexp.MustCompile(`(Opus|Sonnet) [0-9]`)
	for _, home := range []string{".harness", ".squishy"} {
		text := readText(t, filepath.Join(config.RepoRoot, home, "providers.json"))
		assertEqual(t, pinned.FindString(text), "", home)
		// Nor does the note that says what each one is, which would be wrong at the next release.
		for _, tier := range []string{"medium", "strong"} {
			for _, entry := range pyjson.List(loadsObject(t, text).Obj("tiers").Get(tier)) {
				entry := pyjson.Obj(entry)
				if entry.Get("model") == "opus" || entry.Get("model") == "sonnet" {
					assertEqual(t, version.FindString(pyjson.Str(entry.Get("note"))), "", home, entry.Get("model"))
				}
			}
		}
	}
	pool := config.Load("", map[string]string{}).Pool
	for _, p := range pool.Ordered() {
		for _, seat := range pool.Seats(p) {
			if p.CLI == "claude" {
				assertTrue(t, seat.Model == "opus" || seat.Model == "sonnet", p.ID, seat.Model)
			}
		}
	}
}

// Whatever its difficulty and whoever set it, the label stays, the plan that failed is dropped, and it is
// queued again (a person's label and a hard item were blocked at once before #8718).
func TestEscalation_ThreeStrikesConsultAndLeaveTheDifficultyAlone(t *testing.T) {
	for _, c := range []struct {
		label string
		by    string
	}{{ratingMedium, "bot"}, {ratingMedium, "person"}, {ratingHard, "bot"}, {ratingHard, "person"}, {"", "bot"}} {
		gh, ctx := ratingCtx()
		labels := []string{config.LabelBuild}
		if c.label != "" {
			labels = append(labels, c.label)
		}
		gh.AddIssue(12, fakes.Issue{Labels: labels})
		record := pyjson.New("planned_at", clock.ISO(testsupport.Day), "planned_by", "muse", "planned_by_id", "muse-1",
			"planned_tier", "medium", "planned_model", "m", "failures", 2, "handoff", pyjson.New("kind", "plan"))
		if c.by == "bot" && c.label != "" {
			record.Set("difficulty_by", pyjson.New("difficulty", c.label[len("difficulty:"):]))
		}
		flowUpdateItem(ctx, 12, record)
		assertFalse(t, escalationStrikes(ctx, 12, config.StepUpAfter-1))
		assertTrue(t, stepup.Strike(ctx, 12, "failure 3", ""))
		want := setOf(config.LabelBuild)
		if c.label != "" {
			want[c.label] = true
		}
		assertEqual(t, gh.LabelNames(12), want, c)
		after := escalationRecord(ctx, 12)
		assertEqual(t, []any{after.Get("strikes"), after.Get("failures"), dig(t, after, "escalated", "consult"),
			dig(t, after, "escalated", "why")}, []any{0, 0, true, "failure 1; failure 2; failure 3"})
		for _, key := range []string{"planned_at", "planned_by", "planned_by_id", "planned_tier", "planned_model",
			"handoff"} {
			assertFalse(t, after.Has(key), key)
		}
		said := lastOf(t, gh.BotComments(12))
		assertIn(t, "This failed 3 times: failure 1; failure 2; failure 3. Its difficulty stays.", said)
		assertIn(t, "looks into why at `xhigh` effort and plans it anew, and a strong model builds that plan at `high`",
			said)
		candidate := queue.Candidates(ctx, ctx.Store.Load(), nil, nil)[0]
		assertEqual(t, []any{candidate.Escalated, queue.NeedsPlan(candidate), queue.PlanFloor(candidate),
			queue.BuildFloor(candidate)}, []any{true, true, "strong", "strong"})
	}
}

// A consult that ended with no plan is no strike, since nothing was built from it; once its plan is written, the
// next failure blocks the item, and a person's requeue starts the ladder over.
func TestEscalation_TheNextFailureAfterTheConsultsPlanBlocks(t *testing.T) {
	gh, ctx := ratingCtx()
	gh.AddIssue(12, fakes.Issue{Labels: []string{config.LabelBuild, ratingMedium}})
	escalationStrikes(ctx, 12, config.StepUpAfter)
	assertFalse(t, stepup.Strike(ctx, 12, "the consult was cut short", ""))
	assertEqual(t, escalationRecord(ctx, 12).Get("strikes"), 0)
	assertNotIn(t, config.LabelBlocked, gh.LabelNames(12))
	flowUpdateItem(ctx, 12, pyjson.New("planned_at", clock.ISO(testsupport.Day), "planned_tier", "strong"))
	assertTrue(t, stepup.Strike(ctx, 12, "its reviewer did not approve it", ""))
	assertEqual(t, gh.LabelNames(12), setOf(config.LabelBlocked, ratingMedium))
	said := lastOf(t, gh.BotComments(12))
	assertIn(t, "This failed again: its reviewer did not approve it.", said)
	assertIn(t, "a consult at `xhigh` effort and a build of its plan at `high`, so it needs a person", said)
	record := escalationRecord(ctx, 12)
	assertEqual(t, []any{record.Get("strikes"), record.Has("escalated")}, []any{0, false})
	assertFalse(t, escalationStrikes(ctx, 12, config.StepUpAfter-1))
}

// The escalated build's own pull request is blocked with its issue, and does not merge.
func TestEscalation_ABlockTakesTheOpenPullRequestToo(t *testing.T) {
	gh, ctx := ratingCtx()
	gh.AddIssue(12, fakes.Issue{Labels: []string{config.LabelPROpen}})
	gh.AddPull(40, "bot/issue-12", fakes.Pull{Body: "Closes #12", Labels: []string{config.LabelPR}, SHA: "h1"})
	flowUpdateItem(ctx, 40, pyjson.New("issue", 12))
	flowUpdateItem(ctx, 12, pyjson.New("planned_at", clock.ISO(testsupport.Day), "escalated",
		pyjson.New("at", clock.ISO(testsupport.Day), "why", "x", "consult", true)))
	assertTrue(t, stepup.Strike(ctx, 40, "CI still failed after 1 fix(es)", ""))
	assertIn(t, config.LabelBlocked, gh.LabelNames(12))
	assertIn(t, config.LabelBlocked, gh.LabelNames(40))
	assertEqual(t, dig(t, gh.Threads.Item(40), "state"), "open") // kept for the person who takes it
}

// A pull request that closes no issue has no plan to write anew: it is revised once more, by a strong model at
// the higher effort, and then blocked.
func TestEscalation_APullRequestThatClosesNoIssueIsRevisedOnceMore(t *testing.T) {
	gh, ctx := ratingCtx()
	gh.AddPull(40, "bot/tidy", fakes.Pull{Body: "Tidies up.", Labels: []string{config.LabelPR, ratingMedium}, SHA: "h1"})
	assertTrue(t, escalationStrikes(ctx, 40, config.StepUpAfter))
	assertIn(t, config.LabelRevise, gh.LabelNames(40))
	assertEqual(t, dig(t, escalationRecord(ctx, 40), "escalated", "consult"), false)
	assertIn(t, "A strong model now tries it at `high` effort", lastOf(t, gh.BotComments(40)))
	assertTrue(t, stepup.Strike(ctx, 40, "again", ""))
	assertIn(t, config.LabelBlocked, gh.LabelNames(40))
}

// An approved, green head ends the escalation even when no strike followed it.
func TestEscalation_AGreenApprovedHeadEndsIt(t *testing.T) {
	w := newRebuildStrikes(t)
	issue, _ := stepup.Pair(w.ctx, 9)
	flowUpdateItem(w.ctx, issue, pyjson.New("escalated", pyjson.New("at", clock.ISO(testsupport.Day), "consult", true)))
	flowUpdateItem(w.ctx, 9, pyjson.New("cleared", pyjson.New("sha", "s1")))
	w.gh.Patch.CheckRuns = rebuildPassing(w.ctx.Cfg.RequiredChecks)
	assertTrue(t, stepup.ClearIfGreen(w.ctx, 9, "s1"))
	assertFalse(t, escalationRecord(w.ctx, issue).Has("escalated"))
}

// The efforts are floors: a subscription that runs a role harder keeps its own, and a review is untouched.
func TestEscalation_ItsEffortsAreFloors(t *testing.T) {
	pool := config.Load("", map[string]string{}).Pool
	claude := pool.Get("claude-3")
	opus := pool.Seats(claude)[0]
	for role, effort := range map[string]string{"plan": "xhigh", "build": "high", "revise": "high", "fix": "high",
		"review": "medium"} {
		assertEqual(t, work.EscalatedRoleEffort(claude, opus, role), effort, role)
	}
	hard := &providers.Provider{ID: "x"}
	assertEqual(t, work.EscalatedRoleEffort(hard, &providers.Seat{Effort: "max"}, "plan"), "max")
	assertEqual(t, work.EscalatedRoleEffort(hard, &providers.Seat{Effort: "xhigh"}, "build"), "xhigh")
}

// Whole, on the committed Claude account: a medium item Sonnet failed three times is planned by Opus at `xhigh`,
// told how it failed, and built by Opus at `high`; its own review run reviews at the committed `medium` and fixes
// at `high`. When that build fails instead, the item is blocked.
func TestEscalation_OpusConsultsAtXhighThenBuildsAtHigh(t *testing.T) {
	for _, chained := range []bool{true, false} {
		for _, fails := range []bool{false, true} {
			w := planCardWorld(t, chained)
			w.issue("difficulty:medium")
			// The plan that failed is still in the description, where a plan counts as a strong one.
			body := w.description()
			flowUpdateItem(w.h.ctx, 12, pyjson.New("planned_at", clock.ISO(testsupport.Day), "planned_tier", "strong",
				"difficulty_by", pyjson.New("difficulty", "medium")))
			escalationStrikes(w.h.ctx, 12, config.StepUpAfter)
			assertEqual(t, w.description(), body)
			build := workBuilder(map[string]string{"src/game.txt": "rules v2\n"})
			if fails {
				build = escalationBroken
			}
			calls := []*runner.RunRequest{}
			var result *pyjson.Object
			nights := 1
			if !chained {
				nights = 2 // the plan is a run of its own
			}
			for range nights {
				r := workFake(map[string]runner.Handler{"plan": planCardPlanner(planCard, "Planned.", planCardSession),
					"build": build})
				_, result = w.night(r, nil)
				calls = append(calls, r.Calls...)
			}
			assertEqual(t, []string{calls[0].Role, calls[0].Model, calls[0].Effort}, []string{"plan", "opus", "xhigh"})
			assertEqual(t, []string{calls[1].Role, calls[1].Model, calls[1].Effort}, []string{"build", "opus", "high"})
			asked := calls[0].Prompt
			assertIn(t, "## This is a consult", asked)
			assertIn(t, "failure 1; failure 2; failure 3", asked)
			assertIn(t, "Give no rating line.", asked)
			labels := w.h.gh.LabelNames(12)
			assertIn(t, "difficulty:medium", labels)
			if fails {
				assertEqual(t, result.Get("status"), "failed")
				assertIn(t, config.LabelBlocked, labels)
				assertFalse(t, w.record(12).Has("escalated"))
				continue
			}
			assertEqual(t, result.Get("status"), "built", result.Get("reason"))
			assertNotIn(t, config.LabelBlocked, labels)
			r := runner.NewFakeRunner(map[string][]runner.Handler{
				"review": {workReviewer(workChanges("No replay check.")), workReviewer(workApprove)},
				"fix":    {workBuilder(map[string]string{"src/game.txt": "rules v2, checked\n"})}})
			_, result = w.night(r, nil)
			assertEqual(t, result.Get("status"), "approved", result.Get("reason"))
			for _, c := range r.Calls {
				want := map[string]string{"review": "medium", "fix": "high"}[c.Role]
				assertEqual(t, []string{c.Model, c.Effort}, []string{"opus", want}, c.Role)
			}
		}
	}
}
