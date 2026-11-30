package queue

// The own review run (#2748; `own_review_run`).
//
// A run that changes code builds it and runs the checks; its deliver opens or pushes the pull
// request and hands its lane to the change's own review run: a second run on the same
// subscription, which reviews in fresh adversarial sessions, fixes what they find and approves it.
// Between the two the pull request's record holds the reservation (`own_review`): the subscription
// it is for, since when, until when its lane stays reserved, the head run 1 pushed and the checks
// it ran. The pull request carries `bot:reviewing` until the review run delivers. The reservation
// is queued in the state file, as an after-merge spot-check is, since the live label keeps it out
// of every label's list (`Candidates`); `claimed` marks the run that took it up.

import (
	"time"

	"github.com/Jlore-Studios/JackiOh/bot/go/internal/clock"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/py"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/pyjson"
)

var OwnReviewKey = "own_review"

func OwnReviewOf(record *pyjson.Object) *pyjson.Object {
	found, ok := record.Get(OwnReviewKey).(*pyjson.Object)
	if !ok || found == nil || !found.Truthy("provider") {
		return nil
	}
	return found
}

// OwnReviewWaits is: reserved, and no run has taken it up yet.
func OwnReviewWaits(record *pyjson.Object) bool {
	found := OwnReviewOf(record)
	return found != nil && !found.Truthy("claimed")
}

// OwnReviewReserved is: the lane is still reserved at `now`: it waits, the reservation has not run
// out (`until`), and it is not held for that subscription instead (`hold`).
func OwnReviewReserved(record *pyjson.Object, now time.Time) bool {
	if !OwnReviewWaits(record) {
		return false
	}
	if hold := record.Obj("hold"); hold != nil && !hold.Truthy("lifted") && hold.Truthy("owner") {
		return false
	}
	until := clock.ParseISOValue(OwnReviewOf(record).Get("until"))
	return !until.IsZero() && now.Before(until)
}

func OwnReviewsWaiting(s *pyjson.Object) []int {
	items := s.Obj("items")
	var out []int
	for _, key := range items.Keys() {
		if !py.IsDecimal(key) {
			continue
		}
		if record, ok := items.Get(key).(*pyjson.Object); ok && OwnReviewWaits(record) {
			out = append(out, py.MustInt(key))
		}
	}
	return out
}

// RequeueOwnReview puts a claimed own review back to waiting (its run died): its subscription takes
// it up again as its own work.
func RequeueOwnReview(record *pyjson.Object, at time.Time) {
	found := OwnReviewOf(record)
	if found == nil {
		return
	}
	found.Pop("claimed")
	found.Set("until", clock.ISO(at))
}
