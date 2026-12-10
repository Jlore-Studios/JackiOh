// Package declined is bot/harness/declined.py.
//
// Suggestions that came to nothing (#797), kept so that no survey offers one again.
//
// A survey sees only the latest issues (`plan.suggestion_plan`), so a suggestion rejected weeks ago
// falls out of its view and comes back. This log lives in the state file (`suggest.declined`),
// newest last, and every survey reads all of it. A suggestion goes in when:
//
//   - a person rejects it with a `reject` comment (`events.answer_vote`);
//   - a person closes it unbuilt (`sync`, read from GitHub at each survey);
//   - it was approved, and the bot then handed it to people (`deliver.Deliverer._needs_person`) or
//     failed it for good (`deliver.Deliverer._fail`).
//
// A suggestion the survey offers again anyway, by a title already here, is not opened
// (`deliver.Deliverer._suggestions`).
//
// An entry may carry the person's `reason`: the rest of their `reject` comment, or the first
// comment a trusted person leaves on it after it closed (`events.OnComment`).
//
// One the judge rejected may also carry its `salvage`, the narrower part it named worth building alone,
// which every survey is offered until a suggestion takes it up (`SalvageLines`, `Salvaged`).
//
// Beside it, the log of decisions (`suggest.decided`, newest last) holds every suggestion people
// decided on, approved or not, which the judge reads as its rolling window of what people want now
// (`suggestions.auto_approve.window`, `prompts/judge.md`): each one approved (`Approved`) and each
// that came to nothing (`Note`), with its reason when one comes.
package declined

import (
	"fmt"
	"regexp"
	"strings"

	"github.com/Jlore-Studios/JackiOh/bot/go/internal/py"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/pyjson"
)

// Limit is the most entries kept, oldest dropped first.
var Limit int = 200

var DecidedLimit int = 200

var ReasonChars int = 500

// The decisions' verdicts.
const (
	VerdictApproved      = "approved"      // a person queued it
	VerdictAutoApproved  = "auto-approved" // it went ahead by itself (`plan.AutoApprove`): no person's decision
	VerdictAutoRejected  = "auto-rejected" // it closed by itself (`plan.AutoReject`, #5483): no person's decision
	VerdictCameToNothing = "came to nothing"
)

var words = regexp.MustCompile(`[a-z0-9]+`)

func key(title string) string {
	return strings.Join(words.FindAllString(py.Lower(title), -1), " ")
}

func Entries(state *pyjson.Object) []*pyjson.Object {
	return pyjson.Objs(state.Obj("suggest").Get("declined"))
}

// Note logs suggestion `number` as come to nothing, once: true when it was not logged yet.
func Note(state *pyjson.Object, number int, title string, why string, at string) bool {
	suggest, ok := state.SetDefault("suggest", pyjson.New()).(*pyjson.Object)
	log := Entries(state)
	for _, e := range log {
		if py.MustInt(py.Or(e.Get("number"), 0)) == number {
			return false
		}
	}
	log = append(log, pyjson.New(
		"number", number,
		"title", py.SliceTo(strings.Join(py.Split(title), " "), 200),
		"why", py.SliceTo(strings.Join(py.Split(why), " "), 300),
		"at", at))
	if len(log) > Limit {
		log = log[len(log)-Limit:]
	}
	if !ok || suggest == nil {
		// `suggest["declined"] = …` on a "suggest" that is not a dict
		panic(fmt.Errorf("'%s' object does not support item assignment", "NoneType"))
	}
	suggest.Set("declined", pyjson.ListOf(log))
	decide(state, number, title, VerdictCameToNothing, why, at)
	return true
}

// AutoRejected logs suggestion `number`, which closed on the judge's word (`plan.CloseRejected`, #5483): it
// came to nothing, with the judge's `reason`, and its decision is `auto-rejected`, which the judge's window
// shows but counts as no person's. A `salvage` the judge named, the narrower part worth building alone, is
// kept on its entry for the next survey (`SalvageLines`).
func AutoRejected(state *pyjson.Object, number int, title string, why string, reason string, salvage string, at string) {
	Note(state, number, title, why, at)
	decide(state, number, title, VerdictAutoRejected, why, at)
	Reason(state, number, reason)
	salvage = py.SliceTo(strings.Join(py.Split(salvage), " "), ReasonChars)
	if entry := Entry(state, number); entry != nil && salvage != "" && entry.Str("salvage") == "" {
		entry.Set("salvage", salvage)
	}
}

// SalvageLimit is the most parts worth building alone a survey is offered (`SalvageLines`), newest first.
var SalvageLimit int = 10

// SalvageLines is the parts the judge named worth building alone that no suggestion has taken up yet, newest
// first, at most `SalvageLimit`, one a line, or "(none)". A survey offers each again as a suggestion of its own
// (`prompts/suggest.md`), which `Salvaged` then marks taken. Before them, the judge's reason sank the whole
// suggestion and the survey was told never to offer it again, reworded or not, so none came back (#5665's
// three cards declared as harming their target, #5636's six switches; #5979).
func SalvageLines(state *pyjson.Object) string {
	all := Entries(state)
	var found []string
	for i := len(all) - 1; i >= 0 && len(found) < SalvageLimit; i-- {
		e := all[i]
		if e.Str("salvage") == "" || e.Has("salvaged_by") {
			continue
		}
		found = append(found, fmt.Sprintf("- #%s %s: %s", py.Str(e.Get("number")), py.Str(e.Get("title")),
			e.Str("salvage")))
	}
	if len(found) == 0 {
		return "(none)"
	}
	return strings.Join(found, "\n")
}

// Salvages is every part `SalvageLines` offers, by the number of the suggestion it came from, for the judge to
// read beside the suggestion that takes one up.
func Salvages(state *pyjson.Object) *pyjson.Object {
	out := pyjson.New()
	all := Entries(state)
	for i := len(all) - 1; i >= 0 && len(out.Keys()) < SalvageLimit; i-- {
		if e := all[i]; e.Str("salvage") != "" && !e.Has("salvaged_by") {
			out.Set(py.Str(e.Get("number")), e.Str("salvage"))
		}
	}
	return out
}

// Salvage is the part of suggestion `number` the judge named worth building alone that no suggestion has taken
// up yet, or "".
func Salvage(state *pyjson.Object, number int) string {
	entry := Entry(state, number)
	if entry == nil || entry.Has("salvaged_by") {
		return ""
	}
	return entry.Str("salvage")
}

// Salvaged marks the part of suggestion `number` worth building alone as taken up by suggestion `by`, so no
// later survey is offered it again: true when it was still open.
func Salvaged(state *pyjson.Object, number int, by int) bool {
	if Salvage(state, number) == "" {
		return false
	}
	Entry(state, number).Set("salvaged_by", by)
	return true
}

func Entry(state *pyjson.Object, number int) *pyjson.Object {
	for _, e := range Entries(state) {
		if py.MustInt(py.Or(e.Get("number"), 0)) == number {
			return e
		}
	}
	return nil
}

// Reason puts a person's reason on suggestion `number`'s entry and decision, once: true when the
// entry had none yet. Blank text, or a suggestion not in the log, changes nothing.
func Reason(state *pyjson.Object, number int, text string) bool {
	text = py.SliceTo(strings.Join(py.Split(text), " "), ReasonChars)
	entry := Entry(state, number)
	if text == "" || entry == nil || entry.Str("reason") != "" {
		return false
	}
	entry.Set("reason", text)
	onDecision(state, number, text)
	return true
}

// ApprovalReason puts a person's reason for approving suggestion `number` on its decision, once, so
// the judge reads why one was approved as well as why one was rejected. True when it kept it.
func ApprovalReason(state *pyjson.Object, number int, text string) bool {
	text = py.SliceTo(strings.Join(py.Split(text), " "), ReasonChars)
	return text != "" && onDecision(state, number, text)
}

func onDecision(state *pyjson.Object, number int, text string) bool {
	kept := false
	for _, d := range DecidedEntries(state) {
		if py.MustInt(py.Or(d.Get("number"), 0)) == number && d.Str("reason") == "" {
			d.Set("reason", text)
			kept = true
		}
	}
	return kept
}

func DecidedEntries(state *pyjson.Object) []*pyjson.Object {
	return pyjson.Objs(state.Obj("suggest").Get("decided"))
}

// Approved logs suggestion `number` as approved by `by` (`queue.QueueBuild`), or by itself when
// `auto`.
func Approved(state *pyjson.Object, number int, title string, by string, auto bool, at string) {
	verdict, why := VerdictApproved, "approved by @"+by
	if auto {
		verdict, why = VerdictAutoApproved, "approved by itself: no one voted on it"
	}
	decide(state, number, title, verdict, why, at)
}

func decide(state *pyjson.Object, number int, title string, verdict string, why string, at string) {
	suggest := pyjson.Obj(state.SetDefault("suggest", pyjson.New()))
	kept := []*pyjson.Object{}
	for _, d := range DecidedEntries(state) {
		if py.MustInt(py.Or(d.Get("number"), 0)) != number {
			kept = append(kept, d)
		}
	}
	kept = append(kept, pyjson.New(
		"number", number,
		"title", py.SliceTo(strings.Join(py.Split(title), " "), 200),
		"verdict", verdict,
		"why", py.SliceTo(strings.Join(py.Split(why), " "), 300),
		"at", at))
	if len(kept) > DecidedLimit {
		kept = kept[len(kept)-DecidedLimit:]
	}
	suggest.Set("decided", pyjson.ListOf(kept))
}

// DecidedLines is the latest `window` decisions as the judge reads them, newest first, one a line,
// with a tally of the people's verdicts, or "(none)".
func DecidedLines(state *pyjson.Object, window int) string {
	all := DecidedEntries(state)
	if window < len(all) {
		all = all[len(all)-window:]
	}
	if len(all) == 0 || window <= 0 {
		return "(none)"
	}
	approved, declined := 0, 0
	var lines []string
	for i := len(all) - 1; i >= 0; i-- {
		d := all[i]
		switch d.Str("verdict") {
		case VerdictApproved:
			approved++
		case VerdictCameToNothing:
			declined++
		}
		line := fmt.Sprintf("- #%s %s: %s (%s)", py.Str(d.Get("number")), py.Str(d.Get("title")),
			d.Str("verdict"), py.Str(d.Get("why")))
		if r := d.Str("reason"); r != "" {
			line += ". Why: " + r
		}
		lines = append(lines, line)
	}
	head := fmt.Sprintf("The latest %d: %d approved by a person, %d came to nothing.", len(all), approved, declined)
	return head + "\n\n" + strings.Join(lines, "\n")
}

// Sync logs every closed suggestion in `closed` that was closed unbuilt: a suggestion that is built
// loses the label as it is queued, so one still carrying `bot:suggestion` never was. Returns the
// numbers newly logged.
func Sync(state *pyjson.Object, closed []*pyjson.Object, at string) []int {
	added := []int{}
	for _, issue := range closed {
		if issue.Has("pull_request") || !pyjson.Equal(issue.Get("state"), "closed") {
			continue
		}
		reason := py.OrStr(issue.Get("state_reason"), "closed")
		number := py.MustInt(issue.Get("number"))
		if Note(state, number, py.OrStr(issue.Get("title"), ""),
			fmt.Sprintf("closed unbuilt by a person (%s)", strings.ReplaceAll(reason, "_", " ")),
			py.OrStr(issue.Get("closed_at"), at)) {
			added = append(added, py.MustInt(issue.Get("number")))
		}
	}
	return added
}

func Known(state *pyjson.Object, title string) bool {
	k := key(title)
	if k == "" {
		return false
	}
	for _, e := range Entries(state) {
		if key(py.OrStr(e.Get("title"), "")) == k {
			return true
		}
	}
	return false
}

func Lines(state *pyjson.Object) string {
	var found []string
	for _, e := range Entries(state) {
		line := fmt.Sprintf("- #%s %s: %s", py.Str(e.Get("number")), py.Str(e.Get("title")),
			py.Str(e.Get("why")))
		if r := e.Str("reason"); r != "" {
			line += ". Why: " + r
		}
		found = append(found, line)
	}
	if len(found) == 0 {
		return "(none)"
	}
	return strings.Join(found, "\n")
}
