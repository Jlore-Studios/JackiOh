// Package sweep is bot/harness/sweep.py: find every request the event handler never answered, and
// answer it now.
//
// A handler can fail before it acts. The labels are the queue and survive that, but a comment, a
// review, an assignment or a failed CI run lives only in its event. So every ten minutes, and on
// demand, this reads recent history back from GitHub and answers, through the code the event would
// have used: a trusted comment or review that carries a command or names the bot and that nobody
// has claimed (`events.claim`); a review asking a bot pull request for changes; an issue or PR
// assigned to the bot that nothing queued; a failed CI run on a bot PR's head that nothing reran;
// and the housekeeping each part below names: labels, split trees (#60), holds (#2748), turns
// (#2948), person-merged pull requests, missing `difficulty:*` labels
// (#735), stale `bot:merging`, the production countdown's `tracking`, and, last, a night run that
// should be going and is not (GitHub drops scheduled runs): when the gate's own question
// (`plan.peek`) finds work for a free lane and no `bot-night` run is on its way, the sweep starts
// one. With `controller` on (#1455) the status loop's sweep plans the work and starts each run
// (`controller.start`), and any other sweep leaves it to the loop. Just before that, in the status
// loop, it delivers the night runs it started that have ended (`controller.deliver`, #1537).
//
// It looks back to the later of `LOOKBACK` and the first sweep ever, leaves anything younger than
// `SETTLE` to a handler that may still be running, and skips an edited comment, whose editor it
// cannot see: an author's edit arrives as its own event. One failure never stops the rest.
package sweep

import (
	"crypto/sha256"
	"encoding/hex"
	"fmt"
	"regexp"
	"slices"
	"sort"
	"strconv"
	"strings"
	"sync"
	"time"

	"github.com/Jlore-Studios/JackiOh/bot/go/internal/cigate"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/clock"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/commands"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/config"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/controller"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/events"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/hctx"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/herr"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/identity"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/plan"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/py"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/pyjson"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/queue"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/state"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/stepup"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/triage"
)

var Lookback = 3 * 24 * time.Hour

// Settle is SETTLE: anything younger may still be in its handler's hands.
var Settle = 10 * time.Minute

// Edited is EDITED: an edit shows as `updated_at` later than `created_at` by more than this.
var Edited = 5 * time.Second

// QueueLabels is every label that says a run holds the thread (`config.HeldLabels`) and
// `bot:blocked`.
var QueueLabels = slices.Concat([]string{config.LabelBuild, config.LabelRevise}, config.HeldLabels,
	[]string{config.LabelBlocked})

var LiveRun = []string{"queued", "in_progress", "waiting", "pending", "requested"}

var numberRe = regexp.MustCompile(`/(?:issues|pulls)/(\d+)$`)

type part struct {
	name string
	run  func(ctx *hctx.Context, since time.Time) []string
}

// Starting is held while a process delivers finished runs and starts new ones (`Deliveries`, then
// `NightRun`): the sweep's two parts and `StartNow` take it, so the status loop's fast tick and its
// sweep never deliver one run twice or plan over each other (#148).
var Starting sync.Mutex

// StartNow delivers the runs that finished and starts what may start now, and nothing else of the
// sweep (#148). The sweep runs some 25 parts in a row and rests `--every` after it ends, so a lane
// that frees up waited for all of them: on 2026-12-11 the loop's sweeps ended 10 to 25 minutes apart,
// and the Muse lanes stood ready, with work queued for them, about 15% of the day. The status loop
// runs this every `--plan-every` seconds beside the sweep. Nothing before the first sweep.
func StartNow(ctx *hctx.Context) []string {
	since := clock.ParseISOValue(ctx.Store.Load().Obj("last_sweep").Get("since"))
	if since.IsZero() {
		return nil
	}
	if back := ctx.Now().Add(-Lookback); back.After(since) {
		since = back
	}
	notes := []string{}
	for _, p := range []part{{"deliveries", Deliveries}, {"night_run", startNight}} {
		var got []string
		if err := herr.Try(func() { got = startingPart(p)(ctx, since) }); err != nil {
			notes = append(notes, fmt.Sprintf("%s: could not finish (%s: %s)", p.name, herr.Name(err),
				py.SliceTo(err.Error(), 200)))
			continue
		}
		notes = append(notes, got...)
	}
	return notes
}

func startNight(ctx *hctx.Context, since time.Time) []string { return NightRun(ctx, since) }

// startingPart is `p.run` under `Starting`.
func startingPart(p part) func(*hctx.Context, time.Time) []string {
	return func(ctx *hctx.Context, since time.Time) []string {
		Starting.Lock()
		defer Starting.Unlock()
		return p.run(ctx, since)
	}
}

func Sweep(ctx *hctx.Context) []string {
	st := ctx.Store.Load()
	first := clock.ParseISOValue(st.Obj("last_sweep").Get("since"))
	now := ctx.Now()
	if first.IsZero() {
		ctx.Store.Update(func(s *pyjson.Object) any {
			s.Set("last_sweep", pyjson.New("at", clock.ISO(now), "since", clock.ISO(now),
				"notes", []any{"the first sweep: from now on"}))
			return nil
		}, "sweep")
		return []string{"the first sweep: requests from now on are swept"}
	}
	since := first
	if back := now.Add(-Lookback); back.After(since) {
		since = back
	}
	notes := []string{}
	parts := []part{
		{"labels", Labels}, {"comments", comments}, {"reviews", reviews},
		{"assignments", assignments}, {"early_ci", earlyCI}, {"failed_ci", failedCI}, {"main_red", mainRed}, {"needs_plan", needsPlan}, {"holds", holds},
		{"turns", turns}, {"auto_approve", autoApprove}, {"auto_reject", autoReject}, {"green_heads", GreenHeads}, {"merge_retries", MergeRetries}, {"trees", Trees},
		{"deliveries", startingPart(part{"deliveries", Deliveries})},
		{"night_run", startingPart(part{"night_run", startNight})},
		{"issue_types", issueTypes}, {"difficulty_labels", difficultyLabels},
		{"merging", Merging}, {"tracking", tracking},
		{"queue_evac", queueEvac}, {"runner_gate", runnerGate},
	}
	for _, p := range parts {
		var got []string
		if err := herr.Try(func() { got = p.run(ctx, since) }); err != nil {
			// one part failing never stops the rest
			notes = append(notes, fmt.Sprintf("%s: could not finish (%s: %s)", p.name, herr.Name(err),
				py.SliceTo(err.Error(), 200)))
			continue
		}
		notes = append(notes, got...)
	}
	record := func(s *pyjson.Object) any {
		last := notes
		if len(last) > 20 {
			last = last[len(last)-20:]
		}
		s.Set("last_sweep", pyjson.New("at", clock.ISO(now), "since", clock.ISO(first), "notes", pyjson.ListOf(last)))
		if ctx.Cfg.ControllerLoop {
			s.Set("loop_tick", clock.ISO(now)) // the status loop's heartbeat (`plan.loop_alive`)
		}
		return nil
	}

	ctx.Store.Update(record, "sweep")
	return notes
}

func queueEvac(ctx *hctx.Context, since time.Time) []string {
	out := []string{}
	for _, note := range events.EvacQueue(ctx) {
		out = append(out, "merge queue: "+note)
	}
	return out
}

func runnerGate(ctx *hctx.Context, since time.Time) []string {
	if note := cigate.Tick(ctx); note != "" {
		return []string{"runner gate: " + note}
	}
	return nil
}

// Labels creates every label in `config.LABELS` the repository lacks and deletes every one in
// `config.RETIRED_LABELS` it still has, once each time those lists change (`labels_synced`, their
// fingerprint). `bot:working` (`config.LABEL_WORKING`) is first moved on every thread to the live label
// of the run its record names, and each item left waiting on a question is queued again
// (`requeueQuestions`). One the move could not finish stays, and the next tick tries again.
func Labels(ctx *hctx.Context, since time.Time) []string {
	specs := config.LabelSpecs()
	sorted := append([]config.LabelSpec(nil), specs...)
	sort.SliceStable(sorted, func(i, j int) bool { return sorted[i].Name < sorted[j].Name })
	items := make([]any, len(sorted))
	for i, l := range sorted {
		items[i] = []any{l.Name, []any{l.Color, l.Description}}
	}
	sum := sha256.Sum256([]byte(pyjson.Dumps([]any{items, pyjson.ListOf(config.RetiredLabels)})))
	want := hex.EncodeToString(sum[:])[:16]
	if pyjson.Equal(ctx.Store.Load().Get("labels_synced"), want) {
		return []string{}
	}
	notes, refused := []string{}, false
	for _, l := range specs {
		var created bool
		if exc, ok := herr.Catch[*herr.GitHubError](func() { created = ctx.GH.EnsureLabel(l.Name, l.Color, l.Description) }); ok {
			// one GitHub refuses never stops the rest
			refused = true
			notes = append(notes, fmt.Sprintf("could not create the label `%s`: %s", l.Name, py.SliceTo(exc.Error(), 200)))
		} else if created {
			notes = append(notes, fmt.Sprintf("created the label `%s`", l.Name))
		}
	}
	st := ctx.Store.Load()
	for _, name := range config.RetiredLabels {
		if name == config.LabelWorking {
			moved, failed := relabel(ctx, name, "all", func(thread *pyjson.Object) string {
				return liveLabelOf(st, thread)
			})
			notes = append(notes, moved...)
			if failed {
				refused = true
				continue
			}
		}
		if name == config.LabelNeedsDecision {
			moved, left := requeueQuestions(ctx, st)
			notes = append(notes, moved...)
			if left {
				refused = true
				continue
			}
		}
		var deleted bool
		if exc, ok := herr.Catch[*herr.GitHubError](func() { deleted = ctx.GH.DeleteLabel(name) }); ok {
			refused = true
			notes = append(notes, fmt.Sprintf("could not delete the label `%s`: %s", name, py.SliceTo(exc.Error(), 200)))
		} else if deleted {
			notes = append(notes, fmt.Sprintf("deleted the retired label `%s`", name))
		}
	}
	if !refused { // a refused one is tried again next tick
		ctx.Store.Update(func(s *pyjson.Object) any { s.Set("labels_synced", want); return nil }, "labels synced")
	}
	return notes
}

func relabel(ctx *hctx.Context, name string, state string, replacementOf func(*pyjson.Object) string) ([]string, bool) {
	notes, failed := []string{}, false
	var threads []*pyjson.Object
	if exc, ok := herr.Catch[*herr.GitHubError](func() { threads = ctx.GH.ListIssues(name, state, 300, "") }); ok {
		return []string{fmt.Sprintf("could not list the threads labelled `%s`: %s", name, py.SliceTo(exc.Error(), 200))}, true
	}
	for _, thread := range threads {
		number := py.MustInt(py.Item(thread, "number"))
		replacement := replacementOf(thread)
		if exc, ok := herr.Catch[*herr.GitHubError](func() {
			if !queue.LabelNames(thread)[replacement] {
				ctx.GH.AddLabels(number, []string{replacement})
			}
			ctx.GH.RemoveLabel(number, name)
		}); ok {
			failed = true // one GitHub refuses never stops the rest
			notes = append(notes, fmt.Sprintf("#%d: could not move `%s` to `%s`: %s", number, name,
				replacement, py.SliceTo(exc.Error(), 200)))
			continue
		}
		notes = append(notes, fmt.Sprintf("#%d: `%s` is retired, so `%s`", number, name, replacement))
	}
	return notes, failed
}

// requeueQuestions queues again each open item an earlier version of this bot left waiting on a question
// (`needs decision` beside its `bot:blocked`), unassigns whom the question assigned and takes the label off:
// the next run reads the question (`previous_question`) and decides it. `left` is whether an item still carries
// the label, another bot's (its own sweep queues it) or one GitHub refused, so the label stays until none does.
func requeueQuestions(ctx *hctx.Context, st *pyjson.Object) (notes []string, left bool) {
	var threads []*pyjson.Object
	if exc, ok := herr.Catch[*herr.GitHubError](func() {
		threads = ctx.GH.ListIssues(config.LabelNeedsDecision, "open", 300, "")
	}); ok {
		return []string{fmt.Sprintf("could not list the threads labelled `%s`: %s", config.LabelNeedsDecision,
			py.SliceTo(exc.Error(), 200))}, true
	}
	for _, thread := range threads {
		number := py.MustInt(py.Item(thread, "number"))
		names := queue.LabelNames(thread)
		if slices.ContainsFunc(config.Others, func(other *identity.Other) bool { return names[other.LabelPrefix+"blocked"] }) {
			left = true
			continue
		}
		kind, label := "build", config.LabelBuild
		if thread.Has("pull_request") {
			kind, label = "revise", config.LabelRevise
		}
		if exc, ok := herr.Catch[*herr.GitHubError](func() {
			if names[config.LabelBlocked] && !queue.IsHuman(names) {
				asked := st.Obj("items").Obj(strconv.Itoa(number)).Obj("decision")
				if who := pyjson.Strings(asked.Get("assigned")); len(who) > 0 {
					ctx.GH.RemoveAssignees(number, who)
				}
				ctx.Store.Update(func(s *pyjson.Object) any {
					entry := state.Item(s, number)
					entry.Pop("decision")
					entry.Update(pyjson.New("kind", kind, "queued_at", clock.ISO(ctx.Now()), "failures", 0,
						"stop_requested", false, "forced", false))
					return nil
				}, fmt.Sprintf("question #%d queued again", number))
				queue.SetStateLabel(ctx, number, names, label)
				notes = append(notes, fmt.Sprintf("#%d waited on a question, so `%s`: the run decides it", number, label))
			}
			ctx.GH.RemoveLabel(number, config.LabelNeedsDecision)
		}); ok {
			left = true // one GitHub refuses never stops the rest
			notes = append(notes, fmt.Sprintf("#%d: could not take `%s` off: %s", number, config.LabelNeedsDecision,
				py.SliceTo(exc.Error(), 200)))
		}
	}
	return notes, left
}

func liveLabelOf(st *pyjson.Object, thread *pyjson.Object) string {
	record := st.Obj("items").Obj(py.Str(py.Item(thread, "number")))
	run := py.OrStr(record.Get("live"), "")
	if !slices.Contains(config.LiveRuns, run) {
		run = config.LiveRun(py.OrStr(record.Get("kind"), ""), py.OrStr(record.Get("action"), ""),
			queue.ModeOf(queue.LabelNames(thread)), py.OrStr(record.Get("source"), ""), thread.Has("pull_request"))
	}
	return config.LiveLabel(run)
}

// Merging: `bot:merging` comes off a bot pull request merging no more (#2748): closed, or open with
// auto-merge off and out of `main`'s merge queue. A queued pull request reads no auto-merge (REST
// `auto_merge` is null in the queue), so only the queue says it still merges; one whose queue
// cannot be read keeps the label.
func Merging(ctx *hctx.Context, since time.Time) []string {
	notes := []string{}
	act := func(thread *pyjson.Object) string {
		number := py.MustInt(py.Item(thread, "number"))
		names := queue.LabelNames(thread)
		if thread.Get("state") == "open" {
			pull := ctx.GH.GetPull(number)
			if pull.Truthy("auto_merge") || !pull.Truthy("node_id") ||
				ctx.GH.InMergeQueue(py.Str(pull.Get("node_id"))) {
				return ""
			}
			queue.NotMerging(ctx, number, names)
			return fmt.Sprintf("#%d: auto-merge is off and it is out of the merge queue, so `%s` is off",
				number, config.LabelMerging)
		}
		queue.NotMerging(ctx, number, names)
		return fmt.Sprintf("#%d: closed, so `%s` is off", number, config.LabelMerging)
	}
	each(ctx.GH.ListIssues(config.LabelMerging, "all", 300, ""), act, &notes)
	return notes
}

// tracking: the production countdown, the open issue labelled `production merge`
// (scripts/promote-production.sh), carries `tracking` (#2748), which keeps every queue path off it.
func tracking(ctx *hctx.Context, since time.Time) []string {
	notes := []string{}
	act := func(issue *pyjson.Object) string {
		if issue.Has("pull_request") || queue.IsTracking(queue.LabelNames(issue)) {
			return ""
		}
		number := py.MustInt(py.Item(issue, "number"))
		ctx.GH.AddLabels(number, []string{config.LabelTracking})
		return fmt.Sprintf("#%d: the production countdown, so `%s`", number, config.LabelTracking)
	}
	each(ctx.GH.ListIssues(ProductionMerge, "open", 300, ""), act, &notes)
	return notes
}

// ProductionMerge is the label the production countdown carries (`RELEASE_LABEL`).
var ProductionMerge = "production merge"

// needsPlan: every queued item with no plan its difficulty may build from carries `bot:needs-plan`
// (#317 part 8).
func needsPlan(ctx *hctx.Context, since time.Time) []string {
	return plan.SyncNeedsPlan(ctx, ctx.Store.Load())
}

func holds(ctx *hctx.Context, since time.Time) []string {
	state := ctx.Store.Load()
	return plan.SyncHolds(ctx, state, plan.ReadLanes(ctx, state), false, plan.AnyQuiet)
}

func turns(ctx *hctx.Context, since time.Time) []string {
	return plan.SyncTurns(ctx, 0)
}

func autoApprove(ctx *hctx.Context, since time.Time) []string {
	return plan.AutoApprove(ctx)
}

// autoReject closes the suggestions the judge left to a person that no one voted on within
// `reject_after_hours` (`plan.AutoReject`, #5483).
func autoReject(ctx *hctx.Context, since time.Time) []string {
	return plan.AutoReject(ctx)
}

// MergeRetries: a bot pull request whose cleared head GitHub would not auto-merge gets another try, and after
// `queue.MergeRetries` a person (#8695, `queue.RetryMerge`). No person merges one otherwise.
func MergeRetries(ctx *hctx.Context, since time.Time) []string {
	notes := []string{}
	items := ctx.Store.Load().Obj("items")
	act := func(pull *pyjson.Object) string {
		if !queue.LabelNames(pull)[config.LabelPR] {
			return ""
		}
		record := items.Obj(strconv.Itoa(py.MustInt(py.Item(pull, "number"))))
		if !record.Has(queue.MergeRetryKey) {
			return ""
		}
		return queue.RetryMerge(ctx, pull, record)
	}
	each(ctx.GH.ListPulls("open", "", 200), act, &notes)
	return notes
}

// GreenHeads: a bot pull request whose head met the review rule and then went green in CI ends its
// item's strikes (#316).
func GreenHeads(ctx *hctx.Context, since time.Time) []string {
	notes := []string{}
	items := ctx.Store.Load().Obj("items")

	act := func(pull *pyjson.Object) string {
		if !queue.LabelNames(pull)[config.LabelPR] {
			return ""
		}
		number := py.MustInt(py.Item(pull, "number"))
		record := items.Obj(strconv.Itoa(number))
		if _, ok := record.Get("cleared").(*pyjson.Object); !ok {
			return ""
		}
		if stepup.ClearIfGreen(ctx, number, py.OrStr(pull.Obj("head").Get("sha"), "")) {
			return fmt.Sprintf("#%d: approved and green, so its strikes are cleared", number)
		}
		return ""
	}
	each(ctx.GH.ListPulls("open", "", 200), act, &notes)
	return notes
}

// issueTypes: every open issue gets a type; the ones a bot opens never reach triage.
func issueTypes(ctx *hctx.Context, since time.Time) []string {
	notes := []string{}
	var types map[string]string
	fetched := false
	for _, issue := range ctx.GH.ListIssues("", "open", 300, "") {
		if issue.Has("pull_request") || issue.Truthy("type") {
			continue
		}
		if !fetched {
			types, fetched = triage.IssueTypes(ctx.GH), true
		}
		wanted := triage.FallbackType(issue, types)
		if wanted == "" {
			continue
		}
		var done []string
		if err := herr.Try(func() {
			p := &triage.Plan{IssueType: wanted}
			done = triage.Apply(ctx.GH, py.MustInt(py.Item(issue, "number")), p)
		}); err != nil {
			// one issue never stops the rest
			done = []string{fmt.Sprintf("could not type it (%s)", herr.Name(err))}
		}
		notes = append(notes, fmt.Sprintf("#%s: %s", py.Str(py.Item(issue, "number")), strings.Join(done, "; ")))
	}
	return notes
}

// difficultyLabels: a planned issue or a bot pull request with no `difficulty:*` label gets one
// (#735): a pull request takes its issue's, an issue takes medium, recorded as the bot's own rating
// so a later planner may still raise it. An issue waiting for its plan, a `human` thread and a
// person's label are left alone.
func difficultyLabels(ctx *hctx.Context, since time.Time) []string {
	notes := []string{}
	// The issues API lists pull requests too, without their branch: take those from the pulls.
	var threads []*pyjson.Object
	for _, i := range ctx.GH.ListIssues("", "open", 300, "") {
		if !i.Has("pull_request") {
			threads = append(threads, i)
		}
	}
	threads = append(threads, ctx.GH.ListPulls("open", "", 200)...)
	stem := py.SliceTo(queue.BranchForIssue(0), -1)

	act := func(thread *pyjson.Object) string {
		names := queue.LabelNames(thread)
		if queue.LabelledDifficulty(names) != "" || queue.IsHuman(names) {
			return ""
		}
		number := py.MustInt(py.Item(thread, "number"))
		if thread.Has("head") {
			if !names[config.LabelPR] {
				return ""
			}
			ref := py.OrStr(thread.Obj("head").Get("ref"), "")
			wanted := "medium"
			if strings.HasPrefix(ref, stem) && py.IsDecimal(py.SliceFrom(ref, py.Len(stem))) {
				issue := ctx.GH.GetIssue(py.MustInt(py.SliceFrom(ref, py.Len(stem))))
				if got := queue.LabelledDifficulty(queue.LabelNames(issue)); got != "" {
					wanted = got
				}
			}
			ctx.GH.AddLabels(number, []string{"difficulty:" + wanted})
			return fmt.Sprintf("#%d: no difficulty, so `difficulty:%s`", number, wanted)
		}
		if !names[config.LabelPlanned] {
			return ""
		}
		ctx.GH.AddLabels(number, []string{"difficulty:medium"})
		ctx.Store.Update(func(s *pyjson.Object) any {
			state.Item(s, number).Set("difficulty_by", pyjson.New(
				"difficulty", "medium", "provider", "sweep", "tier", "", "at", clock.ISO(ctx.Now()),
				"why", "planned with no rating, so medium"))
			return nil
		}, fmt.Sprintf("sweep #%d", number))
		return fmt.Sprintf("#%d: planned with no difficulty, so `difficulty:medium`", number)
	}
	each(threads, act, &notes)
	return notes
}

func each(items []*pyjson.Object, act func(*pyjson.Object) string, notes *[]string) {
	for _, entry := range items {
		var note string
		if err := herr.Try(func() { note = act(entry) }); err != nil {
			note = fmt.Sprintf("skipped one (%s: %s)", herr.Name(err), py.SliceTo(err.Error(), 200))
		}
		if note != "" {
			*notes = append(*notes, note)
		}
	}
}

func number(url any) *int {
	match := numberRe.FindStringSubmatch(py.OrStr(url, ""))
	if match == nil {
		return nil
	}
	n := py.MustInt(match[1])
	return &n
}

func settled(ctx *hctx.Context, stamp any, since time.Time) bool {
	at := clock.ParseISOValue(stamp)
	return !at.IsZero() && !at.Before(since) && !at.After(ctx.Now().Add(-Settle))
}

func trusted(ctx *hctx.Context, entry *pyjson.Object) bool {
	user := entry.Obj("user")
	var id *int
	if v := user.Get("id"); v != nil {
		n := py.MustInt(v)
		id = &n
	}
	assoc := ""
	if v := entry.Get("author_association"); v != nil {
		assoc = py.Str(v)
	}
	return ctx.Trust.Level(py.Str(user.GetOr("login", "")), id, assoc) >= 1
}

func asks(ctx *hctx.Context, body string) bool {
	return len(commands.Parse(body, ctx.Cfg.BotLogin)) > 0 || commands.NamesTheBot(body, ctx.Cfg.BotLogin)
}

func comments(ctx *hctx.Context, since time.Time) []string {
	notes := []string{}
	lists := []struct {
		reviewComment bool
		found         []*pyjson.Object
	}{
		{false, ctx.GH.ListRepoComments(clock.ISO(since), 500)},
		{true, ctx.GH.ListRepoReviewComments(clock.ISO(since), 500)},
	}
	for _, list := range lists {
		reviewComment := list.reviewComment
		act := func(comment *pyjson.Object) string {
			created := clock.ParseISOValue(comment.Get("created_at"))
			updated := clock.ParseISOValue(comment.Get("updated_at"))
			if updated.IsZero() {
				updated = created
			}
			if !settled(ctx, comment.Get("created_at"), since) {
				return ""
			}
			if created.IsZero() || updated.IsZero() || updated.Sub(created) > Edited {
				return ""
			}
			login := strings.ToLower(py.Str(comment.Obj("user").GetOr("login", "")))
			body := py.OrStr(comment.Get("body"), "")
			if login == strings.ToLower(ctx.Cfg.BotLogin) || login == events.ActionsBot || events.IsOwn(body) {
				return ""
			}
			// A bare `approve` or `reject` is a request too (#929); review comments carry no votes.
			vote := ""
			if !reviewComment {
				vote, _ = commands.Vote(body, ctx.Cfg.BotLogin)
			}
			if (vote == "" && !asks(ctx, body)) || !trusted(ctx, comment) {
				return ""
			}
			prefix := "c"
			if reviewComment {
				prefix = "rc"
			}
			claimKey := prefix + ":" + py.Str(py.Item(comment, "id"))
			if events.Claimed(ctx, claimKey) || events.Answered_(ctx, py.MustInt(py.Item(comment, "id")), reviewComment) {
				return ""
			}
			var payload *pyjson.Object
			var n *int
			if reviewComment {
				n = number(comment.GetOr("pull_request_url", ""))
				if n == nil {
					return ""
				}
				payload = pyjson.New("action", "created", "comment", comment, "pull_request", ctx.GH.GetPull(*n))
			} else {
				n = number(comment.GetOr("issue_url", ""))
				if n == nil {
					return ""
				}
				payload = pyjson.New("action", "created", "comment", comment, "issue", ctx.GH.GetIssue(*n))
			}
			out := events.OnComment(ctx, payload, reviewComment)
			if len(out) == 0 || strings.HasPrefix(out[0], "ignored") || strings.HasPrefix(out[0], "no command") {
				return "" // nothing was answered: the other bot's words, say (#504)
			}
			return fmt.Sprintf("answered a comment on #%d that was never answered", *n)
		}
		each(list.found, act, &notes)
	}
	return notes
}

func reviews(ctx *hctx.Context, since time.Time) []string {
	notes := []string{}
	var pulls []*pyjson.Object
	for _, t := range ctx.GH.ListIssues("", "open", 300, "") {
		if t.Has("pull_request") {
			pulls = append(pulls, t)
		}
	}

	act := func(thread *pyjson.Object) string {
		n := py.MustInt(py.Item(thread, "number"))
		isBotPR := queue.LabelNames(thread)[config.LabelPR]
		var answered []string
		for _, review := range ctx.GH.ListReviews(n) {
			if !settled(ctx, review.Get("submitted_at"), since) || !trusted(ctx, review) {
				continue
			}
			changes := isBotPR && strings.ToUpper(py.Str(review.GetOr("state", ""))) == "CHANGES_REQUESTED"
			if !(changes || asks(ctx, py.OrStr(review.Get("body"), ""))) {
				continue
			}
			if events.Claimed(ctx, "r:"+py.Str(review.Get("id"))) {
				continue
			}
			payload := pyjson.New("action", "submitted", "review", review, "pull_request", ctx.GH.GetPull(n))
			out := events.OnReview(ctx, payload)
			if len(out) > 0 && !strings.HasPrefix(out[0], "ignored") && !strings.HasPrefix(out[0], "no command") {
				answered = append(answered, py.Str(review.Get("id")))
			}
		}
		if len(answered) == 0 {
			return ""
		}
		return fmt.Sprintf("answered %d review(s) on #%d never answered", len(answered), n)
	}

	each(pulls, act, &notes)
	return notes
}

func assignments(ctx *hctx.Context, since time.Time) []string {
	st := ctx.Store.Load()
	notes := []string{}

	act := func(thread *pyjson.Object) string {
		n := py.MustInt(py.Item(thread, "number"))
		record := st.Obj("items").Obj(strconv.Itoa(n))
		if intersects(queue.LabelNames(thread), append(append([]string(nil), QueueLabels...), config.LabelPROpen)) ||
			record.Truthy("queued_at") || record.Truthy("stop_requested") {
			return ""
		}
		if queue.IsTracking(queue.LabelNames(thread)) {
			return "" // a tracker the bot is assigned to is no request to build it (#2748)
		}
		stamp := thread.Get("updated_at")
		if !pyjson.Truthy(stamp) {
			stamp = clock.ISO(since)
		}
		if !settled(ctx, stamp, since.Add(-Lookback)) {
			return ""
		}
		by := "an assignment"
		var answer string
		if thread.Has("pull_request") {
			answer = queue.QueueRevise(ctx, n, by, false, "request", false, nil, nil)
		} else {
			answer = queueBuild(ctx, n, by, nil)
		}
		if queue.IsHuman(queue.LabelNames(thread)) {
			// Answered once: this comment moves updated_at, so while the bot stays assigned every later
			// sweep would answer it again (#10222 got about 60).
			ctx.GH.RemoveAssignees(n, []string{ctx.Cfg.BotLogin})
			ctx.GH.CreateComment(n, "I was assigned here but never queued it, so I took myself off. "+answer)
			return fmt.Sprintf("left #%d, which people do, and took the assignment off", n)
		}
		ctx.GH.CreateComment(n, "I was assigned here but never queued it. "+answer)
		return fmt.Sprintf("queued #%d from an assignment nothing answered", n)
	}

	each(ctx.GH.ListIssues("", "open", 300, ctx.Cfg.BotLogin), act, &notes)
	return notes
}

func queueBuild(ctx *hctx.Context, n int, by string, mode *string) string {
	return queue.QueueBuild(ctx, n, by, false, false, nil, mode)
}

// earlyCI stops the CI runs on this bot's pull requests once a required job failed on the head
// (#2948, `events.StopRedRuns`): the status loop's runners refresh does it for the night bot, and
// this, for Squishy too, whose sweep runs in its own process.
func earlyCI(ctx *hctx.Context, since time.Time) []string {
	return events.StopRedRuns(ctx)
}

// mainRed lifts the holds of bot pull requests red only where `main` is red too, once `main` is green
// on those jobs (#6048, `events.LiftMainHolds`). After `failed_ci`, so a replay never reads a run the
// lift just started again as still red.
func mainRed(ctx *hctx.Context, since time.Time) []string {
	return events.LiftMainHolds(ctx)
}

func failedCI(ctx *hctx.Context, since time.Time) []string {
	st := ctx.Store.Load()
	notes := []string{}
	var pulls []*pyjson.Object
	for _, t := range ctx.GH.ListIssues(config.LabelPR, "open", 300, "") {
		if t.Has("pull_request") {
			pulls = append(pulls, t)
		}
	}

	act := func(thread *pyjson.Object) string {
		n := py.MustInt(py.Item(thread, "number"))
		if intersects(queue.LabelNames(thread), QueueLabels) || st.Obj("items").Obj(strconv.Itoa(n)).Truthy("stop_requested") {
			return ""
		}
		sha := ctx.GH.GetPull(n).Obj("head").Get("sha")
		if !pyjson.Truthy(sha) {
			return ""
		}
		workflows := events.CIWorkflows(ctx)
		var runs []*pyjson.Object
		for _, r := range ctx.GH.RunsForSHA(py.Str(sha), 30) {
			if py.In(r.Get("name"), workflows...) {
				runs = append(runs, r)
			}
		}
		var failed []*pyjson.Object
		for _, r := range runs {
			stamp := r.Get("updated_at")
			if !pyjson.Truthy(stamp) {
				stamp = r.Get("created_at")
			}
			if r.Get("status") == "completed" && py.In(r.Get("conclusion"), events.CIFailed...) &&
				settled(ctx, stamp, since.Add(-Lookback)) {
				failed = append(failed, r)
			}
		}
		if len(failed) == 0 {
			return ""
		}
		// max with a key: the first of the largest (created_at, run_attempt).
		rank := func(r *pyjson.Object) (string, int) {
			attempt := r.Get("run_attempt")
			if !pyjson.Truthy(attempt) {
				attempt = 1
			}
			return py.Str(r.GetOr("created_at", "")), py.MustInt(attempt)
		}
		latest := failed[0]
		bestAt, bestTry := rank(latest)
		for _, r := range failed[1:] {
			at, try := rank(r)
			if at > bestAt || (at == bestAt && try > bestTry) {
				latest, bestAt, bestTry = r, at, try
			}
		}
		out := events.OnCI(ctx, pyjson.New("action", "completed", "workflow_run", latest))
		var acted []string
		for _, line := range out {
			if strings.Contains(line, "re-ran") || strings.Contains(line, "queued") || strings.Contains(line, "blocked") {
				acted = append(acted, line)
			}
		}
		if len(acted) == 0 {
			return ""
		}
		return fmt.Sprintf("CI on #%d: %s", n, strings.Join(acted, "; "))
	}

	each(pulls, act, &notes)
	return notes
}

// Trees: a tree the bot split (#60) whose sub-issues have all closed is queued for its close-out:
// the same split session, which checks the parent's end state against `main` and closes it, or
// opens the sub-issues still missing. One stopped (`stop`) or blocked is left alone.
func Trees(ctx *hctx.Context, since time.Time) []string {
	var splits []string
	for _, mode := range config.Modes {
		if strings.HasPrefix(mode, "split") {
			splits = append(splits, mode)
		}
	}
	if len(splits) == 0 {
		return []string{}
	}
	st := ctx.Store.Load()
	notes := []string{}

	act := func(thread *pyjson.Object) string {
		n := py.MustInt(py.Item(thread, "number"))
		names := queue.LabelNames(thread)
		if thread.Has("pull_request") || intersects(names, append(append([]string(nil), QueueLabels...), config.LabelPROpen)) ||
			queue.IsHuman(names) {
			return ""
		}
		record := st.Obj("items").Obj(strconv.Itoa(n))
		if record.Truthy("stop_requested") {
			return ""
		}
		children := ctx.GH.ListSubIssues(n)
		if len(children) == 0 {
			return ""
		}
		for _, child := range children {
			if child.Get("state") == "open" {
				return ""
			}
		}
		tree, _ := record.Get("tree").(*pyjson.Object)
		mode := py.OrStr(tree.Get("mode"), "")
		if !slices.Contains(splits, mode) {
			mode = splits[0]
		}
		answer := queueBuild(ctx, n, ctx.Cfg.BotLogin, &mode)
		ctx.Store.Update(func(s *pyjson.Object) any {
			state.Item(s, n).Set("closeout", true)
			return nil
		}, fmt.Sprintf("close-out #%d", n))
		ctx.GH.CreateComment(n, "Every sub-issue of this has closed, so its close-out is "+
			"queued: it checks this issue against `main`, and closes it when its "+
			"end state holds or opens what is still missing. "+answer)
		return fmt.Sprintf("#%d: its sub-issues have all closed; queued its close-out", n)
	}

	each(ctx.GH.ListIssues(config.LabelTree, "open", 300, ""), act, &notes)
	return notes
}

// Deliveries: the status loop delivers the night runs it started once they end
// (`controller.deliver`, #1537), before `_night_run`, so the lanes they held are free.
func Deliveries(ctx *hctx.Context, since time.Time) []string {
	if !ctx.Cfg.ControllerLoop {
		return []string{}
	}
	return controller.Deliver(ctx, "")
}

var NightRun = nightRun

func nightRun(ctx *hctx.Context, since time.Time) []string {
	look := plan.Peek_(ctx, false, nil, "auto")
	loop := ctx.Cfg.Controller && ctx.Cfg.ControllerLoop
	if !loop || look.Idle || !look.Work {
		plan.NoteIdle(ctx, look.Idle)
	}
	if !look.Work {
		return []string{}
	}
	if ctx.Cfg.Controller {
		// The status loop plans and starts the runs itself (#1455); any other sweep leaves it to it.
		if loop {
			notes := controller.Start(ctx, nil)
			// The survey clock follows the lanes still spare once the loop has started all it can, not
			// whether anything could start on some other lane: work on one lane leaves the others' clock
			// running, and the next tick surveys on them.
			plan.NoteIdle(ctx, plan.SpareNow(ctx))
			return notes
		}
		if plan.LoopAlive(ctx) {
			return []string{}
		}
	}
	var live []*pyjson.Object
	for _, r := range ctx.GH.ListRuns(config.NightWorkflow, "", 20, false) {
		if py.In(r.Get("status"), LiveRun...) {
			live = append(live, r)
		}
	}
	// A run waiting for the shared subscription to be quiet may wait two hours; it is not on its way
	// to the other subscriptions' work, which `peek` then offers instead.
	waiting := 0
	if plan.QuietWaiting(ctx) {
		waiting = 1
	}
	if len(live)-waiting > look.Held {
		return []string{}
	}
	ctx.Dispatch(nil, false, "auto")
	return []string{"started a night run, as a lane was free: " + look.Reason}
}
