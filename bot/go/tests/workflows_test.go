// test_workflows.py: the workflows keep their safety shape, parsed with regular expressions and
// the standard library only.
//
// The bot's workflows moved to the Go harness (#467): each job that set up Python uses
// `./.github/actions/harness`, which builds bot/go once per version and puts `harness` on PATH,
// and each `python -m harness X` run line is `harness X`. A test whose assertion changed with
// them says so where it does.
package tests

import (
	"math"
	"os"
	"os/exec"
	"path/filepath"
	"regexp"
	"slices"
	"sort"
	"strconv"
	"strings"
	"testing"
	"unicode"

	"github.com/Jlore-Studios/JackiOh/bot/go/internal/cli"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/config"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/dashboard"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/fakes"
	gatespkg "github.com/Jlore-Studios/JackiOh/bot/go/internal/gates"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/providers"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/pyjson"
)

var workflowsDir = filepath.Join(config.RepoRoot, ".github", "workflows")

func workflowsRead(t *testing.T, name string) string {
	t.Helper()
	return readText(t, filepath.Join(workflowsDir, name))
}

var workflowsNextJob = regexp.MustCompile(`(?m)^  [a-z][\w-]*:\n`)

// workflowsJob is job(): the block of one job, from `  name:` to the next job at the same
// indent. The Python's lazy group ends at a lookahead Go's regexp lacks, so the block ends where
// the next such line starts, or at the end.
func workflowsJob(t *testing.T, text, name string) string {
	t.Helper()
	head := regexp.MustCompile(`(?m)^  ` + regexp.QuoteMeta(name) + `:\n`)
	loc := head.FindStringIndex(text)
	if loc == nil {
		t.Fatalf("no job %s", name)
	}
	return workflowsUntil(text[loc[1]:], workflowsNextJob)
}

func workflowsUntil(rest string, next *regexp.Regexp) string {
	if m := next.FindStringIndex(rest); m != nil {
		return rest[:m[0]]
	}
	return rest
}

// workflowsSelftest is selftest(): the `bot selftest` job's block, a job of CI's since #1455.
func workflowsSelftest(t *testing.T) string {
	t.Helper()
	return workflowsJob(t, workflowsRead(t, "ci.yml"), "bot-selftest")
}

const workflowsActionlintEveryWorkflow = "rhysd/actionlint:1.7.10 -color $(ls .github/workflows/*.yml)"

// workflowsLinted is linted(): whether bot selftest's actionlint reads the workflow `name`.
func workflowsLinted(t *testing.T, name string) bool {
	t.Helper()
	if !strings.Contains(workflowsSelftest(t), workflowsActionlintEveryWorkflow) {
		return false
	}
	return isFile(filepath.Join(workflowsDir, name))
}

var workflowsNextStep = regexp.MustCompile(`(?m)^      - `)

// workflowsUses is the `uses: <action>@<version>` head of the first step in text that runs action,
// whatever version Dependabot last pinned (#7228), so a test finds the step by the action it runs
// and a major bump does not break it.
func workflowsUses(t *testing.T, text, action string) string {
	t.Helper()
	head := regexp.MustCompile(`(?m)^      - (uses: ` + regexp.QuoteMeta(action) + `@\S+)$`).FindStringSubmatch(text)
	if head == nil {
		t.Fatalf("no step uses: %s", action)
	}
	return head[1]
}

func workflowsStep(t *testing.T, text, head string) string {
	t.Helper()
	start := regexp.MustCompile(`(?m)^      - ` + regexp.QuoteMeta(head) + `\n`)
	loc := start.FindStringIndex(text)
	if loc == nil {
		t.Fatalf("no step %s", head)
	}
	return workflowsUntil(text[loc[1]:], workflowsNextStep)
}

// workflowsScript is script(): the `run: |` script of the step named `name`, its comments left
// out.
func workflowsScript(t *testing.T, text, name string) string {
	t.Helper()
	lines := strings.Split(workflowsStep(t, text, "name: "+name), "\n")
	start := -1
	for i, line := range lines {
		if strings.TrimSpace(line) == "run: |" {
			start = i + 1
			break
		}
	}
	if start < 0 {
		t.Fatalf("StopIteration: the step %s has no `run: |`", name)
	}
	body := []string{}
	for _, line := range lines[start:] {
		if strings.TrimSpace(line) != "" && !strings.HasPrefix(line, strings.Repeat(" ", 10)) {
			break
		}
		body = append(body, line)
	}
	return strings.TrimRightFunc(strings.Join(body, "\n"), unicode.IsSpace)
}

var (
	workflowsWith  = regexp.MustCompile(`(?m)^        with:\n((?:^          .*\n)+)`)
	workflowsInput = regexp.MustCompile(`(?m)^          ([\w-]+): (.*)$`)
)

func workflowsInputs(t *testing.T, text, action string) map[string]string {
	t.Helper()
	block := workflowsWith.FindStringSubmatch(workflowsStep(t, text, "uses: "+action))
	if block == nil {
		t.Fatalf("AttributeError: the step that uses %s has no `with:`", action)
	}
	found := map[string]string{}
	for _, m := range workflowsInput.FindAllStringSubmatch(block[1], -1) {
		found[m[1]] = m[2]
	}
	return found
}

var (
	workflowsPermissions = regexp.MustCompile(`permissions:\n((?:\s{6}.*\n)+)`)
	workflowsGrant       = regexp.MustCompile(`(?m)^\s+([\w-]+):\s*(\w+)`)
	workflowsSecretUse   = regexp.MustCompile(`\$\{\{\s*(secrets[^}]*?)\s*\}\}`)
)

// workflowsGrants is the first `permissions:` block's grants, which the Python spells out in each
// test.
func workflowsGrants(t *testing.T, block string) map[string]string {
	t.Helper()
	perms := workflowsPermissions.FindStringSubmatch(block)
	if perms == nil {
		t.Fatal("AttributeError: no permissions: block")
	}
	grants := map[string]string{}
	for _, m := range workflowsGrant.FindAllStringSubmatch(perms[1], -1) {
		grants[m[1]] = m[2]
	}
	return grants
}

func workflowsGroups(re *regexp.Regexp, text string) [][]string {
	found := [][]string{}
	for _, m := range re.FindAllStringSubmatch(text, -1) {
		found = append(found, m[1:])
	}
	return found
}

func workflowsFindall(re *regexp.Regexp, text string) []string {
	found := []string{}
	for _, m := range re.FindAllStringSubmatch(text, -1) {
		found = append(found, m[len(m)-1])
	}
	return found
}

func workflowsInt(t *testing.T, s string) int {
	t.Helper()
	n, err := strconv.Atoi(strings.TrimSpace(s))
	if err != nil {
		t.Fatal(err)
	}
	return n
}

func workflowsSearch(t *testing.T, pattern, text string, n int) string {
	t.Helper()
	m := regexp.MustCompile(pattern).FindStringSubmatch(text)
	if m == nil {
		t.Fatalf("AttributeError: %q matches nothing", pattern)
	}
	return m[n]
}

func workflowsNextLine(t *testing.T, text, sub string) string {
	t.Helper()
	parts := strings.SplitN(text[strIndex(t, text, sub):], "\n", 3)
	if len(parts) < 2 {
		t.Fatalf("IndexError: nothing after %q", sub)
	}
	return parts[1]
}

func workflowsNight(t *testing.T) string {
	t.Helper()
	return workflowsRead(t, "bot-night.yml")
}

func TestWorkflows_FourJobsInOrder(t *testing.T) {
	text := workflowsNight(t)
	assertIn(t, "needs: gate", workflowsJob(t, text, "plan"))
	assertIn(t, "if: vars.RELEASE_LINE_OWNER != 'false' && (needs.gate.outputs.go == 'true')", workflowsJob(t, text, "plan"))
	assertIn(t, "needs: plan", workflowsJob(t, text, "work"))
	assertIn(t, "needs: [plan, work]", workflowsJob(t, text, "deliver"))
	assertIn(t, "always()", workflowsJob(t, text, "deliver"))
}

func TestWorkflows_TheModelJobHoldsNoGithubWriteToken(t *testing.T) {
	work := workflowsJob(t, workflowsNight(t), "work")
	assertNotIn(t, "BOT_GITHUB_TOKEN", work)
	assertEqual(t, workflowsGrants(t, work), map[string]string{"contents": "read", "actions": "read", "security-events": "read"})
	// Exactly one model secret: the one plan named, picked by name. A run the status loop started
	// names it in its inputs, which `plan-fetch --check` holds to the plan and to providers.json
	// before any step reads it (#1455).
	assertEqual(t, setOf(workflowsFindall(workflowsSecretUse, work)...),
		setOf("secrets[env.PLAN_SECRET]"))
	assertIn(t, "PLAN_SECRET: ${{ inputs.plan_ref && inputs.secret || "+
		"needs.plan.outputs.secret }}", work)
}

// A model secret's value goes only to the gate's quiet step and to the model job, which hold no
// write token. Every other job learns only whether each secret is set.
func TestWorkflows_ModelSecretsReachOnlyJobsThatCannotWrite(t *testing.T) {
	text := workflowsNight(t)
	for _, name := range []string{"plan", "deliver"} {
		block := workflowsJob(t, text, name)
		for _, secret := range providers.SecretNames {
			assertNotRegex(t, block, `\b`+secret+`\s*:`, name, secret)
			for _, mention := range workflowsFindall(regexp.MustCompile(`secrets\.`+secret+`\b[^}]*`), block) {
				assertTrue(t, strings.HasPrefix(mention, "secrets."+secret+" != '' && '"+secret+"'"),
					name, mention)
			}
		}
		assertNotIn(t, "secrets[", block)
	}
	gate := workflowsJob(t, text, "gate")
	assertRegex(t, gate, `CLAUDE_CODE_OAUTH_TOKEN:\s*\$\{\{ secrets\[steps\.peek\.outputs\.`+
		`quiet_secret\] \}\}`)
	for _, name := range []string{"gate", "work"} {
		block := workflowsJob(t, text, name)
		assertNotIn(t, "BOT_GITHUB_TOKEN", block)
		values := map[string]bool{}
		for _, grant := range workflowsGrants(t, block) {
			values[grant] = true
		}
		assertEqual(t, values, setOf("read"), name)
	}
}

var (
	workflowsSecretsSet = regexp.MustCompile(`HARNESS_SECRETS_SET: >-\n((?:\s+\$\{\{.*\}\}\n)+)`)
	workflowsSecretSet  = regexp.MustCompile(`secrets\.(\w+) != '' && '(\w+)'`)
)

// providers.SECRETS is the list the workflows hand over; each `HARNESS_SECRETS_SET` names every
// one, or a subscription would look unconfigured.
func TestWorkflows_EveryProviderSecretIsKnownToEveryList(t *testing.T) {
	for _, name := range []string{"bot-night.yml", "bot-commands.yml", "claude-wake.yml"} {
		text := workflowsRead(t, name)
		lists := workflowsFindall(workflowsSecretsSet, text)
		assertTrue(t, len(lists) > 0, name)
		for _, found := range lists {
			named := workflowsGroups(workflowsSecretSet, found)
			firsts := []string{}
			same := true
			for _, pair := range named {
				firsts = append(firsts, pair[0])
				same = same && pair[0] == pair[1]
			}
			assertEqual(t, firsts, providers.SecretNames, name)
			assertTrue(t, same, name)
		}
	}
}

func TestWorkflows_OnlyTheChosenCLIIsInstalledAndOnlyOnGithubsRunners(t *testing.T) {
	work := workflowsJob(t, workflowsNight(t), "work")
	for _, cli := range providers.SecretClis {
		assertRegex(t, work, `if: env\.PLAN_CLI == '`+cli+`' && `+
			`startsWith\(env\.PLAN_RUNS_ON, 'ubuntu-'\)`)
	}
	assertNotIn(t, "cli == 'agy'", work) // agy lives on the machine only
	const hosted = "if: startsWith(env.PLAN_RUNS_ON, 'ubuntu-')"
	for _, action := range []string{"pnpm/action-setup", "actions/setup-node", "dtolnay/rust-toolchain"} {
		assertTrue(t, strings.HasPrefix(strings.TrimSpace(workflowsNextLine(t, work, action)), hosted),
			action)
	}
	// The workflow changed (#467): the harness action took the place of `actions/setup-python`. A
	// Python set up here again would be for GitHub's runners only; the harness action runs on the
	// machine too, which has no harness binary of its own, so it is never held to GitHub's runners.
	if strings.Contains(work, "actions/setup-python") {
		assertTrue(t, strings.HasPrefix(strings.TrimSpace(
			workflowsNextLine(t, work, "actions/setup-python")), hosted), "actions/setup-python")
	}
	assertTrue(t, !strings.HasPrefix(strings.TrimSpace(
		workflowsNextLine(t, work, "uses: ./.github/actions/harness")), "if:"), "./.github/actions/harness")
}

// An installer piped to `sh` runs under dash on Ubuntu, and a bash installer stops there: Muse's,
// whose second line is `set -o pipefail`, never installed on GitHub's runners (#5779). Every
// workflow pipes a downloaded installer to bash.
func TestWorkflows_AnInstallerIsPipedToBashNeverSh(t *testing.T) {
	piped := regexp.MustCompile(`curl [^\n|]*\|\s*(\S+)`)
	entries, err := os.ReadDir(workflowsDir)
	if err != nil {
		t.Fatal(err)
	}
	for _, entry := range entries {
		if !strings.HasSuffix(entry.Name(), ".yml") {
			continue
		}
		for _, m := range piped.FindAllStringSubmatch(workflowsRead(t, entry.Name()), -1) {
			if m[1] == "sh" {
				t.Errorf("%s: %q pipes an installer to sh; pipe it to bash", entry.Name(), m[0])
			}
		}
	}
	assertIn(t, "curl -fsSL https://dev.meta.ai/install.sh | bash",
		workflowsJob(t, workflowsNight(t), "work"))
}

// The harness's checks run cargo, so a model job on GitHub's runners sets up the toolchain
// rust-toolchain.toml pins, with the components and target ci.yml's setup installs
// (.github/actions/setup); the machine's users have their own (setup.sh).
func TestWorkflows_TheModelJobsInstallTheRustCIInstalls(t *testing.T) {
	toml := readText(t, filepath.Join(config.RepoRoot, "rust-toolchain.toml"))
	channel := workflowsSearch(t, `(?m)^channel = "([^"]+)"`, toml, 1)
	ci := readText(t, filepath.Join(config.RepoRoot, ".github", "actions", "setup", "action.yml"))
	// Pinned to the commit of the action's branch named after the channel (#2629): a new channel is
	// that branch's commit, read off a run's "Download action repository" line or its branch.
	step := `- uses: dtolnay/rust-toolchain@[0-9a-f]{40} # ` + regexp.QuoteMeta(channel) + `\n(?:\s+if: .*\n)?` +
		`\s+with:\n\s+components: rustfmt, clippy\n` +
		`\s+targets: wasm32-unknown-unknown\n`
	assertRegex(t, ci, step)
	for _, name := range []string{"bot-night.yml", "squishy-run.yml"} {
		assertRegex(t, workflowsJob(t, workflowsRead(t, name), "work"), step, name)
	}
}

func TestWorkflows_TheModelJobRunsOnItsSubscriptionsRunner(t *testing.T) {
	text := workflowsNight(t)
	assertIn(t, "runs_on: ${{ steps.plan.outputs.runs_on }}", workflowsJob(t, text, "plan"))
	assertIn(t, "runs-on: ${{ inputs.plan_ref && inputs.runs_on || needs.plan.outputs.runs_on "+
		"|| 'ubuntu-latest' }}", workflowsJob(t, text, "work"))
	for _, name := range []string{"gate", "plan", "deliver"} { // the jobs that hold a GitHub write token
		assertIn(t, "runs-on: ubuntu-latest", workflowsJob(t, text, name), name)
	}
}

// The partner bot excuses a rise on the shared Claude account while a step named `Build, check
// and review` runs, so a run on any other subscription must not use it.
func TestWorkflows_OnlyARunOnTheSharedSubscriptionLooksLikeSpendingIt(t *testing.T) {
	work := workflowsJob(t, workflowsNight(t), "work")
	shared := regexp.MustCompile(`- name: Build, check and review\n\s+if: (.*)\n`).FindStringSubmatch(work)
	other := regexp.MustCompile(`- name: (Work on another subscription.*)\n\s+if: (.*)\n`).FindStringSubmatch(work)
	if shared == nil || other == nil {
		t.Fatal("AttributeError: 'NoneType' object has no attribute 'group'")
	}
	assertEqual(t, shared[1], "env.PLAN_SHARED == 'true'")
	assertEqual(t, other[2], "env.PLAN_SHARED != 'true'")
	assertTrue(t, !strings.HasPrefix(other[1], "Build, check and review"))
	assertEqual(t, strings.Count(work, "harness work --plan"), 2)
	// Neither may outgrow the runner's memory beside its agent (tests/own_cgroup_test.go).
	assertEqual(t, strings.Count(work, "sh own-cgroup.sh harness work --plan"), 2)
}

// #1455: bot-status's loop plans, and starts a run with `plan_ref`. The run skips its gate (and
// so its plan job), names the plan and its runner in its title, and its model job holds the
// dispatch's runner, CLI, secret name and shared flag to the plan and providers.json before any
// step is handed a secret. #1537: it skips deliver too, which the loop does.
func TestWorkflows_ARunTheLoopStartedSkipsGatePlanAndDeliverAndChecksBeforeAnySecret(t *testing.T) {
	text := workflowsNight(t)
	assertIn(t, "run-name: ${{ inputs.plan_ref && format('bot-night {0} on {1}', "+
		"inputs.plan_ref, inputs.runs_on) || 'bot-night' }}", text)
	assertIn(t, "if: ${{ vars.RELEASE_LINE_OWNER != 'false' && (!inputs.plan_ref) }}", workflowsJob(t, text, "gate"))
	work := workflowsJob(t, text, "work")
	assertIn(t, "if: ${{ vars.RELEASE_LINE_OWNER != 'false' && (!cancelled() && (inputs.plan_ref || ", work)
	afterSteps := strings.SplitN(work, "    steps:\n", 2)
	if len(afterSteps) < 2 {
		t.Fatal("IndexError: the work job has no steps")
	}
	steps := workflowsNextStep.Split(afterSteps[1], -1)[1:]
	heads := []string{}
	for _, body := range steps {
		heads = append(heads, strings.SplitN(body, "\n", 2)[0])
	}
	index := func(head string) int {
		t.Helper()
		i := slices.Index(heads, head)
		if i < 0 {
			t.Fatalf("ValueError: %q is not in list", head)
		}
		return i
	}
	check := index("name: The loop's plan, held to providers.json")
	assertLess(t, check, index("name: Doctor (stops here, before any model call, if "+
		"something is missing)"))
	for i, body := range steps {
		if strings.Contains(body, "secrets[") {
			if !(i > check) {
				t.Fatalf("%d not greater than %d %s", i, check, heads[i])
			}
		}
	}
	assertIn(t, `harness plan-fetch --ref "$PLAN_REF" --out `+
		`"$RUNNER_TEMP/plan/plan.json" --check`, work)
	deliver := workflowsJob(t, text, "deliver")
	assertIn(t, "if: ${{ vars.RELEASE_LINE_OWNER != 'false' && (always() && !inputs.plan_ref && contains(", deliver)
	assertNotIn(t, "plan-fetch", deliver)
	assertIn(t, "name: plan\n", deliver)
}

func TestWorkflows_PlansRunOneAtATimeAndRunsInParallel(t *testing.T) {
	text := workflowsNight(t)
	assertNotRegex(t, text, `^concurrency:`, "a workflow-wide group would serialize runs")
	assertIn(t, "group: bot-night-plan", workflowsJob(t, text, "plan"))
}

var workflowsStepName = regexp.MustCompile(`- name: (.*)`)

// bright-bots-harness treats `Build, check and review` as this bot spending, and its own gate
// must never look like spending (bot/harness/quiet.py).
func TestWorkflows_TheStepNamesThePartnerReads(t *testing.T) {
	text := workflowsNight(t)
	work := workflowsJob(t, text, "work")
	assertIn(t, "- name: Build, check and review", work)
	gate := workflowsJob(t, text, "gate")
	assertIn(t, "- name: Wait until the subscription is quiet", gate)
	cfg := config.Load("", map[string]string{})
	prefixes := []string{}
	for _, partner := range cfg.Quiet.Partners {
		partner.Workflows.Items(func(_ string, steps any) bool {
			prefixes = append(prefixes, pyjson.Strings(steps)...)
			return true
		})
	}
	for _, name := range workflowsFindall(workflowsStepName, text) {
		if strings.HasPrefix(name, "Build, check and review") {
			continue
		}
		assertTrue(t, !slices.ContainsFunc(prefixes, func(p string) bool {
			return strings.HasPrefix(name, p)
		}), name)
	}
}

var workflowsStepHead = regexp.MustCompile(`(?m)^      - (?:name|uses): (.*)$`)

func TestWorkflows_HaltIsTheFirstStepOfTheGateAndThePlan(t *testing.T) {
	text := workflowsNight(t)
	for _, name := range []string{"gate", "plan"} {
		steps := workflowsFindall(workflowsStepHead, workflowsJob(t, text, name))
		if len(steps) == 0 {
			t.Fatalf("IndexError: the %s job has no steps", name)
		}
		assertTrue(t, strings.HasPrefix(steps[0], "HALT check"), name, steps)
	}
}

func TestWorkflows_NoCheckoutKeepsCredentials(t *testing.T) {
	for _, c := range []struct{ name, text string }{
		{"bot-night.yml", workflowsRead(t, "bot-night.yml")},
		{"bot-commands.yml", workflowsRead(t, "bot-commands.yml")},
		{"ci.yml's bot selftest", workflowsSelftest(t)},
	} {
		checkouts := strings.Count(c.text, "uses: actions/checkout@")
		assertEqual(t, strings.Count(c.text, "persist-credentials: false"), checkouts, c.name)
	}
}

// workflowsWholeHistory is the `fetch-depth` of the bots' checkouts (#6049): git's own "infinite"
// depth, what `--unshallow` sends, which a server answers with the ref's whole history and no
// shallow commit. `fetch-depth: 0` would also fetch every other branch and every tag.
const workflowsWholeHistory = math.MaxInt32

// workflowsWiderCheckout is an input that makes a checkout fetch more refs than its own, or less than
// its whole tree: every branch and tag, the tags, a blob filter or a sparse checkout.
var workflowsWiderCheckout = regexp.MustCompile(`(?m)^ +(fetch-depth: 0|fetch-tags:|filter:|sparse-checkout[a-z-]*:).*$`)

// #6049: the bots' checkouts fetch the default branch alone, with all of its history (deliver's
// ancestry checks read it) and all of its tree: no other branch, no tag, no blob filter and no
// sparse checkout. The harness fetches by name every other ref it reads.
func TestWorkflows_TheBotsCheckoutsFetchTheDefaultBranchAlone(t *testing.T) {
	depth := "fetch-depth: " + strconv.Itoa(workflowsWholeHistory)
	for _, file := range []string{"bot-night.yml", "squishy-run.yml"} {
		text := workflowsRead(t, file)
		for _, name := range []string{"work", "deliver"} {
			checkout := workflowsStep(t, workflowsJob(t, text, name), "name: Checkout the default branch")
			assertIn(t, "ref: ${{ github.event.repository.default_branch || 'main' }}\n", checkout, file, name)
			assertIn(t, depth+"\n", checkout, file, name)
			assertIn(t, "persist-credentials: false", checkout, file, name)
		}
		// Every branch and every tag, a partial clone and a partial tree, wherever in the file.
		assertEqual(t, workflowsFindall(workflowsWiderCheckout, text), []string{}, file)
		assertNotIn(t, "SPARSE", text, file)
	}
}

// The depth does what the checkouts' comment says, against a remote with another branch and a tag:
// the action's fetch of `main` at that depth brings all of main's commits, leaves the repository
// whole (not shallow) and brings nothing else.
func TestWorkflows_TheCheckoutsDepthFetchesAllOfOneBranch(t *testing.T) {
	root := t.TempDir()
	origin, clone := fakes.MakeOrigin(root)
	for _, n := range []string{"2", "3"} {
		fakes.PushBranch(origin, root, "main", map[string]string{"src/game.txt": "rules v" + n + "\n"})
	}
	fakes.PushBranch(origin, root, "bot/issue-7", map[string]string{"other.txt": "elsewhere\n"})
	fakes.Git(clone, "fetch", "-q", "origin")
	fakes.Git(clone, "tag", "v1", "origin/main")
	fakes.Git(clone, "push", "-q", "origin", "v1")

	fresh := filepath.Join(root, "fresh")
	fakes.Git(root, "init", "-q", fresh)
	fakes.Git(fresh, "remote", "add", "origin", "file://"+origin)
	// actions/checkout's fetch of the branch `main` at a depth, verbatim but for its credentials.
	fetch := []string{"-c", "protocol.version=2", "fetch", "--no-tags", "--prune", "--no-recurse-submodules",
		"--depth=" + strconv.Itoa(workflowsWholeHistory), "origin",
		"+refs/heads/main*:refs/remotes/origin/main*", "+refs/tags/main*:refs/tags/main*"}
	for range 2 { // a second fetch, as on the bots' machines, leaves it as whole
		fakes.Git(fresh, fetch...)
		assertEqual(t, fakes.Git(fresh, "rev-parse", "--is-shallow-repository"), "false")
		assertEqual(t, fakes.Git(fresh, "rev-list", "--count", "origin/main"), "3")
		assertEqual(t, fakes.Git(fresh, "for-each-ref", "--format=%(refname)"), "refs/remotes/origin/main")
	}
	// One commit deep, the same fetch leaves a shallow repository, which is what the depth avoids.
	shallow := filepath.Join(root, "shallow")
	fakes.Git(root, "init", "-q", shallow)
	fakes.Git(shallow, "remote", "add", "origin", "file://"+origin)
	fakes.Git(shallow, "fetch", "--no-tags", "--depth=1", "origin", "+refs/heads/main*:refs/remotes/origin/main*")
	assertEqual(t, fakes.Git(shallow, "rev-parse", "--is-shallow-repository"), "true")
}

// A job this short, in minutes, has no time to fetch every commit's file contents.
const workflowsShortJob = 10

var (
	workflowsWholeHistoryDepth = regexp.MustCompile(`(?m)^          fetch-depth: (?:0|` + strconv.Itoa(workflowsWholeHistory) + `)(?: |$)`)
	workflowsJobMinutes        = regexp.MustCompile(`(?m)^    timeout-minutes: (\d+)(?: |$)`)
)

// patches-ship.yml's `retitle` had five minutes and spent them all in its checkout, so after 2026-12-15 no
// run of it finished and no shipped thread got its version. A short job that takes the whole history leaves
// the old file contents out; git fetches the few it reads.
func TestWorkflows_AShortJobTakesTheWholeHistoryWithoutItsFileContents(t *testing.T) {
	paths, err := filepath.Glob(filepath.Join(workflowsDir, "*.yml"))
	if err != nil {
		t.Fatal(err)
	}
	short := []string{}
	for _, path := range paths {
		file := filepath.Base(path)
		_, jobs, found := strings.Cut(workflowsRead(t, file), "\njobs:\n")
		if !found {
			t.Fatalf("%s has no jobs", file)
		}
		for _, head := range workflowsFindall(workflowsNextJob, jobs) {
			name := strings.TrimSuffix(strings.TrimSpace(head), ":")
			job := workflowsJob(t, jobs, name)
			minutes := workflowsJobMinutes.FindStringSubmatch(job)
			if minutes == nil || workflowsInt(t, minutes[1]) > workflowsShortJob {
				continue
			}
			for _, step := range workflowsNextStep.Split(job, -1) {
				if workflowsWholeHistoryDepth.MatchString(step) {
					short = append(short, file+" "+name)
					assertIn(t, "\n          filter: blob:none\n", step+"\n", file, name)
				}
			}
		}
	}
	// The job this came from is one of those read.
	assertIn(t, "patches-ship.yml retitle", short)
}

// #6049: on the bots' machines the checkout stays between jobs, and the checkout's fetch prunes the
// default branch alone. The step before it drops every other remote-tracking ref, so a branch
// deleted on GitHub cannot read as there from an earlier job, and it never fails the job.
func TestWorkflows_TheMachineForgetsTheLastJobsBranches(t *testing.T) {
	work := workflowsJob(t, workflowsNight(t), "work")
	const name = "Forget the last job's branches"
	step := workflowsStep(t, work, "name: "+name)
	assertIn(t, "if: ${{ !startsWith(env.PLAN_RUNS_ON, 'ubuntu-') }}", step)
	assertIn(t, "DEFAULT_REF: refs/remotes/origin/${{ github.event.repository.default_branch || 'main' }}\n", step)
	assertLess(t, strIndex(t, work, "- name: "+name), strIndex(t, work, "- name: Checkout the default branch"))
	script := workflowsScript(t, work, name)

	root := t.TempDir()
	origin, clone := fakes.MakeOrigin(root)
	for _, branch := range []string{"bot/issue-7", "bot/wip/7", "main-old"} {
		fakes.PushBranch(origin, root, branch, map[string]string{"other.txt": branch + "\n"})
	}
	fakes.Git(clone, "fetch", "-q", "origin")
	run := func(workspace string) error {
		cmd := exec.Command("bash", "-e", "-c", script)
		cmd.Env = append(os.Environ(), "GITHUB_WORKSPACE="+workspace, "DEFAULT_REF=refs/remotes/origin/main")
		return cmd.Run()
	}
	assertEqual(t, run(clone), nil)
	left := strings.Fields(fakes.Git(clone, "for-each-ref", "--format=%(refname)", "refs/remotes"))
	slices.Sort(left)
	// `origin/HEAD` points at the default branch: it stays, and deleting it would delete `origin/main`.
	assertEqual(t, left, []string{"refs/remotes/origin/HEAD", "refs/remotes/origin/main"})
	assertEqual(t, fakes.Git(clone, "rev-parse", "HEAD"), fakes.Git(clone, "rev-parse", "origin/main"))
	// Nothing left to forget, and no checkout there yet: neither fails the job.
	assertEqual(t, run(clone), nil)
	assertEqual(t, run(filepath.Join(root, "nowhere")), nil)
}

func TestWorkflows_EveryJobHasATimeoutAndTheGroupNeverCancels(t *testing.T) {
	text := workflowsNight(t)
	for _, name := range []string{"gate", "plan", "work", "deliver"} {
		assertRegex(t, workflowsJob(t, text, name), `timeout-minutes: \d+`)
	}
	gate := workflowsInt(t, workflowsSearch(t, `timeout-minutes: (\d+)`, workflowsJob(t, text, "gate"), 1))
	// No gate step waits any more (the quiet wait is retired), so a stuck gate fails fast.
	assertLessEqual(t, gate, 30)
	assertIn(t, "cancel-in-progress: false", text)
}

var workflowsCron = regexp.MustCompile(`cron: "([^"]+)"`)

func TestWorkflows_ARunFiresEveryHourAllDay(t *testing.T) {
	assertEqual(t, workflowsFindall(workflowsCron, workflowsNight(t)), []string{"17 * * * *"})
}

func TestWorkflows_DeliverTakesTheItemFromThePlanJobsOutputs(t *testing.T) {
	deliver := workflowsJob(t, workflowsNight(t), "deliver")
	assertIn(t, "needs.plan.outputs.action", deliver)
	assertIn(t, "needs.plan.outputs.number", deliver)
}

func TestWorkflows_TheBudgetFitsInsideTheJobTimeout(t *testing.T) {
	work := workflowsJob(t, workflowsNight(t), "work")
	timeout := workflowsInt(t, workflowsSearch(t, `timeout-minutes: (\d+)`, work, 1))
	cfg := config.Load("", map[string]string{})
	assertLess(t, cfg.JobBudgetMinutes+10, timeout)
	assertLessEqual(t, timeout, 360)
}

// bot-cache.yml saves the Rust cache the model job restores on GitHub's runners (#1263): only
// from main, with no model and no secret, keyed as the model job keys it, and holding what the
// gates compile.

const workflowsRustCache = "Swatinem/rust-cache@d1527c8f67ef9af357290475d4af4b0fab8f12e0 # v2"

func workflowsInput1(t *testing.T, inputs map[string]string, key string) string {
	t.Helper()
	v, ok := inputs[key]
	if !ok {
		t.Fatalf("KeyError: %q", key)
	}
	return v
}

func TestWorkflows_MainAloneSavesItWithNoSecretAndNoPullRequestCode(t *testing.T) {
	cache := workflowsRead(t, "bot-cache.yml")
	assertNotIn(t, "secrets", cache)
	assertNotRegex(t, cache, `(?m)^  pull_request`, "a pull request's code must not write it")
	assertIn(t, "branches: [main]", cache)
	assertRegex(t, cache, `(?m)^permissions:\n  contents: read\n`)
	assertEqual(t, workflowsInput1(t, workflowsInputs(t, cache, workflowsRustCache), "save-if"),
		"${{ github.ref == 'refs/heads/main' }}")
	assertEqual(t, strings.Count(cache, "persist-credentials: false"),
		strings.Count(cache, "uses: actions/checkout@"))
}

// A model ran in that job: what it left must not reach a later job, on another subscription,
// through the cache.
func TestWorkflows_TheModelJobRestoresAndNeverSaves(t *testing.T) {
	work := workflowsJob(t, workflowsNight(t), "work")
	assertEqual(t, workflowsInput1(t, workflowsInputs(t, work, workflowsRustCache), "save-if"), "false")
	assertIn(t, "uses: actions/cache/restore@", work)
	assertNotRegex(t, work, `uses: actions/cache(/save)?@`)
	for _, head := range []string{"uses: " + workflowsRustCache, workflowsUses(t, work, "actions/cache/restore"),
		"name: The night bot's build directories", "name: Only the pinned toolchain"} {
		assertIn(t, "if: startsWith(env.PLAN_RUNS_ON, 'ubuntu-')",
			strings.SplitN(workflowsStep(t, work, head), "\n", 2)[0], head)
	}
	// The workflow changed (#467): the harness action saves the harness binary's cache
	// (.github/actions/harness). It runs before any step is handed a secret, so nothing a model left
	// reaches a later job that way either.
	assertLess(t, strIndex(t, work, "uses: ./.github/actions/harness"),
		strIndex(t, work, "secrets["))
}

// rust-cache keys its entry on the environment, every toolchain rustup has and its own inputs, so
// a difference in any of them is a cache the model job never hits.
func TestWorkflows_BothKeyTheEntryAlike(t *testing.T) {
	cache := workflowsRead(t, "bot-cache.yml")
	work := workflowsJob(t, workflowsNight(t), "work")
	for _, name := range []string{"The night bot's build directories", "Only the pinned toolchain"} {
		assertEqual(t, workflowsScript(t, work, name), workflowsScript(t, cache, name), name)
		for _, text := range []string{work, cache} {
			assertLess(t, strIndex(t, text, "- name: "+name),
				strIndex(t, text, workflowsRustCache), name)
		}
	}
	ours, theirs := workflowsInputs(t, work, workflowsRustCache), workflowsInputs(t, cache, workflowsRustCache)
	workflowsInput1(t, ours, "save-if")
	delete(ours, "save-if")
	workflowsInput1(t, theirs, "save-if")
	delete(theirs, "save-if")
	assertEqual(t, ours, theirs)
	setup := readText(t, filepath.Join(config.RepoRoot, ".github", "actions", "setup", "action.yml"))
	assertIn(t, "for toolchain in $(rustup toolchain list --quiet); do", setup)
}

var workflowsCargo = regexp.MustCompile(`\bcargo (\w+)`)

func TestWorkflows_ItBuildsWhatTheGatesCompile(t *testing.T) {
	cache := workflowsRead(t, "bot-cache.yml")
	gates := map[string]string{}
	for _, gate := range config.Load("", map[string]string{}).Gates {
		gates[gate.Name] = gate.Run
	}
	used := map[string]bool{}
	for _, run := range gates {
		for _, sub := range workflowsFindall(workflowsCargo, run) {
			used[sub] = true
		}
	}
	assertEqual(t, used, setOf("fmt", "jackioh", "clippy", "test"))
	aliases := readText(t, filepath.Join(config.RepoRoot, ".cargo", "config.toml"))
	assertIn(t, `jackioh = "run --release -p jackioh-tools --"`, aliases)
	assertIn(t, "run: cargo build --release -p jackioh-tools\n", cache)
	assertEqual(t, workflowsInput1(t, gates, "clippy"), "cargo clippy --workspace --all-targets -- -D warnings")
	assertIn(t, "run: cargo clippy --workspace --all-targets\n", cache)
	// #6045: the gate runs CI's groups in the slot, and every crate as one command when it cannot read
	// them; the cache builds that one command's tests, so the dependencies of every group are in it.
	tests := strings.Split(workflowsInput1(t, gates, "cargo tests"), " && ")[0]
	assertEqual(t, tests, "cargo test "+gatespkg.GroupSlot)
	assertIn(t, "run: "+strings.ReplaceAll(tests, gatespkg.GroupSlot, gatespkg.Everything)+" --no-run\n", cache)
	// #8277: the web gate builds the module only for tests to load, by the script the cache runs.
	assertEqual(t, workflowsInput1(t, gates, "web tests"), "node bot/web-gate.mjs origin/main")
	assertIn(t, `run("sh", ["scripts/build-wasm.sh"])`, readText(t, filepath.Join(config.RepoRoot, "bot", "web-gate.mjs")))
	assertIn(t, "run: sh scripts/build-wasm.sh\n", cache)
}

func TestWorkflows_ActionlintReadsIt(t *testing.T) {
	assertTrue(t, workflowsLinted(t, "bot-cache.yml"))
}

func workflowsCommands(t *testing.T) string {
	t.Helper()
	return workflowsRead(t, "bot-commands.yml")
}

func TestWorkflows_NoModelAndNoPullRequestCode(t *testing.T) {
	text := workflowsCommands(t)
	for _, secret := range providers.SecretNames {
		assertNotRegex(t, text, `\b`+secret+`\s*:`)
		for _, mention := range workflowsFindall(regexp.MustCompile(`secrets\.`+secret+`\b[^}]*`), text) {
			assertTrue(t, strings.HasPrefix(mention, "secrets."+secret+" != '' && '"+secret+"'"), mention)
		}
	}
	assertNotIn(t, "secrets[", text)
	assertNotIn(t, "claude-code", text)
	// The head's repository is read only to skip a fork's pull request (#6029), never to check it out.
	assertNotIn(t, "github.event.pull_request.head", strings.ReplaceAll(text, workflowsSameRepo, ""))
	assertIn(t, "ref: ${{ github.event.repository.default_branch || 'main' }}", text)
	assertNotIn(t, "concurrency:", text)
}

func TestWorkflows_TheBotDoesNotWakeItself(t *testing.T) {
	text := workflowsCommands(t)
	cfg := config.Load("", map[string]string{})
	assertIn(t, "github.actor != '"+cfg.BotLogin+"'", text)
	assertIn(t, "'@"+cfg.BotLogin+"'", text)
	// A finished CI run arrives through ci-finished.yml, which calls this file (#6083).
	assertIn(t, "workflows: ["+cfg.CIWorkflow+"]", workflowsRead(t, "ci-finished.yml"))
}

func TestWorkflows_EveryWayARequestArrivesIsHeard(t *testing.T) {
	text := workflowsCommands(t)
	// A comment arrives through comments.yml, which calls this file (#6031).
	assertIn(t, "issue_comment:\n    types: [created, edited]", workflowsRead(t, "comments.yml"))
	assertIn(t, "uses: ./.github/workflows/bot-commands.yml", workflowsJob(t, workflowsRead(t, "comments.yml"), "bot-commands"))
	// An issue's label or assignment arrives through issues.yml, which calls it too (#6083).
	assertIn(t, "issues:\n    types: [opened, labeled, assigned]", workflowsRead(t, "issues.yml"))
	assertIn(t, "uses: ./.github/workflows/bot-commands.yml", workflowsJob(t, workflowsRead(t, "issues.yml"), "bot-commands"))
	for _, trigger := range []string{"workflow_call:",
		"pull_request_review_comment:\n    types: [created, edited]",
		"pull_request_review:", "pull_request:\n    types: [labeled, assigned, closed]",
		"workflow_dispatch:"} {
		assertIn(t, trigger, text)
	}
	// And a finished CI run through ci-finished.yml (#6083).
	assertIn(t, "workflow_run:\n    workflows: [CI]\n    types: [completed]", workflowsRead(t, "ci-finished.yml"))
	assertIn(t, "uses: ./.github/workflows/bot-commands.yml", workflowsJob(t, workflowsRead(t, "ci-finished.yml"), "bot-commands"))
	assertIn(t, "harness sweep", text)
}

func TestWorkflows_TheSweepLeavesNoGapLongerThanTenMinutes(t *testing.T) {
	crons := workflowsFindall(workflowsCron, workflowsCommands(t))
	assertEqual(t, len(crons), 1)
	parts := strings.SplitN(crons[0], " ", 2)
	if len(parts) != 2 {
		t.Fatalf("ValueError: not enough values to unpack: %q", crons[0])
	}
	minutes, rest := parts[0], parts[1]
	assertEqual(t, rest, "* * * *")
	marks := []int{}
	for _, m := range strings.Split(minutes, ",") {
		marks = append(marks, workflowsInt(t, m))
	}
	sort.Ints(marks)
	ends := append(slices.Clone(marks[1:]), marks[0]+60)
	most := 0
	for i, a := range marks {
		if gap := ends[i] - a; i == 0 || gap > most {
			most = gap
		}
	}
	assertLessEqual(t, most, 10, marks)
	assertTrue(t, !slices.Contains(marks, 0), marks) // the top of the hour is when GitHub drops the most
}

// The test that skips a fork's pull request: its run has a read-only token and no secrets (#6029).
const workflowsSameRepo = "github.event.pull_request.head.repo.full_name == github.repository"

// Both bots hear a pull request's label, assignment and closing through `pull_request` (#6029), and
// only from this repository's own branches: every clause of the filter that reads the event checks it.
func TestWorkflows_PullRequestEventsComeFromThisRepositorysBranches(t *testing.T) {
	for _, file := range []string{"bot-commands.yml", "squishy-commands.yml"} {
		text := workflowsRead(t, file)
		assertRegex(t, text, `(?m)^  pull_request:\n    types: \[labeled, assigned, closed\]`, file)
		job := workflowsJob(t, text, "event")
		filter := job[:strings.Index(job, "\n    name:")]
		reads := strings.Count(filter, "github.event_name == 'pull_request'")
		assertEqual(t, reads, 3, file)
		assertEqual(t, strings.Count(filter, workflowsSameRepo), reads, file)
	}
}

// GitHub has refused `pull_request_target` here since 2026-12-02 for want of an Actions event policy
// (infra/README.md, "pull_request_target"). No workflow uses it, so no dashboard setting can stop one
// starting (#6029).
var workflowsOnTarget = regexp.MustCompile(`(?m)^  pull_request_target:`)

func TestWorkflows_NoWorkflowUsesPullRequestTarget(t *testing.T) {
	paths, err := filepath.Glob(filepath.Join(workflowsDir, "*.yml"))
	if err != nil {
		t.Fatal(err)
	}
	using := []string{}
	for _, path := range paths {
		if workflowsOnTarget.MatchString(readText(t, path)) {
			using = append(using, filepath.Base(path))
		}
	}
	assertEqual(t, using, []string{})
	infra := readText(t, filepath.Join(config.RepoRoot, "infra", "README.md"))
	section := infra[strIndex(t, infra, "\n## pull_request_target\n"):]
	section = section[:strIndex(t, section[1:], "\n## ")+1]
	assertIn(t, "No workflow uses it", section)
	assertNotIn(t, "The policy is the owner's to set", section)
}

// #7214: a pull request the merge queue drops carries `dequeued` until it is back in, whoever opened
// it. The label is set from the queue's state, on each queue event of this repository's branches and
// by an hourly sweep of every open pull request (a conflict keeps the event from running), and it is
// the label the sweep keeps, written as `workflowLabels` says it.
func TestWorkflows_DequeuedLabelsWhatTheQueueDropped(t *testing.T) {
	text := workflowsRead(t, "dequeued.yml")
	assertRegex(t, text, `(?m)^  pull_request:\n    types: \[enqueued, dequeued\]`)
	assertRegex(t, text, `schedule:\n    - cron: "\d+ \* \* \* \*"`) // hourly
	sync := workflowsJob(t, text, "sync")
	assertIn(t, "github.event_name != 'pull_request'\n      || "+workflowsSameRepo, sync)
	assertIn(t, "(.isInMergeQueue | not)", sync)
	assertIn(t, `"RemovedFromMergeQueueEvent"`, sync)
	assertIn(t, "pullRequests(states: OPEN", sync)
	assertIn(t, `gh api "repos/$REPO/issues/$number/labels" -f "labels[]=$LABEL"`, sync)
	assertIn(t, `gh api -X DELETE "repos/$REPO/issues/$number/labels/$LABEL"`, sync)
	entry := pyjson.List(config.Labels.Get("dequeued"))
	assertIn(t, "LABEL_COLOR: "+entry[0].(string)+"\n", text)
	assertIn(t, `LABEL_SAYS: "`+entry[1].(string)+`"`, text)
}

// lock-conversations no longer depends on the policy (#6029): it runs on `pull_request`, locks
// this repository's branches as they open, skips a fork's pull request, whose read-only token
// cannot lock, and leaves it to the hourly sweep, which locks every unlocked thread.
func TestWorkflows_LockConversationsOnPullRequestAndTheSweep(t *testing.T) {
	text := workflowsRead(t, "lock-conversations.yml")
	assertNotRegex(t, text, workflowsOnTarget.String())
	assertRegex(t, text, `(?m)^  pull_request:\n    types: \[opened\]`)
	opened := workflowsJob(t, text, "opened")
	assertIn(t, "github.event_name == 'pull_request'", opened)
	assertIn(t, "github.event.pull_request.head.repo.full_name == github.repository", opened)
	sweep := workflowsJob(t, text, "sweep")
	assertIn(t, "github.event_name == 'schedule'", sweep)
	assertIn(t, "select(.locked | not)", sweep)
	assertIn(t, "state=all", sweep)
	assertRegex(t, text, `schedule:\n    - cron: "\d+ \* \* \* \*"`) // hourly
}

// A run GitHub could not start opens no issue of its own (#6029): bot-broke counts every
// workflow's startup failures each hour, one issue for a person while any exist, a comment only for
// a workflow and event it does not name yet.
func TestWorkflows_StartupFailuresOpenOneIssueEachHour(t *testing.T) {
	text := workflowsRead(t, "bot-broke.yml")
	assertRegex(t, text, `(?m)^  schedule:\n    - cron: "\d+ \* \* \* \*"`)
	assertIn(t, "github.event_name == 'workflow_run'", workflowsJob(t, text, "report"))
	job := workflowsJob(t, text, "startup")
	assertIn(t, "if: vars.RELEASE_LINE_OWNER != 'false' && (github.event_name == 'schedule' || "+
		"github.event_name == 'workflow_dispatch')", job)
	window := workflowsInt(t, workflowsSearch(t, `STARTUP_WINDOW_MINUTES: "(\d+)"`, text, 1))
	assertLessEqual(t, 60, window) // no run falls between two hours
	assertIn(t, "actions/runs?status=startup_failure&created=>=${since}", job)
	assertIn(t, "[.path, .event, .html_url]", job)
	assertIn(t, `--label human --label "priority:high"`, job)
	assertIn(t, `select(.title == env.STARTUP_TITLE)`, job)
	assertIn(t, `case "$said" in *"$key"*) continue ;; esac`, job)
	assertIn(t, "gh issue comment \"$open\"", job)
	assertNotIn(t, "actions/checkout", text)
	assertNotIn(t, "secrets.", text)
}

// The pinned status issue is rewritten after every sweep, and never fails the sweep.

func TestWorkflows_AfterTheSweepOnTheSweepsScheduleOnly(t *testing.T) {
	text := workflowsCommands(t)
	step := text[strIndex(t, text, "- name: Rewrite the pinned status issue"):]
	assertLess(t, strIndex(t, text, "harness sweep"),
		strIndex(t, text, "- name: Rewrite the pinned status issue"))
	assertIn(t, "if: github.event_name == 'schedule' || github.event_name == "+
		"'workflow_dispatch'", step)
	assertIn(t, "continue-on-error: true", step)
	assertIn(t, "run: harness dashboard", step)
	assertIn(t, "BOT_GITHUB_TOKEN: ${{ secrets.BOT_GITHUB_TOKEN }}", step)
}

// bot-status keeps the pinned status issue current every five minutes, whatever GitHub does with
// schedules: one job loops and starts the next loop itself.

func workflowsStatus(t *testing.T) string {
	t.Helper()
	return workflowsRead(t, "bot-status.yml")
}

// One job loops (#3675): its sweep every five minutes, on a goroutine of its own, and the issue
// rewritten every two, as often as the issue says.
func TestWorkflows_OneJobRewritesItEveryTwoMinutes(t *testing.T) {
	text := workflowsStatus(t)
	refresh := workflowsJob(t, text, "refresh")
	assertIn(t, "runs-on: ubuntu-latest", refresh)
	assertIn(t, "\n  EVERY_SECONDS: \"300\"\n", text)
	assertIn(t, `REWRITE_EVERY_SECONDS: "120"`, text)
	assertEqual(t, dashboard.EveryMinutes*60, 120) // what the issue says it does
	assertIn(t, "harness dashboard --sweep --stats --companions --controller \\\n"+
		`            --every "${EVERY_SECONDS}" --rewrite-every "${REWRITE_EVERY_SECONDS}" \`+"\n"+
		`            --runners-every "${RUNNERS_EVERY_SECONDS}" \`+"\n"+
		`            --gate-every "${GATE_EVERY_SECONDS}" --plan-every "${PLAN_EVERY_SECONDS}" \`+"\n"+
		`            --for "${LOOP_SECONDS}"`, refresh)
	assertIn(t, `PLAN_EVERY_SECONDS: "60"`, text) // a lane that frees up starts within a minute (#148)
	assertIn(t, `RUNNERS_EVERY_SECONDS: "60"`, text)
	assertEqual(t, dashboard.RunnersMinutes*60, 60)
	loop := workflowsInt(t, workflowsSearch(t, `LOOP_SECONDS: "(\d+)"`, text, 1))
	timeout := workflowsInt(t, workflowsSearch(t, `timeout-minutes: (\d+)`, refresh, 1))
	assertLess(t, loop, timeout*60)
	assertLessEqual(t, timeout, 360)
}

func TestWorkflows_ItStartsTheNextLoopAndAScheduleRestartsAStoppedOne(t *testing.T) {
	text := workflowsStatus(t)
	assertRegex(t, text, `schedule:\n\s+- cron: `)
	assertIn(t, "workflow_dispatch: {}", text)
	assertIn(t, "group: bot-status\n  cancel-in-progress: false", text)
	nxt := text[strIndex(t, text, "- name: Start the next loop"):]
	// Not after a cancellation, nor after a refused BOT_GITHUB_TOKEN, whose loops would fail at once (#6012).
	assertIn(t, "if: (success() || failure()) && steps.token.outputs.refused != 'true'", nxt)
	assertIn(t, `gh workflow run bot-status.yml --repo "${REPO}" --ref "${REF}"`, nxt)
	assertIn(t, "actions: write", workflowsJob(t, text, "refresh"))
}

// #7871: the loop step has a timeout of its own, under the job's, long enough for the loop and its
// drain (`cli.LoopDrain`), so a loop that runs long fails its step and the hand-off still starts the
// next loop; a job-level timeout would cancel the job and skip it. The hand-off is the step after.
func TestWorkflows_TheLoopStepTimesOutBeforeTheJobSoTheHandOffRuns(t *testing.T) {
	text := workflowsStatus(t)
	refresh := workflowsJob(t, text, "refresh")
	job := workflowsInt(t, workflowsSearch(t, `(?m)^    timeout-minutes: (\d+)$`, refresh, 1))
	loopAt := strIndex(t, refresh, "- name: Sweep every five minutes")
	handOffAt := strIndex(t, refresh, "- name: Start the next loop")
	assertLess(t, loopAt, handOffAt)
	loopStep := refresh[loopAt:handOffAt]
	step := workflowsInt(t, workflowsSearch(t, `(?m)^        timeout-minutes: (\d+)$`, loopStep, 1))
	loop := workflowsInt(t, workflowsSearch(t, `LOOP_SECONDS: "(\d+)"`, text, 1))
	assertEqual(t, cli.LoopDrain, 180.0)
	assertLess(t, loop+int(cli.LoopDrain), step*60) // the loop and its drain fit the step
	assertLess(t, step, job)                        // the step's timeout comes first
	assertEqual(t, []int{step, job}, []int{340, 345})
	// Only the hand-off and the harness's own post steps come after the loop: nothing else to wait on.
	assertEqual(t, strings.Count(refresh[handOffAt:], "- name: "), 1)
	assertIn(t, "harness dashboard --sweep", loopStep)
	assertIn(t, "if: (success() || failure())", refresh[handOffAt:])
}

func TestWorkflows_NoModelSecret(t *testing.T) {
	text := workflowsStatus(t)
	assertNotIn(t, "HARNESS_PROVIDER_SECRET", text)
	assertNotIn(t, "secrets[", text)
	assertNotIn(t, "harness work", text)
}

// #664: one job on GitHub's runner, from fixed rules: no model, no machine, no wait.

func workflowsTriage(t *testing.T) string {
	t.Helper()
	return workflowsRead(t, "triage.yml")
}

var (
	workflowsRef     = regexp.MustCompile(`ref: (.*)`)
	workflowsJobName = regexp.MustCompile(`(?m)^  (\w[\w-]*):$`)
)

func TestWorkflows_IssuesAndPullRequestsWhenOpenedNeverTheirCode(t *testing.T) {
	text := workflowsTriage(t)
	// A new issue and the label `human` arrive through issues.yml, which calls this file (#6083).
	assertIn(t, "\n  workflow_call: {}\n", text)
	assertIn(t, "uses: ./.github/workflows/triage.yml", workflowsJob(t, workflowsRead(t, "issues.yml"), "triage"))
	// `pull_request`, not `_target` (infra/README.md, "pull_request_target"): the checkout below is
	// the default branch's, never the pull request's.
	assertRegex(t, text, `(?m)^  pull_request:\n\s+types: \[opened\]`)
	assertNotRegex(t, text, workflowsOnTarget.String())
	assertRegex(t, text, `workflow_dispatch:\n\s+inputs:\n\s+number:`)
	refs := workflowsFindall(workflowsRef, text)
	assertEqual(t, len(refs), 1)
	assertIn(t, "default_branch", refs[0])
	assertIn(t, "persist-credentials: false", text)
	assertNotIn(t, "secrets.", text)
}

func TestWorkflows_OneJobOnGithubsRunnerThatRunsNoModel(t *testing.T) {
	text := workflowsTriage(t)
	jobs := strings.SplitN(text, "\njobs:\n", 2)
	if len(jobs) < 2 {
		t.Fatal("IndexError: no jobs")
	}
	assertEqual(t, workflowsFindall(workflowsJobName, jobs[1]), []string{"triage"})
	triageJob := workflowsJob(t, text, "triage")
	assertIn(t, "runs-on: ubuntu-latest", triageJob)
	assertNotIn(t, "night-vm", text)
	assertNotIn(t, "muse", strings.ToLower(text))
	assertEqual(t, workflowsGrants(t, workflowsJob(t, text, "triage")),
		map[string]string{"contents": "read", "issues": "write", "pull-requests": "write"})
	assertIn(t, `harness triage --payload "$GITHUB_EVENT_PATH"`, triageJob)
	assertIn(t, "timeout-minutes:", triageJob)
	assertTrue(t, workflowsLinted(t, "triage.yml"))
}

func TestWorkflows_OnlyHumanOfTheLabelsStartsIt(t *testing.T) {
	assertIn(t, "if: vars.RELEASE_LINE_OWNER != 'false' && (github.event_name != 'issues' || github.event.action == 'opened' || "+
		"github.event.label.name == 'human')", workflowsJob(t, workflowsTriage(t), "triage"))
}

func workflowsWake(t *testing.T) string {
	t.Helper()
	return workflowsRead(t, "claude-wake.yml")
}

func TestWorkflows_EachWakeHoldsOneSecretAndNoWriteToken(t *testing.T) {
	ping := workflowsJob(t, workflowsWake(t), "ping")
	assertIn(t, "permissions: {}", ping)
	assertEqual(t, setOf(workflowsFindall(workflowsSecretUse, ping)...),
		setOf("secrets[matrix.account.secret]"))
}

var workflowsSecretMention = regexp.MustCompile(`secrets\.(\w+)[^}]*`)

func TestWorkflows_TheClockReadsOnlyAndLearnsOnlyWhichSecretsAreSet(t *testing.T) {
	clock := workflowsJob(t, workflowsWake(t), "clock")
	assertEqual(t, workflowsGrants(t, clock), map[string]string{"contents": "read", "actions": "read"})
	for _, mention := range workflowsFindall(workflowsSecretMention, clock) {
		assertIn(t, "secrets."+mention+" != '' && '"+mention+"'", clock)
	}
	assertNotIn(t, "secrets[", clock)
}

func TestWorkflows_ItIsLinted(t *testing.T) {
	assertTrue(t, workflowsLinted(t, "claude-wake.yml"))
}

// gather.yml plays without a pause (#3740): each run plays GATHER_HOURS on the commit that
// started it, under GitHub's 6-hour job limit, so a rerun plays the same games, and as it ends it
// starts the next run on main, with a schedule to start the chain again; no push starts it. Each
// part plays to the deadline in one process that `timeout` stops there (#5175), so every part
// ends together and a stopped part is no failure.
func TestWorkflows_GatherPlaysTheNewestMainWithoutAPause(t *testing.T) {
	text := workflowsRead(t, "gather.yml")
	assertIn(t, "  schedule:\n    - cron: ", text)
	assertNotIn(t, "  push:", text)
	job := workflowsJob(t, text, "gather")
	assertIn(t, "ref: ${{ github.sha }}", job)
	assertIn(t, "runs-on: ubuntu-latest", job)
	assertIn(t, "timeout-minutes: 350", job)
	hours := regexp.MustCompile(`(?m)^  GATHER_HOURS: "(\d+)"$`).FindStringSubmatch(text)
	assertTrue(t, hours != nil, "GATHER_HOURS")
	// R6019001: past the deadline a part plays out the files it began, for at most the grace.
	grace := regexp.MustCompile(`(?m)^  GATHER_STOP_GRACE_MINUTES: "(\d+)"$`).FindStringSubmatch(text)
	assertTrue(t, grace != nil, "GATHER_STOP_GRACE_MINUTES")
	assertTrue(t, workflowsInt(t, hours[1])*60+workflowsInt(t, grace[1])+30 <= 350,
		"GATHER_HOURS and the grace past it fit GitHub's job limit")
	play := workflowsScript(t, job, workflowsGatherPlay)
	assertIn(t, `deadline=$(( $(date +%s) + HOURS * 3600 ))`, play)
	assertIn(t, `timeout "$(( deadline - $(date +%s) + GATHER_STOP_GRACE_MINUTES * 60 ))" \
            target/release/jackioh stats`, play)
	assertIn(t, `--stop-at "$deadline"`, play)
	assertIn(t, `--out "$dir" > /dev/null || status=$?`, play)
	assertIn(t, `[ "$status" -ne 0 ] && [ "$status" -ne 124 ]`, play)
	next := workflowsJob(t, text, "next")
	assertIn(t, "if: ${{ vars.RELEASE_LINE_OWNER != 'false' && (!cancelled() && vars.GATHER_ON_PATCH == 'true') }}", next)
	assertIn(t, `[ "$minutes" -lt "$GATHER_NEXT_MIN_MINUTES" ]`, next)
	assertIn(t, `gh workflow run gather.yml -R "$REPO" --ref main`, next)
	assertTrue(t, workflowsLinted(t, "gather.yml"))
}

// #3740: the gather lane holds seven of the organization's 60 hosted jobs (five until 2026-12-27, #9468),
// its seven parts, each its own equal slice of a run's GATHER_STRIDE, every job on GitHub's
// runners.
func TestWorkflows_TheGatherLaneHoldsSevenOfGithubsRunners(t *testing.T) {
	text := workflowsRead(t, "gather.yml")
	assertIn(t, "part: [1, 2, 3, 4, 5, 6, 7]\n", workflowsJob(t, text, "gather"))
	stride := regexp.MustCompile(`(?m)^  GATHER_STRIDE: "(\d+)"$`).FindStringSubmatch(text)
	assertTrue(t, stride != nil, "GATHER_STRIDE")
	assertTrue(t, workflowsInt(t, stride[1])%7 == 0, "GATHER_STRIDE splits into seven equal slices")
	assertNotIn(t, "TRAINING_ON_PC", text)
	assertNotIn(t, "jackioh-selfplay-local", text)
	assertNotIn(t, "inputs.runner", text)
}

// workflowsGatherPlay is the name of gather.yml's step that plays the games.
const workflowsGatherPlay = "play (cargo jackioh stats --series gather)"

// gather.yml plays its games and keeps them, GATHER_FILE_GAMES to a file that `stats --out-every` writes
// once every one of its games has finished (#5175). It files nothing itself (R5363000): gather-production.yml
// files each finished day once a version, through training/file-day.sh, a batch a database claims once, so a
// rerun folds no game twice.
func TestWorkflows_GatherPlaysAndKeepsItsGames(t *testing.T) {
	assertTrue(t, isFile(filepath.Join(config.RepoRoot, "training", "file-day.sh")))
	gather := workflowsRead(t, "gather.yml")
	assertTrue(t, regexp.MustCompile(`(?m)^  GATHER_FILE_GAMES: "\d+"$`).MatchString(gather), "GATHER_FILE_GAMES")
	assertTrue(t, regexp.MustCompile(`(?m)^  GATHER_FILING: "daily"$`).MatchString(gather), "GATHER_FILING")
	play := workflowsScript(t, workflowsJob(t, gather, "gather"), workflowsGatherPlay)
	assertIn(t, `--from "$from" --games "$slice" --out-every "$GATHER_FILE_GAMES" --out "$dir"`, play)
	// R9133000: every card dealt about as often, and the new ones twice as often.
	assertIn(t, `stats --series gather --even --patch "$patch"`, play)
	assertNotIn(t, "stats-import", gather)
	assertNotIn(t, "file-records.sh", gather)
	assertIn(t, `sh "$RUNNER_TEMP/$site/training/file-day.sh" "$RUNNER_TEMP/$site-server" "$day"`, workflowsRead(t, "gather-production.yml"))
}

var (
	workflowsOnPullRequest = regexp.MustCompile(`(?m)^  pull_request:`)
	workflowsJobTitle      = regexp.MustCompile(`(?m)^    name: (.+)$`)
	workflowsInputName     = regexp.MustCompile(`\$\{\{ inputs\.[\w-]+ == '[^']*' && '[^']*' \|\| '([^']*)' \}\}`)
)

func TestWorkflows_EveryRequiredCheckIsAJobThatRunsOnEveryPullRequest(t *testing.T) {
	cfg := config.Load("", map[string]string{})
	names := map[string]bool{}
	paths, err := filepath.Glob(filepath.Join(workflowsDir, "*.yml"))
	if err != nil {
		t.Fatal(err)
	}
	for _, path := range paths {
		text := readText(t, path)
		if !workflowsOnPullRequest.MatchString(text) {
			continue
		}
		for _, raw := range workflowsFindall(workflowsJobTitle, text) {
			raw = strings.Trim(strings.TrimSpace(raw), `"`)
			// A name chosen by a dispatch input (`inputs.x == 'v' && 'A' || 'B'`) is its `B` on a pull
			// request, which has no inputs.
			raw = workflowsInputName.ReplaceAllString(raw, "${1}")
			if strings.Contains(raw, "${{ matrix.browser }}") {
				for _, b := range []string{"chrome", "electron"} {
					names[strings.ReplaceAll(raw, "${{ matrix.browser }}", b)] = true
				}
			} else {
				names[raw] = true
			}
		}
	}
	missing := []string{}
	for _, check := range cfg.RequiredChecks {
		if !names[check] {
			missing = append(missing, check)
		}
	}
	assertEqual(t, missing, []string{}, "required checks with no job", missing, "jobs", sortedKeys(names))
}

// `main`'s merge queue (infra/github.json) waits for the same checks on its own builds: a workflow
// that reports one and not on `merge_group` takes every pull request out at the queue's timeout.
// The `changes` job scopes a group's diff as a pull request's.
func TestWorkflows_TheRequiredChecksRunInTheMergeQueueToo(t *testing.T) {
	text := workflowsRead(t, "ci.yml")
	assertRegex(t, text, `(?m)^  merge_group:`)
	scope := workflowsJob(t, text, "changes")
	assertIn(t, "HEAD: ${{ github.event.pull_request.head.sha"+
		" || github.event.merge_group.head_sha }}", scope)
	assertIn(t, `if [ "$EVENT" = pull_request ] || [ "$EVENT" = merge_group ]; then`, scope)
}

// Each required check's own job cancels the rest of a merge-queue build that it failed. A cancel
// that ran before a summary job would leave that check skipped, which counts as passing, so each
// waits on the summary itself and runs only on its failure.
func TestWorkflows_AFailedQueueBuildIsCancelledOnlyAfterItsCheckReported(t *testing.T) {
	text := workflowsRead(t, "ci.yml")
	jobs := [][2]string{{"rust", "rust"}, {"web", "web"}, {"e2e-smoke", "e2e smoke"}, {"db", "db"},
		{"bot-selftest", "bot selftest"}}
	values := map[string]bool{}
	for _, j := range jobs {
		values[j[1]] = true
	}
	assertEqual(t, values, setOf(config.Load("", map[string]string{}).RequiredChecks...))
	for _, j := range jobs {
		summary := j[0]
		cancel := workflowsJob(t, text, "queue-cancel-"+summary)
		assertIn(t, "needs: "+summary+"\n", cancel)
		assertIn(t, "if: ${{ failure() && github.event_name == 'merge_group' }}", cancel)
		assertIn(t, `gh run cancel "$RUN"`, cancel)
	}
}

// A queue build cancels its own pull request's older builds, which the queue rebuilt and GitHub
// leaves running, and nothing else: only on `merge_group`, only runs older than itself on its
// pull request's `gh-readonly-queue/<base>/pr-<n>-` branches, with no checkout. No required
// check waits on it and it never fails the run; the bots leave a build cancelled with no job
// failed alone (`events.QueueBuildFailed`).
func TestWorkflows_AQueueBuildCancelsOnlyItsOwnPullRequestsOlderBuilds(t *testing.T) {
	text := workflowsRead(t, "ci.yml")
	job := workflowsJob(t, text, "queue-supersede")
	assertIn(t, "if: ${{ github.event_name == 'merge_group' }}", job)
	assertIn(t, "continue-on-error: true", job)
	assertIn(t, "actions: write", job)
	assertNotIn(t, "actions/checkout", job)
	assertNotIn(t, "needs:", job)
	assertIn(t, `prefix="${branch%-*}-"`, job)
	assertIn(t, `gh-readonly-queue/*/pr-[0-9]*-) ;;`, job)
	assertIn(t, `.databaseId < $RUN and (.headBranch | startswith(\"$prefix\"))`, job)
	assertNotRegex(t, text, `(?m)^\s+needs:.*queue-supersede`) // no job waits on it
}

// spec-fold.yml (#5671): the bot's token reaches only the step that opens the fold's pull request.
// The checkout held it on 2026-12-02, and its 401 stopped the run before the fold. A refused token
// now costs the pull request alone: the fold goes up on its branch with the run's own token. The
// issue a failed run opens is the night bot's only when the fold itself failed. Anything else (the
// token, the runner, the push) goes to people (`human`), since the bot can neither read a run's log
// nor rotate a token. The one sentence it had for every failure sent two bot runs after a tree that
// was fine.
func TestWorkflows_TheSpecFoldsTokenStopsOnlyItsPullRequest(t *testing.T) {
	text := workflowsRead(t, "spec-fold.yml")
	checkout := workflowsStep(t, text, workflowsUses(t, text, "actions/checkout"))
	assertIn(t, "persist-credentials: false", checkout)
	assertNotIn(t, "secrets.", checkout)
	open := workflowsStep(t, text, "name: open the fold pull request")
	// That step and the token's daily check, which goes on past a refusal so the fold still goes up (#6012).
	check := workflowsStep(t, text, "name: BOT_GITHUB_TOKEN is accepted")
	assertIn(t, "continue-on-error: true", check)
	assertEqual(t, strings.Count(open, "secrets.BOT_GITHUB_TOKEN")+strings.Count(check, "secrets.BOT_GITHUB_TOKEN"),
		strings.Count(text, "secrets.BOT_GITHUB_TOKEN"))
	assertIn(t, "RUN_TOKEN: ${{ github.token }}", open)
	assertIn(t, `if ! user=$(gh api user`, open)
	assertIn(t, `echo "refused=true" >> "$GITHUB_OUTPUT"`, open)
	assertIn(t, "token=$RUN_TOKEN", open)
	assertIn(t, `echo "kept=true" >> "$GITHUB_OUTPUT"`, open)
	assertIn(t, "id: fold", workflowsStep(t, text, "name: fold"))
	report := workflowsStep(t, text, "name: report a failed fold")
	assertIn(t, "FOLD: ${{ steps.fold.outcome }}", report)
	assertIn(t, "REFUSED: ${{ steps.open.outputs.refused == 'true' }}", report)
	assertEqual(t, strings.Count(report, `who="bot:build"`), 1)
	assertEqual(t, strings.Count(report, `who="human"`), 2)
	assertIn(t, `--label "$who"`, report)
	assertNotIn(t, `--label "bot:build"`, report)
}

// A comment starts one workflow, comments.yml, which calls each workflow that answers a command in
// one, under a copy of that workflow's filter (#6031). The copies must not drift: every test of the
// comment, its issue or its actor in a called job's `if:` is in the calling job's, so a comment the
// called job would answer is never skipped by the caller. And a called workflow's token holds no
// more than its caller's job grants, so the caller grants every permission the called one asks for.
var workflowsCommentListeners = []struct{ file, job string }{
	{"bot-commands.yml", "event"},
	{"squishy-commands.yml", "event"},
	{"promote-production.yml", "promote"},
	{"hygiene-delete.yml", "delete"},
}

var (
	workflowsCommentTest = regexp.MustCompile(`(?:contains|startsWith)\(github\.event\.(?:comment|issue)\.[^)]*\)` +
		`|!?github\.event\.(?:comment|issue)\.[a-z_.]+(?: != '[^']*')?|github\.actor != '[^']*'`)
	workflowsPermission = regexp.MustCompile(`(?m)^ {2,6}([a-z-]+): (read|write)\b`)
	workflowsIf         = regexp.MustCompile(`(?s)\n    if: >-\n(.*?)\n    [a-z-]+:`)
)

func TestWorkflows_CommentsCallEachListenerUnderItsFilter(t *testing.T) {
	comments := workflowsRead(t, "comments.yml")
	for _, listener := range workflowsCommentListeners {
		called := workflowsRead(t, listener.file)
		assertIn(t, "\n  workflow_call: {}\n", called, listener.file)
		assertNotRegex(t, called, `(?m)^  issue_comment:`)
		caller := workflowsJob(t, comments, strings.TrimSuffix(listener.file, ".yml"))
		assertIn(t, "uses: ./.github/workflows/"+listener.file+"\n", caller)
		m := workflowsIf.FindStringSubmatch(workflowsJob(t, called, listener.job))
		if m == nil {
			t.Fatalf("%s: no `if:` on job %s", listener.file, listener.job)
		}
		tests := workflowsCommentTest.FindAllString(m[1], -1)
		assertTrue(t, len(tests) >= 3, listener.file, tests)
		for _, test := range tests {
			assertIn(t, test, caller, listener.file)
		}
		for _, p := range workflowsPermission.FindAllStringSubmatch(called, -1) {
			assertIn(t, "      "+p[1]+": "+p[2]+"\n", caller, listener.file)
		}
		// Only a workflow that reads a secret is handed them.
		assertEqual(t, strings.Contains(caller, "secrets: inherit"), strings.Contains(called, "secrets."), listener.file)
	}
}

func TestWorkflows_OnlyCommentsListensForAComment(t *testing.T) {
	paths, err := filepath.Glob(filepath.Join(workflowsDir, "*.yml"))
	if err != nil {
		t.Fatal(err)
	}
	listening := []string{}
	for _, path := range paths {
		if regexp.MustCompile(`(?m)^  issue_comment:`).MatchString(workflowsRead(t, filepath.Base(path))) {
			listening = append(listening, filepath.Base(path))
		}
	}
	assertEqual(t, listening, []string{"comments.yml"})
	assertEqual(t, len(regexp.MustCompile(`(?m)^    uses: \./\.github/workflows/`).FindAllString(workflowsRead(t, "comments.yml"), -1)),
		len(workflowsCommentListeners))
}

// An issue's opening, label or assignment starts one workflow, issues.yml, which calls each
// workflow that acts on one, under a copy of that workflow's filter (#6083), as comments.yml does
// for a comment. The copies must not drift: every test of the label, the assignee or the actor in a
// called job's `if:` is in the calling job's, and the caller grants every permission the called
// workflow asks for.
var workflowsIssueListeners = []struct {
	file, job string
	// what of the event the calling job must test, beside what the called job's `if:` tests
	tests []string
}{
	{"bot-commands.yml", "event", []string{"github.event.action == 'labeled'", "github.event.action == 'assigned'"}},
	{"squishy-commands.yml", "event", []string{"github.event.action == 'labeled'", "github.event.action == 'assigned'"}},
	{"triage.yml", "triage", []string{"github.event.action == 'opened'", "github.event.action == 'labeled'"}},
	{"lock-conversations.yml", "opened", []string{"github.event.action == 'opened'"}},
}

var workflowsIssueTest = regexp.MustCompile(`startsWith\(github\.event\.label\.name, '[^']*'\)` +
	`|github\.event\.label\.name == '[^']*'|github\.event\.assignee\.login == '[^']*'|github\.actor != '[^']*'`)

func TestWorkflows_IssuesCallEachListenerUnderItsFilter(t *testing.T) {
	issues := workflowsRead(t, "issues.yml")
	for _, listener := range workflowsIssueListeners {
		called := workflowsRead(t, listener.file)
		assertIn(t, "\n  workflow_call: {}\n", called, listener.file)
		caller := workflowsJob(t, issues, strings.TrimSuffix(listener.file, ".yml"))
		assertIn(t, "uses: ./.github/workflows/"+listener.file+"\n", caller)
		job := workflowsJob(t, called, listener.job)
		tests := workflowsIssueTest.FindAllString(job[:strings.Index(job, "\n    name:")], -1)
		for _, test := range append(tests, listener.tests...) {
			assertIn(t, test, caller, listener.file)
		}
		for _, p := range workflowsPermission.FindAllStringSubmatch(called, -1) {
			assertIn(t, "      "+p[1]+": "+p[2]+"\n", caller, listener.file)
		}
		// Only a workflow that reads a secret is handed them.
		assertEqual(t, strings.Contains(caller, "secrets: inherit"), strings.Contains(called, "secrets."), listener.file)
	}
	// The bots' filters hold a label and an assignee each; triage's holds `human`.
	assertIn(t, "startsWith(github.event.label.name, 'bot:')", workflowsJob(t, issues, "bot-commands"))
	assertIn(t, "github.event.assignee.login == 'squishy-squooby'", workflowsJob(t, issues, "squishy-commands"))
	assertIn(t, "github.event.label.name == 'human'", workflowsJob(t, issues, "triage"))
}

func TestWorkflows_OnlyIssuesListensForAnIssuesEvent(t *testing.T) {
	paths, err := filepath.Glob(filepath.Join(workflowsDir, "*.yml"))
	if err != nil {
		t.Fatal(err)
	}
	listening := []string{}
	for _, path := range paths {
		if regexp.MustCompile(`(?m)^  issues:$`).MatchString(workflowsRead(t, filepath.Base(path))) {
			listening = append(listening, filepath.Base(path))
		}
	}
	assertEqual(t, listening, []string{"issues.yml"})
	assertEqual(t, len(regexp.MustCompile(`(?m)^    uses: \./\.github/workflows/`).FindAllString(workflowsRead(t, "issues.yml"), -1)),
		len(workflowsIssueListeners))
}

// A finished CI run starts one workflow for the bots' ears and CI's budget, ci-finished.yml, which
// calls each under a copy of its filter (#6083). The listeners that do not mostly skip keep their own
// trigger: patches-ship reads every finished run, and the promotions' `branches:` keep them quiet.
var workflowsCIFinishedListeners = []struct{ file, job string }{
	{"bot-commands.yml", "event"},
	{"squishy-commands.yml", "event"},
	{"ci-duration.yml", "check"},
}

var workflowsRunTest = regexp.MustCompile(`contains\(fromJSON\('[^']*'\), github\.event\.workflow_run\.conclusion\)` +
	`|startsWith\(github\.event\.workflow_run\.head_branch, '[^']*'\)|github\.event\.workflow_run\.event == '[^']*'`)

func TestWorkflows_CIFinishedCallsEachListenerUnderItsFilter(t *testing.T) {
	finished := workflowsRead(t, "ci-finished.yml")
	for _, listener := range workflowsCIFinishedListeners {
		called := workflowsRead(t, listener.file)
		assertIn(t, "\n  workflow_call: {}\n", called, listener.file)
		assertNotRegex(t, called, `(?m)^  workflow_run:$`)
		caller := workflowsJob(t, finished, strings.TrimSuffix(listener.file, ".yml"))
		assertIn(t, "uses: ./.github/workflows/"+listener.file+"\n", caller)
		job := workflowsJob(t, called, listener.job)
		tests := workflowsRunTest.FindAllString(job[:strings.Index(job, "\n    name:")], -1)
		assertTrue(t, len(tests) >= 1, listener.file, tests)
		for _, test := range tests {
			assertIn(t, test, caller, listener.file)
		}
		for _, p := range workflowsPermission.FindAllStringSubmatch(called, -1) {
			assertIn(t, "      "+p[1]+": "+p[2]+"\n", caller, listener.file)
		}
		assertEqual(t, strings.Contains(caller, "secrets: inherit"), strings.Contains(called, "secrets."), listener.file)
	}
	assertEqual(t, len(regexp.MustCompile(`(?m)^    uses: \./\.github/workflows/`).FindAllString(finished, -1)),
		len(workflowsCIFinishedListeners))
}

// Who still listens for a finished run by itself: the three that do not mostly skip, and bot-broke,
// which listens for bot-night's runs. A new listener joins ci-finished.yml, or this list with its count.
func TestWorkflows_WhoListensForAFinishedRun(t *testing.T) {
	paths, err := filepath.Glob(filepath.Join(workflowsDir, "*.yml"))
	if err != nil {
		t.Fatal(err)
	}
	listening := []string{}
	for _, path := range paths {
		if regexp.MustCompile(`(?m)^  workflow_run:$`).MatchString(workflowsRead(t, filepath.Base(path))) {
			listening = append(listening, filepath.Base(path))
		}
	}
	assertEqual(t, listening, []string{"bot-broke.yml", "ci-finished.yml", "patches-ship.yml",
		"promote-production.yml", "promote-staging.yml"})
	assertRegex(t, workflowsRead(t, "promote-staging.yml"), `(?m)^  workflow_run:\n    workflows: \[CI\]\n    types: \[completed\]\n    branches: \[main\]`)
	assertRegex(t, workflowsRead(t, "promote-production.yml"), `(?m)^  workflow_run:\n(    .*\n)*?    branches: `)
	assertIn(t, "workflows: [bot-night]", workflowsRead(t, "bot-broke.yml"))
}
