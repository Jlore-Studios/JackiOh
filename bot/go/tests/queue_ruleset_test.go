// The merge queue's ruleset (infra/github.json, which a session applies through GitHub's API) and
// what the harness reads of it (#6042).
package tests

import (
	"testing"
	"time"

	"github.com/Jlore-Studios/JackiOh/bot/go/internal/events"
)

// The queue waits 90 minutes for a build's checks, not 240 (#6042): a build whose run hangs held its
// entry and every entry behind it for four hours, and no green build took 40 minutes. The harness's
// look at a build that ended (`events.EvacEndedWithin`) reads the same number, so the two move
// together. What the issue leaves as it is stays: three builds at once (more waits for a cheaper
// build and a week of runs), groups from one entry, every one green.
func TestQueueRuleset_TheCheckTimeoutIsNinetyMinutesAndTheHarnessReadsTheSame(t *testing.T) {
	ruleset, ok := readInfraGitHub(t).Rulesets["main-merge-queue"]
	if !ok || ruleset.MergeQueue == nil {
		t.Fatal("infra/github.json has no main-merge-queue ruleset with a merge_queue")
	}
	queue := ruleset.MergeQueue
	assertEqual(t, ruleset.Include, []string{"refs/heads/main"})
	assertEqual(t, ruleset.Enforcement, "active")
	assertEqual(t, queue.CheckResponseTimeoutMinutes, 90)
	assertEqual(t, events.EvacEndedWithin, time.Duration(queue.CheckResponseTimeoutMinutes)*time.Minute)
	assertEqual(t, queue.MaxEntriesToBuild, 3)
	assertEqual(t, queue.MinEntriesToMerge, 1)
	assertEqual(t, queue.GroupingStrategy, "ALLGREEN")
	assertEqual(t, queue.MergeMethod, "SQUASH")
}
