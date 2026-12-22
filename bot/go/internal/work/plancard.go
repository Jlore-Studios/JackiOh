package work

// The plan as a card, and the run that plans and builds (#6046, #6087, #6086).
//
// A planner rates the item first and stops there when the rating is above its seat (`ratedAbove`); else it
// writes the plan once, into its draft, and ends with one line (`Worker.planning`). With `plan_and_build` on,
// an item whose planner's lane builds it is claimed as one build that plans first (`plan.planAndBuild`): the
// harness reads the plan as after any planning call (its rating, `ratedOut`; its **Files to touch** table and
// a `**Human required:**` line, `needsAPerson`; a `bot:plan-first` label, `readFirst`), writes it into
// `result.json` before any file changes, and the first builder pass goes on in the planner's own session
// (`chainFrom`), so the code is read once.

import (
	"fmt"
	"path/filepath"
	"regexp"
	"strings"

	"github.com/Jlore-Studios/JackiOh/bot/go/internal/config"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/journal"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/prompts"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/providers"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/py"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/pyjson"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/queue"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/runner"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/sessions"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/threads"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/verdicts"
)

// ChainHead: what a builder that goes on in its planner's own session is told first (`chainPrompt`).
var ChainHead = "## Now build it, in this session\n\nYour plan is read and kept: the harness took it " +
	"from `" + PlanDraftFile + "`, which is gone, put it at the top of `" + NotesFile + "` and keeps it for " +
	"the issue's description. Nothing in it stops the build, so you build it yourself, here, in the session " +
	"that planned it: what you read is above, so do not read it again. From this message on you are the " +
	"builder, and your planning prompt's read-only rule no longer holds: edit, create and delete what the " +
	"change needs, and do not commit. Build from your plan unless the code shows it is wrong, and say where " +
	"you departed from it and why. The builder's prompt follows; the task and the checks it points to are " +
	"the ones in your planning prompt above."

// ChainThread and ChainGates stand where the builder's prompt would repeat what the session already holds.
var ChainThread = "(The task is in your planning prompt, above in this session: the issue as you read it there.)"

var ChainGates = "(The checks are listed in your planning prompt, above in this session.)"

// callLimit is the limit the last call ran under (`Worker.Call`): its role's `call_timeout_minutes`, or what
// was left of the run's time budget when that was less.
type callLimit struct {
	minutes int
	budget  bool
}

// limitKey is the `call_timeout_minutes` key of a call (#6086): its role, but for a split, which runs as the
// plan role without a draft and is no plan (`config.CallLimitSplit`).
func limitKey(role string, drafting bool) string {
	if role == "plan" && !drafting {
		return config.CallLimitSplit
	}
	return role
}

// ratedAbove is: `rated`, a planner's rating, puts the item above `seat`, which may not plan it
// (`config.PlanFloor`). A person's rating is never the planner's to give.
func (x *Worker) ratedAbove(rated map[string]string, seat *providers.Seat) bool {
	if len(rated) == 0 || x.ratingStands() {
		return false
	}
	floor, known := config.PlanFloor[rated["difficulty"]]
	return known && !providers.TierAtLeast(seat.Tier, floor)
}

// ratedOnly is: this run's planner stopped at its rating and wrote no plan (#6087).
func (x *Worker) ratedOnly() bool { return x.Result.Obj("plan").Truthy("rated_only") }

// planned is: this run has a plan of its own in its result.
func (x *Worker) planned() bool { return isObj(x.Result.Get("plan")) && !x.ratedOnly() }

func (x *Worker) finalLine() string {
	if x.ratingSource() == "person" {
		return "`Planned.` (a person rated this item, so you give no rating line)."
	}
	if x.escalated() {
		return "`Planned.` (this item's difficulty stands, so you give no rating line)."
	}
	return "your rating line, as above, and nothing after it."
}

// oneLine is a final message that is only the line the prompt asks of a planner who gives no rating
// (`finalLine`): with no draft beside it, the planner wrote no plan. Any other message with no draft is the
// plan, as it was before the draft became the plan.
var oneLine = regexp.MustCompile(`(?i)^\W*planned\W*$`)

// draftFile is the planner's draft as it stands in the worktree, or "".
func (x *Worker) draftFile() string {
	path := filepath.Join(x.Wt.Cwd, PlanDraftFile)
	if !isFile(path) {
		return ""
	}
	return strings.TrimSpace(readText(path, true))
}

// noPlan is why a planning call left no plan. One stopped by its limit says which limit, since a usage cap
// reads the same from outside (#6086), and what it kept.
func (x *Worker) noPlan(seat *providers.Seat, result *runner.RunResult) string {
	said := "the planner on " + seat.Model + " wrote no plan"
	if !result.TimedOut {
		if result.Error != "" {
			said += ": " + result.Error
		}
		return said
	}
	stopped := fmt.Sprintf("its call stopped at its call limit of %d minutes (`call_timeout_minutes`), "+
		"not at a usage cap", x.lastLimit.minutes)
	if x.lastLimit.budget {
		stopped = "its call stopped when the run's time budget ran out, not at a usage cap"
	}
	kept := "it left no draft"
	if x.draftFile() != "" {
		kept = "its draft is kept for the next planner"
	}
	x.cameOfIt(stopped + "; " + kept)
	return said + ": " + stopped + "; " + kept
}

// planSession notes the session a finished planning call ran in, which the run's builder may go on in
// (`chainFrom`).
func (x *Worker) planSession(result *runner.RunResult, seat *providers.Seat) {
	x.session.planner = nil
	if result.OK && sessions.ValidID(result.SessionID) {
		x.session.planner = &seenSession{id: result.SessionID, model: seat.Model, kind: "plan", role: "plan",
			cwd: x.Wt.Cwd}
	}
}

// readFirst is the stop of a run that planned an item a person wants to read before it is built
// (`config.LabelPlanFirst`, the plan's `plan_first`): it ends planned, and the queue holds the build while
// the label is on.
func (x *Worker) readFirst() bool {
	if !x.Plan.Truthy("plan_first") {
		return false
	}
	x.Result.Set("status", "planned")
	x.Result.Set("reason", "planned on "+x.SeatFor("plan").Model+"; a person reads the plan before it is "+
		"built (`"+config.LabelPlanFirst+"`)")
	return true
}

// earlierPlan is the plan the issue's description already holds when this run plans the item again, or "": a
// planner plans over a plan only when that one no longer counts (`queue.NeedsPlan`: it came from a model
// under the item's plan floor), so it is the new planner's draft (#6087).
func (x *Worker) earlierPlan() string {
	if !x.planIn("action", "plan") && x.PlanSeat == nil {
		return ""
	}
	return threads.PlanIn(py.OrStr(x.Plan.Get("thread"), ""))
}

func (x *Worker) earlierSection(handoff *pyjson.Object) string {
	by := ""
	if handoff.Get("kind") == "plan" && handoff.Truthy("provider") {
		by = ", written by a planning run on `" + py.Str(handoff.Get("provider")) + "`"
	}
	if x.escalated() {
		// The consult (`consultText`) says what to do about it: the plan that failed is evidence, not a draft to
		// polish.
		return "\n\n## The plan that failed\n\nThis item was built from a plan" + by + ": the **Plan** section " +
			"of the issue's description above, which `" + PlanDraftFile + "` at the top of your worktree holds too. " +
			"It no longer counts. Keep of it only what you checked against the code, and replace the rest in that file."
	}
	parts := []string{"## An earlier plan\n\nThis item already has a plan" + by + ": the **Plan** section of " +
		"the issue's description above. It no longer counts, since a model of this item's tier plans it " +
		"now, and it is your draft: `" + PlanDraftFile + "` at the top of your worktree holds it. Correct " +
		"it rather than write one from nothing: check what it says against the code, keep what holds, fix " +
		"what is wrong, add what it missed, and cut it to the sections this prompt asks for (an older plan " +
		"carries steps, a checklist and code: drop them)."}
	if trail := strings.TrimSpace(py.OrStr(handoff.Get("trail"), "")); handoff.Get("kind") == "draft" && trail != "" {
		parts = append(parts, prompts.Data(trail, "The end of the last planner's session"))
	}
	return "\n\n" + strings.Join(parts, "\n\n")
}

// consultText is what the planner of an escalated item is told beside the plan prompt (#8718), or "": why it
// failed, where the failed work is, and what its plan must do about it. An item nobody could build three times
// most likely has a wrong plan or a wrong premise, so finding the cause comes before any plan.
func (x *Worker) consultText() string {
	if !x.escalated() {
		return ""
	}
	escalated := pyjson.Obj(x.Plan.Get(queue.EscalatedKey))
	parts := []string{fmt.Sprintf("## This is a consult\n\nThis item failed %d times. You are asked to find out "+
		"why before you plan it, and your plan gets one build, by a strong model: if that fails too, the item "+
		"goes to a person.\n\n"+
		"- Find the cause first. Read this item's journal (the end of it is in `%s`), the failed work, and "+
		"what the reviewers and CI said, and check each against the code. Say what is the cause and what is "+
		"only its symptom.\n"+
		"- Question the earlier plan rather than correct its wording: an assumption every attempt shared is the "+
		"likeliest cause.\n"+
		"- Make the first **Decision** the cause and what this plan does differently because of it, and give "+
		"**Acceptance** a test that fails while the cause stands.\n"+
		"- Decide what is open yourself. When only a person can do what is left (`**Human required:**`, above), "+
		"say so rather than plan another try.",
		config.StepUpAfter, journal.JournalFile)}
	parts = append(parts, prompts.Data(py.OrStr(escalated.Get("why"), "no reason recorded"), "How it failed"))
	if x.Plan.Truthy("previous_pr") {
		kept := ""
		if x.Plan.Truthy("previous_branch") {
			kept = ", and its branch is kept as `" + py.Str(x.Plan.Get("previous_branch")) + "`"
		}
		parts = append(parts, "Its last pull request, #"+py.Str(x.Plan.Get("previous_pr"))+", is closed"+kept+
			". The build starts from `main`.")
	}
	if prior := pyjson.List(x.Plan.Get("previous_findings")); len(prior) > 0 {
		var findings []*verdicts.Finding
		for _, f := range prior {
			findings = append(findings, finding(f))
		}
		parts = append(parts, x.findingsText(findings, "The last review's blocking findings"))
	}
	return "\n\n" + strings.Join(parts, "\n\n")
}

// reviseReads is who a revision's issue is read by (`threads.For`): a conflict revision gets none of the plan.
func (x *Worker) reviseReads() string {
	if x.Plan.Get("source") == "conflict" {
		return threads.Conflict
	}
	return threads.Whole
}

// chains is: this run's first builder pass may go on in its planner's session (#6046): `plan_and_build` is
// on, the planning call of this run finished and named its session, the builder runs on the model that
// planned, in the same worktree, and the CLI resumes a session (Claude's alone does, `NewSessions`). Any
// other run builds in a fresh session, from the plan in its prompt.
func (x *Worker) chains() bool {
	planner := x.session.planner
	return x.Cfg.PlanAndBuild && planner != nil && x.PlanText != "" && x.Provider.CLI == "claude" &&
		x.Wt != nil && planner.cwd == x.Wt.Cwd && planner.model == x.BuildSeat.Model
}

// chainPrompt is the first builder pass's prompt when it goes on in its planner's session, or "": the
// builder's own prompt (`values`, `previous` without the plan), with a pointer where it would repeat the task
// and the checks, which that session already holds.
func (x *Worker) chainPrompt(values *pyjson.Object, previous string) string {
	if !x.chains() {
		return ""
	}
	told := values.Copy()
	told.Set("thread", ChainThread)
	told.Set("gate_list", ChainGates)
	told.Set("previous", strings.TrimSpace(previous))
	return ChainHead + "\n\n" + x.Render("build", told)
}

// chainFrom is the planner's session and the prompt this call goes on in it with, or ("", ""): the run's
// first builder pass, once, on the model that planned.
func (x *Worker) chainFrom(kind string, request *runner.RunRequest) (string, string) {
	planner := x.session.planner
	if kind != "build" || request.Role != "build" || x.session.chain == "" || planner == nil ||
		planner.model != request.Model || planner.cwd != request.Cwd {
		return "", ""
	}
	prompt := x.session.chain + NotesAsk + x.switchAsk()
	x.session.chain = "" // once: a pass after it is a fix, in the builder's session as ever
	return planner.id, prompt
}

// noteChained records on the result's plan whether its build went on in the planner's session (`chained`),
// and why not when the CLI could not (`chain_failed`).
func (x *Worker) noteChained(failed string) {
	plan := x.Result.Obj("plan")
	if plan == nil {
		return
	}
	plan.Set("chained", failed == "")
	if failed != "" {
		plan.Set("chain_failed", failed)
	}
}
