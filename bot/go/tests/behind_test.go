// #6085: a planned item whose plan's **Files to touch** table shares a path with an open bot pull request, or
// with an item being built now, is not built beside it: it waits, holding no lane, until nothing ahead of it
// shares a file with it any more or `hold_minutes` have passed (`plan/behind.go`).
package tests

import (
	"strings"
	"testing"
	"time"

	"github.com/Jlore-Studios/JackiOh/bot/go/internal/config"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/fakes"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/hctx"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/issueplan"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/plan"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/pyjson"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/queue"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/state"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/status"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/testsupport"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/waiting"
)

// behindShared is the file the two siblings' plans both name, as the nine "more card sounds" issues did.
const behindShared = "apps/web/src/audio/sounds.test.ts"

// behindBody is an issue whose description holds a plan with a **Files to touch** table of `paths`.
func behindBody(task string, paths ...string) string {
	rows := ""
	for _, p := range paths {
		rows += "| `" + p + "` | edit |\n"
	}
	return issueplan.WithPlan(task, "1. Add the sounds.\n\n**Files to touch**\n\n| Path | Change |\n| --- | --- |\n"+rows,
		"`claude-3`", "")
}

// behindSiblings is #3 and #4, both planned, whose tables share `shared` and one file of their own each.
func behindSiblings(shared string) (*fakes.FakeGitHub, *hctx.Context) {
	gh := fakes.NewFakeGitHub()
	ctx := needsPlanLaneCtx(gh)
	labels := []string{config.LabelBuild, difficultyEasy}
	gh.AddIssue(3, fakes.Issue{Labels: labels, Body: behindBody("More card sounds for Classic.", shared, "apps/web/src/audio/classic.ts")})
	gh.AddIssue(4, fakes.Issue{Labels: labels, Body: behindBody("More card sounds for Plus.", "./"+strings.ToUpper(shared[:4])+shared[4:], "apps/web/src/audio/plus.ts")})
	return gh, ctx
}

// behindDelivered is #3's build delivered as the open bot pull request #40, which changes `files`.
func behindDelivered(gh *fakes.FakeGitHub, ctx *hctx.Context, files ...string) {
	gh.Runs.Set("3", pyjson.New("status", "completed"))
	gh.Threads.Item(3).Set("labels", []any{}) // its build's live label is off, and it is queued no more
	gh.AddPull(40, "bot/3-more-card-sounds", fakes.Pull{Labels: []string{config.LabelPR}, Body: "Closes #3."})
	gh.Threads.Item(40).Set("files", pyjson.ListOf(files))
	flowUpdate(ctx, func(s *pyjson.Object) {
		state.Item(s, 3).Set("run_id", nil).Set("pr", 40)
		state.Item(s, 40).Set("issue", 3)
	})
}

func behindWait(ctx *hctx.Context, number int) *pyjson.Object {
	return queue.FileWaitOf(ownershipRecord(ctx, number))
}

func behindComments(gh *fakes.FakeGitHub, number int) []string {
	var found []string
	for _, body := range gh.BotComments(number) {
		if strings.Contains(body, "**Not built yet") {
			found = append(found, body)
		}
	}
	return found
}

func behindNotes(planned *pyjson.Object) string {
	return strings.Join(pyjson.Strings(planned.Get("housekeeping")), "\n")
}

// The issue's acceptance: of two planned items whose tables share a path, the second is held while the first
// is built and while the first's pull request is open, and starts when that merges.
func TestBehind_TheSecondOfTwoThatShareAFileWaitsUntilTheFirstsPullRequestMerges(t *testing.T) {
	gh, ctx := behindSiblings(behindShared)
	first := flowMake(ctx)
	needsPlanIs(t, first, []string{"action", "number"}, "build", 3)
	needsPlanRunning(gh, ctx, first)

	// #3 is being built: #4, which would edit the same file, is not built beside it.
	held := flowMake(ctx)
	assertNotEqual(t, held.Get("number"), 4)
	wait := behindWait(ctx, 4)
	assertIsNotNone(t, wait)
	assertEqual(t, queue.Behind(wait), []int{3})
	assertEqual(t, pyjson.Strings(wait.Get("paths")), []string{"./APPS/web/src/audio/sounds.test.ts"})
	assertEqual(t, wait.Get("ends"), "2026-09-30T05:00:00Z") // `hold_minutes` (120) after NIGHT, 03:00 UTC
	assertIn(t, "#4: not built yet, waits behind #3 (being built now), which edits the same files", behindNotes(held))
	said := behindComments(gh, 4)
	assertEqual(t, len(said), 1)
	assertIn(t, "#3 (being built now) edits the same files", said[0])
	assertIn(t, "It holds no lane meanwhile.", said[0])
	assertFalse(t, config.IsLive(gh.LabelNames(4))) // nothing claimed it
	assertIsNone(t, ownershipRecord(ctx, 4).Get("run_id"))
	_, laned := plan.ReadLanes(ctx, ctx.Store.Load()).Held[4]
	assertFalse(t, laned)

	// #3's build is delivered as #40, which does change that file: #4 waits on, behind the pull request now,
	// and is told nothing twice.
	behindDelivered(gh, ctx, behindShared, "apps/web/src/audio/classic.ts")
	testsupport.ClockOf(ctx).At = testsupport.Night.Add(30 * time.Minute)
	still := flowMake(ctx)
	assertNotEqual(t, still.Get("number"), 4)
	wait = behindWait(ctx, 4)
	assertEqual(t, queue.Behind(wait), []int{40})
	assertEqual(t, wait.Get("ends"), "2026-09-30T05:00:00Z") // the bound is the item's, not each wait's
	assertFalse(t, wait.Truthy("lifted"))
	assertIn(t, "#4: now waits behind #40, which edits the same files", behindNotes(still))
	assertEqual(t, still.Get("action"), "none")
	assertIn(t, "; not built yet, as work ahead of them edits the same files: #4 behind #40 (", still.Str("reason"))
	four := 4
	assertIn(t, "it waits behind #40, which edits the same files", flowMake(ctx, flowPlanArgs{Item: &four}).Str("reason"))
	assertEqual(t, len(behindComments(gh, 4)), 1)

	// #40 merges: #4 is built.
	gh.Threads.Item(40).Set("state", "closed").Set("merged", true)
	built := flowMake(ctx)
	needsPlanIs(t, built, []string{"action", "number"}, "build", 4)
	assertIn(t, "#4: #40, which it waited behind, no longer shares a file with it, so it may be built", behindNotes(built))
	assertTrue(t, behindWait(ctx, 4).Truthy("lifted"))
}

// A path a resolver takes (`resolvers` in `.harness/config.json`) is no overlap: the harness settles that
// conflict with no model, so both start.
func TestBehind_AFileAResolverTakesHoldsNothing(t *testing.T) {
	gh, ctx := behindSiblings("spec/INDEX.md")
	assertTrue(t, len(ctx.Cfg.Resolvers) > 0)
	assertEqual(t, plan.Touches(ctx.Cfg, []string{"spec/INDEX.md", "./Spec/index.md", "spec/README.md"}), []string{"spec/README.md"})
	first := flowMake(ctx)
	needsPlanIs(t, first, []string{"action", "number"}, "build", 3)
	needsPlanRunning(gh, ctx, first)
	second := flowMake(ctx)
	needsPlanIs(t, second, []string{"action", "number"}, "build", 4)
	assertIsNone(t, behindWait(ctx, 4))
	assertEqual(t, len(behindComments(gh, 4)), 0)
}

// The wait is bounded as a pull request's turn is (`hold_minutes`): after it the item is built though the pull
// request ahead of it is still open, and it never waits a second time.
func TestBehind_ItWaitsHoldMinutesAtMostAndOnlyOnce(t *testing.T) {
	gh, ctx := behindSiblings(behindShared)
	first := flowMake(ctx)
	needsPlanRunning(gh, ctx, first)
	flowMake(ctx)
	assertIsNotNone(t, behindWait(ctx, 4))
	behindDelivered(gh, ctx, behindShared)

	testsupport.ClockOf(ctx).At = testsupport.Night.Add(time.Duration(ctx.Cfg.HoldMinutes)*time.Minute - time.Minute)
	assertNotEqual(t, flowMake(ctx).Get("number"), 4) // a minute short of the bound
	testsupport.ClockOf(ctx).At = testsupport.Night.Add(time.Duration(ctx.Cfg.HoldMinutes) * time.Minute)
	built := flowMake(ctx)
	needsPlanIs(t, built, []string{"action", "number"}, "build", 4)
	assertIn(t, "#4: it waited 120 minutes behind #40, the most an item waits for files it shares (`hold_minutes`), "+
		"so it is built anyway", behindNotes(built))
	assertTrue(t, behindWait(ctx, 4).Truthy("lifted"))

	// Its run dies and it is queued again while #40 is still open: its bound is spent, so it is built.
	gh.Runs.Set(ownershipRecord(ctx, 4).Str("run_id"), pyjson.New("status", "completed"))
	gh.Threads.Item(4).Set("labels", []any{pyjson.New("name", config.LabelBuild), pyjson.New("name", difficultyEasy)})
	flowUpdate(ctx, func(s *pyjson.Object) { state.Item(s, 4).Set("run_id", nil) })
	again := flowMake(ctx)
	needsPlanIs(t, again, []string{"action", "number"}, "build", 4)
	assertEqual(t, len(behindComments(gh, 4)), 1)
}

// A pull request that does not change the file after all (the table is a plan, not the diff) holds nothing,
// and one a person merges (`queue.PersonMerges`) is never waited behind, as no pull request waits its turn
// behind one.
func TestBehind_OnlyAPullRequestThatChangesTheFileIsWaitedBehind(t *testing.T) {
	gh, ctx := behindSiblings(behindShared)
	first := flowMake(ctx)
	needsPlanRunning(gh, ctx, first)
	flowMake(ctx)
	assertEqual(t, queue.Behind(behindWait(ctx, 4)), []int{3})
	behindDelivered(gh, ctx, "apps/web/src/audio/classic.ts") // not the shared file
	built := flowMake(ctx)
	needsPlanIs(t, built, []string{"action", "number"}, "build", 4)

	gh, ctx = behindSiblings(behindShared)
	first = flowMake(ctx)
	needsPlanRunning(gh, ctx, first)
	behindDelivered(gh, ctx, behindShared)
	gh.AddLabels(40, []string{config.LabelPersonMerges})
	built = flowMake(ctx)
	needsPlanIs(t, built, []string{"action", "number"}, "build", 4)
	assertIsNone(t, behindWait(ctx, 4))
}

// One forced (`/harness run`, `--force`) is never held, a config with `hold_minutes` 0 (Squishy's) holds
// nothing, and an item closed or taken out of the queue while it waits waits no more.
func TestBehind_AForcedItemAndAConfigWithoutHoldsAreNotHeld(t *testing.T) {
	gh, ctx := behindSiblings(behindShared)
	first := flowMake(ctx)
	needsPlanRunning(gh, ctx, first)
	four := 4
	forced := flowMake(ctx, flowPlanArgs{Force: true, Item: &four})
	needsPlanIs(t, forced, []string{"action", "number"}, "build", 4)
	assertIsNone(t, behindWait(ctx, 4))

	gh, ctx = behindSiblings(behindShared)
	ctx.Cfg.HoldMinutes = 0
	first = flowMake(ctx)
	needsPlanRunning(gh, ctx, first)
	needsPlanIs(t, flowMake(ctx), []string{"action", "number"}, "build", 4)
	assertIsNone(t, behindWait(ctx, 4))

	gh, ctx = behindSiblings(behindShared)
	first = flowMake(ctx)
	needsPlanRunning(gh, ctx, first)
	flowMake(ctx)
	assertEqual(t, plan.SyncBehind(ctx, ctx.Store.Load(), plan.ReadLanes(ctx, ctx.Store.Load())), []string{})
	gh.Threads.Item(4).Set("state", "closed")
	assertEqual(t, plan.SyncBehind(ctx, ctx.Store.Load(), plan.ReadLanes(ctx, ctx.Store.Load())),
		[]string{"#4: it closed, so it waits behind nothing"})
	assertEqual(t, queue.FileWaits(ctx.Store.Load()), []int(nil))

	// So does one a person took out of the queue (its `bot:build` is off).
	gh, ctx = behindSiblings(behindShared)
	first = flowMake(ctx)
	needsPlanRunning(gh, ctx, first)
	flowMake(ctx)
	gh.Threads.Item(4).Set("labels", []any{})
	assertEqual(t, plan.SyncBehind(ctx, ctx.Store.Load(), plan.ReadLanes(ctx, ctx.Store.Load())),
		[]string{"#4: it is not queued to build any more, so it waits behind nothing"})
}

// The status issue names them in one line, the queue's waiting says why the item has not started, and a stop
// drops the wait.
func TestBehind_TheStatusIssueAndTheQueueSayWhatItWaitsBehind(t *testing.T) {
	gh, ctx := behindSiblings(behindShared)
	first := flowMake(ctx)
	needsPlanRunning(gh, ctx, first)
	assertNotIn(t, "that edits the same files", status.Report(ctx))
	flowMake(ctx)
	behindDelivered(gh, ctx, behindShared)
	flowMake(ctx)
	assertIn(t, "- 1 item waits behind a pull request that edits the same files (not built yet, holding no "+
		"lane): #4 behind #40 (`./APPS/web/src/audio/sounds.test.ts`), until Wed 00:00 at most.", status.Report(ctx))
	var row *waiting.Row
	for _, r := range waiting.Explain(ctx, ctx.Store.Load(), pyjson.New(), nil, "").Rows {
		if r.Number == 4 {
			row = r
		}
	}
	assertIsNotNone(t, row)
	assertEqual(t, row.Waiting, "⏸️ waits behind #40, which edits the same files "+
		"(`./APPS/web/src/audio/sounds.test.ts`), until Wed 00:00 at most")

	queue.Stop(ctx, 4, "jgoetzmann")
	assertIsNone(t, behindWait(ctx, 4))
	assertNotIn(t, "that edits the same files", status.Report(ctx))
}

func TestBehind_SharedPathsAreTheSameFileOrAFileUnderANamedDirectory(t *testing.T) {
	mine := []string{"crates/cards/src/scripts/classic/c001.rs", "apps/web/src/audio/sounds.test.ts", "docs/a.md"}
	assertEqual(t, plan.SharedPaths(mine, []string{"./Apps/Web/src/audio/sounds.test.ts", "docs/b.md"}),
		[]string{"apps/web/src/audio/sounds.test.ts"})
	// A table cell that names a directory covers what is under it, on either side.
	assertEqual(t, plan.SharedPaths(mine, []string{"crates/cards/src/scripts/classic/"}),
		[]string{"crates/cards/src/scripts/classic/c001.rs"})
	assertEqual(t, plan.SharedPaths([]string{"crates/cards/src/scripts/classic/"}, mine),
		[]string{"crates/cards/src/scripts/classic/"})
	// A name that only starts the same is another file.
	assertEqual(t, plan.SharedPaths([]string{"docs/a.md"}, []string{"docs/a.mdx", "docs/a"}), []string(nil))
	assertEqual(t, plan.SharedPaths(mine, nil), []string(nil))
}
