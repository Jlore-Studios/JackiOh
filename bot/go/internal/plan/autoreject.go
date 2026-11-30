package plan

// Suggestions the judge rejects (#5483). No suggestion waits for a person's vote: the judge's word
// is final. One it would approve is queued as it opens (`AutoApprove`); one it rejects is closed as
// it opens (`CloseRejected`), with a comment that gives the judge's reason and with that reason in
// the log of suggestions that came to nothing, which every survey reads, so a narrower change the
// judge named can come back as a suggestion of its own. So is one later surveys still could not
// judge after `RejudgeTries` tries (#5290). Its decision is `auto-rejected`
// (`declined.AutoRejected`), which the judge counts as no person's. `AutoReject`, in the sweep,
// closes the suggestions still open from before, whose word left them to a person.

import (
	"fmt"
	"strings"

	"github.com/Jlore-Studios/JackiOh/bot/go/internal/clock"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/config"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/declined"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/hctx"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/identity"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/py"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/pyjson"
)

// Rejects is how the judge's word that rejects a suggestion begins, after `JudgeLine`.
const Rejects = "rejects it"

// leftToAPerson is how the judge's word began before #5483, when it left a suggestion to a person.
const leftToAPerson = "leaves it to a person"

// couldNotAnswer is how the judge's comment begins when later surveys could not judge it (#5290).
const couldNotAnswer = "could not answer"

// CloseRejected closes suggestion `number` as not planned on the judge's word: a comment with `why`,
// the issue closed, and the decision logged as `auto-rejected` with `why` as its reason.
func CloseRejected(ctx *hctx.Context, number int, title string, why string) {
	reason := strings.TrimRight(strings.TrimSpace(why), ".")
	said := ""
	if reason != "" {
		said = ": " + reason
	}
	ctx.GH.CreateComment(number, fmt.Sprintf("Closed by itself as not planned, on the judge's word%s. The reason "+
		"goes into the log of suggestions that came to nothing, which every survey reads, so a narrower "+
		"change it names can come back as a suggestion of its own.\n\n%s", said, config.Marker))
	ctx.GH.UpdateIssue(number, pyjson.New("state", "closed", "state_reason", "not_planned"))
	now := clock.ISO(ctx.Now())
	ctx.Store.Update(func(s *pyjson.Object) any {
		declined.AutoRejected(s, number, title, "rejected by the judge", reason, now)
		return nil
	}, fmt.Sprintf("suggestion #%d rejected by the judge", number))
}

// judgeWord is the rest of the line after `JudgeLine` in `text`, if it has one.
func judgeWord(text string) (string, bool) {
	at := strings.Index(text, JudgeLine)
	if at < 0 {
		return "", false
	}
	rest := strings.TrimSpace(text[at+len(JudgeLine):])
	if end := strings.Index(rest, "\n"); end >= 0 {
		rest = rest[:end]
	}
	return rest, true
}

// waitingWord is the reason in a judge's word from before #5483 that left a suggestion to a person
// (its footer's, else the bot's later judge comment, #5290), and whether it has one.
func waitingWord(ctx *hctx.Context, issue *pyjson.Object) (string, bool) {
	line, found := judgeWord(issue.Str("body"))
	if !found {
		for _, c := range ctx.GH.ListComments(issue.Int("number"), 100) {
			if identity.Carries(c.Str("body"), JudgeMarker) {
				line, found = judgeWord(c.Str("body"))
				break
			}
		}
	}
	if !found || !(strings.HasPrefix(line, leftToAPerson) || strings.HasPrefix(line, couldNotAnswer)) {
		return "", false
	}
	if after, cut := strings.CutPrefix(line, leftToAPerson+":"); cut {
		line = after
	}
	return strings.TrimSpace(line), true
}

// AutoReject closes the suggestions still open from before #5483 whose judge's word left them to a
// person: no suggestion waits for a person's vote now. Returns what it did.
func AutoReject(ctx *hctx.Context) []string {
	if !config.Identity.Suggestions || !ctx.Cfg.AutoApprove.Enabled {
		return nil
	}
	notes := []string{}
	for _, issue := range ctx.GH.ListIssues(config.LabelSuggestion, "open", 300, "") {
		if issue.Has("pull_request") {
			continue
		}
		why, waiting := waitingWord(ctx, issue)
		if !waiting {
			continue
		}
		number := issue.Int("number")
		CloseRejected(ctx, number, py.OrStr(issue.Get("title"), ""), why)
		notes = append(notes, fmt.Sprintf("#%d closed on the judge's word", number))
	}
	return notes
}
