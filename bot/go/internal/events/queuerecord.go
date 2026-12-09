package events

import (
	"fmt"
	"regexp"
	"strings"

	"github.com/Jlore-Studios/JackiOh/bot/go/internal/cifail"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/hctx"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/herr"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/py"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/pyjson"
)

// QueueRecordMarker starts the record of a failed merge-queue build on its pull request, naming the
// build's run (#6042). ci.yml's `queue-cancel-*` jobs write the same comment for a build they end
// (.github/ci/queue_record.py, whose MARKER this is; bot/go/tests/queue_record_test.go holds the
// two together), so a build has one record whoever stopped it.
var QueueRecordMarker = "<!-- queue-build %s -->"

// QueueRecordChars is the most of one job's failing tests a record shows (scripts/failures.py
// writes at most 4 KB a job).
var QueueRecordChars = 4096

var backticks = regexp.MustCompile("`+")

// recordQueueBuild leaves on pull request `number` what failed in its queue build `run`, which the
// status loop stops before any `queue-cancel-*` job runs (#6042): the red jobs and each one's
// failing tests (its failures.json, #6010), fenced as the outside text they are. A cancelled build
// left nothing behind, so nobody could tell a conflict with what merged ahead from a test that fails
// by chance; with the record, a test that fails in the queue on two unrelated pull requests in a
// week is found by its name. A record that cannot be written is only missing.
func recordQueueBuild(ctx *hctx.Context, number int, run *pyjson.Object, red []string) {
	id := py.Str(run.Get("id"))
	lines := []string{
		fmt.Sprintf(QueueRecordMarker, id),
		fmt.Sprintf("**The merge queue's build of `%s` with this on top failed** ([run %s](%s)): %s. A red build "+
			"takes its pull request out of the queue and its run is cancelled, so what failed is kept here.",
			ctx.Cfg.DefaultBranch, id, py.OrStr(run.Get("html_url"), ""), ticks(red)),
	}
	blocks := cifail.Blocks(ctx.GH, run.Get("id"), ctx.Cfg.Repo)
	for _, name := range red {
		text := strings.Trim(py.SliceTo(blocks[name].Text, QueueRecordChars), "\n")
		if strings.TrimSpace(text) == "" {
			lines = append(lines, "", "`"+name+"` kept no failing test.")
			continue
		}
		// A fence longer than any run of backticks in the text, so the text cannot end it.
		fence := "```"
		for _, held := range backticks.FindAllString(text, -1) {
			if len(held) >= len(fence) {
				fence = strings.Repeat("`", len(held)+1)
			}
		}
		lines = append(lines, "", "`"+name+"`, its failing tests:", "", fence+"text", text, fence)
	}
	herr.Catch[*herr.GitHubError](func() { ctx.GH.CreateComment(number, strings.Join(lines, "\n")+"\n") })
}
