package config

// The CI jobs that count as required checks (#2948), for an own review run's CI reader
// (`work.Worker.ciRed`) and the status loop's early stop of a red bot pull request
// (`events.StopRedCI`).
//
// Four of the five `required_checks` (ci.yml's header, infra/github.json) are summary jobs that fail
// unless every piece passed, and the pieces are named after them (`rust (test engine)`,
// `web (unit 1/4)`), so a failed piece is a red required check before its summary has run (a
// summary is skipped when its run is cancelled). `CINeeded` names the jobs a required check needs
// that carry no check's name. tests/workflows_test.go holds this to ci.yml.

import "strings"

// CIRed is the conclusions of a CI job that make a required check red. A cancelled job says
// nothing of the change.
var CIRed = []string{"failure", "timed_out"}

// CINeeded are the CI jobs a required check needs that are named after none: `changes`, which
// every check needs, the runner gate's `gate` (`runner gate (N jobs)`, #6038), which every heavy
// piece needs, and `e2e component`, which `e2e smoke` needs.
var CINeeded = []string{"what the change touches", "runner gate", "e2e component"}

// RequiredJob is whether a CI job named `name` counts as a required check of `required`: its own
// job, one it gathers (`rust (test engine)`), or a job of `CINeeded`.
func RequiredJob(name string, required []string) bool {
	for _, check := range append(append([]string{}, required...), CINeeded...) {
		if name == check || strings.HasPrefix(name, check+" (") {
			return true
		}
	}
	return false
}
