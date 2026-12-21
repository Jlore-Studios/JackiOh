package queue

// A merge that GitHub would not take (#8695). No person merges a bot pull request: when the review rule
// cleared its head but GitHub refused auto-merge, or the branch protection could not be read, the deliver job
// records `merge_retry` and the sweep tries again (`sweep.MergeRetries`), at most `MergeRetries` times at that
// head, then hands it over (`human required`).

import (
	"fmt"
	"strconv"
	"strings"

	"github.com/Jlore-Studios/JackiOh/bot/go/internal/clock"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/config"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/hctx"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/herr"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/py"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/pyjson"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/state"
)

// MergeRetryKey is the item record's merge GitHub refused: the head (`sha`), why, how many tries, since when.
const MergeRetryKey = "merge_retry"

// MergeRetries is how many times auto-merge is tried at one head before a person is asked.
const MergeRetries = 3

// SourceLoosened is a revision that puts back a check the change loosened (`mergegate.Loosens`, #8695).
const SourceLoosened = "loosened"

// RetryMerge tries auto-merge again on bot pull request `pull` whose record holds a refused merge at its
// head. Returns the sweep's note, or "".
func RetryMerge(ctx *hctx.Context, pull *pyjson.Object, record *pyjson.Object) string {
	retry, ok := record.Get(MergeRetryKey).(*pyjson.Object)
	number := py.MustInt(py.Or(pull.Get("number"), 0))
	if !ok || number == 0 {
		return ""
	}
	head := py.OrStr(pull.Obj("head").Get("sha"), "")
	names := LabelNames(pull)
	forget := func() {
		ctx.Store.Update(func(s *pyjson.Object) any {
			state.Item(s, number).Pop(MergeRetryKey)
			return nil
		}, fmt.Sprintf("#%d: merge retry forgotten", number))
	}
	if pull.Get("state") != "open" || pull.Truthy("auto_merge") || retry.Str("sha") != head ||
		!pyjson.Equal(Cleared(record).Get("sha"), head) || IsHuman(names) || names[config.LabelBlocked] ||
		names[config.LabelRevise] || config.IsLive(names) {
		forget() // it merged, moved on, or went back to work: the retry is of a head it no longer has
		return ""
	}
	tries := py.MustInt(py.Or(retry.Get("tries"), 1))
	why := ""
	if exc, failed := herr.Catch[*herr.GitHubError](func() {
		required := ctx.GH.RequiredChecks(ctx.Cfg.DefaultBranch)
		for _, c := range ctx.Cfg.RequiredChecks {
			if !required[c] {
				why = fmt.Sprintf("`%s` does not require `%s`", ctx.Cfg.DefaultBranch, c)
				return
			}
		}
		ctx.GH.EnableAutoMerge(py.Str(pull.Get("node_id")), ctx.Cfg.MergeMethod, head, MergeTitle(pull, ctx.Cfg.MergeMethod))
	}); failed {
		why = exc.Error()
	}
	if why == "" {
		forget()
		Merging(ctx, number, names)
		ctx.GH.CreateComment(number, fmt.Sprintf("Auto-merge is on at the %s try: it merges when every "+
			"required check passes.", ordinal(tries+1)))
		return fmt.Sprintf("#%d: auto-merge is on at its %s try", number, ordinal(tries+1))
	}
	tries++
	if tries < MergeRetries {
		ctx.Store.Update(func(s *pyjson.Object) any {
			state.Item(s, number).Set(MergeRetryKey, retry.Copy().Set("tries", tries).Set("why", why).
				Set("at", clock.ISO(ctx.Now())))
			return nil
		}, fmt.Sprintf("#%d: merge try %d", number, tries))
		return fmt.Sprintf("#%d: auto-merge refused again (%s), try %d of %d", number, why, tries, MergeRetries)
	}
	forget()
	ctx.GH.AddLabels(number, []string{config.LabelHumanRequired})
	ctx.GH.CreateComment(number, fmt.Sprintf("@%s: auto-merge would not turn on after %d tries at `%s` "+
		"(last: %s). The reviews approved it, so it only needs merging, or the cause fixing; I labelled it `%s` "+
		"and leave it alone until that label comes off.", ctx.Cfg.Operator, tries, py.SliceTo(head, 12),
		strings.TrimSpace(why), config.LabelHumanRequired))
	return fmt.Sprintf("#%d: auto-merge refused %d times, handed to a person", number, tries)
}

func ordinal(n int) string {
	switch n {
	case 1:
		return "1st"
	case 2:
		return "2nd"
	case 3:
		return "3rd"
	}
	return strconv.Itoa(n) + "th"
}
