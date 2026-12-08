// #6017: a job that reads a site's database runs that site's build, and a win-rate refresh that stalls
// two scheduled days in a row tells a person once.
package tests

import (
	"os"
	"os/exec"
	"path/filepath"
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
}

const sitebuildStalled = "tell a person the refresh has stalled"

// sitebuildRunStall runs the stall step's script with a fake gh: `previous` is the conclusion of the
// previous scheduled run, `open` the number of an open stall issue or empty. It returns what the fake
// gh was asked to create, one line a call.
func sitebuildRunStall(t *testing.T, previous, open, assignees string) string {
	t.Helper()
	job := workflowsJob(t, workflowsRead(t, "winrates-refresh.yml"), "refresh")
	script := workflowsScript(t, job, sitebuildStalled)
	dir := t.TempDir()
	fake := `#!/bin/sh
case "$1 $2" in
  "api -X") echo "$FAKE_PREVIOUS https://example.invalid/runs/1" ;;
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
		"FAKE_PREVIOUS="+previous, "FAKE_OPEN="+open, "FAKE_LOG="+log,
		"ASSIGNEES="+assignees, "REPO=o/r", "SERVER=https://github.com",
		"GITHUB_RUN_ID=2", "GITHUB_RUN_NUMBER=7", "GITHUB_STEP_SUMMARY="+filepath.Join(dir, "summary"),
		"WINRATES_STALLED_TITLE=Win rates: the refresh has failed two scheduled days in a row")
	out, err := cmd.CombinedOutput()
	if err != nil {
		t.Fatalf("the stall step failed: %v\n%s", err, out)
	}
	created, _ := os.ReadFile(log)
	return string(created)
}

// A scheduled run that fails after a failed scheduled day opens one `human` issue, assigned to the
// logins HUMAN_ALERT_ASSIGNEES lists (#6078); one failed day opens nothing, and nor does a third while
// the issue is open.
func TestWorkflows_TwoFailedScheduledRefreshesOpenOneAssignedIssue(t *testing.T) {
	step := workflowsStep(t, workflowsJob(t, workflowsRead(t, "winrates-refresh.yml"), "refresh"), "name: "+sitebuildStalled)
	assertIn(t, "if: ${{ failure() && github.event_name == 'schedule' }}", step)
	assertIn(t, "ASSIGNEES: ${{ vars.HUMAN_ALERT_ASSIGNEES }}", step)

	assertEqual(t, sitebuildRunStall(t, "success", "", "someone"), "")
	opened := sitebuildRunStall(t, "failure", "", "someone,another")
	assertEqual(t, strings.Count(opened, "issue create"), 1, opened)
	assertIn(t, "--label human --assignee someone,another", opened)
	assertEqual(t, sitebuildRunStall(t, "failure", "12", "someone"), "")
	// Unset, the issue still opens, unassigned.
	assertIn(t, "--label human --body", sitebuildRunStall(t, "failure", "", ""))
}

// The refresh job may read its own runs and open the issue.
func TestWorkflows_TheRefreshJobMayOpenItsStallIssue(t *testing.T) {
	grants := workflowsGrants(t, workflowsJob(t, workflowsRead(t, "winrates-refresh.yml"), "refresh"))
	assertEqual(t, grants["issues"], "write")
	assertEqual(t, grants["actions"], "read")
}
