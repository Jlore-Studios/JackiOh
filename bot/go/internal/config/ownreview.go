package config

// The own review run (#2748).
//
// `own_review_run`: a run that changes code (a build, a revision a person asked for, an auditor's
// fix, a CI fix) runs the repository's checks but reviews nothing itself: its deliver opens or
// pushes the pull request, so CI starts, and hands its lane to a second run on the same
// subscription, which reviews the change in fresh adversarial sessions, fixes what they find and
// approves it (`work.Worker.OwnReview`, `deliver.Deliverer.OwnReview`). A fullsend part and a
// conflict-only carry keep their rules. Off (Squishy's): one run builds, checks and reviews.
//
// `own_review_reserve_minutes`: how long the lane stays reserved for that run once the build has
// delivered. Past it the own review waits for its subscription as owned work does
// (`hold_minutes`), or is handed off as a final audit.
func init() {
	optional.Set("own_review_run", false)
	optional.Set("own_review_reserve_minutes", 30)
}

// LabelOwnReview is a bot pull request reserved for, waiting for or in its own review run
// (`bot:reviewing`).
var LabelOwnReview = LabelReviewing
