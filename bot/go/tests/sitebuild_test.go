// #6017: a job that reads a site's database runs that site's build, and a win-rate refresh that goes
// two scheduled days in a row without refreshing, however each run ended, tells a person once.
package tests

import (
	"os"
	"os/exec"
	"path/filepath"
	"regexp"
	"strconv"
	"strings"
	"testing"
)

// winrates-refresh.yml reads production with `jackioh-server stats-cards` built from `_production`, the
// build production runs: main's asked production for migration 0107's table before production had it,
// and failed every day from 2026-12-02 to 12-07. The refresh itself stays main's build.
func TestWorkflows_TheWinRateReadIsBuiltFromProductionsBranch(t *testing.T) {
	winrates := workflowsRead(t, "winrates-refresh.yml")
	job := workflowsJob(t, winrates, "refresh")
	build := workflowsScript(t, job, "production's server")
	assertIn(t, "git fetch -q --depth 1 origin _production", build)
	assertIn(t, `git worktree add -q --detach "$RUNNER_TEMP/production" FETCH_HEAD`, build)
	assertIn(t, `(cd "$RUNNER_TEMP/production" && CARGO_TARGET_DIR="$GITHUB_WORKSPACE/target" cargo build --release -q -p jackioh-server)`, build)
	assertIn(t, `"$RUNNER_TEMP/production-server" stats-cards --window --json`, workflowsStep(t, job, "name: the windowed card figures"))
	assertNotIn(t, "-p jackioh-server --", winrates)
	assertIn(t, `cargo jackioh winrates --refresh "$RUNNER_TEMP/window.json"`, job)
}

// gather-production.yml files each database with its own site's server and scripts, so the importer
// knows the database's schema and each script the flags of the binary it calls.
func TestWorkflows_EachGatherDatabaseIsFiledByItsSitesBuild(t *testing.T) {
	filing := workflowsRead(t, "gather-production.yml")
	job := workflowsJob(t, filing, "file")
	build := workflowsScript(t, job, "build each site's server")
	assertIn(t, "for site in staging production; do", build)
	assertIn(t, `git fetch -q --depth 1 origin "_$site"`, build)
	assertIn(t, `cp target/release/jackioh-server "$RUNNER_TEMP/$site-server"`, build)
	// No step runs main's copy of a filing script or main's build (the alert, which reads no database, stays main's).
	assertNotIn(t, "sh training/file-", filing)
	assertNotIn(t, "cargo build --release -q -p jackioh-server\n", filing)
	assertIn(t, `sh "$RUNNER_TEMP/staging/training/file-staging.sh" "$RUNNER_TEMP/staging-server"`, job)
	assertIn(t, `sh "$RUNNER_TEMP/production/training/file-production.sh" "$RUNNER_TEMP/production-server"`, job)
	day := workflowsScript(t, job, "file each finished gather day the databases have not taken")
	// Each site's call sees only its own database's address.
	assertIn(t, `if [ "$site" = staging ]; then staging_url=$STATS_IMPORT_DATABASE_URL; else production_url=$PRODUCTION_STATS_IMPORT_DATABASE_URL; fi`, day)
	assertIn(t, `STATS_IMPORT_DATABASE_URL=$staging_url PRODUCTION_STATS_IMPORT_DATABASE_URL=$production_url`, day)
	// R8150002: and only its own statistics files, which that site's build folds.
	assertIn(t, `if [ "$site" = staging ]; then staging_files=$staging_dir; else production_files=$production_dir; fi`, day)
	assertIn(t, `STATS_DIR=$staging_files PRODUCTION_STATS_DIR=$production_files`, day)
}

// R8150002: the token that writes a site's statistics files back never reaches the sites' builds: `file`
// reads, and `stats`, which runs git alone, writes the one commit of `_stats-<site>`.
func TestWorkflows_TheStatisticsFilesAreWrittenBackByAJobThatBuildsNothing(t *testing.T) {
	filing := workflowsRead(t, "gather-production.yml")
	file := workflowsJob(t, filing, "file")
	assertIn(t, "contents: read", file)
	assertNotIn(t, "contents: write", file)
	assertIn(t, `name: stats-staging`, file)
	assertIn(t, `name: stats-production`, file)
	stats := workflowsJob(t, filing, "stats")
	assertIn(t, "contents: write", stats)
	assertNotIn(t, "cargo", stats)
	assertNotIn(t, "-server", stats)
	assertIn(t, `git -C "$work" push -q -f "https://github.com/$REPO.git" "HEAD:refs/heads/_stats-$site"`, stats)
}

const sitebuildStalled = "tell a person the refresh has stalled"

// sitebuildDay is an earlier scheduled run as the stall step reads it: the conclusion of its refresh
// step ("" for a run that never listed it) and the step that failed, if one did.
type sitebuildDay struct{ refresh, failed string }

// sitebuildSetting is the value of the workflow-level setting `name` in winrates-refresh.yml.
func sitebuildSetting(t *testing.T, name string) string {
	t.Helper()
	m := regexp.MustCompile(`(?m)^  ` + name + `: "([^"\n]+)"$`).FindStringSubmatch(workflowsRead(t, "winrates-refresh.yml"))
	if m == nil {
		t.Fatalf("winrates-refresh.yml sets no %s", name)
	}
	return m[1]
}

// sitebuildRunStall runs the stall step's script, on a scheduled day that had no refresh, with a gh
// that answers from files through the step's own jq: `earlier` are the scheduled runs before this one,
// newest first, `open` the number of an open stall issue or empty, and `env` what the step's env adds.
// It returns what gh was asked to create and the step's summary.
func sitebuildRunStall(t *testing.T, earlier []sitebuildDay, open, assignees string, env ...string) (created, summary string) {
	t.Helper()
	job := workflowsJob(t, workflowsRead(t, "winrates-refresh.yml"), "refresh")
	script := workflowsScript(t, job, sitebuildStalled)
	dir := t.TempDir()
	refreshStep := sitebuildSetting(t, "WINRATES_REFRESH_STEP")
	// This run leads the list, as GitHub lists it, and the step leaves it out.
	runs := `{"workflow_runs":[{"id":2,"run_number":7,"html_url":"https://example.invalid/runs/2"}`
	for i, day := range earlier {
		id := strconv.Itoa(10 + i)
		runs += `,{"id":` + id + `,"run_number":` + strconv.Itoa(6-i) + `,"html_url":"https://example.invalid/runs/` + id + `"}`
		steps := `{"name":"the stats database","conclusion":"success"}`
		if day.failed != "" {
			steps += `,{"name":"` + day.failed + `","conclusion":"failure"}`
		}
		if day.refresh != "" {
			steps += `,{"name":"` + refreshStep + `","conclusion":"` + day.refresh + `"}`
		}
		assertEqual(t, os.WriteFile(filepath.Join(dir, "jobs-"+id+".json"), []byte(`{"jobs":[{"steps":[`+steps+`]}]}`), 0o644), nil)
	}
	assertEqual(t, os.WriteFile(filepath.Join(dir, "runs.json"), []byte(runs+"]}"), 0o644), nil)
	fake := `#!/bin/sh
for last; do :; done
case "$1 $2" in
  "api -X") jq -r "$last" < "$FAKE_DIR/runs.json" ;;
  "api repos/o/r/actions/runs/"*) id=${2#repos/o/r/actions/runs/}; jq -r "$last" < "$FAKE_DIR/jobs-${id%/jobs}.json" ;;
  "issue list") echo "$FAKE_OPEN" ;;
  "issue create") echo "$*" >> "$FAKE_LOG"; echo https://example.invalid/issues/9 ;;
  *) echo "unexpected gh $*" >&2; exit 1 ;;
esac
`
	assertEqual(t, os.WriteFile(filepath.Join(dir, "gh"), []byte(fake), 0o755), nil)
	log := filepath.Join(dir, "log")
	cmd := exec.Command("bash", "-e", "-c", script)
	cmd.Env = append(os.Environ(),
		"PATH="+dir+":"+os.Getenv("PATH"),
		"FAKE_DIR="+dir, "FAKE_OPEN="+open, "FAKE_LOG="+log,
		"ASSIGNEES="+assignees, "REPO=o/r", "SERVER=https://github.com",
		"GITHUB_RUN_ID=2", "GITHUB_RUN_NUMBER=7", "GITHUB_STEP_SUMMARY="+filepath.Join(dir, "summary"),
		"DB_SET=true", "OPEN_URL=",
		"WINRATES_STALLED_TITLE="+sitebuildSetting(t, "WINRATES_STALLED_TITLE"),
		"WINRATES_STALLED_DAYS="+sitebuildSetting(t, "WINRATES_STALLED_DAYS"),
		"WINRATES_REFRESH_STEP="+refreshStep)
	cmd.Env = append(cmd.Env, env...)
	out, err := cmd.CombinedOutput()
	if err != nil {
		t.Fatalf("the stall step failed: %v\n%s", err, out)
	}
	made, _ := os.ReadFile(log)
	said, _ := os.ReadFile(filepath.Join(dir, "summary"))
	return string(made), string(said)
}

// A scheduled day without a refresh is counted however its run ended: the step runs on every such
// day, green or red, and a day had a refresh only when the refresh step itself passed. Two in a row
// open one `human` issue, assigned to the logins HUMAN_ALERT_ASSIGNEES lists (#6078); one opens
// nothing, and nor does a third while the issue is open.
func TestWorkflows_TwoScheduledDaysWithoutARefreshOpenOneAssignedIssue(t *testing.T) {
	job := workflowsJob(t, workflowsRead(t, "winrates-refresh.yml"), "refresh")
	step := workflowsStep(t, job, "name: "+sitebuildStalled)
	assertIn(t, "if: ${{ !cancelled() && github.event_name == 'schedule' && steps.refresh.outcome != 'success' && steps.token.outputs.refused != 'true' }}", step)
	assertIn(t, "ASSIGNEES: ${{ vars.HUMAN_ALERT_ASSIGNEES }}", step)
	assertIn(t, "DB_SET: ${{ steps.db.outputs.set }}", step)
	assertIn(t, "OPEN_URL: ${{ steps.open.outputs.url }}", step)
	// The step whose passing is a day's refresh is the one that runs the refresh.
	refresh := workflowsStep(t, job, "name: "+sitebuildSetting(t, "WINRATES_REFRESH_STEP"))
	assertIn(t, "id: refresh\n", refresh)
	assertIn(t, "cargo jackioh winrates --refresh", refresh)
	assertEqual(t, sitebuildSetting(t, "WINRATES_STALLED_DAYS"), "2")

	refreshed := sitebuildDay{refresh: "success"}
	failed := sitebuildDay{refresh: "skipped", failed: "the windowed card figures"}
	// A run that ended green without reaching the refresh: no secret, or a refresh still open.
	stopped := sitebuildDay{refresh: "skipped"}

	// One day without a refresh, after a day with one, or with no day before it: nothing yet.
	created, summary := sitebuildRunStall(t, []sitebuildDay{refreshed, failed}, "", "someone")
	assertEqual(t, created, "")
	assertIn(t, "1 scheduled day(s) in a row without one, and 2 open an issue.", summary)
	created, _ = sitebuildRunStall(t, nil, "", "someone")
	assertEqual(t, created, "")

	// A failed day after a failed day.
	created, _ = sitebuildRunStall(t, []sitebuildDay{failed, refreshed}, "", "someone,another")
	assertEqual(t, strings.Count(created, "issue create"), 1, created)
	assertIn(t, "--title "+sitebuildSetting(t, "WINRATES_STALLED_TITLE")+" --label human --assignee someone,another", created)
	assertIn(t, "- [run 7](https://github.com/o/r/actions/runs/2): a step failed, which the run's page names", created)
	assertIn(t, `- [run 6](https://example.invalid/runs/10): its step "the windowed card figures" failed`, created)
	assertNotIn(t, "runs/11", created)

	// Two days that stopped early, each run green: counted all the same.
	created, _ = sitebuildRunStall(t, []sitebuildDay{stopped}, "", "someone", "DB_SET=false")
	assertEqual(t, strings.Count(created, "issue create"), 1, created)
	assertIn(t, "- [run 7](https://github.com/o/r/actions/runs/2): it stopped early: STATS_DATABASE_URL is not set", created)
	assertIn(t, "- [run 6](https://example.invalid/runs/10): it stopped before the refresh", created)
	created, _ = sitebuildRunStall(t, []sitebuildDay{{}}, "", "someone", "OPEN_URL=https://example.invalid/pull/5")
	assertIn(t, "it stopped early: a refresh was still open, https://example.invalid/pull/5", created)

	// Once: a third day adds nothing while the issue is open.
	created, summary = sitebuildRunStall(t, []sitebuildDay{failed, failed}, "12", "someone")
	assertEqual(t, created, "")
	assertIn(t, "The stall is already open as #12.", summary)
	// Unset, the issue still opens, unassigned.
	created, _ = sitebuildRunStall(t, []sitebuildDay{failed}, "", "")
	assertIn(t, "--label human --body", created)
	// The count is WINRATES_STALLED_DAYS's.
	created, _ = sitebuildRunStall(t, []sitebuildDay{failed, refreshed}, "", "someone", "WINRATES_STALLED_DAYS=3")
	assertEqual(t, created, "")
	created, _ = sitebuildRunStall(t, []sitebuildDay{failed, stopped, refreshed}, "", "someone", "WINRATES_STALLED_DAYS=3")
	assertEqual(t, strings.Count(created, "issue create"), 1, created)
	assertIn(t, "not refreshed on 3 scheduled days in a row", created)
}

// The refresh job may read its own runs and open the issue.
func TestWorkflows_TheRefreshJobMayOpenItsStallIssue(t *testing.T) {
	grants := workflowsGrants(t, workflowsJob(t, workflowsRead(t, "winrates-refresh.yml"), "refresh"))
	assertEqual(t, grants["issues"], "write")
	assertEqual(t, grants["actions"], "read")
}
