// Package alerts is what becomes of a code scanning alert's issue once the bot found the alert to be a
// false positive (#10608, bot/README.md "Code scanning alerts"), and of one whose alert is no longer open.
//
// `.github/ci/codeql_report.py` files one public issue for an alert, once. The model job reads the alert
// twice (`work.Worker.falsePositive`) and may dismiss nothing; deliver keeps what the two reads came to on
// the state branch, where only the bots and people with write access write (`Verdict`). `code-alerts.yml`
// then runs this package in two jobs with no model in them: `Dismiss`, whose token may close an alert and
// write nothing else, and `Close`, which closes an issue only when GitHub says its alerts are closed.
//
// The repository, its issues and its runs' logs are public and the alerts are not, so nothing here writes
// or prints more of an alert than its number and its state, and a failed request gives its status alone.
package alerts

import (
	"fmt"
	"regexp"
	"slices"
	"strconv"
	"strings"
	"time"

	"github.com/Jlore-Studios/JackiOh/bot/go/internal/clock"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/config"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/events"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/gh"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/hctx"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/herr"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/py"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/pyjson"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/queue"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/triage"
)

// Workflow is the workflow that dismisses and closes; deliver starts it when it keeps a verdict.
const Workflow = "code-alerts.yml"

// Status is how a run ends that read its alert twice as a false positive.
const Status = "false_positive"

// VerdictKey is the item's record of those two reads.
var VerdictKey = queue.AlertVerdictKey

// Critical is the severity whose second read is a strong model's, and Strong that model's tier.
const (
	Critical = "critical"
	Strong   = "strong"
)

// GiveUp is how long a verdict waits for a dismissal that keeps failing before people get the issue.
const GiveUp = 24 * time.Hour

// falsePositive is GitHub's `dismissed_reason` for one.
const falsePositive = "false positive"

// commentChars is GitHub's longest `dismissed_comment`.
const commentChars = 280

// openIssues is the most open issues one run looks through.
const openIssues = 3000

// mark is `codeql_report.py`'s MARKER.
var mark = regexp.MustCompile(`<!-- codeql-alert: (\d+) -->`)

// Marked is whether `text` holds an alert's mark, whoever wrote it.
func Marked(text string) bool { return mark.MatchString(text) }

// Numbers are the alerts `issue` is about, none unless a workflow opened it: anyone may write a mark into an
// issue of their own.
func Numbers(issue *pyjson.Object) []int {
	found := []int{}
	if issue.Obj("user").Get("login") != events.ActionsBot || issue.Has("pull_request") {
		return found
	}
	for _, m := range mark.FindAllStringSubmatch(py.OrStr(issue.Get("body"), ""), -1) {
		if n, err := strconv.Atoi(m[1]); err == nil && n > 0 && !slices.Contains(found, n) {
			found = append(found, n)
		}
	}
	return found
}

// Number is the one alert `issue` is about, or 0: one that lists many is a person's to sort.
func Number(issue *pyjson.Object) int {
	if found := Numbers(issue); len(found) == 1 {
		return found[0]
	}
	return 0
}

// Reopened is whether somebody ever opened `issue` again after it closed. An alert's issue is reopened to
// have the alert looked at again, so the bot's word dismisses nothing of it any more.
func Reopened(client gh.Client, repo string, issue int) bool {
	path := fmt.Sprintf("/repos/%s/issues/%d/events", repo, issue)
	for _, e := range client.Paginate(path, nil, "", 1000, false) {
		if pyjson.Obj(e).Get("event") == "reopened" {
			return true
		}
	}
	return false
}

// VerdictOf is the verdict kept for `issue`, or nil.
func VerdictOf(state *pyjson.Object, issue int) *pyjson.Object {
	found, ok := state.Obj("items").Obj(strconv.Itoa(issue)).Get(VerdictKey).(*pyjson.Object)
	if !ok || found == nil || !found.Truthy("alert") {
		return nil
	}
	return found
}

// readers are the models of a verdict's two reads, in words; nil unless there are exactly two.
func readers(verdict *pyjson.Object) []string {
	said := []string{}
	for _, read := range pyjson.Objs(verdict.Get("reads")) {
		if who := py.OrStr(read.Get("who"), ""); who != "" {
			said = append(said, who)
		}
	}
	if len(said) != 2 {
		return nil
	}
	return said
}

// enough is whether `verdict` may dismiss an alert of `severity`: two reads, the second a strong model's when
// the alert is critical. The severity is GitHub's, read here, not the model job's.
func enough(verdict *pyjson.Object, severity string) bool {
	if readers(verdict) == nil {
		return false
	}
	return severity != Critical || pyjson.Objs(verdict.Get("reads"))[1].Get("tier") == Strong
}

// Outcome is what a run did, a line each, and whether anything it tried failed.
type Outcome struct {
	Lines  []string
	Failed bool
}

func (x *Outcome) say(format string, args ...any) {
	x.Lines = append(x.Lines, fmt.Sprintf(format, args...))
}

// try runs `do`, and on a failure says `what` could not be done, with the HTTP status and nothing GitHub said.
func (x *Outcome) try(what string, do func()) bool {
	err := herr.Try(do)
	if err == nil {
		return true
	}
	why := "no usable answer"
	if refused, ok := err.(*herr.GitHubError); ok {
		why = fmt.Sprintf("HTTP %d", refused.Status)
	}
	x.say("%s (%s)", what, why)
	x.Failed = true
	return false
}

func alertPath(ctx *hctx.Context, number int) string {
	return fmt.Sprintf("/repos/%s/code-scanning/alerts/%d", ctx.Cfg.Repo, number)
}

func readAlert(ctx *hctx.Context, number int) *pyjson.Object {
	found := pyjson.Obj(ctx.GH.Request("GET", alertPath(ctx, number), nil, "", false, false))
	if !found.Truthy("state") {
		herr.Raise(&herr.GitHubError{Msg: "an alert with no state", Status: 200})
	}
	return found
}

// filed are the open issues about alerts, the workflows' own.
func filed(ctx *hctx.Context) []*pyjson.Object {
	found := []*pyjson.Object{}
	for _, issue := range ctx.GH.ListIssues("", "open", openIssues, "") {
		if len(Numbers(issue)) > 0 {
			found = append(found, issue)
		}
	}
	return found
}

// halted is `.harness/HALT` or `/harness halt`, which stop these jobs too.
func halted(ctx *hctx.Context, state *pyjson.Object) bool {
	return state.Truthy("halted") || ctx.RepoHalted()
}

// held is why the bot's verdict on `issue` does not count now, or "": people have the issue, a run has it or
// is queued for it, or somebody reopened it.
func held(ctx *hctx.Context, issue *pyjson.Object) string {
	names := queue.LabelNames(issue)
	if queue.IsHuman(names) {
		return "people have it"
	}
	for _, label := range queue.StateLabels {
		if names[label] {
			return "it carries `" + label + "`"
		}
	}
	if Reopened(ctx.GH, ctx.Cfg.Repo, issue.Int("number")) {
		return "it was reopened"
	}
	return ""
}

// Dismiss dismisses, as a false positive, the alert of each open issue whose kept verdict says so. It writes
// to nothing but the alert: `Close` closes the issue, once GitHub says the alert is closed.
func Dismiss(ctx *hctx.Context) *Outcome {
	out := &Outcome{}
	state := ctx.Store.Load()
	if halted(ctx, state) {
		out.say("Halted: nothing dismissed.")
		return out
	}
	for _, issue := range filed(ctx) {
		number := issue.Int("number")
		alert, verdict := Number(issue), VerdictOf(state, number)
		if alert == 0 || verdict == nil || verdict.Int("alert") != alert {
			continue
		}
		out.try(fmt.Sprintf("#%d: alert %d could not be dismissed", number, alert), func() {
			if why := held(ctx, issue); why != "" {
				out.say("#%d: left alone, since %s.", number, why)
				return
			}
			found := readAlert(ctx, alert)
			if found.Get("state") != "open" {
				return
			}
			if !enough(verdict, py.OrStr(found.Obj("rule").Get("security_severity_level"), "")) {
				out.say("#%d: alert %d is not dismissed: its two reads are not enough for its severity.", number, alert)
				out.Failed = true
				return
			}
			who := readers(verdict)
			ctx.GH.Request("PATCH", alertPath(ctx, alert), pyjson.New("state", "dismissed",
				"dismissed_reason", falsePositive, "dismissed_comment", py.SliceTo(fmt.Sprintf(
					"Read twice by the night bot, each read apart from the other: %s, then %s. See #%d.",
					who[0], who[1], number), commentChars)), "", false, false)
			out.say("#%d: alert %d dismissed as a false positive.", number, alert)
		})
	}
	return out
}

// Close closes each open issue whose alerts are all closed, whoever closed them: the bot's verdict, a person
// or a fix. A dismissed alert needs no change, so the bot's own open pull request for it closes too. An issue
// whose verdict could not dismiss its alert for `GiveUp` goes to people, so it is never left with nobody.
func Close(ctx *hctx.Context) *Outcome {
	out := &Outcome{}
	state := ctx.Store.Load()
	if halted(ctx, state) {
		out.say("Halted: nothing closed.")
		return out
	}
	for _, issue := range filed(ctx) {
		number := issue.Int("number")
		var found []*pyjson.Object
		open := 0
		if !out.try(fmt.Sprintf("#%d: its alert could not be read, so it stays open", number), func() {
			for _, n := range Numbers(issue) {
				alert := readAlert(ctx, n)
				found = append(found, alert)
				// Only a state GitHub names as closed counts as closed.
				if s := alert.Get("state"); s != "dismissed" && s != "fixed" {
					open++
				}
			}
		}) {
			continue
		}
		verdict := VerdictOf(state, number)
		if verdict != nil && verdict.Int("alert") != Number(issue) {
			verdict = nil
		}
		if open > 0 {
			if verdict != nil && !queue.IsHuman(queue.LabelNames(issue)) && waited(ctx, verdict) {
				out.try(fmt.Sprintf("#%d could not be handed to people", number), func() {
					handOver(ctx, issue)
					out.say("#%d: its alert is still open, so people have it.", number)
				})
			}
			continue
		}
		out.try(fmt.Sprintf("#%d could not be closed", number), func() {
			closeIssue(ctx, out, issue, found, verdict)
		})
	}
	return out
}

func waited(ctx *hctx.Context, verdict *pyjson.Object) bool {
	at := clock.ParseISO(py.OrStr(verdict.Get("at"), ""))
	return at.IsZero() || ctx.Now().Sub(at) >= GiveUp
}

// handOver gives people an issue whose alert the bot's verdict could not dismiss.
func handOver(ctx *hctx.Context, issue *pyjson.Object) {
	number := issue.Int("number")
	why := fmt.Sprintf("`%s` could not dismiss it for %d hours: its runs say why", Workflow, int(GiveUp.Hours()))
	if Reopened(ctx.GH, ctx.Cfg.Repo, number) {
		why = "somebody reopened this issue since, so it is not the bot's to dismiss"
	}
	plan := &triage.Plan{}
	triage.HandToPeople(plan, issue, ctx.Cfg.BotLogin)
	triage.Apply(ctx.GH, number, plan)
	ctx.GH.AddLabels(number, []string{config.LabelHumanRequired})
	mentions := []string{}
	for _, login := range triage.Humans {
		mentions = append(mentions, "@"+login)
	}
	ctx.GH.CreateComment(number, fmt.Sprintf("%s this needs a person. The night bot read its alert twice as a "+
		"false positive, and %s. Dismiss the alert in Security -> Code scanning if you agree, and this closes by "+
		"itself.", strings.Join(mentions, " "), why))
}

func closeIssue(ctx *hctx.Context, out *Outcome, issue *pyjson.Object, found []*pyjson.Object, verdict *pyjson.Object) {
	number := issue.Int("number")
	dismissed := 0
	byBot := verdict != nil
	for _, alert := range found {
		if alert.Get("state") == "dismissed" {
			dismissed++
		}
		by := py.OrStr(alert.Obj("dismissed_by").Get("login"), events.ActionsBot)
		byBot = byBot && by == events.ActionsBot && alert.Get("dismissed_reason") == falsePositive
	}
	what, them := "Its alert was", "the alert"
	if len(found) > 1 {
		what, them = "Its alerts were all", "one"
	}
	reason := "not_planned"
	var said string
	switch {
	case dismissed == 0:
		reason = "completed"
		said = what + " fixed on `" + ctx.Cfg.DefaultBranch + "`"
	case byBot && readers(verdict) != nil:
		who := readers(verdict)
		said = fmt.Sprintf("The night bot's models read this alert twice, each read apart from the other: %s, then "+
			"%s. Both found it a false positive, so it was dismissed as one", who[0], who[1])
	case dismissed == len(found):
		said = what + " dismissed in Security -> Code scanning"
	default:
		said = what + " fixed or dismissed"
	}
	pulls := []int{}
	if len(found) == 1 && dismissed == 1 {
		pulls = botPulls(ctx, number)
	}
	for _, pr := range pulls {
		ctx.GH.UpdatePull(pr, pyjson.New("state", "closed")) // before its comment, so a failed close says nothing
		ctx.GH.CreateComment(pr, fmt.Sprintf("The alert #%d is about was dismissed, so this change is not needed "+
			"and I closed it. Its branch is kept.", number))
		out.say("#%d: closed its pull request #%d.", number, pr)
	}
	ctx.GH.UpdateIssue(number, pyjson.New("state", "closed", "state_reason", reason))
	ctx.GH.CreateComment(number, fmt.Sprintf("%s, so I closed this.\n\nTo have it looked at again, reopen %s "+
		"in Security -> Code scanning and then this issue: the bot dismisses nothing of an issue somebody reopened, "+
		"so people decide it from there.", said, them))
	out.say("#%d: its alert is closed, so it is too.", number)
}

// botPulls are the bot's own open pull requests for `issue`: from its branch, in this repository.
func botPulls(ctx *hctx.Context, issue int) []int {
	found := []int{}
	for _, pull := range ctx.GH.ListPulls("open", queue.BranchForIssue(issue), 200) {
		head := pull.Obj("head")
		login := py.OrStr(pull.Obj("user").Get("login"), "")
		if strings.EqualFold(login, ctx.Cfg.BotLogin) && head.Get("ref") == queue.BranchForIssue(issue) &&
			head.Obj("repo").Get("full_name") == ctx.Cfg.Repo {
			found = append(found, pull.Int("number"))
		}
	}
	return found
}
