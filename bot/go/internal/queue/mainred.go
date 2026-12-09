package queue

// A bot pull request held because `main` is red on the jobs it is red on (#6048): no CI fix is
// queued and no model run starts, since no change to the pull request can turn a job green that is
// red on `main` too. It carries `bot:main-red` (`config.LabelMainRed`), a label of its own, and its
// record's `main_red` says which jobs, the red run on `main` and the pull request's own red run;
// `events.LiftMainHolds` lifts it once those jobs go green on `main`.

import (
	"sort"
	"strconv"

	"github.com/Jlore-Studios/JackiOh/bot/go/internal/config"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/hctx"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/pyjson"
)

// MainRedKey is the record's hold for a red `main`; MainRedRerunKey the head the lift already ran
// again with no commit, once (`events.LiftMainHolds`): its failed jobs, or its place in the merge
// queue. It is a count of its own, one a head, apart from `ci_reruns` (`CIRerunsLeft`).
const (
	MainRedKey      = "main_red"
	MainRedRerunKey = "main_red_rerun"
)

// MainRedOf is the record's hold for a red `main`, or nil.
func MainRedOf(record *pyjson.Object) *pyjson.Object {
	if record == nil {
		return nil
	}
	held, ok := record.Get(MainRedKey).(*pyjson.Object)
	if !ok || held == nil || !held.Truthy("sha") {
		return nil
	}
	return held
}

// MainRedHolds is the items held for a red `main`, by number.
func MainRedHolds(state *pyjson.Object) []int {
	var out []int
	items := state.Obj("items")
	for _, key := range items.Keys() {
		if MainRedOf(items.Obj(key)) == nil {
			continue
		}
		if n, err := strconv.Atoi(key); err == nil {
			out = append(out, n)
		}
	}
	sort.Ints(out)
	return out
}

// SetMainRed puts `bot:main-red` on a pull request held for a red `main`, or takes it off.
func SetMainRed(ctx *hctx.Context, number int, current map[string]bool, held bool) {
	if held && !current[config.LabelMainRed] {
		ctx.GH.AddLabels(number, []string{config.LabelMainRed})
	} else if !held && current[config.LabelMainRed] {
		ctx.GH.RemoveLabel(number, config.LabelMainRed)
	}
}
