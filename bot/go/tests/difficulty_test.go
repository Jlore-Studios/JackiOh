// The difficulty system: every model a tier, every item a difficulty, and the difficulty deciding
// who may plan, build and review it, in the owner's usage order; and a self-checking builder's
// loop (bot/tests/test_difficulty.py). Its EASY, MEDIUM, HARD, queue, busy and seats are
// difficultyEasy, difficultyMedium, difficultyHard, difficultyQueue, difficultyBusy and
// difficultySeats, which other files import.
package tests

import (
	"fmt"
	"os"
	"path/filepath"
	"slices"
	"strconv"
	"strings"
	"testing"
	"time"

	"github.com/Jlore-Studios/JackiOh/bot/go/internal/cli"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/clock"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/config"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/deliver"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/fakes"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/hctx"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/herr"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/plan"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/providers"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/pyjson"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/queue"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/reviewrule"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/runner"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/state"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/status"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/testsupport"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/work"
)

func difficultyOne(h runner.Handler) []runner.Handler { return []runner.Handler{h} }

var (
	difficultyEasy   = "difficulty:easy"
	difficultyMedium = "difficulty:medium"
	difficultyHard   = "difficulty:hard"
)

var difficultyClaudeSecrets = map[string]string{"claude-1": "CLAUDE_CODE_OAUTH_TOKEN",
	"claude-2": "CLAUDE_CODE_OAUTH_TOKEN_2", "claude-3": "CLAUDE_CODE_OAUTH_TOKEN_3",
	"claude-4": "CLAUDE_CODE_OAUTH_TOKEN_4", "claude-5": "CLAUDE_CODE_OAUTH_TOKEN_5",
	"claude-6": "CLAUDE_CODE_OAUTH_TOKEN_6", "claude-7": "CLAUDE_CODE_OAUTH_TOKEN_7",
	"claude-8": "CLAUDE_CODE_OAUTH_TOKEN_8"}

type difficultyCtxOpts struct {
	At             time.Time         // at = NIGHT
	Env            map[string]string // env = None: every secret
	Machine        []string
	CommittedHours bool
}

func difficultyCtxFor(gh *fakes.FakeGitHub, opts ...difficultyCtxOpts) *hctx.Context {
	var o difficultyCtxOpts
	if len(opts) > 0 {
		o = opts[0]
	}
	env := o.Env
	if env == nil {
		env = providersSecrets(providers.SecretNames...)
	}
	machine := o.Machine
	if machine == nil {
		machine = testsupport.Machine
	}
	return testsupport.MakeCtx(gh, testsupport.Ctx{At: o.At, Cfg: testsupport.MakeConfig(
		testsupport.Config{Env: env, Machine: machine, CommittedHours: o.CommittedHours})})
}

func difficultyQueue(gh *fakes.FakeGitHub, ctx *hctx.Context, number int, planned bool, labels ...string) {
	gh.AddIssue(number, fakes.Issue{Labels: append([]string{config.LabelBuild}, labels...)})
	if planned {
		ctx.Store.Update(func(s *pyjson.Object) any {
			state.Item(s, number).Update(pyjson.New("planned_at", clock.ISO(testsupport.Day)))
			return nil
		}, "state")
	}
}

// difficultyBusy gives each provider a run in progress on a working item, so it holds a lane:
// `pairs` alternate provider and item number.
func difficultyBusy(gh *fakes.FakeGitHub, ctx *hctx.Context, pairs ...any) {
	for i := 0; i+1 < len(pairs); i += 2 {
		provider, number := pairs[i].(string), pairs[i+1].(int)
		gh.AddIssue(number, fakes.Issue{Labels: []string{"bot:working"}})
		gh.Runs.Set(strconv.Itoa(number), pyjson.New("status", "in_progress"))
		ctx.Store.Update(func(s *pyjson.Object) any {
			state.Item(s, number).Update(pyjson.New("run_id", strconv.Itoa(number), "provider", provider))
			return nil
		}, "state")
	}
}

func difficultyEach(provider string, from, to int) []any {
	out := []any{}
	for n := from; n < to; n++ {
		out = append(out, provider, n)
	}
	return out
}

type difficultySeat [3]string

// difficultySeats is seats(planned): each role's (provider, model, tier), or nil.
func difficultySeats(planned *pyjson.Object) map[string]any {
	out := map[string]any{}
	planned.Obj("seats").Items(func(role string, v any) bool {
		if seat := pyjson.Obj(v); pyjson.Truthy(v) && seat != nil {
			out[role] = difficultySeat{pyjson.Str(seat.Get("provider")), pyjson.Str(seat.Get("model")),
				pyjson.Str(seat.Get("tier"))}
		} else {
			out[role] = nil
		}
		return true
	})
	return out
}

// difficultySeatAt is seats(planned)[role]: the role's seat, or nil for None.
func difficultySeatAt(t *testing.T, planned *pyjson.Object, role string) any {
	t.Helper()
	seat, ok := difficultySeats(planned)[role]
	if !ok {
		t.Fatalf("KeyError: %q in %s", role, pyjson.Dumps(planned.Get("seats")))
	}
	return seat
}

func difficultySeatOf(t *testing.T, planned *pyjson.Object, role string) difficultySeat {
	t.Helper()
	seat, ok := difficultySeatAt(t, planned, role).(difficultySeat)
	if !ok {
		t.Fatalf("no %s seat in %s", role, pyjson.Dumps(planned.Get("seats")))
	}
	return seat
}

// difficultyWithPool is make_ctx with `change` applied to a copy of the pool.
func difficultyWithPool(gh *fakes.FakeGitHub, at time.Time, cfg *config.Config, change func(*providers.Pool)) *hctx.Context {
	pool := *cfg.Pool
	change(&pool)
	replaced := *cfg
	replaced.Pool = &pool
	return testsupport.MakeCtx(gh, testsupport.Ctx{At: at, Cfg: &replaced})
}

func difficultyReplaceProvider(pool *providers.Pool, id string, change func(*providers.Provider)) {
	provider := *pool.Get(id)
	change(&provider)
	providersCopy := pool.Providers.Copy()
	providersCopy.Set(id, &provider)
	pool.Providers = providersCopy
}

func difficultyStr(planned *pyjson.Object, key string) string { return pyjson.Str(planned.Get(key)) }

func TestDifficulty_NoLabelIsMediumAndTheHardestCounts(t *testing.T) {
	of := func(names ...string) map[string]bool {
		out := map[string]bool{}
		for _, n := range names {
			out[n] = true
		}
		return out
	}
	assertEqual(t, queue.DifficultyOf(of(), ""), "medium")
	// `difficulty:easy` is retired (#2748): a thread that still carries it is medium.
	assertEqual(t, queue.DifficultyOf(of(difficultyEasy), ""), "medium")
	assertEqual(t, queue.DifficultyOf(of("Difficulty:HARD"), ""), "hard")
	assertEqual(t, queue.DifficultyOf(of(difficultyEasy, difficultyHard), ""), "hard")
	assertEqual(t, queue.DifficultyOf(of(difficultyEasy, difficultyMedium), ""), "medium")
	assertEqual(t, queue.DifficultyOf(of("difficulty:trivial", "bot:build"), ""), "medium")
	assertEqual(t, queue.DifficultyOf(of(config.LabelPR), "hard"), "hard")
	assertEqual(t, queue.DifficultyOf(of(difficultyEasy), "medium"), "medium")
	assertEqual(t, queue.DifficultyOf(of(config.LabelPR), "easy"), "medium") // an old record's
	assertEqual(t, config.Difficulties, []string{"medium", "hard"})
	assertEqual(t, config.MinTier, map[string]string{"medium": "medium", "hard": "strong"})
}

func TestDifficulty_PriorityNeverDecidesWhoMayTakeIt(t *testing.T) {
	gh := fakes.NewFakeGitHub()
	ctx := difficultyCtxFor(gh, difficultyCtxOpts{At: testsupport.Day})
	difficultyQueue(gh, ctx, 3, true, difficultyHard, "priority:high")
	planned := flowMake(ctx)
	assertEqual(t, planned.Get("action"), "none") // no strong model is open by day
}

// The builder: the first free subscription in the usage order with a seat that meets the item's
// tier, on its weakest such seat.

// With the medium models off, an item still labelled `difficulty:easy` (retired in #2748) is
// built as a medium one, on claude-3's Sonnet (medium since #317 part 5).
func TestDifficulty_AnItemStillLabelledEasyIsBuiltAsMediumWithSonnet(t *testing.T) {
	gh := fakes.NewFakeGitHub()
	ctx := difficultyCtxFor(gh, difficultyCtxOpts{Env: providersSecrets("CLAUDE_CODE_OAUTH_TOKEN_3"),
		Machine: []string{}})
	difficultyQueue(gh, ctx, 3, false, difficultyEasy)
	planned := flowMake(ctx)
	assertEqual(t, []any{planned.Get("action"), planned.Get("provider"), planned.Get("difficulty")},
		[]any{"build", "claude-3", "medium"})
	assertEqual(t, difficultySeats(planned), map[string]any{
		"plan":   difficultySeat{"claude-3", "opus", "strong"},
		"build":  difficultySeat{"claude-3", "sonnet", "medium"},
		"review": difficultySeat{"claude-3", "opus", "strong"}})
	assertEqual(t, planned.Get("routing"), []any{})
}

// Sonnet at xhigh is medium (#317 part 5): claude-3 builds a medium item with it and keeps Opus
// for planning, reviews and hard items.
func TestDifficulty_AMediumItemOnAClaudeAccountIsBuiltWithSonnet(t *testing.T) {
	gh := fakes.NewFakeGitHub()
	ctx := difficultyCtxFor(gh, difficultyCtxOpts{Env: providersSecrets("CLAUDE_CODE_OAUTH_TOKEN_3"),
		Machine: []string{}})
	difficultyQueue(gh, ctx, 3, true)
	planned := flowMake(ctx)
	assertEqual(t, difficultySeats(planned)["build"], difficultySeat{"claude-3", "sonnet", "medium"})
	assertEqual(t, planned.Get("routing"), []any{})
}

func TestDifficulty_AHardItemTakesAStrongModelOnly(t *testing.T) {
	gh := fakes.NewFakeGitHub()
	ctx := difficultyCtxFor(gh)
	// Room past the Claude accounts' nineteen runs (at night three lanes each on claude-4, claude-6,
	// claude-7 and claude-8, claude-5's one, and two on the rest, `lanes_by_cap`), so the medium models are free to refuse it.
	ctx = difficultyWithPool(gh, testsupport.Night, ctx.Cfg, func(p *providers.Pool) { p.MaxParallel = 20 })
	difficultyBusy(gh, ctx, "claude-3", 50, "claude-3", 54, "claude-7", 72, "claude-7", 73,
		"claude-7", 77, "claude-8", 74, "claude-8", 75, "claude-8", 78, "claude-4", 79, "claude-6", 80, "claude-1", 51,
		"claude-1", 55, "claude-4", 52, "claude-4", 57, "claude-6", 71, "claude-6", 76, "claude-5", 70,
		"claude-2", 53, "claude-2", 56)
	difficultyQueue(gh, ctx, 3, true, difficultyHard)
	planned := flowMake(ctx)
	assertEqual(t, planned.Get("action"), "none") // agy and muse are free and medium
	assertIn(t, "no subscription can take the queue now", difficultyStr(planned, "reason"))
}

// For medium items the lanes fill in tier order (#695): the medium models first (Muse on its four
// lanes, #1273, agy and Codex on one each); then the Sonnet seats in usage order, once each, and
// only then their second and third lanes: at night each account has two in force by its 5-hour cap
// (`lanes_by_cap`, #2748), claude-4, claude-6, claude-7 and claude-8 three (#9822), and claude-5, whose 40%
// gives it one, one; with every account's room level,
// the load balancer gives the next run to one holding the fewest (`plan.balance`); claude-2
// builds only after all of them (`build_last`), and the tests' own subscription (`Lite`) last, on its
// one lane. Past that every lane is held, and the rest wait.
func TestDifficulty_TheUsageOrder(t *testing.T) {
	gh := fakes.NewFakeGitHub()
	ctx := difficultyCtxFor(gh, difficultyCtxOpts{Machine: testsupport.AllMachine})
	for number := 3; number < 30; number++ {
		difficultyQueue(gh, ctx, number, true)
		ctx.Store.Update(func(s *pyjson.Object) any {
			state.Item(s, number).Update(pyjson.New("queued_at", fmt.Sprintf("2026-09-08T00:%02d:00Z", number)))
			return nil
		}, "state")
	}
	ctx = difficultyWithPool(gh, testsupport.Night, ctx.Cfg, func(p *providers.Pool) {
		p.MaxParallel, p.MachineParallel = 20, 20
		difficultyReplaceProvider(p, "lite", func(lite *providers.Provider) { lite.Lanes = 1 })
	})
	order := []any{}
	for range 27 {
		planned := flowMake(ctx)
		if planned.Get("action") == "none" {
			break
		}
		number, _ := pyjson.AsInt(planned.Get("number"))
		gh.Runs.Set(strconv.Itoa(number), pyjson.New("status", "in_progress"))
		ctx.Store.Update(func(s *pyjson.Object) any {
			state.Item(s, number).Update(pyjson.New("run_id", strconv.Itoa(number)))
			return nil
		}, "state")
		order = append(order, []any{planned.Get("provider"), difficultySeatOf(t, planned, "build")[1]})
	}
	want := []any{}
	for range 4 {
		want = append(want, []any{"muse", "muse-spark-1.3-contributor"})
	}
	for _, p := range [][2]string{{"agy", "gemini-3.8-flash-high"}, {"gpt", "gpt-5.6-sol"},
		{"claude-3", "sonnet"}, {"claude-7", "sonnet"}, {"claude-8", "sonnet"}, {"claude-1", "sonnet"},
		{"claude-4", "sonnet"}, {"claude-6", "sonnet"}, {"claude-5", "sonnet"}, {"claude-3", "sonnet"},
		{"claude-7", "sonnet"}, {"claude-8", "sonnet"}, {"claude-1", "sonnet"}, {"claude-4", "sonnet"},
		{"claude-6", "sonnet"}, {"claude-7", "sonnet"}, {"claude-8", "sonnet"}, {"claude-4", "sonnet"},
		{"claude-6", "sonnet"}, {"claude-2", "sonnet"}, {"claude-2", "sonnet"}, {"lite", "lite-1"}} {
		want = append(want, []any{p[0], p[1]})
	}
	assertEqual(t, order, want)
}

// Each Claude account runs Opus and Sonnet both: a medium item goes to its weakest seat that
// meets the tier, Sonnet, and Opus stays for the strong roles.
func TestDifficulty_EveryClaudeAccountBuildsAMediumItemOnSonnet(t *testing.T) {
	for _, account := range []string{"claude-1", "claude-2", "claude-3", "claude-4", "claude-5",
		"claude-6", "claude-7", "claude-8"} {
		t.Run("account="+account, func(t *testing.T) {
			gh := fakes.NewFakeGitHub()
			ctx := difficultyCtxFor(gh, difficultyCtxOpts{
				Env: providersSecrets(difficultyClaudeSecrets[account]), Machine: []string{}})
			difficultyQueue(gh, ctx, 3, true, difficultyMedium)
			assertEqual(t, difficultySeats(flowMake(ctx))["build"], difficultySeat{account, "sonnet", "medium"})
			gh = fakes.NewFakeGitHub()
			ctx = difficultyCtxFor(gh, difficultyCtxOpts{
				Env: providersSecrets(difficultyClaudeSecrets[account]), Machine: []string{}})
			difficultyQueue(gh, ctx, 3, true, difficultyHard)
			assertEqual(t, difficultySeats(flowMake(ctx))["build"], difficultySeat{account, "opus", "strong"})
		})
	}
}

func TestDifficulty_SonnetOnlyWhileClaude1OrClaude3IsOpen(t *testing.T) {
	// claude-3 (two lanes at night), claude-7 and claude-8 (three) full, claude-1 open and the medium
	// models off: claude-1 builds the medium item with Sonnet.
	gh := fakes.NewFakeGitHub()
	ctx := difficultyCtxFor(gh, difficultyCtxOpts{Machine: []string{"lite"}})
	difficultyBusy(gh, ctx, "claude-3", 50, "claude-3", 59, "claude-7", 72, "claude-7", 73,
		"claude-7", 77, "claude-8", 74, "claude-8", 75, "claude-8", 78)
	difficultyQueue(gh, ctx, 3, true)
	assertEqual(t, difficultySeats(flowMake(ctx))["build"], difficultySeat{"claude-1", "sonnet", "medium"})
	// Neither open and the medium models busy: claude-2 (build_last) builds it on its Sonnet seat,
	// ahead of the tests' own subscription, last in the usage order.
	gh = fakes.NewFakeGitHub()
	ctx = difficultyCtxFor(gh, difficultyCtxOpts{Machine: testsupport.AllMachine})
	difficultyBusy(gh, ctx, "claude-3", 50, "claude-3", 63, "claude-7", 72, "claude-7", 73,
		"claude-7", 77, "claude-8", 74, "claude-8", 75, "claude-8", 78, "claude-4", 79, "claude-6", 80, "claude-1", 51,
		"claude-1", 64, "claude-4", 52, "claude-4", 65, "claude-6", 71, "claude-6", 76, "claude-5", 70,
		"agy", 53)
	ctx = difficultyWithPool(gh, testsupport.Night, ctx.Cfg, func(p *providers.Pool) {
		p.MaxParallel, p.MachineParallel = 20, 20
	})
	difficultyBusy(gh, ctx, "muse", 54, "muse", 62, "muse", 66, "muse", 67, // Muse has four lanes
		"gpt", 55)
	difficultyQueue(gh, ctx, 3, true, difficultyEasy)
	assertEqual(t, difficultySeats(flowMake(ctx))["build"], difficultySeat{"claude-2", "sonnet", "medium"})
}

// claude-2 builds a medium item on Sonnet ahead of the tests' own subscription, last in the usage order.
func TestDifficulty_Claude2BuildsAMediumItemBeforeTheLastSubscription(t *testing.T) {
	gh := fakes.NewFakeGitHub()
	ctx := difficultyCtxFor(gh, difficultyCtxOpts{Machine: testsupport.AllMachine})
	ctx = difficultyWithPool(gh, testsupport.Night, ctx.Cfg, func(p *providers.Pool) {
		p.MaxParallel, p.MachineParallel = 20, 20
	})
	difficultyBusy(gh, ctx, "claude-3", 50, "claude-3", 57, "claude-7", 72, "claude-7", 73,
		"claude-7", 77, "claude-8", 74, "claude-8", 75, "claude-8", 78, "claude-4", 79, "claude-6", 80, "claude-1", 51,
		"claude-1", 58, "claude-4", 52, "claude-4", 59, "claude-6", 71, "claude-6", 76, "claude-5", 70,
		"agy", 53, "muse", 54, "muse", 56, "muse", 60, "muse", 61, "gpt", 55)
	difficultyQueue(gh, ctx, 3, true, difficultyMedium)
	assertEqual(t, difficultySeats(flowMake(ctx))["build"], difficultySeat{"claude-2", "sonnet", "medium"})
}

func TestDifficulty_WithNoModelOfItsTierFreeItStepsUpAndSaysWhy(t *testing.T) {
	gh := fakes.NewFakeGitHub()
	ctx := difficultyCtxFor(gh, difficultyCtxOpts{At: testsupport.Day, Machine: []string{"agy"}}) // by day: no Claude
	difficultyQueue(gh, ctx, 3, true, difficultyEasy)
	planned := flowMake(ctx)
	assertEqual(t, difficultySeats(planned)["build"], difficultySeat{"agy", "gemini-3.8-flash-high", "medium"})
	assertEqual(t, planned.Get("routing"), []any{})
	// Medium with only a strong model free steps up to strong: claude-2 by day, whose Sonnet is
	// switched off for the test.
	gh = fakes.NewFakeGitHub()
	ctx = difficultyCtxFor(gh, difficultyCtxOpts{At: testsupport.Day,
		Env: providersSecrets("CLAUDE_CODE_OAUTH_TOKEN_2"), Machine: []string{}, CommittedHours: true})
	ctx = difficultyWithPool(gh, testsupport.Day, ctx.Cfg, func(p *providers.Pool) {
		difficultyReplaceProvider(p, "claude-2", func(c *providers.Provider) { c.ExtraModels = []*providers.ExtraModel{} })
	})
	difficultyQueue(gh, ctx, 3, true)
	planned = flowMake(ctx)
	assertEqual(t, difficultySeats(planned)["build"], difficultySeat{"claude-2", "opus", "strong"})
	assertIn(t, "stepped up from medium to strong", pyjson.Str(planned.List("routing")[0]))
}

func TestDifficulty_APersonsPullRequestIsRevisedOnlyWithAReviewerInTheRun(t *testing.T) {
	gh := fakes.NewFakeGitHub()
	ctx := difficultyCtxFor(gh, difficultyCtxOpts{At: testsupport.Day, Env: providersSecrets(),
		Machine: []string{"agy"}})
	ctx = difficultyWithPool(gh, testsupport.Day, ctx.Cfg, func(p *providers.Pool) {
		difficultyReplaceProvider(p, "agy", func(a *providers.Provider) {
			a.Roles = []string{"plan", "build", "fix", "revise"}
		})
	})
	gh.AddPull(9, "feature/someone", fakes.Pull{Labels: []string{"bot:revise"}})
	assertEqual(t, flowMake(ctx).Get("action"), "none")
	gh.AddPull(10, "bot/issue-1", fakes.Pull{Labels: []string{config.LabelPR, "bot:revise"}})
	planned := flowMake(ctx)
	assertEqual(t, []any{planned.Get("number"), planned.Get("provider")}, []any{10, "agy"})
}

func TestDifficulty_RevisionsFollowTheBuildingRule(t *testing.T) {
	// The lane's weakest medium seat revises a pull request, Muse (#695), also one still labelled
	// `difficulty:easy`, ahead of the tests' own subscription, last in the usage order.
	for _, machine := range [][]string{{"lite", "muse"}, testsupport.Machine} {
		gh := fakes.NewFakeGitHub()
		ctx := difficultyCtxFor(gh, difficultyCtxOpts{Machine: machine})
		gh.AddPull(9, "bot/issue-1", fakes.Pull{Labels: []string{config.LabelPR, "bot:revise", difficultyEasy}})
		planned := flowMake(ctx)
		assertEqual(t, []any{planned.Get("action"), difficultySeats(planned)["build"]},
			[]any{"revise", difficultySeat{"muse", "muse-spark-1.3-contributor", "medium"}})
		assertEqual(t, difficultySeats(planned)["plan"], nil) // a revision is not planned again
	}
}

// The lane's weakest planner meeting the floor plans it (#695): Muse plans an unrated item; a
// hard one still takes a strong planner (claude-2).
// `plan_and_build` off: the plan is a run of its own (#6046).
func TestDifficulty_AStrongPlannerPlansOnThePlanningLane(t *testing.T) {
	gh := fakes.NewFakeGitHub()
	ctx := testsupport.MakeCtx(gh, testsupport.Ctx{At: testsupport.Day, Cfg: testsupport.MakeConfig(
		testsupport.Config{Env: providersSecrets("CLAUDE_CODE_OAUTH_TOKEN_2"), Machine: testsupport.Machine,
			CommittedHours: true, CommittedPlanLanes: true, Overrides: pyjson.New("plan_and_build", false)})})
	difficultyQueue(gh, ctx, 3, false)
	planned := flowMake(ctx)
	assertEqual(t, []any{planned.Get("action"), planned.Get("provider")}, []any{"plan", "muse"})
	assertEqual(t, difficultySeats(planned), map[string]any{
		"plan":  difficultySeat{"muse", "muse-spark-1.3-contributor", "medium"},
		"build": nil, "review": nil})
	assertIn(t, "needs a plan; `muse`", pyjson.Str(planned.List("routing")[0]))
	difficultyQueue(gh, ctx, 4, false, difficultyHard)
	planned = flowMake(ctx)
	assertEqual(t, []any{planned.Get("action"), planned.Get("provider")}, []any{"plan", "claude-2"})
	assertEqual(t, difficultySeats(planned)["plan"], difficultySeat{"claude-2", "opus", "strong"})
	said := gh.BotComments(3)
	assertIn(t, "goes into this issue's description", said[len(said)-1])
}

// An item nobody has rated or planned may be rated and planned by a medium model (#317 part 8):
// Muse plans it in its own run.
func TestDifficulty_WithNoStrongModelFreeAMediumOnePlansInTheSameRun(t *testing.T) {
	gh := fakes.NewFakeGitHub()
	ctx := difficultyCtxFor(gh, difficultyCtxOpts{At: testsupport.Day})
	difficultyQueue(gh, ctx, 3, false)
	planned := flowMake(ctx)
	assertEqual(t, []any{planned.Get("action"), difficultySeats(planned)["plan"]},
		[]any{"build", difficultySeat{"muse", "muse-spark-1.3-contributor", "medium"}})
}

// A rated medium item is planned by a medium model (#695); with none free on the lane, a medium
// builder plans it in its own run.
func TestDifficulty_AMediumModelPlansARatedMediumItemInItsRun(t *testing.T) {
	gh := fakes.NewFakeGitHub()
	ctx := difficultyCtxFor(gh, difficultyCtxOpts{At: testsupport.Day})
	difficultyQueue(gh, ctx, 3, false, difficultyMedium)
	planned := flowMake(ctx)
	assertEqual(t, []any{planned.Get("action"), difficultySeatOf(t, planned, "plan")[2]}, []any{"build", "medium"})
	difficultyQueue(gh, ctx, 4, false, difficultyEasy)
	planned = flowMake(ctx)
	assertEqual(t, []any{planned.Get("number"), difficultySeatOf(t, planned, "plan")[2]}, []any{4, "medium"})
}

func TestDifficulty_APlanningRunHandsItsPlanToTheBuilder(t *testing.T) {
	h := newFlowHarness(t, flowHarnessOpts{Env: providersSecrets("CLAUDE_CODE_OAUTH_TOKEN_2"),
		Machine: testsupport.Machine, At: testsupport.Day, CommittedPlanLanes: true})
	h.committedHours()
	h.gh.AddIssue(12, fakes.Issue{Labels: []string{config.LabelBuild}, Body: "Make the rules v2."})
	planText := "1. **Goal.** Rules v2.\n2. **Steps.** Edit src/game.txt; run the checks."
	planner := workFake(map[string][]runner.Handler{"plan": difficultyOne(func(request *runner.RunRequest) *runner.RunResult {
		return runner.NewRunResult(true, planText)
	})})
	planned, result := h.night(planner)
	assertEqual(t, []any{planned.Get("action"), planned.Get("provider"), result.Get("status")},
		[]any{"plan", "muse", "planned"})
	calls := []any{}
	for _, c := range planner.Calls {
		calls = append(calls, []any{c.Role, c.Model})
	}
	assertEqual(t, calls, []any{[]any{"plan", "muse-spark-1.3-contributor"}})
	record := h.ctx.Store.Load().Obj("items").Obj("12")
	assertEqual(t, record.Obj("handoff").Get("kind"), "plan")
	assertIn(t, "Rules v2", pyjson.Str(record.Obj("handoff").Get("notes")))
	assertTrue(t, record.Truthy("planned_at"))
	assertEqual(t, record.Get("planned_tier"), "medium")
	assertEqual(t, record.Get("planned_by_id"), "muse")
	assertEqual(t, h.gh.LabelNames(12), map[string]bool{config.LabelBuild: true, "bot:planned": true,
		"difficulty:medium": true})
	said := h.gh.BotComments(12)
	assertIn(t, "Planned on `muse` (muse, `muse-spark-1.3-contributor`, medium)", said[len(said)-1])
	assertIn(t, "in this issue's description", said[len(said)-1])
	body := pyjson.Str(h.gh.Threads.Item(12).Get("body"))
	assertTrue(t, strings.HasPrefix(body, "Make the rules v2.\n\n<!-- jackioh-bot:plan -->"), body)
	assertIn(t, "## Plan", body)
	assertIn(t, "Edit src/game.txt", body)
	assertEqual(t, h.originSHA("bot/issue-12"), "") // nothing built yet
	h.gh.Threads.Item(12).Set("body", strings.ReplaceAll(body, "Edit src/game.txt", "Edit src/game.txt only"))
	seen := map[string]string{}
	building := func(request *runner.RunRequest) *runner.RunResult {
		notes, err := os.ReadFile(filepath.Join(request.Cwd, work.NotesFile))
		if err != nil {
			panic(err)
		}
		seen["notes"] = string(notes)
		return workBuilder(map[string]string{"src/game.txt": "rules v2\n"})(request)
	}
	r := workFake(map[string][]runner.Handler{"build": difficultyOne(building),
		"review": difficultyOne(workReviewer(workApprove))})
	planned, result = h.night(r)
	// One lane, one owner (#725): Muse keeps the medium item it planned. Its own review approves and
	// its own lane's approval ships it (#2748): auto-merge turns on, with no review run
	// (`bot:merging`, not `bot:cross-review`).
	assertEqual(t, []any{planned.Get("action"), planned.Get("provider"), result.Get("status")},
		[]any{"build", "muse", "approved"})
	roles := []string{}
	for _, c := range r.Calls {
		roles = append(roles, c.Role)
	}
	assertEqual(t, roles, []string{"build", "review"})
	pulls := h.gh.ListPulls("open", "bot/issue-12", 200)
	assertEqual(t, len(pulls), 1)
	number, _ := pyjson.AsInt(pulls[0].Get("number"))
	assertEqual(t, h.gh.LabelNames(number), setOf(config.LabelPR, config.LabelMerging, "difficulty:medium"))
	assertIn(t, "## The plan", r.Calls[0].Prompt)
	assertIn(t, "**Plan** section of the issue's description", r.Calls[0].Prompt)
	assertIn(t, "Edit src/game.txt only", r.Calls[0].Prompt)
	assertIn(t, "Edit src/game.txt only", seen["notes"])
}

// difficultyPull is a bot pull request waiting for a review run. By default gpt built its head
// and its own reviewer's approval is on record.
func difficultyPull(gh *fakes.FakeGitHub, ctx *hctx.Context, labels []string, votes *pyjson.Object) {
	gh.AddPull(9, "bot/issue-5", fakes.Pull{Labels: append([]string{config.LabelPR, config.LabelCross}, labels...),
		SHA: "h1"})
	if votes == nil {
		votes = difficultyVotes("gpt", "gpt", "medium")
	}
	ctx.Store.Update(func(s *pyjson.Object) any {
		state.Item(s, 9).Update(pyjson.New("votes", pyjson.DeepCopy(votes)))
		return nil
	}, "state")
}

// difficultyVotes is head h1's votes: `builtBy`'s run built it (family `family`), and its own
// reviewer, on `builtBy` at `tier`, approved it.
func difficultyVotes(builtBy, family, tier string) *pyjson.Object {
	return pyjson.New("sha", "h1", "builder", family, "built_by", builtBy, "approvals", []any{family},
		"rejections", []any{}, "tiers", pyjson.New(family, tier),
		"reviews", []any{pyjson.New("family", family, "tier", tier, "provider", builtBy, "run", "1")})
}

// A medium item's review run takes a medium seat first (#2748), Muse first in the tier order, and
// the subscription that built it only after every other; a hard item's takes a strong one, in the
// usage order.
func TestDifficulty_StrongFirstInTheUsageOrder(t *testing.T) {
	gh := fakes.NewFakeGitHub()
	ctx := difficultyCtxFor(gh)
	// Room past the cap on GitHub's runners (`max_parallel`, #1455), which has its own test.
	ctx = difficultyWithPool(gh, testsupport.Night, ctx.Cfg, func(p *providers.Pool) { p.MaxParallel = 20 })
	difficultyPull(gh, ctx, nil, nil)
	planned := flowMake(ctx)
	assertEqual(t, []any{planned.Get("action"), difficultySeats(planned)["review"]},
		[]any{"review", difficultySeat{"muse", "muse-spark-1.3-contributor", "medium"}})
	gh = fakes.NewFakeGitHub()
	ctx = difficultyWithPool(gh, testsupport.Night, difficultyCtxFor(gh).Cfg, func(p *providers.Pool) { p.MaxParallel = 20 })
	difficultyPull(gh, ctx, []string{difficultyHard}, pyjson.New("sha", "h1", "builder", "claude",
		"built_by", "claude-3", "approvals", []any{}, "rejections", []any{}, "tiers", pyjson.New(), "reviews", []any{}))
	planned = flowMake(ctx)
	// claude-3 built it, so the other accounts' Opus go before its own: claude-7.
	assertEqual(t, []any{planned.Get("action"), difficultySeats(planned)["review"]},
		[]any{"review", difficultySeat{"claude-7", "opus", "strong"}})
	difficultyBusy(gh, ctx, "claude-7", 72, "claude-8", 74, "claude-8", 75, "claude-1", 51)
	gh.Threads.Item(9).Set("labels", []any{pyjson.New("name", config.LabelPR), pyjson.New("name", config.LabelCross),
		pyjson.New("name", difficultyHard)})
	assertEqual(t, difficultySeatOf(t, flowMake(ctx), "review")[0], "claude-4")
}

// A medium item's final audit is a medium seat on another subscription first (#2748): Muse built
// it and its own reviewer did not approve it, so agy audits it; with only Muse on the machine by
// day, Muse's own lane does. Votes from before #2748 name no builder subscription and keep the
// rule they were cast under: they wait for a strong seat.
func TestDifficulty_AMediumItemsFinalAuditIsAMediumSeatOnAnotherSubscriptionFirst(t *testing.T) {
	votes := pyjson.New("sha", "h1", "builder", "muse", "built_by", "muse", "approvals", []any{},
		"rejections", []any{}, "tiers", pyjson.New(), "reviews", []any{})
	gh := fakes.NewFakeGitHub()
	ctx := difficultyCtxFor(gh, difficultyCtxOpts{At: testsupport.Day}) // no Claude account by day
	difficultyPull(gh, ctx, nil, votes)
	planned := flowMake(ctx)
	assertEqual(t, []any{planned.Get("action"), difficultySeats(planned)["review"]},
		[]any{"review", difficultySeat{"agy", "gemini-3.8-flash-high", "medium"}})
	assertEqual(t, planned.Get("approved"), []any{})
	gh = fakes.NewFakeGitHub()
	ctx = difficultyCtxFor(gh, difficultyCtxOpts{At: testsupport.Day, Machine: []string{"muse"}})
	difficultyPull(gh, ctx, nil, votes)
	planned = flowMake(ctx) // no other subscription is free: the builder's own lane audits it
	assertEqual(t, []any{planned.Get("action"), difficultySeats(planned)["review"]},
		[]any{"review", difficultySeat{"muse", "muse-spark-1.3-contributor", "medium"}})
	legacy := pyjson.New("sha", "h1", "builder", "muse", "approvals", []any{"muse"},
		"tiers", pyjson.New("muse", "medium"))
	gh = fakes.NewFakeGitHub()
	ctx = difficultyCtxFor(gh, difficultyCtxOpts{At: testsupport.Day})
	difficultyPull(gh, ctx, nil, legacy)
	assertEqual(t, flowMake(ctx).Get("action"), "none")
	gh = fakes.NewFakeGitHub()
	ctx = difficultyCtxFor(gh, difficultyCtxOpts{At: testsupport.Day, CommittedHours: true}) // claude-3 all day
	difficultyPull(gh, ctx, nil, legacy)
	planned = flowMake(ctx)
	assertEqual(t, []any{planned.Get("action"), difficultySeats(planned)["review"]},
		[]any{"review", difficultySeat{"claude-3", "opus", "strong"}})
}

func TestDifficulty_AHardPullRequestWaitsForStrong(t *testing.T) {
	gh := fakes.NewFakeGitHub()
	ctx := difficultyCtxFor(gh, difficultyCtxOpts{At: testsupport.Day, CommittedHours: true}) // claude-3 all day
	difficultyPull(gh, ctx, []string{difficultyHard}, nil)
	assertEqual(t, difficultySeats(flowMake(ctx))["review"], difficultySeat{"claude-3", "opus", "strong"})
	gh = fakes.NewFakeGitHub()
	ctx = difficultyCtxFor(gh, difficultyCtxOpts{At: testsupport.Day}) // no strong seat by day: a hard item waits for Opus
	difficultyPull(gh, ctx, []string{difficultyHard}, nil)
	assertEqual(t, flowMake(ctx).Get("action"), "none")
}

func TestDifficulty_WhetherTheReviewersSetUpCouldStillShipIt(t *testing.T) {
	// A strong reviewer ships anything; a medium one a medium item (#2748). A vote with no tier never
	// ships.
	assertTrue(t, reviewrule.Reachable([]string{}, []string{"strong"}, "hard"))
	assertTrue(t, reviewrule.Reachable([]string{}, []string{"strong"}, "medium"))
	assertFalse(t, reviewrule.Reachable([]string{}, []string{"medium"}, "hard"))
	assertTrue(t, reviewrule.Reachable([]string{}, []string{"medium"}, "medium"))
	assertTrue(t, reviewrule.Reachable([]string{"medium"}, []string{""}, "medium")) // already met
	assertFalse(t, reviewrule.Reachable([]string{"medium"}, []string{""}, "hard"))
	assertFalse(t, reviewrule.Reachable([]string{}, []string{""}, "medium")) // no tier alone never ships it
	assertFalse(t, reviewrule.Reachable([]string{""}, []string{}, "medium"))
	assertEqual(t, reviewrule.Who([][2]string{{"muse", "medium"}, {"muse", "medium"}, {"claude", "strong"}}),
		"`muse` (medium) twice, `claude` (strong)")
}

func TestDifficulty_TheRule(t *testing.T) {
	h := newFlowHarness(t, flowHarnessOpts{Env: crossAll, Machine: testsupport.Machine})
	out := filepath.Join(h.root, "o")
	if err := os.Mkdir(out, 0o777); err != nil {
		t.Fatal(err)
	}
	d := deliver.NewDeliverer(h.ctx, pyjson.New("action", "review", "provider", "agy"), out, h.deliverRepo,
		"", nil, "")
	rule := d.RuleMet

	type vote struct{ family, tier, provider string }
	reviews := func(builtBy string, votes ...vote) *pyjson.Object {
		approvals := []any{}
		list := []any{}
		for _, v := range votes {
			if !slices.ContainsFunc(approvals, func(a any) bool { return a == v.family }) {
				approvals = append(approvals, v.family)
			}
			list = append(list, pyjson.New("family", v.family, "tier", v.tier, "provider", v.provider))
		}
		out := pyjson.New("approvals", approvals, "reviews", list)
		if builtBy != "" {
			out.Set("built_by", builtBy)
		}
		return out
	}
	opus2, opus3 := vote{"claude", "strong", "claude-2"}, vote{"claude", "strong", "claude-3"}
	sonnet2 := vote{"claude", "medium", "claude-2"}
	gemini, muse, untiered := vote{"gemini", "medium", "agy"}, vote{"muse", "medium", "muse"},
		vote{"nobody", "", "nobody"}
	// #2748: one medium or strong approval ships a medium item, one strong approval a hard one, from
	// any subscription, the builder's own lane's included; an approval with no tier never ships.
	assertTrue(t, rule(reviews("muse", gemini), "medium"))
	assertTrue(t, rule(reviews("claude-3", sonnet2), "medium"))
	assertTrue(t, rule(reviews("muse", opus2), "medium"))
	assertTrue(t, rule(reviews("muse", muse), "medium")) // its own lane's
	assertTrue(t, rule(reviews("claude-3", opus3), "medium"))
	assertFalse(t, rule(reviews("muse", untiered, untiered), "medium"))
	assertTrue(t, rule(reviews("muse", muse, gemini), "medium"))
	assertTrue(t, rule(reviews("claude-3", opus3, opus2), "hard"))
	assertTrue(t, rule(reviews("claude-3", opus3), "hard")) // Opus on the same account
	assertFalse(t, rule(reviews("claude-3", gemini, muse, sonnet2), "hard"))
	assertFalse(t, rule(reviews("muse", muse), "hard"))
	none := reviews("muse", muse)
	none.Set("built_by", "")
	assertTrue(t, rule(none, "medium"))
	assertFalse(t, rule(none, "hard"))
	// Votes from before #2748, which name no builder subscription, keep the rule they were cast
	// under: one strong approval, from any subscription.
	for _, difficulty := range []string{"medium", "hard"} {
		assertTrue(t, rule(reviews("", opus3), difficulty))
		assertFalse(t, rule(reviews("", gemini, muse), difficulty))
		assertFalse(t, rule(reviews("", muse, muse), difficulty))
		assertFalse(t, rule(reviews("", untiered, gemini), difficulty))
	}
	assertFalse(t, rule(pyjson.New("approvals", []any{"gemini", "muse"},
		"tiers", pyjson.New("gemini", "medium", "muse", "medium")), "hard"))
	assertFalse(t, rule(pyjson.New("approvals", []any{"gemini", "lite"},
		"tiers", pyjson.New("gemini", "medium", "lite", "")), "medium"))
	assertFalse(t, rule(pyjson.New("approvals", []any{"claude"}, "rejections", []any{"gemini"},
		"tiers", pyjson.New("claude", "strong")), "medium"))
	assertFalse(t, rule(reviews("muse", gemini).Set("rejections", []any{"claude"}), "medium"))
	assertTrue(t, rule(pyjson.New("approvals", []any{"claude"}), "medium"))
	assertFalse(t, rule(pyjson.New("approvals", []any{"gpt"}), "medium"))
}

// A stale config that still sets the retired self-check loop or the retired weak tier fails loudly (#5783).
func TestDifficulty_TheRetiredSelfCheckAndWeakTierFailLoudly(t *testing.T) {
	err := herr.Try(func() {
		testsupport.MakeConfig(testsupport.Config{Overrides: pyjson.New("max_self_check_rounds", 3)})
	})
	assertIn(t, "max_self_check_rounds is retired", fmt.Sprint(err))
	for _, set := range []func(*pyjson.Object){
		func(raw *pyjson.Object) { raw.Obj("providers").Obj("agy").Set("self_check", true) },
		func(raw *pyjson.Object) { raw.Obj("providers").Obj("agy").Set("tier", "weak") },
		func(raw *pyjson.Object) { raw.Obj("tiers").Set("weak", []any{}) },
	} {
		raw := testsupport.RawProviders()
		set(raw)
		err := herr.Try(func() { providers.Parse(raw) })
		assertIn(t, "retired", fmt.Sprint(err))
	}
}

func TestDifficulty_StatusAndProvidersShowTiers(t *testing.T) {
	gh := fakes.NewFakeGitHub()
	text := status.Report(difficultyCtxFor(gh, difficultyCtxOpts{Machine: testsupport.AllMachine}))
	assertIn(t, "`lite` (codex: `lite-1` medium;", text)
	assertIn(t, "`claude-3` (claude: `opus` strong, `sonnet` medium;", text)
	out, restore := capture(t, &cli.Stdout)
	assertEqual(t, cli.CmdProviders(testsupport.MakeConfig(testsupport.Config{
		Env: providersSecrets(providers.SecretNames...), Machine: testsupport.AllMachine}),
		&cli.Args{Offline: true}), 0)
	restore()
	printed := out.String()
	assertIn(t, "lite-1 medium", printed)
	assertIn(t, "medium tier, tried in this order:", printed)
	assertNotIn(t, "weak", printed)
	assertNotIn(t, "self-check", printed)
}

func TestDifficulty_PeekShowsTheDifficultyAndEachRolesTier(t *testing.T) {
	gh := fakes.NewFakeGitHub()
	ctx := difficultyCtxFor(gh)
	difficultyQueue(gh, ctx, 3, false, difficultyEasy) // retired (#2748): it reads as medium
	look := plan.Peek_(ctx, false, nil, "auto")
	assertEqual(t, look.Reason, "#3 (medium) is queued to build, for `muse`: plan on "+
		"`muse` (muse, `muse-spark-1.3-contributor`, medium); build on `muse` "+
		"(muse, `muse-spark-1.3-contributor`, medium); review on `muse` (muse, "+
		"`muse-spark-1.3-contributor`, medium)")
}
