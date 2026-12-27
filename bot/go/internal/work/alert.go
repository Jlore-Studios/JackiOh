package work

// The code scanning alert an issue is about. `.github/ci/codeql_report.py` files one issue for each new
// CodeQL alert, and the issue is public where the alert is not, so it gives a number and nothing of the flaw.
// This job reads the alert with its own read-only token (`security-events: read`) and tells it to the model
// alone: it goes into the system prompt of every call, never into the plan, which is an artifact anyone can
// download. What the run then writes passes through `redact`, which drops the alert's own words.

import (
	"fmt"
	"regexp"
	"strconv"
	"strings"

	"github.com/Jlore-Studios/JackiOh/bot/go/internal/events"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/herr"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/prompts"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/py"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/pyjson"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/redact"
)

// alertMark is `codeql_report.py`'s MARKER.
var alertMark = regexp.MustCompile(`<!-- codeql-alert: (\d+) -->`)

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
	"- CodeQL can be wrong. When the code is safe as it stands, change nothing: only a person can dismiss an alert. " +
	"End `blocked` with `\"human_required\": true`, and let the question say only that the alert looks like a false " +
	"positive to dismiss in Security -> Code scanning."

// alertNumber is the alert this run's issue is about, or 0. The mark counts only in an issue a workflow
// opened: anyone may write one into an issue of their own, and would get the alert's words into a public run.
func (x *Worker) alertNumber() int {
	if x.GH == nil || !alertMark.MatchString(py.OrStr(x.Plan.Get("thread"), "")) {
		return 0
	}
	number := py.Or(x.Plan.Get("issue_number"), x.Plan.Get("number"))
	issue := x.GH.GetIssue(py.MustInt(number))
	if issue.Obj("user").Get("login") != events.ActionsBot {
		return 0
	}
	found := alertMark.FindAllStringSubmatch(py.OrStr(issue.Get("body"), ""), -1)
	if len(found) != 1 {
		return 0 // an issue that lists many alerts is a person's to sort (`codeql_report.py`'s CAP)
	}
	n, _ := strconv.Atoi(found[0][1])
	return n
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

// dismissAlert ends a run whose builder found nothing to change while its alert is still open. Closing the
// issue would leave the alert open for good, since the scan files each alert once, and would post the evidence.
func (x *Worker) dismissAlert() {
	x.needPersonForAlert(fmt.Sprintf("Code scanning alert %d looks like a false positive: nothing in the code needs "+
		"changing for it. Read it in Security -> Code scanning, dismiss it there with a reason if you agree, and "+
		"close this.", x.Alert), "its alert looks like a false positive, which only a person can dismiss")
}
