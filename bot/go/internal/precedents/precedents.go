// Package precedents is the decision judge's memory (#8630): every question a bot stopped on
// (`needs decision`, #2986 and #3009) and how it ended, collected from GitHub by `harness precedents
// collect` into a committed file (`decision_judge.precedents`, `bot/precedents/decisions.json` by
// default), which the judge reads at run time and `harness precedents measure` holds out.
//
// A question is the problem, the numbered options (each a change and its trade-off), the suggestion
// and why, as the bot's question comment gave them (`deliver.decisionMd`); an older question
// (before #3009) is its text alone, with no options. Its outcome is one of `Outcomes`: a person's
// plain reply taken as the answer, a command that queued it instead, the default taken at the
// deadline, the judge's choice, a person overruling the judge, or nothing yet. Each other option a
// default filed as an issue (`(option N of #M)`) is kept beside it with its state, which says
// whether a person later queued it or closed it.
package precedents

import (
	"fmt"
	"os"
	"path/filepath"
	"regexp"
	"sort"
	"strings"

	"github.com/Jlore-Studios/JackiOh/bot/go/internal/herr"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/py"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/pyjson"
)

// Outcomes are how a question can end.
const (
	// Answered is a trusted person's plain reply, taken as the decision (✅ **Answered**, or before #3009
	// the reply a person left before queuing it again).
	Answered = "answered"
	// Command is a person who queued it with a command (`/harness revise …`, a mention) instead of a reply.
	Command = "command"
	// Default is the suggestion built at the deadline (`decision_wait_hours`): nobody chose.
	Default = "default"
	// Judged is the decision judge's choice, which nobody overruled.
	Judged = "judged"
	// Overruled is a person's reply that overruled the judge's choice.
	Overruled = "overruled"
	// Open is a question with no outcome yet, or one whose thread closed unanswered.
	Open = "open"
)

// PersonChose is: `outcome` is a person's own choice, which the measurement holds the judge to.
func PersonChose(outcome string) bool {
	return outcome == Answered || outcome == Command || outcome == Overruled
}

// Option is one numbered option of a question.
type Option struct {
	Change   string
	Tradeoff string
}

// Filed is an option a default filed as an issue of its own (`plan.fileOptions`).
type Filed struct {
	Number int
	Option int
	State  string // open or closed
	Reason string // GitHub's state_reason: completed, not_planned, …
}

// Decision is one question and how it ended.
type Decision struct {
	Thread  int
	Title   string
	Bot     string // the login that asked
	Kind    string // build or revise
	AskedAt string
	URL     string
	// Problem is what the asker explained; Question is its one-line question ("" when its problem says it).
	Problem    string
	Question   string
	Options    []Option
	Suggestion int // the option the asker suggested, from 1; 0 for none
	Why        string
	// Outcome is one of the Outcomes; Option is the option it chose, from 1 (0: a person's own words, or
	// none); By is who chose (a login, or "judge"); Answer is their words; At is when.
	Outcome string
	Option  int
	By      string
	Answer  string
	At      string
	// JudgeOption is the judge's choice on a question a person overruled (0 for none).
	JudgeOption int
	Filed       []Filed
}

// ID names a decision in a prompt and a report: its thread and when it was asked.
func (d *Decision) ID() string { return fmt.Sprintf("#%d@%s", d.Thread, d.AskedAt) }

// Structured is: the question numbers two or more options, so a choice among them can be measured.
func (d *Decision) Structured() bool { return len(d.Options) >= 2 }

// Clip limits are how much of each text the file keeps.
var (
	ProblemChars = 2000
	OptionChars  = 600
	AnswerChars  = 800
)

func (d *Decision) ToObject() *pyjson.Object {
	options := []any{}
	for _, o := range d.Options {
		options = append(options, pyjson.New("change", o.Change, "tradeoff", o.Tradeoff))
	}
	filed := []any{}
	for _, f := range d.Filed {
		filed = append(filed, pyjson.New("number", f.Number, "option", f.Option, "state", f.State, "reason", f.Reason))
	}
	out := pyjson.New("thread", d.Thread, "title", d.Title, "bot", d.Bot, "kind", d.Kind, "asked_at", d.AskedAt,
		"url", d.URL, "problem", d.Problem, "question", d.Question, "options", options,
		"suggestion", d.Suggestion, "why", d.Why, "outcome", d.Outcome, "option", d.Option, "by", d.By,
		"answer", d.Answer, "at", d.At)
	if d.JudgeOption > 0 {
		out.Set("judge_option", d.JudgeOption)
	}
	if len(filed) > 0 {
		out.Set("filed", filed)
	}
	return out
}

func FromObject(o *pyjson.Object) *Decision {
	d := &Decision{Thread: o.Int("thread"), Title: o.Str("title"), Bot: o.Str("bot"), Kind: o.Str("kind"),
		AskedAt: o.Str("asked_at"), URL: o.Str("url"), Problem: o.Str("problem"), Question: o.Str("question"),
		Suggestion: o.Int("suggestion"), Why: o.Str("why"), Outcome: o.Str("outcome"), Option: o.Int("option"),
		By: o.Str("by"), Answer: o.Str("answer"), At: o.Str("at"), JudgeOption: o.Int("judge_option")}
	for _, raw := range pyjson.Objs(o.Get("options")) {
		d.Options = append(d.Options, Option{Change: raw.Str("change"), Tradeoff: raw.Str("tradeoff")})
	}
	for _, raw := range pyjson.Objs(o.Get("filed")) {
		d.Filed = append(d.Filed, Filed{Number: raw.Int("number"), Option: raw.Int("option"), State: raw.Str("state"),
			Reason: raw.Str("reason")})
	}
	return d
}

// Set is the collected file: where and when it was collected, and its decisions, oldest first.
type Set struct {
	Repo        string
	CollectedAt string
	Decisions   []*Decision
}

// Sort orders the decisions oldest first, then by thread.
func (s *Set) Sort() {
	sort.SliceStable(s.Decisions, func(i, j int) bool {
		a, b := s.Decisions[i], s.Decisions[j]
		if a.AskedAt != b.AskedAt {
			return a.AskedAt < b.AskedAt
		}
		return a.Thread < b.Thread
	})
}

// Dumps is the file's text: one decision a line inside the list, so a refresh's diff reads by decision.
func (s *Set) Dumps() string {
	s.Sort()
	lines := []string{"{", fmt.Sprintf(" \"repo\": %s,", pyjson.Quote(s.Repo, false)),
		fmt.Sprintf(" \"collected_at\": %s,", pyjson.Quote(s.CollectedAt, false)), " \"decisions\": ["}
	for i, d := range s.Decisions {
		line := "  " + pyjson.DumpsWith(d.ToObject(), pyjson.Options{NoASCII: true})
		if i < len(s.Decisions)-1 {
			line += ","
		}
		lines = append(lines, line)
	}
	return strings.Join(append(lines, " ]", "}"), "\n") + "\n"
}

// Loads reads the file's text.
func Loads(text []byte) (*Set, error) {
	raw, err := pyjson.Loads(text)
	if err != nil {
		return nil, err
	}
	o := pyjson.Obj(raw)
	if o == nil {
		return nil, fmt.Errorf("expected an object")
	}
	s := &Set{Repo: o.Str("repo"), CollectedAt: o.Str("collected_at")}
	for _, d := range pyjson.Objs(o.Get("decisions")) {
		s.Decisions = append(s.Decisions, FromObject(d))
	}
	return s, nil
}

// Load reads the file at `path` (under `root` unless absolute). A missing or broken file is an empty set and
// the reason, which the judge notes and goes on without: precedents are its context, not its permission.
func Load(root, path string) (*Set, string) {
	if !filepath.IsAbs(path) {
		path = filepath.Join(root, path)
	}
	data, err := os.ReadFile(path)
	if err != nil {
		return &Set{}, fmt.Sprintf("no precedents: %s", err)
	}
	s, err := Loads(data)
	if err != nil {
		return &Set{}, fmt.Sprintf("no precedents: %s is not valid: %s", path, err)
	}
	return s, ""
}

// Save writes the file.
func Save(root, path string, s *Set) {
	if !filepath.IsAbs(path) {
		path = filepath.Join(root, path)
	}
	herr.Must(os.MkdirAll(filepath.Dir(path), 0o777))
	herr.Must(os.WriteFile(path, []byte(s.Dumps()), 0o666))
}

// Counts is how many decisions ended each way, and how many of those a person chose among numbered options.
func (s *Set) Counts() map[string]int {
	out := map[string]int{}
	for _, d := range s.Decisions {
		out[d.Outcome]++
		if d.Structured() {
			out["structured"]++
			if PersonChose(d.Outcome) {
				if d.Option > 0 {
					out["person_chose_an_option"]++
				} else {
					out["person_wrote_their_own"]++
				}
			}
		}
	}
	return out
}

func clip(text string, n int) string {
	text = py.Strip(text)
	if py.Len(text) <= n {
		return text
	}
	return py.Strip(py.SliceTo(text, n-1)) + "…"
}

// Scrub replaces each of `names` (the subscriptions' model names, read from providers.json) in the
// decision's text with "a model", whole words in any case: which model asked or answered is not what a
// precedent teaches, and the committed file names none.
func (d *Decision) Scrub(names []string) {
	var alts []string
	for _, n := range names {
		if n = strings.TrimSpace(n); n != "" {
			alts = append(alts, regexp.QuoteMeta(n))
		}
	}
	if len(alts) == 0 {
		return
	}
	sort.Slice(alts, func(i, j int) bool { return len(alts[i]) > len(alts[j]) })
	re := regexp.MustCompile(`(?i)\b(?:` + strings.Join(alts, "|") + `)\b`)
	fix := func(s string) string { return re.ReplaceAllString(s, "a model") }
	d.Title, d.Problem, d.Question, d.Why, d.Answer = fix(d.Title), fix(d.Problem), fix(d.Question), fix(d.Why),
		fix(d.Answer)
	for i := range d.Options {
		d.Options[i].Change, d.Options[i].Tradeoff = fix(d.Options[i].Change), fix(d.Options[i].Tradeoff)
	}
}
