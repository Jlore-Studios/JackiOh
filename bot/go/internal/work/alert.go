package work

// The code scanning alert an issue is about. `.github/ci/codeql_report.py` files one issue for each new
// CodeQL alert, and the issue is public where the alert is not, so it gives a number and nothing of the flaw.
// This job reads the alert with its own read-only token (`security-events: read`) and tells it to the model
// alone: it goes into the system prompt of every call, never into the plan, which is an artifact anyone can
// download. What the run then writes passes through `redact`, which drops the alert's own words.

import (
	"fmt"
	"path/filepath"
	"strings"

	"github.com/Jlore-Studios/JackiOh/bot/go/internal/alerts"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/git"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/herr"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/prompts"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/providers"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/py"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/pyjson"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/redact"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/verdicts"
)

// AlertHelpChars is how much of a rule's own help the model is given.
const AlertHelpChars = 6000

// AlertRules is what every call of a run on an alert is told beside the alert.
const AlertRules = "## The code scanning alert this issue is about\n\n" +
	"GitHub's CodeQL found what is below on `main`. The repository, its issues, its pull requests and this " +
	"bot's journal are public and the alert is not, so until the fix is on `main` nothing you write may give the " +
	"flaw away: not a title, a plan, a report, a finding, your notes, a question, a commit message or a code " +
	"comment. This rule wins over any prompt that asks you to explain the change.\n\n" +
	"- Say the alert's number and what the code does now, as for any other change. Never say which rule it broke, " +
	"that it was unsafe, how it could be misused, or what a caller could have done.\n" +
	"- A plan leaves out its **Files to touch** and names no file, line or rule: whoever builds from it is given this " +
	"alert too. A reviewer's finding says what must change, not what goes wrong until it does.\n" +
	"- Fix the cause where it lives, with a test that fails without the fix. Never silence the scanner, with a " +
	"comment, an exclusion or a rewrite that only hides the pattern from it.\n" +
	"- CodeQL can be wrong. When the code the alert points to is safe as it stands on `main`, whatever a branch now " +
	"changes, change nothing for it and say so with `\"alert\": \"false_positive\"` in the JSON of the HTML comment " +
	"your final message opens with. A planner writes no plan and answers `<!-- bot: {\"alert\": \"false_positive\"} -->`; " +
	"a builder answers `<!-- bot: {\"status\": \"blocked\", \"human_required\": true, \"alert\": \"false_positive\", " +
	"\"question\": \"Its alert looks like a false positive.\"} -->`; a reviewer adds the key beside its `verdict`, " +
	"also when the change itself is harmless, since merging one that misses the alert closes its issue with the alert " +
	"still open. Say it only when you read the code and are sure: another model then reads the alert apart from you, " +
	"and when it agrees the alert is dismissed with no person asked. Unsure, and nothing you can fix: end `blocked` " +
	"with `\"human_required\": true` and no `alert` key, the question saying only that a person must judge the alert."

// alertNumber is the alert this run's issue is about, or 0. The mark counts only in an issue a workflow
// opened: anyone may write one into an issue of their own, and would get the alert's words into a public run.
func (x *Worker) alertNumber() int {
	if x.GH == nil || !alerts.Marked(py.OrStr(x.Plan.Get("thread"), "")) {
		return 0
	}
	number := py.Or(x.Plan.Get("issue_number"), x.Plan.Get("number"))
	return alerts.Number(x.GH.GetIssue(py.MustInt(number)))
}

// readAlert puts the alert this run's issue is about, if any, into the system prompt. It says whether the run
// goes on: a build or a plan that may not read its alert would only guess, so it goes to people.
func (x *Worker) readAlert() bool {
	number := 0
	var alert *pyjson.Object
	failed, refused := herr.Catch[*herr.GitHubError](func() {
		if number = x.alertNumber(); number != 0 {
			alert = pyjson.Obj(x.GH.Request("GET", fmt.Sprintf("/repos/%s/code-scanning/alerts/%d", x.Cfg.Repo, number),
				nil, "", false, false))
		}
	})
	if refused {
		if (failed.Status == 403 || failed.Status == 404) && number != 0 && x.planIn("action", "build", "plan") {
			x.needPersonForAlert(fmt.Sprintf("Code scanning alert %d could not be read (HTTP %d). The run's work job "+
				"needs `security-events: read`, which `bot-night.yml` gives it; else fix or dismiss the alert in "+
				"Security -> Code scanning.", number, failed.Status), "it could not read its code scanning alert")
			return false
		}
		x.Result.Set("infra_scope", "repository") // not the subscription's fault
		// GitHub's answer is not quoted: a run's reason is public.
		herr.Raise(NewInterrupt(fmt.Sprintf("the code scanning alert could not be read (HTTP %d)", failed.Status),
			"infra", ""))
	}
	if number == 0 {
		return true
	}
	rule, seen := alert.Obj("rule"), alert.Obj("most_recent_instance")
	at := seen.Obj("location")
	message := strings.TrimSpace(py.OrStr(seen.Obj("message").Get("text"), ""))
	redact.Remember([]string{py.OrStr(rule.Get("id"), ""), py.OrStr(rule.Get("name"), ""),
		py.OrStr(rule.Get("description"), ""), message})
	x.Alert, x.AlertOpen = number, alert.Get("state") == "open"
	x.alertSeverity = py.OrStr(rule.Get("security_severity_level"), "")
	lines := []string{
		fmt.Sprintf("Alert %d, %s, state: %s", number, py.OrStr(rule.Get("security_severity_level"), "no severity"),
			py.OrStr(alert.Get("state"), "unknown")),
		fmt.Sprintf("Rule: %s (%s)", py.OrStr(rule.Get("id"), ""), py.OrStr(rule.Get("description"), "")),
		fmt.Sprintf("Where: %s, lines %s to %s, at commit %s", py.OrStr(at.Get("path"), "?"),
			py.Str(at.Get("start_line")), py.Str(at.Get("end_line")), py.OrStr(seen.Get("commit_sha"), "?")),
		"Message: " + message,
	}
	if help := strings.TrimSpace(py.OrStr(rule.Get("help"), "")); help != "" {
		lines = append(lines, "", "The rule's help:", "", py.SliceTo(help, AlertHelpChars))
	}
	x.System += "\n\n" + AlertRules + "\n\n" + prompts.Data(strings.Join(lines, "\n"), "The alert")
	return true
}

func (x *Worker) needPersonForAlert(question, reason string) {
	x.Result.Set("status", "blocked")
	x.Result.Set("human_required", true)
	x.Result.Set("question", question)
	x.Result.Set("reason", reason)
}

// AlertReads is how many times a second read is asked before an answer nobody can read counts as unsure.
const AlertReads = 2

// falsePositive ends a run one of whose calls, `role`'s, found that its open alert is a false positive
// (#10608). A second call then reads the alert on its own (`readAgain`): when it agrees, the run ends
// `alerts.Status` with who read it, and once deliver keeps that verdict `code-alerts.yml` dismisses the alert.
// When it does not, or no model here may read a critical alert, the item goes to people. Closing the issue here
// would leave the alert open for good, since the scan files each alert once.
func (x *Worker) falsePositive(role string) {
	first := x.SeatFor(role)
	x.cameOfIt("its alert looks like a false positive")
	x.alertSeat = x.readerSeat()
	if x.alertSeat == nil {
		x.needPersonForAlert(fmt.Sprintf("Code scanning alert %d looks like a false positive to one model, and no "+
			"strong model on its subscription could read a critical alert again. %s", x.Alert, alertAsk),
			"its alert looks like a false positive, and no strong model here can confirm it")
		return
	}
	switch x.readAgain() {
	case verdicts.FalsePositive:
		x.Result.Set("status", alerts.Status)
		x.Result.Set("reason", "two separate reads found its alert to be a false positive")
		x.Result.Set("alert", pyjson.New("number", x.Alert, "reads", []any{
			pyjson.New("model", first.Model), pyjson.New("model", x.alertSeat.Model)}))
	case "real":
		x.needPersonForAlert(fmt.Sprintf("Two reads of code scanning alert %d disagree: one found it a false positive, "+
			"the other found it real. %s", x.Alert, alertAsk), "two reads of its alert disagree")
	default:
		x.needPersonForAlert(fmt.Sprintf("Code scanning alert %d looks like a false positive to one model, and a "+
			"second read was not sure. %s", x.Alert, alertAsk), "a second read of its alert was not sure")
	}
}

// alertAsk is what a person does about an alert the bot could not settle.
const alertAsk = "Read it in Security -> Code scanning, then fix it, or dismiss it there with a reason: this closes " +
	"by itself once the alert is closed."

// readerSeat is the model the second read runs on: the subscription's strongest that reviews, and nil for a
// critical alert when that is not a strong one.
func (x *Worker) readerSeat() *providers.Seat {
	fits := []*providers.Seat{}
	for _, seat := range x.Cfg.Pool.Seats(x.Provider) {
		if seat.Does("review") {
			fits = append(fits, seat)
		}
	}
	if len(fits) == 0 {
		return nil
	}
	seat := strongestSeat(fits)
	if x.alertSeverity == alerts.Critical && !providers.TierAtLeast(seat.Tier, alerts.Strong) {
		return nil
	}
	return seat
}

// readAgain is the second read: a fresh session, in a worktree of its own at `main` as this run started from
// it, told the alert and its rules and nothing of the first read, the branch or the issue's thread. It returns
// "false_positive", "real" or "unsure", which an answer nobody can read is too.
func (x *Worker) readAgain() string {
	x.Check()
	wt := git.WorktreeAdd(x.Repo, filepath.Join(x.WorkDir, "alert"), "bot-alert-read", x.BaseSHA)
	prompt := x.Render("alert", pyjson.New("number", x.Alert, "repo", x.Cfg.Repo, "base", x.BaseSHA))
	for attempt := 1; attempt <= AlertReads; attempt++ {
		why := "read its alert again, apart from the first read"
		if attempt > 1 {
			why += ": the last answer could not be read"
		}
		result := x.Call("alert", prompt, wt.Cwd, true, why, false)
		if found := verdicts.AlertRead(result.Text); result.OK && found != "" {
			x.cameOfIt(strings.ReplaceAll(found, "_", " "))
			return found
		}
		x.cameOfIt("no verdict to read")
		x.Check()
	}
	return "unsure"
}
