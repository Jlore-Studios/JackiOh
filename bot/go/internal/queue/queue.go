// Package queue is bot/harness/queue.py: the work queue, kept as labels on issues and pull requests
// plus a record in the state file.
//
// `bot:build` on an issue and `bot:revise` on a pull request mean queued; `bot:cross-review` on a
// bot pull request means it waits for a review run; a live label (`config.LiveLabels`) means a run
// holds it; `bot:blocked` means it waits for a person. Only one `bot:` state label is on a thread
// at a time, apart from `bot:pr`, `bot:pr-open` and `bot:merging`.
//
// The prefix is the running bot's (`config.LABEL_PREFIX`; Squishy's is `squishy:build`, #60).
// Beside its queue label, a mode label (Squishy's `squishy:split` and `squishy:split-bot`) says how
// a queued issue is built (`mode_of`). A thread that
// is another bot's (`owner`: its labels on it, or assigned to it) is left alone.
package queue

import (
	"fmt"
	"slices"
	"sort"
	"strconv"
	"strings"

	"github.com/Jlore-Studios/JackiOh/bot/go/internal/asks"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/clock"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/config"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/declined"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/hctx"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/herr"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/identity"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/providers"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/py"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/pyjson"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/state"
)

func cfgOthers(v any) []*identity.Other {
	if v == nil {
		return nil
	}
	return v.([]*identity.Other)
}

type modeLabel struct{ label, mode string }

func modeLabels() []modeLabel {
	var out []modeLabel
	for _, mode := range config.Modes {
		out = append(out, modeLabel{config.LabelPrefix + mode, mode})
	}
	return out
}

func difficultyLabel(lowered string) (string, bool) {
	return config.LabelDifficulty(lowered)
}

func stateItem(s *pyjson.Object, number int) *pyjson.Object { return state.Item(s, number) }

func recordOf(s *pyjson.Object, number int) *pyjson.Object {
	if record := s.Obj("items").Obj(strconv.Itoa(number)); record != nil {
		return record
	}
	return pyjson.New()
}

func numberOf(thread *pyjson.Object) int {
	v, ok := thread.Lookup("number")
	if !ok {
		panic(fmt.Errorf("KeyError: 'number'"))
	}
	return py.MustInt(py.Or(v, 0))
}

func lowered(names map[string]bool) map[string]bool {
	out := make(map[string]bool, len(names))
	for name := range names {
		out[py.Lower(name)] = true
	}
	return out
}

// StateLabels are the queue's: every label that says a run holds the thread (`config.HeldLabels`,
// the retired `bot:working` included), `bot:blocked`, and `bot:waiting-turn` (#2948); a thread
// leaves that state whenever it goes into any other.
var StateLabels = slices.Concat([]string{config.LabelBuild, config.LabelRevise, config.LabelCross},
	config.HeldLabels, []string{config.LabelBlocked, config.LabelWaitingTurn})

func LabelNames(thread *pyjson.Object) map[string]bool {
	names := map[string]bool{}
	for _, label := range thread.List("labels") {
		if o, ok := label.(*pyjson.Object); ok {
			names[py.Str(o.Get("name"))] = true
		}
	}
	return names
}

// SetStateLabel leaves exactly `wanted` (or none) of the queue's state labels on the thread. A pull
// request back in the queue is no longer ready to merge (`ready for merge` comes off); a thread
// that leaves the queue waits for no owner (`bot:waiting` comes off unless it stays queued); one
// that leaves `bot:blocked` waits for no decision (`needs decision` comes off, #2986).
func SetStateLabel(ctx *hctx.Context, number int, current map[string]bool, wanted string) {
	for _, name := range StateLabels {
		if current[name] && name != wanted {
			ctx.GH.RemoveLabel(number, name)
		}
	}
	if current[config.LabelNeedsDecision] && wanted != config.LabelBlocked {
		ctx.GH.RemoveLabel(number, config.LabelNeedsDecision)
	}
	if current[config.LabelWaiting] && wanted != config.LabelBuild && wanted != config.LabelRevise {
		ctx.GH.RemoveLabel(number, config.LabelWaiting)
	}
	if wanted != "" && current[config.LabelReady] {
		ctx.GH.RemoveLabel(number, config.LabelReady)
	}
	if wanted != "" && !current[wanted] {
		ctx.GH.AddLabels(number, []string{wanted})
	}
}

func LiveLabelOn(names map[string]bool) string {
	for _, label := range config.HeldLabels {
		if names[label] {
			return label
		}
	}
	return ""
}

func Merging(ctx *hctx.Context, number int, current map[string]bool) {
	if !current[config.LabelMerging] {
		ctx.GH.AddLabels(number, []string{config.LabelMerging})
	}
}

func NotMerging(ctx *hctx.Context, number int, current map[string]bool) {
	if current[config.LabelMerging] {
		ctx.GH.RemoveLabel(number, config.LabelMerging)
	}
}

// SetWaiting puts `bot:waiting` on an item held for its owner (#2748, section 1), or takes it off:
// the hold (`plan.SyncHolds`) and a handoff (`plan.Handoff`) call it. No other subscription takes
// an item while it waits (`plan.Owning`, `plan.Pairs`).
func SetWaiting(ctx *hctx.Context, number int, current map[string]bool, waiting bool) {
	if waiting && !current[config.LabelWaiting] {
		ctx.GH.AddLabels(number, []string{config.LabelWaiting})
	} else if !waiting && current[config.LabelWaiting] {
		ctx.GH.RemoveLabel(number, config.LabelWaiting)
	}
}

func BranchForIssue(number int) string {
	return fmt.Sprintf("%sissue-%d", config.BranchPrefix, number)
}

// WipBranch is where a cut-off revision of pull request `number` keeps its unfinished work (#317
// part 3): never the pull request's own branch, which would start CI on it.
func WipBranch(number int) string {
	return fmt.Sprintf("%swip/%d", config.BranchPrefix, number)
}

func OpenPullForBranch(ctx *hctx.Context, branch string) *pyjson.Object {
	pulls := ctx.GH.ListPulls("open", branch, 200)
	if len(pulls) > 0 {
		return pulls[0]
	}
	return nil
}

func when(ctx *hctx.Context, s *pyjson.Object) string {
	return providers.WhenFree(ctx.Cfg.Pool, s, ctx.Now(), ctx.Cfg.Timezone, ctx.Cfg.Secrets)
}

func haltNote(ctx *hctx.Context, s *pyjson.Object) string {
	if s.Truthy("halted") {
		return fmt.Sprintf(" The bot is halted, though: `%s start` resumes it.", config.Slash)
	}
	return ""
}

// IsHuman: labelled `human` (whatever its case), `human required` (#793,
// `deliver.Deliverer._needs_person`), or `tracking` (#2748): people's, which the bot never queues,
// plans, builds or splits.
func IsHuman(names map[string]bool) bool {
	low := lowered(names)
	return low[config.LabelHuman] || low[config.LabelHumanRequired] || low[config.LabelTracking]
}

func IsTracking(names map[string]bool) bool {
	return lowered(names)[config.LabelTracking]
}

func KeptBy(names map[string]bool) string {
	low := lowered(names)
	for _, label := range []string{config.LabelHuman, config.LabelHumanRequired, config.LabelTracking} {
		if low[label] {
			return label
		}
	}
	return ""
}

// Owning is what follows another bot's prefix on a label that makes the thread that bot's (#60):
// queue and state labels, pull request, modes and trees; not a stale `planned` or `stuck`.
var Owning = slices.Concat([]string{"build", "revise", "cross-review"}, config.LiveRuns,
	[]string{"working", "blocked", "pr-open", "pr", "merging", "waiting", "waiting-turn", "needs-plan",
		"split", "split-bot", "tree"})

// Owner is the other bot whose thread this is (`config.OTHERS`), or nil: one of its owning labels
// is on it, or it is assigned to that bot's account.
func Owner(thread *pyjson.Object) *identity.Other {
	names := lowered(LabelNames(thread))
	assignees := map[string]bool{}
	for _, a := range thread.List("assignees") {
		if o, ok := a.(*pyjson.Object); ok {
			assignees[py.Lower(py.OrStr(o.Get("login"), ""))] = true
		}
	}
	for _, other := range cfgOthers(config.Others) {
		owns := slices.ContainsFunc(Owning, func(suffix string) bool {
			return names[other.LabelPrefix+suffix]
		})
		if owns || assignees[py.Lower(other.Login)] {
			return other
		}
	}
	return nil
}

func OwnerReply(number int, other *identity.Other) string {
	return fmt.Sprintf("#%d is %s's (@%s): it carries %s's labels or is "+
		"assigned to it, so I leave it alone. Take its `%s…` labels off "+
		"(and unassign @%s) to hand it to me.", number, other.Name, other.Login, other.Name,
		other.LabelPrefix, other.Login)
}

// ModeOf is the first of the bot's modes whose label is on the issue (#60), or "" for a plain build.
func ModeOf(names map[string]bool) string {
	low := lowered(names)
	for _, ml := range modeLabels() {
		if low[ml.label] {
			return ml.mode
		}
	}
	return ""
}

// SetMode leaves exactly `mode`'s label (or none) of the mode labels on the issue; returns the labels after.
func SetMode(ctx *hctx.Context, number int, names map[string]bool, mode string) map[string]bool {
	labels := modeLabels()
	wanted := map[string]bool{}
	isMode := map[string]bool{}
	for _, ml := range labels {
		isMode[ml.label] = true
		if ml.mode == mode {
			wanted[ml.label] = true
		}
	}
	for _, ml := range labels {
		if names[ml.label] && !wanted[ml.label] {
			ctx.GH.RemoveLabel(number, ml.label)
		}
	}
	var missing []string
	for label := range wanted {
		if !names[label] {
			missing = append(missing, label)
		}
	}
	if len(missing) > 0 {
		sort.Strings(missing)
		ctx.GH.AddLabels(number, missing)
	}
	after := map[string]bool{}
	for name := range names {
		if !isMode[name] {
			after[name] = true
		}
	}
	for label := range wanted {
		after[label] = true
	}
	return after
}

var ModeWords = map[string]string{"": "build it",
	"split":     "split it into sub-issues I build",
	"split-bot": "split it into sub-issues the night bot builds"}

func refs(numbers []int) string {
	listed := make([]string, len(numbers))
	for i, n := range numbers {
		listed[i] = fmt.Sprintf("#%d", n)
	}
	return strings.Join(listed, ", ")
}

func HumanReply(number int, names map[string]bool /* = frozenset() */) string {
	low := lowered(names)
	if KeptBy(names) == config.LabelTracking {
		return fmt.Sprintf("#%d is labelled `%s`: a tracker or status issue, which I may comment on "+
			"but never queue, plan or build. Take that label off to hand it to me.", number,
			config.LabelTracking)
	}
	if low[config.LabelHumanRequired] && !low[config.LabelHuman] {
		return fmt.Sprintf("#%d is labelled `%s`: it needs something only a "+
			"person can do (my comment on it says what), so it is people's and I leave it "+
			"alone. Take that label off to hand it back to me.", number, config.LabelHumanRequired)
	}
	return fmt.Sprintf("#%d is labelled `%s`: people do it, so I leave it alone. Take that "+
		"label off to hand it to me.", number, config.LabelHuman)
}

func labelNote(names map[string]bool) string {
	if DifficultyOf(names, "") == "hard" {
		return " It is labelled `difficulty:hard`, so only Opus plans, builds and reviews it."
	}
	return ""
}

func hardest(found []string, fallback string) string {
	best := -1
	for _, d := range found {
		best = max(best, slices.Index(config.Difficulties, d))
	}
	if best < 0 {
		return fallback
	}
	return config.Difficulties[best]
}

func labelled(names map[string]bool) []string {
	var found []string
	for name := range names {
		if d, ok := difficultyLabel(py.Lower(name)); ok {
			found = append(found, d)
		}
	}
	return found
}

// DifficultyOf is the hardest `difficulty:*` label on the thread or `carried`, else `medium`.
func DifficultyOf(names map[string]bool, carried string /* = "" */) string {
	found := labelled(names)
	if d := config.AsDifficulty(carried); d != "" {
		found = append(found, d)
	}
	return hardest(found, config.DefaultDifficulty)
}

func LabelledDifficulty(names map[string]bool) string {
	return hardest(labelled(names), "")
}

// CarriedDifficulty is what the state file carries for a thread's difficulty: its issue's
// (`difficulty`) or the floor the bot raised it to (`difficulty_floor`), the harder.
func CarriedDifficulty(record *pyjson.Object) string {
	var found []string
	for _, key := range []string{"difficulty", "difficulty_floor"} {
		if d := config.AsDifficulty(py.OrStr(record.Get(key), "")); d != "" {
			found = append(found, d)
		}
	}
	return hardest(found, "")
}

// RatingSource is who set the item's difficulty label: `bot` when its record's rating
// (`difficulty_by`) names the label it carries, `person` for any other, "" for none (#317 part 8).
func RatingSource(names map[string]bool, record *pyjson.Object) string {
	label := LabelledDifficulty(names)
	by := record.Obj("difficulty_by")
	// A pre-#2748 rating may say easy, which reads as medium.
	if label != "" && config.AsDifficulty(py.OrStr(by.Get("difficulty"), "")) == label {
		return "bot"
	}
	if label != "" {
		return "person"
	}
	return ""
}

// Rated: a `difficulty:*` label, the bot's rating, or a recorded difficulty. An unrated item counts
// as medium for routing; a medium or strong model rates it when it plans it (#317 part 8).
func Rated(names map[string]bool, record *pyjson.Object) bool {
	return LabelledDifficulty(names) != "" || record.Truthy("difficulty_by") ||
		CarriedDifficulty(record) != ""
}

// QueueBuild queues an issue for building and returns the reply line. `ask` is the comment that
// asked, kept on the queued record (`asks`). `mode` is one of the bot's modes, "" for a plain
// build (mode labels come off), or nil to leave them.
func QueueBuild(ctx *hctx.Context, number int, by string, force bool /* = False */, labelPresent bool /* = False */, ask *asks.Ask /* = None */, mode *string /* = None */) string {
	issue := ctx.GH.GetIssue(number)
	if issue.Has("pull_request") {
		if mode != nil && *mode != "" {
			return fmt.Sprintf("`%s` works on an issue; on a pull request, ask for a revision.", *mode)
		}
		return QueueRevise(ctx, number, by, force, "request", labelPresent, nil, ask)
	}
	if issue.Get("state") != "open" {
		return fmt.Sprintf("#%d is closed, so there is nothing to build. Reopen it first.", number)
	}
	names := LabelNames(issue)
	if IsHuman(names) {
		return HumanReply(number, names)
	}
	labelBuild := config.LabelBuild
	if other := Owner(issue); other != nil {
		if labelPresent && names[labelBuild] {
			ctx.GH.RemoveLabel(number, labelBuild)
		}
		return OwnerReply(number, other)
	}
	modes := config.Modes
	if mode != nil && *mode != "" && !slices.Contains(modes, *mode) {
		mine := ""
		if len(modes) > 0 {
			quoted := make([]string, len(modes))
			for i, m := range modes {
				quoted[i] = "`" + m + "`"
			}
			mine = fmt.Sprintf(" Mine: %s.", strings.Join(quoted, ", "))
		}
		return fmt.Sprintf("I have no `%s` mode.", *mode) + mine
	}
	if mode != nil && *mode != "" && names[config.LabelPROpen] &&
		OpenPullForBranch(ctx, BranchForIssue(number)) != nil {
		return fmt.Sprintf("#%d has a pull request of mine open already, so I will not %s"+
			" over it: `%s rebuild` closes it and builds again, or comment on the pull "+
			"request to change it.", number, ModeWords[*mode], config.Slash)
	}
	if mode != nil && len(modes) > 0 {
		names = SetMode(ctx, number, names, *mode)
	}
	words, ok := ModeWords[ModeOf(names)]
	if !ok {
		words = "build it"
	}
	if labelSuggestion := config.LabelSuggestion; names[labelSuggestion] {
		// A person queued one of my suggestions, which is their yes (#664). Its record remembers it was
		// one, so it is logged if it comes to nothing (#797) and joins the log the judge reads
		// (`declined.Approved`); queued by the bot it had no one's vote (`plan.AutoApprove`).
		ctx.GH.RemoveLabel(number, labelSuggestion)
		ctx.Store.Update(func(s *pyjson.Object) any {
			stateItem(s, number).Set("suggestion", true)
			declined.Approved(s, number, py.OrStr(issue.Get("title"), ""), by,
				strings.EqualFold(by, strings.TrimLeft(ctx.Cfg.BotLogin, "@")), clock.ISO(ctx.Now()))
			return nil
		}, fmt.Sprintf("suggestion #%d approved", number))
	}
	if config.IsLive(names) {
		pending(ctx, number, by, ask)
		return fmt.Sprintf("I am working on #%d right now. When this run ends I go round once more "+
			"with your comment.", number)
	}
	if names[config.LabelPROpen] {
		if pull := OpenPullForBranch(ctx, BranchForIssue(number)); pull != nil {
			SetStateLabel(ctx, number, names, "")
			return QueueRevise(ctx, numberOf(pull), by, force, "request", false, nil, ask)
		}
	}
	SetStateLabel(ctx, number, names, labelBuild)
	s := ctx.Store.Update(func(s *pyjson.Object) any {
		queued(s, number, "build", by, force, ctx, ask)
		return nil
	}, fmt.Sprintf("queue #%d", number))
	if force {
		return startNow(ctx, number, "build", fmt.Sprintf("Queued #%d", number)) + haltNote(ctx, s) +
			labelNote(names)
	}
	return fmt.Sprintf("Queued #%d; I will %s %s.%s%s", number, words, when(ctx, s), haltNote(ctx, s),
		labelNote(names))
}

// MergeTitle is the squash commit's title: the pull request's, as GitHub writes it for several
// commits. Without it a one-commit pull request lands under "bot: build pass 1 for #85".
func MergeTitle(pull *pyjson.Object, method string) string {
	title := py.Strip(py.OrStr(pull.Get("title"), ""))
	if method != "squash" || title == "" {
		return ""
	}
	return fmt.Sprintf("%s (#%s)", title, py.Str(pull.Get("number")))
}

// HoldMerge keeps a pull request from merging: auto-merge off, out of `main`'s merge queue, and
// `bot:merging` off (#2748). A queued pull request has no auto-merge left to turn off (REST
// `auto_merge` reads null once it is in the queue), so only the dequeue stops it.
func HoldMerge(ctx *hctx.Context, pull *pyjson.Object) {
	if number := py.MustInt(py.Or(pull.Get("number"), 0)); number != 0 {
		NotMerging(ctx, number, LabelNames(pull))
	}
	node := pull.Get("node_id")
	if !pyjson.Truthy(node) {
		return
	}
	var actions []func(string)
	if pull.Truthy("auto_merge") {
		actions = append(actions, ctx.GH.DisableAutoMerge)
	}
	for _, action := range append(actions, ctx.GH.Dequeue) {
		herr.Catch[*herr.GitHubError](func() { action(py.Str(node)) }) // nothing to turn off, or not in the queue
	}
}

// RequeueCleared puts a bot pull request back in `main`'s merge queue when the queue took its
// cleared head out and no failed build says why (`events.on_queue_ci` never heard): it conflicted
// with a pull request ahead that then failed, or its checks ran past the queue's timeout. Only when
// the queue's removal is the last thing that touched its auto-merge, once per commit `main` is at.
// The housekeeping pass calls it. Returns a note, or "".
func RequeueCleared(ctx *hctx.Context, pull *pyjson.Object, record *pyjson.Object) string {
	head := py.OrStr(pull.Obj("head").Get("sha"), "")
	node := py.OrStr(pull.Get("node_id"), "")
	names := LabelNames(pull)
	if pull.Truthy("auto_merge") || pull.Get("state") != "open" || node == "" ||
		pull.Get("mergeable_state") == "dirty" || Cleared(record).Get("sha") != head ||
		names[config.LabelReady] || names[config.LabelPersonMerges] ||
		record.Truthy("stop_requested") {
		return ""
	}
	removal := ctx.GH.QueueRemoval(node)
	if removal == nil || (removal["type"] == "User" &&
		py.Lower(removal["actor"]) != py.Lower(ctx.Cfg.BotLogin)) {
		return ""
	}
	main := ctx.GH.BranchSHA(ctx.Cfg.DefaultBranch)
	tried := record.Obj("requeued").Copy()
	if tried.Get(head) == main {
		return ""
	}
	ctx.GH.EnableAutoMerge(node, ctx.Cfg.MergeMethod, head, MergeTitle(pull, ctx.Cfg.MergeMethod))
	number := numberOf(pull)
	Merging(ctx, number, names)
	tried.Set(head, main)
	ctx.Store.Update(func(s *pyjson.Object) any {
		stateItem(s, number).Set("requeued", tried)
		return nil
	}, fmt.Sprintf("requeue #%d", number))
	reason := removal["reason"]
	if reason == "" {
		reason = "no reason"
	}
	return fmt.Sprintf("#%d: back in the merge queue (taken out: %s)", number, reason)
}

// CIRerunsLeft is how many more times CI may run again with no commit on the head a CI fix is for
// (`ci_sha`), out of `allowed` (`ci_reruns`, #2948), counted by head.
func CIRerunsLeft(record *pyjson.Object, allowed int) int {
	sha := py.OrStr(record.Get("ci_sha"), "")
	return max(0, allowed-py.MustInt(py.Or(record.Obj("ci_reruns").Get(sha), 0)))
}

func QueueRevise(ctx *hctx.Context, number int, by string, force bool /* = False */, source string /* = "request" */, labelPresent bool /* = False */, extra *pyjson.Object /* = None */, ask *asks.Ask /* = None */) string {
	pull := ctx.GH.GetPull(number)
	if pull.Get("state") != "open" {
		return fmt.Sprintf("#%d is not open, so I will not change it.", number)
	}
	if IsHuman(LabelNames(pull)) {
		return HumanReply(number, LabelNames(pull))
	}
	headRepo := pull.Obj("head").Obj("repo").Get("full_name")
	if headRepo != ctx.Cfg.Repo {
		return fmt.Sprintf("#%d comes from a fork; I can only push to branches in %s.", number,
			ctx.Cfg.Repo)
	}
	names := LabelNames(pull)
	waits := OwnReviewWaits(recordOf(ctx.Store.Load(), number))
	if config.IsLive(names) && !waits {
		pending(ctx, number, by, ask)
		return fmt.Sprintf("I am revising #%d right now. When this run ends I go round once more "+
			"with your comment.", number)
	}
	if waits {
		// Its own review run has not started (#2748): the revision goes first and chains an own review run.
		ctx.Store.Update(func(s *pyjson.Object) any {
			stateItem(s, number).Pop(OwnReviewKey)
			return nil
		}, fmt.Sprintf("own review #%d gives way", number))
	}
	SetStateLabel(ctx, number, names, config.LabelRevise)
	botPR := names[config.LabelPR]
	if botPR {
		HoldMerge(ctx, pull)
	}
	change := func(s *pyjson.Object) any {
		queued(s, number, "revise", by, force, ctx, ask)
		record := stateItem(s, number)
		record.Set("source", source)
		if extra != nil {
			record.Update(extra)
		}
		return nil
	}
	s := ctx.Store.Update(change, fmt.Sprintf("queue revise #%d", number))
	held := ""
	if botPR {
		held = " Auto-merge is off until the revision lands."
	}
	if force {
		return startNow(ctx, number, "revise", fmt.Sprintf("Queued a revision of #%d", number)) +
			held + haltNote(ctx, s) + labelNote(names)
	}
	return fmt.Sprintf("Queued a revision of #%d; I will do it %s.%s%s%s", number, when(ctx, s), held,
		haltNote(ctx, s), labelNote(names))
}

// QueueReview queues a review run of a bot pull request's head, and no revision (`/harness
// review`, #317 part 10): with `floor` it waits for a reviewer of that tier or stronger.
func QueueReview(ctx *hctx.Context, number int, by string, floor string /* = "" */, notes string /* = "" */, ask *asks.Ask /* = None */) string {
	pull := ctx.GH.GetPull(number)
	names := LabelNames(pull)
	if pull.Get("state") != "open" {
		return fmt.Sprintf("#%d is not open, so there is nothing to review.", number)
	}
	if IsHuman(names) {
		return HumanReply(number, names)
	}
	if !names[config.LabelPR] {
		return fmt.Sprintf("#%d is not a pull request I opened; review runs are for mine only.", number)
	}
	waits := OwnReviewWaits(recordOf(ctx.Store.Load(), number))
	if config.IsLive(names) && !waits {
		pending(ctx, number, by, ask)
		return fmt.Sprintf("I am working on #%d right now. When this run ends I go round once more "+
			"with your comment.", number)
	}
	if waits {
		// Its own review run has not started (#2748): the review asked for takes its place.
		ctx.Store.Update(func(s *pyjson.Object) any {
			stateItem(s, number).Pop(OwnReviewKey)
			return nil
		}, fmt.Sprintf("own review #%d gives way", number))
	}
	SetStateLabel(ctx, number, names, config.LabelCross)

	change := func(s *pyjson.Object) any {
		record := stateItem(s, number)
		record.Set("queued_at", clock.ISO(ctx.Now())).Set("requested_by", by).
			Set("review_floor", floor).Set("review_notes", py.SliceTo(notes, 2000)).
			Set("stop_requested", false).Set("pending_request", false)
		asks.Note(record, ask)
		return nil
	}
	s := ctx.Store.Update(change, fmt.Sprintf("queue review #%d", number))
	tier := ""
	if floor != "" {
		tier = fmt.Sprintf(", by a %s model or stronger", floor)
	}
	return fmt.Sprintf("Queued a review run of #%d%s; I will do it %s.", number, tier, when(ctx, s))
}

// startNow starts a forced run. If GitHub refuses, the item stays queued and forced; the next
// hourly run starts it.
func startNow(ctx *hctx.Context, number int, mode string, queued string) string {
	if exc, ok := herr.Catch[*herr.GitHubError](func() { ctx.Dispatch(&number, true, mode) }); ok {
		return fmt.Sprintf("%s, but starting a run now failed (%s). It stays forced, so "+
			"the next hourly run starts it.", queued, py.SliceTo(exc.Error(), 200))
	}
	return fmt.Sprintf("%s and started a run now (`--force`).", queued)
}

// queued is a fresh request: it clears a stop, the failure and interruption counts and any pending
// note, and keeps `ci_fixes` (only a person's `forget` clears it).
func queued(s *pyjson.Object, number int, kind string, by string, force bool, ctx *hctx.Context, ask *asks.Ask /* = None */) {
	record := stateItem(s, number)
	record.Set("kind", kind).Set("queued_at", clock.ISO(ctx.Now())).Set("requested_by", by).
		Set("forced", force).Set("stop_requested", false).Set("failures", 0).
		Set("interruptions", 0).Set("pending_request", false)
	asks.Note(record, ask)
}

func pending(ctx *hctx.Context, number int, by string, ask *asks.Ask /* = None */) {
	change := func(s *pyjson.Object) any {
		record := stateItem(s, number)
		record.Set("pending_request", true).Set("pending_by", by).Set("pending_at", clock.ISO(ctx.Now()))
		asks.Note(record, ask)
		return nil
	}
	ctx.Store.Update(change, fmt.Sprintf("pending #%d", number))
}

// Stop takes a thread out of the queue. A run that holds it keeps its live label until it has
// stopped, so a request made meanwhile waits for that run.
func Stop(ctx *hctx.Context, number int, by string) string {
	thread := ctx.GH.GetIssue(number)
	names := LabelNames(thread)
	working := config.IsLive(names)
	// A pull request whose own review run has not started (#2748) carries `bot:reviewing` with no run
	// behind it: it leaves the queue, and its reservation goes.
	reserved := OwnReviewWaits(recordOf(ctx.Store.Load(), number))
	if reserved {
		working = false
		SetStateLabel(ctx, number, names, "")
	} else {
		SetStateLabel(ctx, number, names, LiveLabelOn(names))
	}
	if thread.Has("pull_request") && names[config.LabelPR] {
		herr.Catch[*herr.GitHubError](func() { HoldMerge(ctx, ctx.GH.GetPull(number)) })
	}
	var dropped []string
	change := func(s *pyjson.Object) any {
		record := stateItem(s, number)
		record.Set("stop_requested", true).Set("stopped_by", by).Set("stopped_at", clock.ISO(ctx.Now())).
			Set("forced", false).Set("pending_request", false)
		record.Pop("hold")         // out of the queue, it waits for no owner (its `bot:waiting` is off)
		record.Pop(BuildNextKey)   // nor keeps its planner's lane for a build (#2903)
		record.Pop(WaitingTurnKey) // nor waits its turn behind another pull request (#2948)
		record.Pop(TurnKey)
		record.Pop(FileWaitKey) // nor behind work that edits the same files (#6085)
		if reserved {
			record.Pop(OwnReviewKey)
		}
		// Asks still waiting will never be answered; a run's own are settled when it stops.
		dropped = asks.PopWaiting(record)
		return nil
	}
	ctx.Store.Update(change, fmt.Sprintf("stop #%d", number))
	asks.React(ctx.GH, dropped, asks.NoAnswer)
	if working {
		return fmt.Sprintf("Stopping work on #%d; the run gives up at its next checkpoint.", number)
	}
	return fmt.Sprintf("#%d is out of the queue.", number)
}
