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

// Modes are the modes beyond a plain build: Squishy's `oneshot`, `split`, `split-bot` and
// `fullsend`; the night bot's `fullsend` (#505).
var Modes = Identity.Modes

// Others are the other bots in the repository, whose issues this one leaves alone.
var Others = Identity.Others

// BranchPrefix is what the bot's branches start with: `bot/issue-<n>`, `bot/wip/<pr>`.
var BranchPrefix = Identity.BranchPrefix

// CommitPrefix is what its commit messages start with (`bot: build pass 1 for #85`).
var CommitPrefix = strings.TrimRight(Identity.LabelPrefix, ":")

var ConfigPath = filepath.Join(Home, "config.json")

// TrustPath is the identity's trust file.
var TrustPath = filepath.Clean(Identity.Trust)

var HaltPath = Home + "/HALT"

// PromptsDir is `bot/prompts` under the repository root.
var PromptsDir = filepath.Join(RepoRoot, "bot", "prompts")

// Marker is carried by every comment, issue and PR body the harness writes, so the event workflow
// can tell the bot's words from a person's.
var Marker = Identity.Marker

// SessionHandoffMarker marks a handoff a Claude session outside the harness leaves on an issue or
// pull request (CLAUDE.md rule 14, #2748 section 10). Both bots read it: a claim puts the newest
// trusted ones in the run's journal (`journal.SessionHandoffs`), and no command, vote or mention
// is ever read from one (`commands.CommandLines`).
const SessionHandoffMarker = "<!-- jackioh-session:handoff -->"

// IsSessionHandoff: `body` is a session's handoff (it carries SessionHandoffMarker).
func IsSessionHandoff(body string) bool { return strings.Contains(body, SessionHandoffMarker) }

var StateBranch = Identity.StateBranch

var StateFile string = "state.json"

var NightWorkflow = Identity.Workflow

// StatusWorkflow is the status loop's workflow: with `controller` on, its loop is the one place
// that plans and starts the night runs (#1455).
var StatusWorkflow string = "bot-status.yml"

// ProviderSecretKey is the environment key a run's model job receives its provider's secret in.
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

// LabelPrefix is the prefix of the labels that are the bot's own (`bot:`, `squishy:`).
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

// labelDef is one label: name, color, description.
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
	{"reconciling", "fbca04", "The night bot is reconciling this tree's parts into one pull request now"},
	{"pr-open", "0e8a16", "The night bot opened a PR for this"},
	{"revise", "5319e7", "Queued for the night bot to revise this PR"},
	{"blocked", "b60205", "The night bot needs a person before it can go on"},
	{"pr", "c5def5", "A pull request the night bot opened"},
	{"suggestion", "d4c5f9", "An improvement the night bot suggests; add bot:build to have it built"},
	{"cross-review", "0052cc", "A night bot pull request waiting for its final audit (a review run)"},
	{"needs-plan", "1d76db", "Queued for the night bot: a model of its tier plans it first, into the description"},
	{"planned", "0075ca", "It has a plan: in its description, which the builder starts from"},
	{"stuck", "d93f0b", "It failed every review round it had: a comment says why, for a person to review"},
	{"merging", "0e8a16", "Approved, with auto-merge on: the night bot's pull request is in CI or the merge queue"},
	{"waiting", "c5def5", "The night bot holds it for the subscription that owns it until that can start again: see its comment"},
	{"waiting-turn", "c2e0c6", "Approved: the night bot's draft waits for an overlapping pull request ahead of it to merge first"},
}

// modeLabelDefs are the labels of the modes (`identity.MODES`), and of a parent whose sub-issues
// the bot made (`bot:tree`, `squishy:tree`).
var modeLabelDefs = []labelDef{
	{"oneshot", "5319e7", "Queued for Squishy to build in one run, many agents at once (fullsend)"},
	{"split", "1d76db", "Queued for Squishy to break into sub-issues that Squishy builds"},
	{"split-bot", "0e8a16", "Queued for Squishy to break into sub-issues that the night bot builds"},
	{"fullsend", "b60205", "Queued for the night bot to split into parts that land on one branch, then reconcile into one PR"},
	{"tree", "c5def5", "A parent whose sub-issues the night bot made and watches; it closes once their work is on main"},
}

// saidModeLabels are the mode labels both bots have (#505), written as the night bot says them
// and said by the running bot (`said`); `split-bot` names both bots.
var saidModeLabels = []string{"fullsend", "tree"}

// shared are labels both bots use, kept as the night bot wrote them.
var shared = []labelDef{
	{"ready for merge", "0e8a16", "The night bot's reviews approved it, but auto-merge could not turn on: a person merges it"},
	// #2986, #3009: a question a person answers and the bot carries out.
	{"needs decision", "d4c5f9", "A bot asks a person to decide: its comment explains the problem and suggests; a reply revises it"},
	{"human", "ededed", "People do this: the night bot never queues, plans, builds or labels it"},
	{"human required", "e99695", "The night bot found it cannot do this (bot/, .github/, a secret, a dashboard): people do it"},
	{"person merges", "1d76db", "The bot builds it, but a person reviews and merges its pull request"},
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

// KindLabels are the labels the classifier puts on a pull request (#1370), its kind first.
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

// LabelSpec is one label: its name, colour and description.
type LabelSpec struct{ Name, Color, Description string }

// LabelSpecs is Labels' items, in order.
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

// LiveRuns are the kinds of run that hold an item, each with its live label (`bot:building`,
// #2748): while a run holds an item it carries exactly one, put on by the claim (`plan.Claim`) and
// taken off as the run is delivered.
var LiveRuns = []string{"planning", "splitting", "building", "revising", "fixing-ci", "resolving", "reviewing",
	"reconciling"}

// LiveLabels are the live labels, in `LiveRuns`' order.
var LiveLabels = liveLabels()

func liveLabels() []string {
	out := make([]string, len(LiveRuns))
	for i, run := range LiveRuns {
		out[i] = LabelPrefix + run
	}
	return out
}

// LabelPlanning is a planning run's live label.
var LabelPlanning = LabelPrefix + "planning"

// LabelSplitting is a split run's (a fullsend parent's split, or one of Squishy's).
var LabelSplitting = LabelPrefix + "splitting"

// LabelBuilding is a build's.
var LabelBuilding = LabelPrefix + "building"

// LabelRevising is a revision's.
var LabelRevising = LabelPrefix + "revising"

// LabelFixingCI is a revision's whose cause is a red CI run or the merge queue (`source` "ci").
var LabelFixingCI = LabelPrefix + "fixing-ci"

// LabelResolving is a revision's whose cause is a merge conflict (`source` "conflict", #2948): it
// merges `main` and resolves it, the harness first (`resolve`).
var LabelResolving = LabelPrefix + "resolving"

// LabelReviewing is a review run's.
var LabelReviewing = LabelPrefix + "reviewing"

// LabelReconciling is a fullsend parent's build once its parts have landed: the reconcile.
var LabelReconciling = LabelPrefix + "reconciling"

// LabelWorking is what a run that held an item put on until #2748; retired (`RetiredLabels`). A
// thread still carrying it is held as ever (`HeldLabels`), and the sweep moves it to its run's live
// label before deleting it (`sweep.Labels`).
var LabelWorking = LabelPrefix + "working"

// HeldLabels are the labels that say a run holds a thread: the live labels, and `bot:working`.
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

// LiveLabel is the live label of a kind of run (one of `LiveRuns`).
func LiveLabel(run string) string {
	if !slices.Contains(LiveRuns, run) {
		panic(fmt.Errorf("ValueError: %s is not a live run (%s)", py.Repr(run), strings.Join(LiveRuns, ", ")))
	}
	return LabelPrefix + run
}

// LiveRun is the kind of run (`LiveRuns`) that holds an item: `kind` is the item's (`build`,
// `revise`, `review`; "" reads as a build, or a revision when `pr`), `action` the run's, `mode` how
// a build is made (`queue.ModeOf`), `source` what queued a revision (`ci` is a CI fix; `conflict`
// is a resolution, #2948), and `reconcile` whether a fullsend build merges parts already split.
func LiveRun(kind, action, mode, source string, reconcile, pr bool) string {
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
	case mode == "fullsend" && reconcile:
		return "reconciling"
	case mode == "fullsend" || strings.HasPrefix(mode, "split"):
		return "splitting"
	}
	return "building"
}

// LabelMerging is a bot pull request whose auto-merge the bot turned on (#2748): approved, and in
// CI or `main`'s merge queue. It comes off when auto-merge goes off (`queue.HoldMerge`), when the
// pull request merges or closes, and in the sweep once nothing keeps it merging (`sweep.Merging`).
// A pull request a person merges (`ready for merge`, `person merges`) never carries it.
var LabelMerging = LabelPrefix + "merging"

// LabelWaiting is an item held for the subscription that owns it (#2748, section 1): only its
// owner's 5-hour session keeps that one from taking it, and it can start again within
// `hold_minutes`. The planner and the sweep put it on and take it off (`plan.SyncHolds`, through
// `queue.SetWaiting`), the planner gives a held item to nobody else (`plan.Owning`, `plan.Pairs`),
// and it comes off with the queue label (`queue.SetStateLabel`) or when a person hands it off
// (`plan.Handoff`).
var LabelWaiting = LabelPrefix + "waiting"

// LabelWaitingTurn is an approved draft that waits for an overlapping pull request ahead of it to
// merge before it goes ready (#2948, section 2): its test-merge after a pull request approved
// earlier, and conflict-free, conflicted. A state label (`queue.StateLabels`): when that pull
// request merges, or the wait runs out (`hold_minutes`), it is taken up again as a conflict
// revision on the same subscription and model (`plan.TakeTurn`).
var LabelWaitingTurn = LabelPrefix + "waiting-turn"

// LabelTracking is the type label of a tracker, the production countdown and the status issues
// (#2748): the bot may comment on one but never queues, plans, builds or splits it, nor adopts it
// as a fullsend tree: every queue path treats it as `human` (`queue.IsHuman`).
var LabelTracking string = "tracking"
var LabelPROpen = LabelPrefix + "pr-open"
var LabelRevise = LabelPrefix + "revise"
var LabelBlocked = LabelPrefix + "blocked"
var LabelPR = LabelPrefix + "pr"

// LabelSuggestion is one of the bot's own ideas (`prompts/suggest.md`): a person who queues it
// approves it, and the label comes off (`queue.queue_build`).
var LabelSuggestion = LabelPrefix + "suggestion"

// LabelReady is a bot pull request whose head the review rule approved but which auto-merge could
// not take (a review-only path, `main`'s protection, GitHub refusing it, or `auto_merge` off): it
// waits for a person to merge it. It comes off when the pull request goes back into the queue.
var LabelReady string = "ready for merge"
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
// From then on it is `human`. A person puts it on too (`triage`); taking it off hands the item back.
var LabelHumanRequired string = "human required"

// LabelPersonMerges: the bot builds and reviews it, but never auto-merges its pull request (#839):
// the pull request carries the label from its issue (`deliver._carried`). The weekly hygiene issue
// carries it.
var LabelPersonMerges string = "person merges"

// RetiredLabels are labels the bot used to have; the sweep deletes them (`sweep._labels`). #664
// took the method labels, `bot:approved`, `bot:needs-review`, `large patch` and `Info`. #2748 took
// `difficulty:easy` (`Relabelled`) and `bot:working` (`LabelWorking`).
var RetiredLabels = []string{"method:manual", "method:use-bot", LabelPrefix + "approved",
	LabelPrefix + "needs-review", "large patch", "Info", "difficulty:easy", LabelWorking}

// Relabelled is a retired label whose meaning another label carries now: the sweep gives every
// open thread that carries it the other one first (`sweep._labels`). `difficulty:easy` is
// `difficulty:medium` (#2748); a person's easy label becomes a person's medium label.
var Relabelled = map[string]string{"difficulty:easy": "difficulty:medium"}

// Difficulties decide which models may plan, build and review an item; no label counts as medium,
// and with several the hardest counts. Like `human`, these match whatever their case.
var Difficulties = []string{"medium", "hard"}

// RetiredDifficulties maps a difficulty the bot no longer has to the one it reads as (`easy` went
// in #2748).
var RetiredDifficulties = map[string]string{"easy": "medium"}

// AsDifficulty is the difficulty `name` reads as, or "" for any other name.
func AsDifficulty(name string) string {
	if slices.Contains(Difficulties, name) {
		return name
	}
	return RetiredDifficulties[name]
}

// LabelDifficulty is the difficulty a lowercased `difficulty:*` label reads as.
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

// MinTier is the weakest tier that may build an item of each difficulty (`providers.TIERS`).
var MinTier = map[string]string{"medium": "medium", "hard": "strong"}

// PartFloor is the weakest tier that may build a fullsend part (#505) of any difficulty once its
// plan meets its plan floor, on a subscription with no seat of the part's own tier (Muse): a part
// lands with no checks or review, and its tree's strong reconcile checks and reviews them all.
var PartFloor string = "medium"

// PlanFloor is the weakest tier whose plan an item of each difficulty builds from (#317 part 6,
// #695). An item no one has rated yet (`UNRATED_PLAN_FLOOR`) may be rated and planned by a medium
// model, whose plan then stands only if it rates the item medium (#317 part 8); one it rates hard
// goes on to a strong planner. The planning lane offers a medium item to medium planners first.
var PlanFloor = map[string]string{"medium": "medium", "hard": "strong"}

var UnratedPlanFloor string = "medium"

// StepUpAfter is an item's own failures (not infra, a usage pause, a halt or a stop) at one
// difficulty before the bot raises it a step; three more at hard block it (#317 part 8).
var StepUpAfter int = 3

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

// AutoApprove is `suggestions.auto_approve`: after a survey, a second model call (the judge,
// `prompts/judge.md`) reads each suggestion against the recent decisions on suggestions and says
// whether it would approve it. One it would approve goes ahead by itself once it has waited
// `WaitHours` with no vote, no person's comment and no 👎 on it, at `priority:low`, at most
// `PerDay` in any 24 hours (`plan.AutoApprove`, in the sweep; 0 caps none). Off, or left out, judges
// nothing.
type AutoApprove struct {
	Enabled   bool
	WaitHours int // how long a suggestion the judge would approve waits for a person first
	PerDay    int // the most suggestions approved by themselves in any 24 hours; 0 caps none
	Window    int // how many of the latest decisions on suggestions the judge reads
	// Votes is whether people vote on suggestions (`approve`, `reject`, #760). Off (#5483), the judge's
	// word on each is final: a vote is ignored, and no comment or 👎 holds one back.
	Votes bool
}

// SuggestionClasses are the classes a suggestion survey files each suggestion under
// (`prompts/suggest.md`, #1409). `suggestions.priorities` maps a class to the `priority:*` level
// its suggestions open with; a class it leaves out (`feature`, the owner's call) opens with none.
var SuggestionClasses = []string{"fuzz", "checks", "telemetry", "refactor", "ai", "fairness", "security",
	"data", "polish", "feature"}

var PriorityLevels = []string{"high", "medium", "low"}

type Gate struct {
	Name           string
	Run            string
	TimeoutMinutes int
	// Machine: runs in a model job on the bot's machine too; `false` leaves it to the pull request's
	// CI (the machine's two vCPUs are shared by every job on it, GitHub's runners are not).
	Machine bool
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

// Partner is another bot on the same subscription, and the steps of its workflows that spend it.
// Workflows maps a workflow to its step prefixes, each value a list of strings.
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
	// Opus owner. Only rounds ending in a readable verdict count; pauses, infra failures, halts and
	// stops keep the work and pause the count.
	MaxReviewCycles    *pyjson.Object
	MaxFailures        int
	AutoMerge          bool
	MergeMethod        string
	CIWorkflow         string
	RequiredChecks     []string
	CIReruns           int // `ci_reruns`: CI runs again on a head with no commit at most this often (#2948)
	SuggestionsEnabled bool
	SuggestionsMaxOpen int
	// SuggestionsIdleMinutes: a survey is due once the excess compute has stood at
	// `SuggestionsSpareLanes` or more for this long (#797, #3659).
	SuggestionsIdleMinutes int
	// SuggestionsSpareLanes: the spare lanes (`plan.Spare`) a survey waits for (#3659): lanes free on
	// subscriptions that may start a build or a plan now, with nothing queued they can start.
	SuggestionsSpareLanes int
	// SuggestionPriorities: suggestion class -> the priority level it opens with (#1409).
	SuggestionPriorities map[string]string
	// SuggestionAreas: the parts of the repository a survey keeps to (#4026), one survey each at a
	// time. None: one survey, of everything.
	SuggestionAreas []SuggestionArea
	// AutoApprove is `suggestions.auto_approve`: a judge reads each new suggestion.
	AutoApprove    AutoApprove
	Quiet          *Quiet
	ForbiddenPaths []string
	ReviewPaths    []string
	// MigrationPaths and LockFiles are the paths that merge themselves on a condition (#2986,
	// `merge.go`): a migration with no data-losing or access-changing statement that changes no
	// migration `main` has, and a lock that gains no package.
	MigrationPaths []string
	LockFiles      []string
	// DecisionWaitHours: how long a question with a default waits for a trusted answer before the lane
	// builds its default (#2986, `decision.go`); 0 never goes ahead.
	DecisionWaitHours int
	// DecisionAssignees: the people a question assigns while it waits (#3009, `decision.go`).
	DecisionAssignees []string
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
	// HoldExempt: the subscriptions an item never waits for (`hold_exempt`).
	HoldExempt []string
	// SpotCheckEvery: every how many merged medium bot pull requests one gets the after-merge
	// spot-check (#2748, section 5; `internal/spotcheck`); 0 samples none.
	SpotCheckEvery int
	// FullsendAdopt: a queued parent with open sub-issues is adopted as a fullsend tree by itself
	// (#2748, section 2; `fullsend.go`).
	FullsendAdopt bool
	// FullsendSendBacks: how many times a fullsend reconcile may send one part back to the
	// subscription that built it (#2748, section 2); 0 sends none.
	FullsendSendBacks int
	// OwnReviewRun: a run that changes code hands its lane to its own review run on the same
	// subscription, which reviews, fixes and approves it (#2748, 2026-11-02; `ownreview.go`). Off, as
	// Squishy's is: one run builds, checks and reviews.
	OwnReviewRun bool
	// OwnReviewReserveMinutes: how long the lane stays reserved for that review run (30 when left out).
	OwnReviewReserveMinutes int
	// UsageHistory: the status loop records every subscription's usage over time on the usage branch
	// (#2749, `usage.go`, `internal/usage`).
	UsageHistory bool
	Pool         *providers.Pool
	// Resolvers are the conflicted files the harness resolves itself when it merges `main`.
	Resolvers []*Resolver
	// MaxSelfCheckRounds: self checks a self-checking builder gets before its change goes to review.
	MaxSelfCheckRounds int
	// Controller: the status loop plans and starts the runs (#1455): bot-night's gate and plan jobs
	// run only while no loop is going.
	Controller bool
	// ControllerLoop: this process is that loop (`dashboard --controller`).
	ControllerLoop bool
	BotToken       string
	ActionsToken   string
	Backend        string
	DryRun         bool
	// CLIBins is the binary of each CLI (`HARNESS_<CLI>_BIN` overrides it, for tests).
	CLIBins     map[string]string
	RunID       string
	ServerURL   string
	NowOverride string
	// Secrets says which provider secrets the workflow has; the plan job never learns their values.
	Secrets *providers.Secrets
	// ProviderSecrets is the model job's one provider secret, or, run by hand, those this shell holds.
	ProviderSecrets map[string]string
}

// NewConfig is a Config with the dataclass's defaults set; the caller sets the rest.
func NewConfig() *Config {
	return &Config{
		Resolvers:          []*Resolver{},
		MaxSelfCheckRounds: 3,
		Backend:            "cli",
		CLIBins:            map[string]string{},
		ServerURL:          "https://github.com",
		Secrets:            &providers.Secrets{Present: map[string]bool{}, Known: false},
		ProviderSecrets:    map[string]string{},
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

// WriteToken is the token GitHub writes use: the bot account's when present, else the job's own.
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
