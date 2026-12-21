package work

// The decision judge (#8630, `decision_judge`): a builder or reviser that stops on a question with numbered
// options is answered at once, in the same run, by a fresh read-only call (`prompts/decide.md`) that reads the
// past questions nearest it and how each ended (`internal/precedents`) and the rulings it cites, and chooses
// one option. Its word goes into the result's `decision` as `judged` (the option, why, the precedents it
// followed), for delivery to carry out as the answer (`deliver.judgeDecision`); a call that fails, or a judge
// that leaves it to a person (`choice` 0), keeps the question for a person as before (`judge_left`). A
// hand-over (`human_required`) never comes here: `buildPass` asks only for a question.

import (
	"fmt"

	"github.com/Jlore-Studios/JackiOh/bot/go/internal/clock"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/herr"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/precedents"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/py"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/pyjson"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/verdicts"
)

func (x *Worker) decide(report *verdicts.BuildReport) {
	if !x.Cfg.DecisionJudge.Enabled || report.HumanRequired || len(report.Options) == 0 {
		return
	}
	decision := x.Result.Obj("decision")
	if decision == nil {
		return
	}
	kind := "revise"
	if py.OrStr(x.Plan.Get("action"), "") == "build" {
		kind = "build"
	}
	options := make([]precedents.Option, len(report.Options))
	for i, o := range report.Options {
		options[i] = precedents.Option{Change: o.Change, Tradeoff: o.Tradeoff}
	}
	q := &precedents.Question{Number: py.MustInt(py.Or(x.Plan.Get("number"), 0)),
		Title: py.OrStr(x.Plan.Get("title"), ""), Kind: kind, Problem: report.Problem, Question: report.Question,
		Options: options, Suggestion: report.Default, Why: report.Why}
	set, missing := precedents.Load(x.Cfg.Root, x.Cfg.DecisionJudge.Precedents)
	picked := precedents.Pick(set, q, x.Cfg.DecisionJudge.Read, nil)
	cwd := x.Cfg.Root
	if x.Wt != nil {
		cwd = x.Wt.Cwd
	}
	prompt := x.Render("decide", precedents.Values(x.Cfg.Repo, q, picked, precedents.Rulings(cwd, q.Text()),
		precedents.BaseRate(set, nil)))
	var verdict *precedents.Verdict
	left := ""
	if err := herr.Try(func() {
		result := x.Call("decide", prompt, cwd, true, "the decision judge answers the question", false)
		switch {
		case result.OK:
			if verdict = precedents.ParseVerdict(result.Text, len(options)); verdict == nil {
				left = "the decision judge's answer held no decision"
			}
		case result.TimedOut:
			left = "the decision judge's call timed out"
		default:
			left = "the decision judge's call failed: " + py.SliceTo(py.OrStr(result.Error, "no answer"), 200)
		}
	}); err != nil {
		left = "the decision judge did not answer: " + py.SliceTo(err.Error(), 200)
	}
	if left == "" && verdict.Choice == 0 {
		left = "the decision judge left it to a person: " + verdict.Why
	}
	if left != "" {
		decision.Set("judge_left", left)
		x.Step("decide", left, pyjson.New())
		return
	}
	cited := []any{}
	for _, d := range precedents.CitedOf(verdict, picked) {
		cited = append(cited, pyjson.New("thread", d.Thread, "asked_at", d.AskedAt, "url", d.URL,
			"outcome", d.Outcome, "option", d.Option, "by", d.By))
	}
	judged := pyjson.New("choice", verdict.Choice, "why", verdict.Why, "precedents", cited, "read", len(picked),
		"at", clock.ISO(x.Now()), "model", x.SeatFor("decide").Model)
	if missing != "" {
		judged.Set("note", missing)
	}
	decision.Set("judged", judged)
	x.Step("decide", fmt.Sprintf("the decision judge chose option %d of %d", verdict.Choice, len(options)),
		pyjson.New())
}
