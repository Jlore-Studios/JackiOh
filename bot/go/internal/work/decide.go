package work

// A builder decides for itself (`prompts/system.md`, Decide for yourself): nobody reads a question, so no run
// stops on one. A pass that asks anyway is told so at once and goes on in the same session, where everything it
// read is still cached (Claude's; another CLI's goes on in a fresh one, in the same worktree). Nothing goes to
// GitHub: the decision is in the report, like any other.

import (
	"strings"

	"github.com/Jlore-Studios/JackiOh/bot/go/internal/prompts"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/runner"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/sessions"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/verdicts"
)

// DecideNow is what a pass that stopped on a question is told.
var DecideNow = "## Decide it yourself\n\nYou stopped on a question. Nobody answers one, and this one was " +
	"passed on to nobody: you know this change best, so decide it now, as **Decide for yourself** in your " +
	"instructions says, finish the work that way, and record the decision and what you rejected in your report. " +
	"End as your first prompt asked, its first line the `<!-- bot: ... -->` comment. `\"human_required\": true` " +
	"is only for a step no code here can take (a secret, an account, a dashboard, a path you may not change), " +
	"never for a hard choice."

// asks is whether a builder stopped on a question: blocked, and not on what only a person can do.
func asks(report *verdicts.BuildReport) bool {
	return report.Status == "blocked" && !report.HumanRequired
}

// decideNow has a pass that stopped on a question decide it and go on, once. One that asks again is taken as it
// stands, like a report with no status: the checks and the reviewer judge what is on the branch.
func (x *Worker) decideNow(role, prompt string, asked *runner.RunResult, report *verdicts.BuildReport) (*runner.RunResult, *verdicts.BuildReport) {
	if x.Provider.CLI == "claude" && sessions.ValidID(asked.SessionID) {
		x.session.goOn = asked.SessionID
	}
	question := strings.TrimSpace(report.Question + "\n\n" + report.Body)
	built := x.Call(role, prompt+"\n\n"+DecideNow+"\n\n"+prompts.Data(question, "What you stopped on"),
		x.Wt.Cwd, false, "it stopped on a question, which it decides itself", false)
	again := verdicts.BuildReport_(built.Text)
	if asks(again) {
		again.Status = "unknown"
	}
	return built, again
}
