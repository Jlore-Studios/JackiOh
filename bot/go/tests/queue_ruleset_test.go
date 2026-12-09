// The merge queue's ruleset (infra/github.tf, which a person applies with Terraform) and what the
// harness reads of it (#6042).
package tests

import (
	"path/filepath"
	"regexp"
	"strconv"
	"strings"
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
	tf := readText(t, filepath.Join(filepath.Dir(filepath.Dir(workflowsDir)), "infra", "github.tf"))
	start := strings.Index(tf, `resource "github_repository_ruleset" "main_merge_queue" {`)
	if start < 0 {
		t.Fatal("infra/github.tf has no main_merge_queue ruleset")
	}
	block := tf[start:]
	block = block[:strings.Index(block, "\n}\n")]
	number := func(name string) int {
		t.Helper()
		found := regexp.MustCompile(`(?m)^ +` + name + ` += (\d+)$`).FindStringSubmatch(block)
		if found == nil {
			t.Fatalf("the merge queue's ruleset has no %s", name)
		}
		n, _ := strconv.Atoi(found[1])
		return n
	}
	assertEqual(t, number("check_response_timeout_minutes"), 90)
	assertEqual(t, events.EvacEndedWithin, time.Duration(number("check_response_timeout_minutes"))*time.Minute)
	assertEqual(t, number("max_entries_to_build"), 3)
	assertEqual(t, number("min_entries_to_merge"), 1)
	assertIn(t, `grouping_strategy                 = "ALLGREEN"`, block)
	assertIn(t, `merge_method                      = "SQUASH"`, block)
}
