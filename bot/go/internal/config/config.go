// Package config is bot/harness/config.py: `<home>/config.json` for the knobs, the environment for
// secrets and run facts. The home is `.harness/` for the night bot and `.squishy/` for Squishy
// (`identity.py`, #60). This module and `identity.py` are the only ones that read `os.environ`.
package config

import (
	"fmt"
	"path/filepath"
	"slices"
	"strings"

	"github.com/Jlore-Studios/JackiOh/bot/go/internal/identity"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/providers"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/py"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/pyjson"
)

// RepoRoot is the repository root.
var RepoRoot = identity.RepoRoot

// Home is which bot this process is: the night bot's or Squishy's.
var Home = identity.Home_

var Identity = identity.Current

// Name is how the bot names itself: "the night bot" in a sentence, "Night bot" in a title.
var Name = Identity.Name

var Title = Identity.Title

// Slash is its slash command (`/harness`, `/squishy`).
var Slash = "/" + Identity.Command

// Modes are the modes beyond a plain build: Squishy's `split` and `split-bot`; the night bot has
// none (#5852).
var Modes = Identity.Modes

// Others are the other bots in the repository, whose issues this one leaves alone (`queue.owner`).
var Others = Identity.Others

// BranchPrefix starts the bot's branches: `bot/issue-<n>`, `bot/wip/<pr>`, `bot/old/…`.
var BranchPrefix = Identity.BranchPrefix

// CommitPrefix starts its commit messages (`bot: build pass 1 for #85`): the label prefix without its colons.
var CommitPrefix = strings.TrimRight(Identity.LabelPrefix, ":")

var ConfigPath = filepath.Join(Home, "config.json")

var TrustPath = filepath.Clean(Identity.Trust)

var HaltPath = Home + "/HALT"

var PromptsDir = filepath.Join(RepoRoot, "bot", "prompts")

// Marker is carried by every comment, issue and PR body the harness writes, so the event workflow
// can tell the bot's words from a person's.
var Marker = Identity.Marker

// SessionHandoffMarker marks a handoff a Claude session outside the harness leaves on an issue or
// pull request (CLAUDE.md rule 14, #2748 section 10). Both bots read it, in a claim's journal
// (`journal.SessionHandoffs`); no command, vote or mention is read from one (`commands.CommandLines`).
const SessionHandoffMarker = "<!-- jackioh-session:handoff -->"

func IsSessionHandoff(body string) bool { return strings.Contains(body, SessionHandoffMarker) }

var StateBranch = Identity.StateBranch

var StateFile string = "state.json"

var NightWorkflow = Identity.Workflow

// StatusWorkflow is the status loop's workflow: with `controller` on, its loop is the one place
// that plans and starts the night runs (#1455).
var StatusWorkflow string = "bot-status.yml"

var ProviderSecretKey string = "HARNESS_PROVIDER_SECRET"

// SecretKeys are environment keys whose values are secrets: redacted from everything the harness
// writes and stripped from the model's environment; a backend puts back only its own login.
var SecretKeys = append(append([]string{
	"BOT_GITHUB_TOKEN",
	"SQUISHY_GITHUB_TOKEN",
	"GITHUB_TOKEN",
	"GH_TOKEN",
	ProviderSecretKey,
}, providers.SecretNames...),
	"ANTHROPIC_API_KEY",
	"ANTHROPIC_AUTH_TOKEN",
	"OPENAI_API_KEY",
	"CODEX_API_KEY",
	"GEMINI_API_KEY",
	"GOOGLE_API_KEY",
	"META_API_KEY",
	"ACTIONS_RUNTIME_TOKEN",
	"ACTIONS_ID_TOKEN_REQUEST_TOKEN",
)

// LabelDescriptionMax: GitHub refuses (422) a label description longer than this (#307).
var LabelDescriptionMax int = 100

var LabelPrefix = Identity.LabelPrefix

func said(name, text string) string {
	plain := name
	if strings.HasPrefix(name, "the ") {
		plain = py.SliceFrom(name, 4)
	}
	text = strings.ReplaceAll(text, "The night bot", strings.ToUpper(py.SliceTo(name, 1))+py.SliceFrom(name, 1))
	text = strings.ReplaceAll(text, "the night bot", name)
	return strings.ReplaceAll(text, "night bot", plain)
}

type labelDef struct{ name, color, text string }

// own is the bot's own labels, by what follows the prefix. The live labels (`LiveRuns`) follow
// `build`.
var own = []labelDef{
	{"build", "1d76db", "Queued for the night bot to build"},
	{"planning", "fbca04", "The night bot is planning this now"},
	{"splitting", "fbca04", "The night bot is splitting this into parts now"},
	{"building", "fbca04", "The night bot is building this now"},
	{"revising", "fbca04", "The night bot is revising this pull request now"},
	{"fixing-ci", "fbca04", "The night bot is fixing this pull request's red CI or merge queue build now"},
	{"resolving", "fbca04", "The night bot is resolving this pull request's merge conflict now"},
	{"reviewing", "fbca04", "The night bot is reviewing this pull request now"},
	{"pr-open", "0e8a16", "The night bot opened a PR for this"},
	{"revise", "5319e7", "Queued for the night bot to revise this PR"},
	{"blocked", "b60205", "The night bot needs a person before it can go on"},
	{"pr", "c5def5", "A pull request the night bot opened"},
	{"suggestion", "d4c5f9", "An improvement the night bot suggests; add bot:build to have it built"},
	{"cross-review", "0052cc", "A night bot pull request waiting for its final audit (a review run)"},
	{"needs-plan", "1d76db", "Queued for the night bot: a model of its tier plans it first, into the description"},
	{"plan-first", "1d76db", "A person reads its plan before the night bot builds it: take this off to have it built"},
	{"planned", "0075ca", "It has a plan: in its description, which the builder starts from"},
	{"stuck", "d93f0b", "It failed every review round it had: a comment says why, for a person to review"},
	{"merging", "0e8a16", "Approved, with auto-merge on: the night bot's pull request is in CI or the merge queue"},
	{"waiting", "c5def5", "The night bot holds it for the subscription that owns it until that can start again: see its comment"},
	{"waiting-turn", "c2e0c6", "Approved: the night bot's draft waits for an overlapping pull request ahead of it to merge first"},
	{"main-red", "f9d0c4", "Red only where main is red too: the night bot holds its CI fix until main is green"},
}

// modeLabelDefs are the labels of the modes (`identity.MODES`), and of a parent whose sub-issues
// the bot made (`bot:tree`, `squishy:tree`).
var modeLabelDefs = []labelDef{
	{"split", "1d76db", "Queued for Squishy to break into sub-issues that Squishy builds"},
	{"split-bot", "0e8a16", "Queued for Squishy to break into sub-issues that the night bot builds"},
	{"tree", "c5def5", "A parent whose sub-issues the night bot made and watches; it closes once their work is on main"},
}

// saidModeLabels are the mode labels written as the night bot says them and said by the running bot
// (`said`); `split-bot` names both bots.
var saidModeLabels = []string{"tree"}

var shared = []labelDef{
	{"human", "ededed", "People do this: the night bot never queues, plans, builds or labels it"},
	{"human required", "e99695", "The night bot found it cannot do this (bot/, .github/, a secret, a dashboard): people do it"},
	// #8575: a judge-approved suggestion of the night bot's, and its pull request (`LabelOriginSuggestion`).
	{"origin: suggestion", "d4c5f9", "The night bot suggested it and its judge approved it; its pull request carries it too"},
	{"difficulty:medium", "fef2c0", "A medium model or stronger builds it (the default with no difficulty label)"},
	{"difficulty:hard", "b60205", "Only a strong model (Opus) plans, builds and reviews it"},
	{"priority:high", "d73a4a", "The night bot picks this up first"},
	{"priority:medium", "fbca04", "The night bot picks this up after priority:high"},
	{"priority:low", "0e8a16", "The night bot picks this up last, after unlabelled work"},
}

// types are the type labels (`docs/issues-and-patches.md`, Labels): every issue carries at least
// one, and they are the only labels triage gives a pull request.
var types = []labelDef{
	{"patch", "fbca04", "A numbered release of the game: cards, rules, the client, the server's features"},
	{"major version", "0052cc", "A vX.Y.0 release that changes the game or the codebase broadly, and each of its parts"},
	{"architecture", "0e8a16", "The repository, tooling, CI, deploys and agent setup"},
	{"night bot", "5319e7", "The night bot and Squishy themselves: bot/, .harness/, .squishy/ and their workflows"},
	// #2748: trackers and status issues; the bot comments on them but never queues, plans, builds or
	// splits them (`LabelTracking`).
	{"tracking", "bfd4f2", "A tracker or status issue: the bots comment on it, but never queue, plan or build it"},
}

var TypeLabels = defNames(types)

// workflowLabels are labels a workflow puts on, written exactly as it writes them (it creates its
// own with `--force`, which would undo any other colour or description).
var workflowLabels = []labelDef{
	{"production merge", "5319e7", "The merge of main into production (promote-production.yml)"},
	// #7214: dequeued.yml puts it on a pull request the merge queue took out, and off once it is back in.
	{"dequeued", "e99695", "The merge queue took it out without merging: fix what it says and queue it again"},
	// #1370: ci.yml's `rust (classify)` puts a pull request's kind and, for a card change, its tier on
	// (R1365000), and takes any other one off.
	{"kind:cards", "d93f0b", "It changes how a card plays, or its words: a patch version (#1360)"},
	{"kind:ai", "5319e7", "It changes the practice and ladder AI's decisions; no version (#1360)"},
	{"kind:app", "1d76db", "It changes the client or the server, what players see and use; no version (#1360)"},
	{"kind:internal", "c5def5", "CI, bots, tooling, docs, tests or a refactor; no version (#1360)"},
	{"tier:major", "b60205", "A set ships: the next v0.X.0 (#1360, #3944)"},
	{"tier:patch", "fbca04", "The day's patch, patches cut: the next v0.X.Y, rolling up the micros since the last (#3944)"},
	{"tier:micro", "fef2c0", "Any card change that ships no set, whatever its size: the next letter (#1360, #3944)"},
}

var KindLabels = []string{"kind:cards", "kind:ai", "kind:app", "kind:internal"}

var TierLabels = []string{"tier:major", "tier:patch", "tier:micro"}

var noSuggestions = []string{"suggestion"}

func defNames(defs []labelDef) []string {
	out := make([]string, len(defs))
	for i, d := range defs {
		out[i] = d.name
	}
	return out
}

// Labels is every label the repository uses, with its colour and description (#187). The sweep
// creates any the repository lacks; `harness setup` brings each one's colour and description back
// to this list. Each value is a (color, description) two-item list.
var Labels = labels(Identity, LabelPrefix, Modes)

type LabelSpec struct{ Name, Color, Description string }

func LabelSpecs() []LabelSpec {
	var out []LabelSpec
	Labels.Items(func(name string, v any) bool {
		spec := pyjson.Strings(v)
		out = append(out, LabelSpec{name, spec[0], spec[1]})
		return true
	})
	return out
}

func labels(id *identity.Identity, prefix string, modes []string) *pyjson.Object {
	out := pyjson.New()
	for _, d := range own {
		if id.Suggestions || !slices.Contains(noSuggestions, d.name) {
			out.Set(prefix+d.name, []any{d.color, said(id.Name, d.text)})
		}
	}
	for _, d := range modeLabelDefs {
		if d.name == "tree" && len(modes) > 0 || slices.Contains(modes, d.name) {
			text := d.text
			if slices.Contains(saidModeLabels, d.name) {
				text = said(id.Name, text)
			}
			out.Set(prefix+d.name, []any{d.color, text})
		}
	}
	for _, table := range [][]labelDef{shared, types, workflowLabels} {
		for _, d := range table {
			out.Set(d.name, []any{d.color, d.text})
		}
	}
	return out
}

var LabelBuild = LabelPrefix + "build"

// LiveRuns are the kinds of run that hold an item, each with its live label (#2748): a held item
// carries exactly one, put on by the claim (`plan.Claim`) and taken off at delivery.
var LiveRuns = []string{"planning", "splitting", "building", "revising", "fixing-ci", "resolving", "reviewing"}

var LiveLabels = liveLabels()

func liveLabels() []string {
	out := make([]string, len(LiveRuns))
	for i, run := range LiveRuns {
		out[i] = LabelPrefix + run
	}
	return out
}

var LabelPlanning = LabelPrefix + "planning"

// LabelSplitting is a split run's (Squishy's `split` and `split-bot`).
var LabelSplitting = LabelPrefix + "splitting"

var LabelBuilding = LabelPrefix + "building"

var LabelRevising = LabelPrefix + "revising"

var LabelFixingCI = LabelPrefix + "fixing-ci"

// LabelResolving is a revision's whose cause is a merge conflict (`source` "conflict", #2948): it
// merges `main` and resolves it, the harness first (`resolve`).
var LabelResolving = LabelPrefix + "resolving"

var LabelReviewing = LabelPrefix + "reviewing"

// LabelWorking is what a run put on until #2748; retired (`RetiredLabels`). A thread still
// carrying it is held as ever (`HeldLabels`); the sweep swaps it for the live label (`sweep.Labels`).
var LabelWorking = LabelPrefix + "working"

var HeldLabels = append(slices.Clone(LiveLabels), LabelWorking)

// IsLive: a run holds the thread. Every reader of "a run holds it" asks this, never one label.
func IsLive(names map[string]bool) bool {
	for _, label := range HeldLabels {
		if names[label] {
			return true
		}
	}
	return false
}

func LiveLabel(run string) string {
	if !slices.Contains(LiveRuns, run) {
		panic(fmt.Errorf("ValueError: %s is not a live run (%s)", py.Repr(run), strings.Join(LiveRuns, ", ")))
	}
	return LabelPrefix + run
}

// LiveRun is the kind of run (`LiveRuns`) that holds an item: `kind` is the item's (`build`,
// `revise`, `review`; "" reads as a build, or a revision when `pr`), `action` the run's, `mode` how
// a build is made (`queue.ModeOf`), `source` what queued a revision (`ci` is a CI fix; `conflict`
// is a resolution, #2948).
func LiveRun(kind, action, mode, source string, pr bool) string {
	if kind == "" {
		kind = "build"
		if pr {
			kind = "revise"
		}
	}
	switch {
	case kind == "review":
		return "reviewing"
	case kind == "revise" && source == "ci":
		return "fixing-ci"
	case kind == "revise" && source == "conflict":
		return "resolving"
	case kind == "revise":
		return "revising"
	case action == "plan":
		return "planning"
	case strings.HasPrefix(mode, "split"):
		return "splitting"
	}
	return "building"
}

// LabelMerging is a bot pull request whose auto-merge the bot turned on (#2748): approved, in CI or
// `main`'s merge queue. It comes off when auto-merge goes off (`queue.HoldMerge`), on merge or
// close, and in the sweep (`sweep.Merging`). A pull request a person merges never carries it.
var LabelMerging = LabelPrefix + "merging"

// LabelWaiting is an item held for the subscription that owns it (#2748, section 1): only its
// owner's 5-hour session keeps that one from taking it, and it can start again within
// `hold_minutes`. The planner and sweep put it on and take it off (`plan.SyncHolds`,
// `queue.SetWaiting`); the planner gives a held item to nobody else (`plan.Owning`, `plan.Pairs`).
var LabelWaiting = LabelPrefix + "waiting"

// LabelWaitingTurn is an approved draft that waits for an overlapping pull request ahead of it to
// merge first (#2948, section 2). A state label (`queue.StateLabels`): when that pull request
// merges, or the wait runs out (`overlap_minutes`), it is taken up again as a conflict revision on
// the same subscription and model (`plan.TakeTurn`).
var LabelWaitingTurn = LabelPrefix + "waiting-turn"

// LabelMainRed is a bot pull request held because every job it is red on is red on `main` too, at the
// same step (#6048): no CI fix is queued and no model run starts until those jobs go green there
// (`events.LiftMainHolds`). Its own label, beside the others: `LabelWaiting` says an item waits for a
// subscription, and this one waits for `main`.
var LabelMainRed = LabelPrefix + "main-red"

// LabelTracking is the type label of a tracker, the production countdown and the status issues
// (#2748): the bot never queues, plans, builds, splits or adopts it (`queue.IsHuman`).
var LabelTracking string = "tracking"
var LabelPROpen = LabelPrefix + "pr-open"
var LabelRevise = LabelPrefix + "revise"
var LabelBlocked = LabelPrefix + "blocked"
var LabelPR = LabelPrefix + "pr"

// LabelSuggestion is one of the bot's own ideas (`prompts/suggest.md`): a person who queues it
// approves it, and the label comes off (`queue.queue_build`).
var LabelSuggestion = LabelPrefix + "suggestion"

// LabelOriginSuggestion is a suggestion the bot opened that its judge approved (#8575), and the pull
// request built from it: unlike `LabelSuggestion` it stays once the issue is queued, so the work
// the bot thought of itself can be told apart from a person's.
var LabelOriginSuggestion = "origin: suggestion"

var LabelCross = LabelPrefix + "cross-review"

// LabelNeedsPlan is the Needs plan stage: a queued item (still `bot:build`) waiting for a strong
// model's plan, which goes into its description. Not a state label: it sits beside `bot:build`.
var LabelNeedsPlan = LabelPrefix + "needs-plan"

// LabelPlanned: a plan is in the description; beside `bot:build` while queued, kept after.
var LabelPlanned = LabelPrefix + "planned"

// LabelStuck: a build or revision used every review round (`max_review_cycles`) without an
// approval; its comment says why, for a person to review.
var LabelStuck = LabelPrefix + "stuck"

// ModeLabels maps a mode's label (beside the queue label, `queue.mode_of`) to its mode (#60, #505).
// `squishy:tree` marks a parent whose sub-issues the bot made, until their work is on `main`.
var ModeLabels = modeLabels()

func modeLabels() *pyjson.Object {
	out := pyjson.New()
	for _, mode := range Modes {
		out.Set(LabelPrefix+mode, mode)
	}
	return out
}

var LabelTree = LabelPrefix + "tree"

// LabelHuman: people do a thread labelled `human` (#96): a decision, an account, a secret, or
// repository work the bot may not do (bot/, .harness/, .github/) or a person is building. The bot
// never queues, plans, builds, labels or assigns it.
var LabelHuman string = "human"

// LabelHumanRequired is the bot's hand-over (#793): it found the item needs what only a person can
// do (a change to bot/, .harness/, .squishy/ or .github/, a secret, a dashboard or an account), so
// it took its own labels off, unassigned itself, assigned both people and said what in a comment.
// From then on it is `human`; taking it off hands the item back.
var LabelHumanRequired string = "human required"

// RetiredLabels are labels the sweep deletes (`sweep._labels`), which takes each off every thread
// that carries it: #664's method labels and others, `bot:working` (`LabelWorking`), and the labels
// of the method #5852 removed (`RetiredMode`, `oneshot`, `reconciling`), with `bot:tree` on a bot
// that no longer splits, the two that made a person merge a pull request (#8695: `RetiredMergeLabels`),
// and `needs decision` (`LabelNeedsDecision`).
// A parent that carried one is an ordinary issue from then on.
var RetiredLabels = retiredLabels()

// RetiredMergeLabels are the labels that held a bot pull request for a person to merge, which #8695 removed:
// an approved pull request auto-merges, after a strong model's final audit where a person used to read it.
var RetiredMergeLabels = []string{"ready for merge", "person merges"}

// LabelNeedsDecision is what both bots put on an item that waited for a person to answer a question. No run
// asks one any more (`prompts/system.md`, Decide for yourself), so the sweep queues each item still waiting on
// one again and deletes the label (`sweep.requeueQuestions`).
var LabelNeedsDecision = "needs decision"

// RetiredMode is the name of the split-into-parts-and-reconcile method #5852 removed, spelt in two
// so that no file of the bots names it (#5852's acceptance) and a check can still refuse it
// (`config_test.go`, `commands_test.go`).
const RetiredMode = "full" + "send"

// RetiredVerbs are the commands #5852 removed: each answers as unknown.
var RetiredVerbs = []string{RetiredMode, "oneshot"}

func retiredLabels() []string {
	out := []string{"method:manual", "method:use-bot", LabelPrefix + "approved",
		LabelPrefix + "needs-review", "large patch", "Info", LabelWorking, LabelNeedsDecision,
		LabelPrefix + RetiredMode, LabelPrefix + "oneshot", LabelPrefix + "reconciling"}
	out = append(out, RetiredMergeLabels...)
	if !slices.ContainsFunc(Modes, func(mode string) bool { return strings.HasPrefix(mode, "split") }) {
		out = append(out, LabelTree)
	}
	return out
}

// Difficulties decide which models may plan, build and review an item; no label counts as medium,
// and with several the hardest counts. Like `human`, these match whatever their case.
var Difficulties = []string{"medium", "hard"}

// RetiredDifficulties maps a retired difficulty to the one it reads as (#2748).
var RetiredDifficulties = map[string]string{"easy": "medium"}

func AsDifficulty(name string) string {
	if slices.Contains(Difficulties, name) {
		return name
	}
	return RetiredDifficulties[name]
}

func LabelDifficulty(lowered string) (string, bool) {
	name, ok := strings.CutPrefix(lowered, "difficulty:")
	if !ok {
		return "", false
	}
	found := AsDifficulty(name)
	return found, found != ""
}

var DifficultyLabels = difficultyLabels()

func difficultyLabels() *pyjson.Object {
	out := pyjson.New()
	for _, name := range Difficulties {
		out.Set("difficulty:"+name, name)
	}
	return out
}

var DefaultDifficulty string = "medium"

var MinTier = map[string]string{"medium": "medium", "hard": "strong"}

// PlanFloor is the weakest tier whose plan an item of each difficulty builds from (#317 part 6,
// #695). An unrated item (`UNRATED_PLAN_FLOOR`) may be rated and planned by a medium model, whose
// plan stands only if it rates the item medium (#317 part 8); a hard rating goes on to a strong
// planner.
var PlanFloor = map[string]string{"medium": "medium", "hard": "strong"}

var UnratedPlanFloor string = "medium"

// StepUpAfter is an item's own failures (not infra, a usage pause, a halt or a stop) before the bot
// escalates it (#317 part 8, #8718): a strong model is consulted at `ConsultEffort`, reads what failed and
// plans it anew, and a strong model builds that plan at `EscalatedEffort`. Its difficulty stands.
var StepUpAfter int = 3

// EscalatedStrikes is the failures of its own an escalated item's build gets before it is blocked (#8718).
var EscalatedStrikes int = 1

// EscalatedTier is the weakest tier that plans and builds an escalated item, whatever its difficulty.
const EscalatedTier = "strong"

// ConsultEffort is the effort of an escalated item's plan, and EscalatedEffort of its build, revisions and
// fixes: at least these, so a subscription that runs a role harder keeps its own.
const ConsultEffort = "xhigh"

const EscalatedEffort = "high"

// SpotCheckEffort is the effort of an after-merge spot-check (#9822), whatever its subscription's
// `review_effort`: the check measures the reviews, so a change of theirs must not change it too.
const SpotCheckEffort = "high"

// LabelPriorityHigh is the first of the pickup tiers; a thread with no priority label sits
// between medium and low (#90). Like `human`, these match whatever their case.
var LabelPriorityHigh string = "priority:high"

var LabelPriorityMedium string = "priority:medium"

var LabelPriorityLow string = "priority:low"

// SuggestionArea is one of `suggestions.areas` (#4026): its id, and what a survey of it reads
// (its directories and concerns), which its prompt names.
type SuggestionArea struct {
	ID    string
	Focus string
}

// AutoApprove is `suggestions.auto_approve`: a second model call (the judge, `prompts/judge.md`)
// reads each suggestion against the recent decisions on suggestions. One it would approve goes
// ahead by itself once it has waited `WaitHours` with no vote, no person's comment and no 👎, at
// `priority:low`, at most `PerDay` in any 24 hours (`plan.AutoApprove`; 0 caps none). Off, or left
// out, judges nothing.
type AutoApprove struct {
	Enabled   bool
	WaitHours int // how long a suggestion the judge would approve waits for a person first
	PerDay    int // the most suggestions approved by themselves in any 24 hours; 0 caps none
	Window    int // how many of the latest decisions on suggestions the judge reads
	// Votes is whether people vote on suggestions (`approve`, `reject`, #760). Off (#5483), the judge's
	// word on each is final: a vote is ignored, and no comment or 👎 holds one back.
	Votes bool
}

// SuggestionClasses are the classes a survey files each suggestion under (`prompts/suggest.md`,
// #1409). A class says what a suggestion is about and sets no priority (#9620).
var SuggestionClasses = []string{"fuzz", "checks", "telemetry", "refactor", "ai", "fairness", "security",
	"data", "polish", "feature"}

type Gate struct {
	Name           string
	Run            string
	TimeoutMinutes int
	// Machine: runs in a model job on the bot's machine too; `false` leaves it to the pull request's
	// CI (the machine's two vCPUs are shared by every job on it, GitHub's runners are not).
	Machine bool
	// Scope: the gate runs only for what the change turns on (`gates.ForChange`, #6045): a line of
	// scripts/ci-scope.sh's output (`clippy`, `web`) runs it when that line is on; `rust` runs its
	// command once for each group of .github/ci/rust-test.toml whose `rust_<group>` line is on,
	// `{group}` in `run` being the group's `test`, all inside `timeout_minutes`. Empty runs it always.
	Scope string
	// RestMinutes (`rest_minutes`): once a `rust` gate has passed every group of the crates the change
	// touches, the warm groups of the others get at most this many minutes, inside `timeout_minutes`, and
	// what does not fit is left to CI, which runs them all (#148). Nil gives them the gate's whole time.
	RestMinutes *int
	// Skip is set by `gates.ForChange` on a scoped gate the change leaves off: it is recorded as
	// skipped and passing, never run. Never read from the config.
	Skip string
	// Parts is set by `gates.ForChange` on a `rust` gate: the commands it runs, in order, one a
	// group. Never read from the config.
	Parts []GatePart
}

// GatePart is one command of a gate that runs in parts: a group's name and its command. Touched: it
// tests a crate the change touches (`gates.Order`), or it is the one command that tests every crate.
// Cold: it tests none and needs a compile of its own, so the gate leaves it to CI without starting it (#8277).
type GatePart struct {
	Name    string
	Run     string
	Touched bool
	Cold    bool
}

func NewGate(name, run string, timeoutMinutes int) *Gate {
	return &Gate{Name: name, Run: run, TimeoutMinutes: timeoutMinutes, Machine: true}
}

// ResolverTakes is what a `take` resolver takes: the version `main` brought in, or both sides'
// lines (`union`, #2948): only for a truly append-only list, since union keeps both sides of an
// edited line.
var ResolverTakes = []string{"main", "union"}

// Resolver is a file whose merge conflict the harness resolves itself (`resolve.py`): `take` the
// version `main` brought in or both sides' lines, or `run` a command that rewrites the file from
// the merged tree; one of the two. From `resolvers` in `.harness/config.json`.
type Resolver struct {
	Path           string
	Take           string
	Run            string
	TimeoutMinutes int
}

// Partner is another bot on the same subscription, and the steps of its workflows that spend it
// (Workflows: workflow to step prefixes).
type Partner struct {
	Repo      string
	Workflows *pyjson.Object
}

type Quiet struct {
	Enabled         bool
	IntervalMinutes int
	MaxWaitMinutes  int
	PingModel       string
	Partners        []*Partner
}

type Config struct {
	Root               string
	Repo               string
	DefaultBranch      string
	BotLogin           string
	BotUserID          int
	Operator           string
	Timezone           string
	MaxTurns           *pyjson.Object
	CallTimeoutMinutes int
	JobBudgetMinutes   int
	MinMinutesForACall int
	// MaxReviewCycles: review verdict rounds per in-run review loop, by difficulty (#725): a medium
	// item gets 3 verdicts from its lane owner, then its final audit; a hard item up to 10 from its
	// Opus owner. Only readable verdicts count; pauses, infra failures, halts and stops pause the count.
	MaxReviewCycles    *pyjson.Object
	MaxFailures        int
	AutoMerge          bool
	MergeMethod        string
	CIWorkflow         string
	RequiredChecks     []string
	CIReruns           int // `ci_reruns`: CI runs again on a head with no commit at most this often (#2948)
	SuggestionsEnabled bool
	// SuggestionsMaxOpen: no survey starts while this many suggestions are open (`bot:suggestion`), which
	// are only those awaiting the judge's or a person's verdict, since an approved one leaves the label and a
	// rejected one closes (#6293). It guards against a judge that has stopped answering; it does not cap how
	// many suggestions the bot makes. 0: no guard.
	SuggestionsMaxOpen int
	// SuggestionsPerSurvey: the most suggestions one survey asks for (#6293); a survey off
	// `suggestions.survey_on` asks for as many of these as its window's excess holds (`providers.SurveyRoom`).
	SuggestionsPerSurvey int
	// SuggestionsIdleMinutes: a survey is due once the excess compute has stood at
	// `SuggestionsSpareLanes` or more for this long (#797, #3659).
	SuggestionsIdleMinutes int
	// SuggestionsSpareLanes: the spare lanes (`plan.Spare`) a survey waits for (#3659): lanes free on
	// subscriptions that may start a build or a plan now, with nothing queued they can start.
	SuggestionsSpareLanes int
	// SuggestionAreas: the parts of the repository a survey keeps to (#4026), one survey each at a
	// time. None: one survey, of everything.
	SuggestionAreas []SuggestionArea
	// SuggestionsSurveyOn: the subscriptions that run surveys first (#5841), whatever their seat's tier
	// and without the excess-compute rule (#5337), and own the suggestions theirs open, so they build them
	// first. Muse (`muse-1` to `muse-4`).
	SuggestionsSurveyOn []string
	// SuggestionsWorkReserve: the share of the dearest run work could still need that a survey on any
	// other subscription keeps free in its 5-hour window (`providers.Excess`, #5841); 1 keeps all of it.
	SuggestionsWorkReserve float64
	// SuggestionsFallbackHours: a subscription `SuggestionsSurveyOn` does not name surveys only once none it
	// names has claimed a survey for this many hours (`suggest.survey_on_at`, #6051); 0 lets it whenever
	// its window has room, as before.
	SuggestionsFallbackHours float64
	AutoApprove              AutoApprove
	Quiet                    *Quiet
	ForbiddenPaths           []string
	ReviewPaths              []string
	// MigrationPaths and LockFiles merge themselves on a condition (#2986, `merge.go`): a migration
	// with no data-losing or access-changing statement, a lock that gains no package.
	MigrationPaths    []string
	LockFiles         []string
	UploadTranscripts bool
	Install           *Gate
	Gates             []*Gate
	// ResumeSessions: a run on a Claude account keeps its own session and the item's next run on the
	// same account resumes it (`internal/sessions`, #2748).
	ResumeSessions bool
	// HoldMinutes: how long a queued item waits for the subscription that owns it when only that
	// one's 5-hour window keeps it from starting (#2748, section 1; `hold.go`, `plan.Owning`); 0 holds
	// nothing.
	HoldMinutes int
	// OverlapMinutes: how long an item, or an approved pull request, waits behind another that changes the
	// same files (`plan/behind.go`, `plan/turn.go`); 0 waits for none. `HoldMinutes` when the config names
	// none (#9822).
	OverlapMinutes int
	HoldExempt     []string
	// SpotCheckEvery: every how many merged medium bot pull requests one gets the after-merge
	// spot-check (#2748, section 5; `internal/spotcheck`); 0 samples none.
	SpotCheckEvery int
	// OwnReviewRun: a run that changes code hands its lane to its own review run on the same
	// subscription (#2748, 2026-11-02; `ownreview.go`). Off, as Squishy's is: one run does all.
	OwnReviewRun bool
	// OwnReviewReserveMinutes: how long the lane stays reserved for that review run (30 when left out).
	OwnReviewReserveMinutes int
	// PlanAndBuild: one run plans and builds when the same lane will build (#6046; `plan.go`). Off: a
	// planning run, then a build in a fresh session.
	PlanAndBuild bool
	// CallTimeouts: the calls whose limit is their own and not CallTimeoutMinutes, the limit of every
	// other (`call_timeout_minutes`, `CallLimitKeys`). Read both through `CallTimeout` (#6086).
	CallTimeouts map[string]int
	// UsageHistory: the status loop records every subscription's usage over time on the usage branch
	// (#2749, `usage.go`, `internal/usage`).
	UsageHistory bool
	Pool         *providers.Pool
	Resolvers    []*Resolver
	// Controller: the status loop plans and starts the runs (#1455): bot-night's gate and plan jobs
	// run only while no loop is going.
	Controller     bool
	ControllerLoop bool
	BotToken       string
	ActionsToken   string
	Backend        string
	DryRun         bool
	// CLIBins is the binary of each CLI (`HARNESS_<CLI>_BIN` overrides it, for tests).
	CLIBins         map[string]string
	RunID           string
	ServerURL       string
	NowOverride     string
	Secrets         *providers.Secrets
	ProviderSecrets map[string]string
}

func NewConfig() *Config {
	return &Config{
		Resolvers:       []*Resolver{},
		Backend:         "cli",
		CLIBins:         map[string]string{},
		ServerURL:       "https://github.com",
		Secrets:         &providers.Secrets{Present: map[string]bool{}, Known: false},
		ProviderSecrets: map[string]string{},
	}
}

func (x *Config) SecretFor(name string) string {
	if s := x.ProviderSecrets[ProviderSecretKey]; s != "" {
		return s
	}
	return x.ProviderSecrets[name]
}

func (x *Config) Bin(cli string) string {
	if b := x.CLIBins[cli]; b != "" {
		return b
	}
	return cli
}

func (x *Config) ClaudeBin() string {
	return x.Bin("claude")
}

func (x *Config) WriteToken() string {
	if x.BotToken != "" {
		return x.BotToken
	}
	return x.ActionsToken
}

func (x *Config) RunURL() string {
	// A claim the status loop made before its run was listed has no page yet (#1455).
	if x.RunID == "" || strings.HasPrefix(x.RunID, "pending:") {
		return ""
	}
	return x.ServerURL + "/" + x.Repo + "/actions/runs/" + x.RunID
}
