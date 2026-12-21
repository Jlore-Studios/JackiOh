package deliver

import (
	"fmt"
	"slices"
	"strconv"
	"strings"
	"time"

	"github.com/Jlore-Studios/JackiOh/bot/go/internal/asks"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/clock"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/config"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/declined"
	planmod "github.com/Jlore-Studios/JackiOh/bot/go/internal/plan"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/py"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/pyjson"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/queue"
)

func (x *Deliverer) Suggestions() {
	if x.Result.Get("status") == "infra" {
		x.Chain = false
	}
	x.applyRejudged()
	lane := planmod.SurveyLaneOf(x.Plan) // its own record (#4026), or lane 0 for a plan from before
	if x.Result.Get("status") != "suggested" {
		// A survey that did not finish gives its slot back: it is due again as before, and its asks wait for the
		// next one.
		before := pyjson.New("last_run", x.Plan.Get("previous_last_run"),
			"requested", x.Plan.Truthy("was_requested"),
			"idle_since", x.Plan.Get("previous_idle_since"))

		unfinished := func(s *pyjson.Object) any {
			ended := planmod.EndSurvey(s, lane)
			suggest := s.Obj("suggest")
			suggest.Update(before)
			asks.Add(suggest, planmod.SurveyAsks(ended))
			return nil
		}

		x.Ctx.Store.Update(unfinished, "survey unfinished")
	} else {
		var settled []string

		done := func(s *pyjson.Object) any {
			settled = planmod.SurveyAsks(planmod.EndSurvey(s, lane))
			return nil
		}

		x.Ctx.Store.Update(done, "survey asks")
		asks.React(x.GH, settled, asks.Done)
	}
	found := objList(x.Result.Get("suggestions"))
	// It opens what it was asked for (#6293): the plan sized the survey to the compute it had, and
	// `suggestions.max_open` holds the next survey back, never what this one found.
	room := max(1, x.Plan.Int("count"))
	made := []any{}
	state := x.Ctx.Store.Load()
	var fresh []*pyjson.Object
	for _, entry := range found {
		if declined.Known(state, py.OrStr(entry.Get("title"), "")) {
			x.log("dropped a suggestion that came to nothing before: " + py.Str(entry.Get("title")))
			continue
		}
		fresh = append(fresh, entry)
	}
	for _, entry := range headN(fresh, room) {
		title := strings.TrimSpace(py.OrStr(entry.Get("title"), ""))
		body := strings.TrimSpace(py.OrStr(entry.Get("body"), ""))
		if title == "" || body == "" {
			continue
		}
		footer := fmt.Sprintf("\n\n---\nSuggested by @%s while the queue was empty. "+
			"Comment `approve` to have it built (the "+
			"`%s` label works too), and the bot rates its difficulty when "+
			"it plans it. Comment `reject` to close it without building it.", x.Cfg.BotLogin, config.LabelBuild)
		if x.Cfg.AutoApprove.Enabled && !x.Cfg.AutoApprove.Votes {
			footer = fmt.Sprintf("\n\n---\nSuggested by @%s while the queue was empty. The judge decides it as "+
				"it opens: one it would approve is queued to build, and one it rejects is closed with its reason.",
				x.Cfg.BotLogin)
		}
		if area := x.Plan.Str("area"); area != "" {
			footer += fmt.Sprintf("\n\nArea: `%s` (`suggestions.areas`).", area) // #4026
		}
		labels := []string{config.LabelSuggestion}
		kind := py.OrStr(entry.Get("class"), "")
		if level := x.Cfg.SuggestionPriorities[kind]; level != "" {
			labels = append(labels, "priority:"+level)
			footer += fmt.Sprintf("\n\nClass: `%s` → `priority:%s`; relabel to change it.", kind, level)
		}
		// The judge's word on it (`suggestions.auto_approve`): one it would approve goes ahead by itself once it has
		// waited with no one's vote, comment or 👎 (`plan.AutoApprove`), or as it opens when `wait_hours` is 0
		// (#5104).
		judge := pyjson.Obj(entry.Get("judge"))
		auto := x.Cfg.AutoApprove
		approve := auto.Enabled && judge != nil && judge.Truthy("approve")
		if judge != nil && auto.Enabled {
			why := py.OrStr(judge.Get("why"), "")
			if why != "" {
				why = ": " + strings.TrimRight(why, ".")
			}
			capped := ""
			if auto.PerDay > 0 {
				capped = fmt.Sprintf(" (at most %d a day; one past that waits for room)", auto.PerDay)
			}
			if approve && auto.WaitHours == 0 {
				footer += fmt.Sprintf("\n\n**Judge:** would approve it%s, so it is approved by itself as it opens, "+
					"at `priority:low`%s. `%s stop` takes it back out of the queue.", why, capped, config.Slash)
			} else if approve {
				due := x.Ctx.Now().Add(time.Duration(auto.WaitHours) * time.Hour)
				footer += fmt.Sprintf("\n\n**Judge:** would approve it%s. With no vote, no comment and no 👎 on "+
					"this issue by %s, it is approved by itself at `priority:low`%s; "+
					"comment `reject`, or anything at all, to decide it yourself.", why,
					planmod.DecisionClock(x.Ctx, due), capped)
			} else {
				footer += fmt.Sprintf("\n\n**Judge:** %s%s.", planmod.Rejects, why)
			}
		}
		if approve {
			labels = append(labels, config.LabelOriginSuggestion) // #8575: it stays once `bot:suggestion` comes off
		}
		salvages := py.MustInt(py.Or(entry.Get("salvages"), 0))
		if salvages > 0 {
			footer += fmt.Sprintf("\n\nSalvages #%d: it builds the part a judge named worth building alone when "+
				"it closed that suggestion.", salvages)
		}
		owner := x.SuggestionOwner()
		if owner != "" {
			footer += fmt.Sprintf("\n\nOwner: `%s`, which suggested it, builds it first (`suggestions.survey_on`).", owner)
		}
		issue := x.GH.CreateIssue(title, body+footer, labels)
		made = append(made, issue.Get("number"))
		if salvages > 0 {
			number := py.MustInt(issue.Get("number"))
			x.Ctx.Store.Update(func(s *pyjson.Object) any {
				declined.Salvaged(s, salvages, number)
				return nil
			}, fmt.Sprintf("suggestion #%d takes up #%d's part worth building alone", number, salvages))
		}
		if owner != "" {
			number := py.MustInt(issue.Get("number"))
			x.Ctx.Store.Update(func(s *pyjson.Object) any {
				planmod.Own(s, number, owner, "it suggested it (`suggestions.survey_on`)", x.Ctx.Now())
				return nil
			}, fmt.Sprintf("suggestion #%d is %s's", number, owner))
		}
		if approve {
			number := py.MustInt(issue.Get("number"))
			x.Ctx.Store.Update(func(s *pyjson.Object) any {
				planmod.MarkAutoApprove(s, number, clock.ISO(x.Ctx.Now()), py.OrStr(judge.Get("why"), ""))
				return nil
			}, fmt.Sprintf("suggestion #%d may approve itself", number))
		} else if judge != nil && auto.Enabled {
			planmod.CloseRejected(x.Ctx, py.MustInt(issue.Get("number")), title, py.OrStr(judge.Get("why"), ""),
				py.OrStr(judge.Get("salvage"), ""))
		}
	}
	x.log("opened suggestions: " + py.Repr(made))
	x.Result.Set("opened", made) // for the run's usage row (#6051, `usage.RunOf`)
	if auto := x.Cfg.AutoApprove; auto.Enabled && auto.WaitHours == 0 {
		for _, note := range planmod.AutoApprove(x.Ctx) {
			x.log(note)
		}
	}
}

// SuggestionOwner is the subscription that owns the suggestions this survey opens (#5841): the one it ran on,
// when `suggestions.survey_on` names it, so it builds them first; "" leaves them to whoever plans them.
func (x *Deliverer) SuggestionOwner() string {
	if x.Provider != nil && slices.Contains(x.Cfg.SuggestionsSurveyOn, x.Provider.ID) {
		return x.Provider.ID
	}
	return ""
}

// Chain_ is Deliverer._chain (the field `Chain` holds `self.chain`): start the next run at once when a lane is
// free and a subscription can take more.
func (x *Deliverer) Chain_() {
	if !x.Chain {
		return
	}
	if planmod.LoopAlive(x.Ctx) {
		x.log("the status loop starts the next run (#1455)")
		return
	}
	look := planmod.Peek_(x.Ctx, false, nil, "auto")
	if look.Work {
		x.Ctx.Dispatch(nil, false, "auto")
		x.log("dispatched the next run: " + look.Reason)
	}
}

// applyRejudged acts on the judge's word on each suggestion an earlier judge never answered (the result's
// `rejudged`, `work.Worker.rejudge`). One it would approve gets a comment carrying `plan.JudgeMarker`, so no
// later survey judges it again, `origin: suggestion` (#8575), and is kept for `plan.AutoApprove`. One it rejects is closed on its word
// (`plan.CloseRejected`, #5483). One it still could not answer counts a try (`suggest.judge_tries`), and after
// `plan.RejudgeTries` it is closed too.
func (x *Deliverer) applyRejudged() {
	auto := x.Cfg.AutoApprove
	for _, entry := range objList(x.Result.Get("rejudged")) {
		number := py.MustInt(entry.Get("number"))
		issue := x.GH.GetIssue(number)
		if issue.Get("state") != "open" || !queue.LabelNames(issue)[config.LabelSuggestion] {
			x.forgetJudgeTries(number)
			continue
		}
		// A backstop to the survey's claim (`plan.RejudgeClaimed`): one another run judged in the meantime keeps
		// that word alone.
		if planmod.JudgedIn(x.GH.ListComments(number, 100)) {
			x.log(fmt.Sprintf("#%d: judged already, so its verdict is not posted twice", number))
			x.forgetJudgeTries(number)
			continue
		}
		judge := pyjson.Obj(entry.Get("judge"))
		if judge == nil {
			tries := 0
			x.Ctx.Store.Update(func(s *pyjson.Object) any {
				counts := pyjson.Obj(pyjson.Obj(s.SetDefault("suggest", pyjson.New())).SetDefault("judge_tries", pyjson.New()))
				tries = py.MustInt(py.Or(counts.Get(strconv.Itoa(number)), 0)) + 1
				counts.Set(strconv.Itoa(number), tries)
				return nil
			}, fmt.Sprintf("suggestion #%d not judged yet", number))
			if tries < planmod.RejudgeTries {
				x.log(fmt.Sprintf("#%d: the judge could not answer it (try %d of %d)", number, tries, planmod.RejudgeTries))
				continue
			}
			planmod.CloseRejected(x.Ctx, number, py.OrStr(issue.Get("title"), ""),
				fmt.Sprintf("the judge could not answer it after %d tries", tries), "")
			x.forgetJudgeTries(number)
			continue
		}
		why := strings.TrimRight(py.OrStr(judge.Get("why"), ""), ".")
		if why != "" {
			why = ": " + why
		}
		if judge.Truthy("approve") {
			when := "now"
			if auto.WaitHours > 0 {
				when = fmt.Sprintf("once it has waited %d hours with no one's vote, comment or 👎", auto.WaitHours)
			}
			x.GH.CreateComment(number, fmt.Sprintf("%s would approve it%s. It opened before the judge could "+
				"answer, so it is approved by itself %s, at `priority:low`. `%s stop` takes it back out of the "+
				"queue.\n\n%s\n%s", planmod.JudgeLine, why, when, config.Slash, planmod.JudgeMarker, config.Marker))
			x.GH.AddLabels(number, []string{config.LabelOriginSuggestion}) // #8575
			x.Ctx.Store.Update(func(s *pyjson.Object) any {
				planmod.MarkAutoApprove(s, number, clock.ISO(x.Ctx.Now()), py.OrStr(judge.Get("why"), ""))
				return nil
			}, fmt.Sprintf("suggestion #%d may approve itself", number))
		} else {
			planmod.CloseRejected(x.Ctx, number, py.OrStr(issue.Get("title"), ""), py.OrStr(judge.Get("why"), ""),
				py.OrStr(judge.Get("salvage"), ""))
		}
		x.forgetJudgeTries(number)
	}
}

func (x *Deliverer) forgetJudgeTries(number int) {
	if x.Ctx.Store.Load().Obj("suggest").Obj("judge_tries").Has(strconv.Itoa(number)) {
		x.Ctx.Store.Update(func(s *pyjson.Object) any {
			s.Obj("suggest").Obj("judge_tries").Delete(strconv.Itoa(number))
			return nil
		}, fmt.Sprintf("suggestion #%d judged", number))
	}
}
