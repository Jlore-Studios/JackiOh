package queue

// The planner's lane (#2903; `own_review_run`).
//
// An item's plan, its build (run 1) and its own review run (run 2) go on one lane with one model.
// A planning run of an item that will be built takes a lane of its own subscription when it has
// room (`plan.InLanePlanners`), rather than the planning lane: its record marks it (`InLaneKey`),
// so it holds that lane as a build does (`plan.ReadLanes`). Its delivery hands the lane to the
// item's build: the issue's record holds the reservation (`build_next`): the subscription and model
// that planned it, since when, until when the lane stays reserved (`own_review_reserve_minutes`),
// and the run that planned it. Until then the lane counts as held for that subscription, and its
// build takes it (`Lanes.Without`), on the planner's model (`plan.Assign`, `planned_model`); the
// build's claim drops the reservation. The item stays queued by `bot:build`. When its subscription
// cannot start the build, the hold and handoff go as for any owned item (`plan.Owning`), and a
// handoff or release drops it (`plan.Release`).

import (
	"time"

	"github.com/Jlore-Studios/JackiOh/bot/go/internal/clock"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/py"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/pyjson"
)

var BuildNextKey = "build_next"

// InLaneKey marks a planning run that holds a lane of its own subscription, not the planning lane.
var InLaneKey = "in_lane"

// PlanModelKey is the model whose planning run wrote the plan: its subscription builds on it, and
// its own review run reviews on it (#2903).
var PlanModelKey = "planned_model"

func BuildNextOf(record *pyjson.Object) *pyjson.Object {
	found, ok := record.Get(BuildNextKey).(*pyjson.Object)
	if !ok || found == nil || !found.Truthy("provider") {
		return nil
	}
	return found
}

// BuildReserved is: the planner's lane is still reserved for the build at `now`: not run out
// (`until`), and the item not held for its owner instead (`hold`), as `OwnReviewReserved` reads.
func BuildReserved(record *pyjson.Object, now time.Time) bool {
	found := BuildNextOf(record)
	if found == nil {
		return false
	}
	if hold := record.Obj("hold"); hold != nil && !hold.Truthy("lifted") && hold.Truthy("owner") {
		return false
	}
	until := clock.ParseISOValue(found.Get("until"))
	return !until.IsZero() && now.Before(until)
}

// PlanningPool is: the run is a planning run on the planning lane (`plan_lanes`), which takes none
// of its subscription's lanes.
func PlanningPool(record *pyjson.Object) bool {
	return record.Get("action") == "plan" && !record.Truthy(InLaneKey)
}

func BuildsNext(s *pyjson.Object) []int {
	items := s.Obj("items")
	var out []int
	for _, key := range items.Keys() {
		if !py.IsDecimal(key) {
			continue
		}
		if record, ok := items.Get(key).(*pyjson.Object); ok && BuildNextOf(record) != nil {
			out = append(out, py.MustInt(key))
		}
	}
	return out
}
