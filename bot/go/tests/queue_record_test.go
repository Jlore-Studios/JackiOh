// The record a failed merge-queue build leaves on its pull request (#6042): the jobs that failed
// and their failing tests, written by the status loop for a build it stops
// (bot/go/internal/events `recordQueueBuild`) and by ci.yml's `queue-cancel-*` jobs for one they end
// (.github/ci/queue_record.py, bot/tests/test_ci_queue_record.py).
package tests

import (
	"fmt"
	"path/filepath"
	"strings"
	"testing"

	"github.com/Jlore-Studios/JackiOh/bot/go/internal/events"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/pyjson"
)

// A build the status loop takes out and stops never reaches a `queue-cancel-*` job, so the loop
// writes the record itself: one comment that starts with the build's marker, names the red job and
// shows its failing tests from its failures.json (#6010), fenced so the text cannot leave the fence;
// a red job that kept none says so. The CI fix's own comment still follows it.
func TestQueueRecord_ABuildTheStatusLoopStopsLeavesItsFailedJobAndTests(t *testing.T) {
	w := newEvacWorld()
	w.build(77, 9, evacMain, "bbbb", "in_progress", "",
		evacJob(1, "web (unit 4/8)", "failure"), evacJob(2, "rust (fmt, clippy)", "failure"), evacGoing(3, "rust"))
	w.gh.Artifacts["77"] = []*pyjson.Object{pyjson.New("id", 61, "name", "failures-web-unit-4-8", "expired", false)}
	w.gh.ArtifactZips[61] = cifailZip(t, `{"job": "web (unit 4/8)", "count": 1, "text": `+
		`"src/patches/github.test.ts > open each release line\n`+"```"+`\nAssertionError"}`)
	events.EvacQueue(w.ctx)
	assertEqual(t, w.gh.Cancels, []any{77})
	comments := w.gh.BotComments(9)
	record := comments[len(comments)-2]
	assertTrue(t, strings.HasPrefix(record, "<!-- queue-build 77 -->\n**The merge queue's build of `main` with this "+
		"on top failed** ([run 77](https://github.com/x/actions/runs/77)): `web (unit 4/8)`, `rust (fmt, clippy)`. "),
		record)
	assertIn(t, "\n\n`web (unit 4/8)`, its failing tests:\n\n````text\nsrc/patches/github.test.ts > open each "+
		"release line\n```\nAssertionError\n````\n", record)
	assertIn(t, "\n\n`rust (fmt, clippy)` kept no failing test.\n", record)
	assertIn(t, "so I took this out of the queue at once", lastOf(t, comments))
	// The workflow's jobs write the same marker, so a build has one record whoever stopped it.
	script := readText(t, filepath.Join(filepath.Dir(workflowsDir), "ci", "queue_record.py"))
	assertIn(t, fmt.Sprintf("MARKER = %q\n", strings.Replace(events.QueueRecordMarker, "%s", "{run}", 1)), script)
	assertIn(t, "**The merge queue's build of `{base}` with this on top failed** ([run {run}]({url})): {names}. ", script)
}
