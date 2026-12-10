package plan

// Waiting behind work that edits the same files (#6085; `queue/behind.go` has the record).
//
// Sibling issues that edit the same files used to be built side by side: each then met the others in its
// final check (`work.Worker.finalCheck`), waited its turn and paid for a conflict revision. So the planner
// looks before the build. When a planned item is about to be given to a builder (`WaitBehind`, in `Make`), its
// plan's **Files to touch** table (`issueplan.FilesToTouch`) is compared with the files each open bot pull
// request changes and with the tables of the items being built now (`WorkAhead`). On a shared path the item is
// not built: its record holds `file_wait`, one comment names what it waits behind, and no lane is held. Every
// plan then looks again (`SyncBehind`): it starts once nothing ahead of it shares a path any more, or once it
// has waited `hold_minutes`, the bound a pull request waiting its turn has. That bound is the item's whole
// wait: one held again later waits only what is left of it.
//
// A path a resolver takes (`resolvers`) is no overlap: the harness settles that conflict with no model. The
// table is a plan, not the diff, so the final check stays as the backstop, and what it finds still waits its
// turn (`queue/turn.go`). An item forced, a fullsend part, a mode's build, work already begun and a build that
// plans first in its own run (it has no table yet) are never held, and `hold_minutes` 0 holds nothing.

import (
	"fmt"
	"slices"
	"strconv"
	"strings"
	"time"

	"github.com/Jlore-Studios/JackiOh/bot/go/internal/clock"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/config"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/git"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/hctx"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/herr"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/issueplan"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/py"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/pyjson"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/queue"
	hstate "github.com/Jlore-Studios/JackiOh/bot/go/internal/state"
)

// AheadPulls is how many open pull requests the planner lists to find the bots' own.
var AheadPulls = 200

// AheadFiles is how many of a pull request's changed files the planner reads. One that changes more is
// compared by its first `AheadFiles`: the final check still sees the rest.
var AheadFiles = 300

// SharedShown is how many shared paths a wait's comment and its line in the status issue name.
var SharedShown = 3

// Ahead is work a build about to start is compared with: an open bot pull request with the files it changes,
// or an item being built now with the paths of its plan's table. `Item` is the item it builds.
type Ahead struct {
	Number int
	Pull   bool
	Item   int
	Paths  []string
}

// aheadWork reads the work ahead once for a plan, however many items are compared with it.
type aheadWork struct {
	read  bool
	found []Ahead
}

func (x *aheadWork) of(ctx *hctx.Context, state *pyjson.Object, lanes *Lanes) []Ahead {
	if !x.read {
		x.found, x.read = WorkAhead(ctx, state, lanes), true
	}
	return x.found
}

// WorkAhead is the work a build about to start could collide with: every open bot pull request into the
// default branch, but one a person merges (`queue.PersonMerges`, which no other waits behind either) and one
// handed to a person (`queue.ArchivedOf`), and every item a run is building now (`lanes`) for a pull request of
// its own. It raises what GitHub raises: a plan that cannot read them holds nothing.
func WorkAhead(ctx *hctx.Context, state *pyjson.Object, lanes *Lanes) []Ahead {
	found := []Ahead{}
	for _, pull := range ctx.GH.ListPulls("open", "", AheadPulls) {
		number := py.MustInt(py.Or(pull.Get("number"), 0))
		names := queue.LabelNames(pull)
		if number == 0 || !names[config.LabelPR] || queue.PersonMerges(names) ||
			!pyjson.Equal(pull.Obj("base").Get("ref"), ctx.Cfg.DefaultBranch) ||
			queue.ArchivedOf(recordOf(state, strconv.Itoa(number))) != nil {
			continue
		}
		found = append(found, Ahead{Number: number, Pull: true, Item: queue.OwnerItem(state, number),
			Paths: ctx.GH.PullFiles(number, AheadFiles)})
	}
	building := []int{}
	for number := range lanes.Held {
		building = append(building, number)
	}
	slices.Sort(building)
	for _, number := range building {
		record := recordOf(state, strconv.Itoa(number))
		// A lane kept for a run that has not started (`Reserved`, `Builds`, `Turns`) builds nothing yet, a
		// survey's lane is under 0, and a fullsend part lands on its tree's branch, where its tree reconciles it.
		if number <= 0 || lanes.Planning[number] || lanes.Reserved[number] || lanes.Builds[number] ||
			lanes.Turns[number] || !eqStr(record.Get("kind"), "build") || !eqStr(record.Get("action"), "build") ||
			queue.IsPart(record) {
			continue
		}
		if paths := tableOf(ctx, number); len(paths) > 0 {
			found = append(found, Ahead{Number: number, Item: number, Paths: paths})
		}
	}
	return found
}

// tableOf is the paths of item `number`'s **Files to touch** table, as its description has it now.
func tableOf(ctx *hctx.Context, number int) []string {
	body := py.OrStr(ctx.GH.GetIssue(number).Get("body"), "")
	return issueplan.FilesToTouch(issueplan.PlanOf(body))
}

// Touches is `paths` less those a resolver takes (`resolvers`): a conflict there is settled by the harness
// before any model sees it, so it is no reason to wait.
func Touches(cfg *config.Config, paths []string) []string {
	return filter(paths, func(p string) bool {
		return !slices.ContainsFunc(cfg.Resolvers, func(r *config.Resolver) bool {
			return git.Normalise(r.Path) == git.Normalise(p)
		})
	})
}

// SharedPaths is the paths of `mine` that `theirs` names too: the same file, or a file under a directory the
// other names (a path that ends in `/`). Case and a leading `./` never matter (`git.Normalise`).
func SharedPaths(mine, theirs []string) []string {
	var shared []string
	for _, a := range mine {
		if slices.ContainsFunc(theirs, func(b string) bool { return samePath(a, b) }) && !slices.Contains(shared, a) {
			shared = append(shared, a)
		}
	}
	return shared
}

func samePath(a, b string) bool {
	if strings.TrimSpace(a) == "" || strings.TrimSpace(b) == "" {
		return false
	}
	na, nb := git.Normalise(a), git.Normalise(b)
	return na == nb || (strings.HasSuffix(a, "/") && strings.HasPrefix(nb, na+"/")) ||
		(strings.HasSuffix(b, "/") && strings.HasPrefix(na, nb+"/"))
}

// overlapping is the work ahead of item `number` that shares a path with its table, and those paths.
func overlapping(ctx *hctx.Context, state *pyjson.Object, lanes *Lanes, number int, ahead *aheadWork) ([]Ahead, []string) {
	mine := Touches(ctx.Cfg, tableOf(ctx, number))
	if len(mine) == 0 {
		return nil, nil
	}
	var behind []Ahead
	var paths []string
	for _, other := range ahead.of(ctx, state, lanes) {
		if other.Number == number || other.Item == number {
			continue
		}
		shared := SharedPaths(mine, other.Paths)
		if len(shared) == 0 {
			continue
		}
		behind = append(behind, other)
		for _, p := range shared {
			if !slices.Contains(paths, p) {
				paths = append(paths, p)
			}
		}
	}
	return behind, paths
}

// startsFresh is: giving `c` to `a` starts a plain build from a written plan, the one case that waits behind
// work that edits the same files.
func startsFresh(c *queue.Candidate, a *Assignment) bool {
	return c.Kind == "build" && a.Action == "build" && a.Plan == nil && c.Planned && !queue.NeedsPlan(c) &&
		c.Mode == "" && !c.Part && !c.Continues && !c.Forced
}

// WaitBehind keeps candidate `c`, about to be given to a builder (`a`), unbuilt when its plan's table shares a
// path with work ahead of it, and says so; "" when it may start. Its record's `file_wait` takes what it waits
// behind, the shared paths and the bound (`hold_minutes` from its first wait), the lane its planner kept for
// its build is given up (`queue.BuildNextKey`), and the first time it waits one comment says what for.
func WaitBehind(ctx *hctx.Context, c *queue.Candidate, a *Assignment, lanes *Lanes, force bool, ahead *aheadWork) string {
	if !ctx.Cfg.Holds() || force || !startsFresh(c, a) {
		return ""
	}
	state := ctx.Store.Load()
	now := ctx.Now()
	kept := queue.FileWaitOf(recordOf(state, strconv.Itoa(c.Number)))
	since, ends := now, now.Add(time.Duration(ctx.Cfg.HoldMinutes)*time.Minute)
	if kept != nil {
		since, ends = clock.ParseISOValue(kept.Get("since")), clock.ParseISOValue(kept.Get("ends"))
		if ends.IsZero() || !now.Before(ends) {
			return "" // it has waited its whole bound already
		}
	}
	var behind []Ahead
	var paths []string
	if _, failed := herr.Catch[*herr.GitHubError](func() {
		behind, paths = overlapping(ctx, state, lanes, c.Number, ahead)
	}); failed || len(behind) == 0 {
		return ""
	}
	entry := fileWait(since, ends, behind, paths)
	ctx.Store.Update(func(s *pyjson.Object) any {
		record := hstate.Item(s, c.Number)
		record.Set(queue.FileWaitKey, entry)
		record.Pop(queue.BuildNextKey) // it holds no lane while it waits
		return nil
	}, fmt.Sprintf("#%d waits behind %s", c.Number, refsOf(queue.Behind(entry))))
	if kept == nil || kept.Truthy("lifted") {
		ctx.GH.CreateComment(c.Number, fmt.Sprintf("⏸️ **Not built yet: %s the same files.** This item's plan "+
			"would touch %s, and so %s. Built side by side they would collide and one would need a conflict "+
			"revision, so this one starts once nothing ahead of it shares a file with it any more, or at %s at "+
			"the latest (`hold_minutes`). It holds no lane meanwhile.", aheadText(behind), pathsText(paths),
			map[bool]string{true: "does that work", false: "do those"}[len(behind) == 1], Clock(ctx, ends)))
	}
	return fmt.Sprintf("#%d: not built yet, %s", c.Number, BehindLine(ctx, entry))
}

func fileWait(since, ends time.Time, behind []Ahead, paths []string) *pyjson.Object {
	numbers, building := []any{}, []any{}
	for _, other := range behind {
		numbers = append(numbers, other.Number)
		if !other.Pull {
			building = append(building, other.Number)
		}
	}
	return pyjson.New("since", clock.ISO(since), "ends", clock.ISO(ends), "behind", numbers,
		"building", building, "paths", pyjson.ListOf(paths))
}

// aheadText is what an item waits behind, with its verb: "#40 edits", "#12 (being built now) and #40 edit".
func aheadText(behind []Ahead) string {
	parts := make([]string, len(behind))
	for i, other := range behind {
		parts[i] = "#" + strconv.Itoa(other.Number)
		if !other.Pull {
			parts[i] += " (being built now)"
		}
	}
	verb := "edit"
	if len(parts) == 1 {
		verb = "edits"
	}
	return joinAnd(parts) + " " + verb
}

func joinAnd(parts []string) string {
	if len(parts) < 2 {
		return strings.Join(parts, "")
	}
	return strings.Join(parts[:len(parts)-1], ", ") + " and " + parts[len(parts)-1]
}

// pathsText is the first `SharedShown` paths in backticks, and how many more.
func pathsText(paths []string) string {
	shown := make([]string, 0, SharedShown)
	for _, p := range paths[:min(len(paths), SharedShown)] {
		shown = append(shown, "`"+p+"`")
	}
	text := strings.Join(shown, ", ")
	if more := len(paths) - len(shown); more > 0 {
		text += fmt.Sprintf(" and %d more", more)
	}
	return text
}

// BehindLine is a waiting item's line in the queue's waiting and in the planner's notes: "waits behind #40,
// which edits the same files (`a/b.rs`), until 03:10 at most".
func BehindLine(ctx *hctx.Context, wait *pyjson.Object) string {
	which := "which edits"
	if len(queue.Behind(wait)) != 1 {
		which = "which edit"
	}
	return fmt.Sprintf("waits behind %s, %s the same files%s", aheadRefs(wait), which, sharedUntil(ctx, wait))
}

// BehindWhat is the same for the status issue, whose line has said the rest: "behind #40 (`a/b.rs`), until
// 03:10 at most".
func BehindWhat(ctx *hctx.Context, wait *pyjson.Object) string {
	return "behind " + aheadRefs(wait) + sharedUntil(ctx, wait)
}

// aheadRefs is what a wait is behind, an item a run is building marked as such: "#12 (being built now) and
// #40".
func aheadRefs(wait *pyjson.Object) string {
	numbers := queue.Behind(wait)
	slices.Sort(numbers)
	building := pyjson.List(wait.Get("building"))
	parts := make([]string, len(numbers))
	for i, number := range numbers {
		parts[i] = "#" + strconv.Itoa(number)
		if slices.ContainsFunc(building, func(b any) bool { return pyjson.Equal(b, number) }) {
			parts[i] += " (being built now)"
		}
	}
	return joinAnd(parts)
}

// sharedUntil is a wait's shared paths and its bound: " (`a/b.rs`), until 03:10 at most".
func sharedUntil(ctx *hctx.Context, wait *pyjson.Object) string {
	text := ""
	if paths := pyjson.Strings(wait.Get("paths")); len(paths) > 0 {
		text += " (" + pathsText(paths) + ")"
	}
	if ends := clock.ParseISOValue(wait.Get("ends")); !ends.IsZero() {
		text += ", until " + Clock(ctx, ends) + " at most"
	}
	return text
}

// BehindNote is those of `numbers` that wait behind work that edits the same files now, for the planner's
// reason when it starts nothing: "#4 behind #40 (`a/b.rs`), until 03:10 at most; #9 behind #41".
func BehindNote(ctx *hctx.Context, state *pyjson.Object, numbers []int) string {
	var parts []string
	for _, number := range numbers {
		if record := recordOf(state, strconv.Itoa(number)); queue.FileWaiting(record, ctx.Now()) {
			parts = append(parts, fmt.Sprintf("#%d %s", number, BehindWhat(ctx, queue.FileWaitOf(record))))
		}
	}
	return strings.Join(parts, "; ")
}

func numbersOf(q []*queue.Candidate) []int {
	var numbers []int
	for _, c := range q {
		if c.Kind == "build" && !slices.Contains(numbers, c.Number) {
			numbers = append(numbers, c.Number)
		}
	}
	slices.Sort(numbers)
	return numbers
}

// liftFileWait ends the record's wait, keeping its entry so the bound it has used is not given again.
func liftFileWait(record *pyjson.Object, why string, at time.Time) {
	if wait := queue.FileWaitOf(record); wait != nil && !wait.Truthy("lifted") {
		wait.Set("lifted", true).Set("lifted_at", clock.ISO(at)).Set("why", py.SliceTo(why, 300))
	}
}

// SyncBehind looks again at every item that waits behind work that edits the same files, in every plan: one
// closed or taken out of the queue meanwhile waits no more, one that has waited `hold_minutes` goes ahead
// anyway, one that nothing ahead of it shares a path with any more may start, and one that still waits has what
// it waits behind kept current. One GitHub would not show this time is looked at again by the next plan.
func SyncBehind(ctx *hctx.Context, state *pyjson.Object, lanes *Lanes) []string {
	notes := []string{}
	ahead := &aheadWork{}
	for _, number := range queue.FileWaits(state) {
		var note string
		if exc, failed := herr.Catch[*herr.GitHubError](func() {
			note = syncBehind(ctx, state, lanes, number, ahead)
		}); failed {
			note = fmt.Sprintf("#%d: could not see what it waits behind (%s)", number, py.SliceTo(exc.Error(), 200))
		}
		if note != "" {
			notes = append(notes, note)
		}
	}
	return notes
}

func syncBehind(ctx *hctx.Context, state *pyjson.Object, lanes *Lanes, number int, ahead *aheadWork) string {
	wait := queue.FileWaitOf(recordOf(state, strconv.Itoa(number)))
	lift := func(why string) string {
		ctx.Store.Update(func(s *pyjson.Object) any {
			liftFileWait(hstate.Item(s, number), why, ctx.Now())
			return nil
		}, fmt.Sprintf("#%d waits behind nothing", number))
		return fmt.Sprintf("#%d: %s", number, why)
	}
	thread := ctx.GH.GetIssue(number)
	if !eqStr(thread.Get("state"), "open") {
		return lift("it closed, so it waits behind nothing")
	}
	if names := queue.LabelNames(thread); !names[config.LabelBuild] || queue.IsHuman(names) {
		return lift("it is not queued to build any more, so it waits behind nothing")
	}
	was := queue.Behind(wait)
	if ends := clock.ParseISOValue(wait.Get("ends")); ends.IsZero() || !ctx.Now().Before(ends) {
		return lift(fmt.Sprintf("it waited %d minutes behind %s, the most an item waits for files it shares "+
			"(`hold_minutes`), so it is built anyway", ctx.Cfg.HoldMinutes, refsOf(was)))
	}
	behind, paths := overlapping(ctx, state, lanes, number, ahead)
	if len(behind) == 0 {
		return lift(fmt.Sprintf("%s, which it waited behind, no longer %s a file with it, so it may be built",
			refsOf(was), map[bool]string{true: "shares", false: "share"}[len(was) == 1]))
	}
	entry := fileWait(clock.ParseISOValue(wait.Get("since")), clock.ParseISOValue(wait.Get("ends")), behind, paths)
	if pyjson.Equal(entry, wait) {
		return ""
	}
	ctx.Store.Update(func(s *pyjson.Object) any {
		hstate.Item(s, number).Set(queue.FileWaitKey, entry)
		return nil
	}, fmt.Sprintf("#%d waits behind %s", number, refsOf(queue.Behind(entry))))
	return fmt.Sprintf("#%d: now %s", number, BehindLine(ctx, entry))
}
