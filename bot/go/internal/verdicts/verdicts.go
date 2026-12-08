// Package verdicts is bot/harness/verdicts.py.
//
// Reading the one-line JSON header each model call opens its final message with.
//
// `<!-- bot: {...} -->` from a builder, `<!-- review: {...} -->` from the reviewer and
// `<!-- suggestions: [...] -->` from the suggestion survey. The header is searched for anywhere in
// the message, so a model that wrote a sentence first is still read; the text after it is the
// report a person sees.
package verdicts

import (
	"fmt"
	"regexp"
	"slices"
	"strings"
	"sync"

	"github.com/Jlore-Studios/JackiOh/bot/go/internal/config"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/declined"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/py"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/pyjson"
)

var MaxFindings int = 20

var (
	headersMu sync.Mutex
	headers   = map[string]*regexp.Regexp{}
)

func headerPattern(tag string) *regexp.Regexp {
	headersMu.Lock()
	defer headersMu.Unlock()
	re, ok := headers[tag]
	if !ok {
		ws := `[` + py.SpaceClass + `]*`
		re = regexp.MustCompile(`<!--` + ws + regexp.QuoteMeta(tag) + ws + `:` + ws)
		headers[tag] = re
	}
	return re
}

func Header(text string, tag string) (any, string) {
	source := text
	match := headerPattern(tag).FindStringIndex(source)
	if match == nil {
		return nil, py.Strip(source)
	}
	tail := source[match[1]:]
	value, used, ok := rawDecode(tail)
	if !ok {
		if end := strings.Index(tail, "-->"); end >= 0 {
			return nil, py.Strip(tail[end+3:])
		}
		return nil, py.Strip(tail)
	}
	rest := tail[used:]
	if close := strings.Index(rest, "-->"); close >= 0 {
		rest = rest[close+3:]
	}
	return value, py.Strip(rest)
}

// Ratings are the difficulties a planner may rate an item (`config.DIFFICULTIES`); a retired one
// (`easy`) is read as what it became (`config.as_difficulty`).
var Ratings = config.Difficulties

// Rating is a planner's rating, `{"difficulty", "why"}`, from the `<!-- bot: ... -->` line its
// answer starts with (#317 part 8), and the plan without it. Only a line at the very start counts,
// as a plan may quote such a line further down.
func Rating(text string) (map[string]string, string) {
	source := py.Strip(text)
	if !strings.HasPrefix(source, "<!--") {
		return nil, source
	}
	value, rest := Header(source, "bot")
	found, ok := value.(*pyjson.Object)
	if !ok {
		return nil, source
	}
	difficulty := py.Lower(py.Strip(py.OrStr(found.Get("difficulty"), "")))
	if retired := config.RetiredDifficulties[difficulty]; retired != "" {
		difficulty = retired
	}
	if !slices.Contains(Ratings, difficulty) {
		return nil, rest
	}
	return map[string]string{"difficulty": difficulty,
		"why": py.SliceTo(strings.Join(py.Split(py.OrStr(found.Get("why"), "")), " "), 300)}, rest
}

// SendBack is one part a fullsend reconcile sends back to the subscription that built it (#2748,
// section 2): its issue number and what is wrong with it.
type SendBack struct {
	Part     int
	Findings string
}

var SendBackChars int = 4000

// sendBacks is a reconcile's `"send_back"` list: each part once (its first entry), a number or
// `#41`, with findings, at most `MaxFindings` of them.
func sendBacks(raw any) []SendBack {
	out := []SendBack{}
	entries, ok := raw.([]any)
	if !ok {
		return out
	}
	seen := map[int]bool{}
	for _, entry := range entries {
		o, ok := entry.(*pyjson.Object)
		if !ok || len(out) >= MaxFindings {
			continue
		}
		part, err := py.Int(o.Get("part"))
		if text, isText := o.Get("part").(string); isText {
			part, err = py.Int(strings.TrimPrefix(py.Strip(text), "#"))
		}
		findings := py.SliceTo(py.Strip(py.OrStr(o.Get("findings"), "")), SendBackChars)
		if err != nil || part <= 0 || seen[part] || findings == "" {
			continue
		}
		seen[part] = true
		out = append(out, SendBack{part, findings})
	}
	return out
}

// BuildReport is verdicts.BuildReport. Status is "done", "blocked", "send_back" (a fullsend
// reconcile sending parts back) or "unknown".
type BuildReport struct {
	Status   string
	Title    string
	Question string
	Body     string
	// NextModel is the model the builder asks this run's next pass to run on, lowercased
	// (`work.Worker._switch`).
	NextModel string
	// HumanRequired: a blocked builder says only a person can do it (#793): a change to a path the bot
	// may not touch, a secret, a dashboard or an account (`human.py`).
	HumanRequired bool
	// SendBack: the parts a fullsend reconcile sends back to their builders (#2748).
	SendBack []SendBack
	// CILocal: a CI fix's builder ran the failing check locally and says how it went (`passed`,
	// lowercased; #2948).
	CILocal string
	// Problem, Options, Default and Why: a question's problem as the builder would explain it in a
	// chat (#3009), its options (each one's change and trade-off), the one it suggests (its number in
	// `Options` from 1, read as `"default"` too, #2986), which goes ahead if nobody answers in time,
	// and why. A report from before #3009 gives each option as its text and the default's trade-off as
	// `"gives_up"`. Default is 0 when it names none of the options, and always for a `human_required`
	// stop, which is no question.
	Problem string
	Options []Option
	Default int
	Why     string
}

// Option is one of a question's options: what it changes, and what it gives up or risks.
type Option struct {
	Change   string
	Tradeoff string
}

// MaxOptions is how many of a question's options are kept, OptionChars how much of each option's
// text, and ProblemChars how much of its problem.
var (
	MaxOptions   = 6
	OptionChars  = 1000
	ProblemChars = 4000
)

// options is a blocked report's `"options"`, its suggestion and why: each option's change and
// trade-off stripped (an option given as text is its change), the empty ones left out, at most
// `MaxOptions`; the suggestion's number when it names one of them, else 0. An older report's
// `"gives_up"` is its default's trade-off.
func options(found *pyjson.Object) ([]Option, int, string) {
	out := []Option{}
	listed, _ := found.Get("options").([]any)
	for _, raw := range listed {
		option := Option{}
		switch value := raw.(type) {
		case string:
			option.Change = value
		case *pyjson.Object:
			option = Option{py.OrStr(value.Get("change"), ""), py.OrStr(value.Get("tradeoff"), "")}
		}
		option = Option{py.SliceTo(py.Strip(option.Change), OptionChars), py.SliceTo(py.Strip(option.Tradeoff), OptionChars)}
		if option.Change != "" && len(out) < MaxOptions {
			out = append(out, option)
		}
	}
	said := found.Get("suggestion")
	if said == nil {
		said = found.Get("default")
	}
	chosen, err := py.Int(said)
	if text, isText := said.(string); isText {
		chosen, err = py.Int(py.Strip(text))
	}
	if err != nil || chosen < 1 || chosen > len(out) {
		return out, 0, ""
	}
	if out[chosen-1].Tradeoff == "" {
		out[chosen-1].Tradeoff = py.SliceTo(py.Strip(py.OrStr(found.Get("gives_up"), "")), OptionChars)
	}
	return out, chosen, py.SliceTo(py.Strip(py.OrStr(found.Get("why"), "")), OptionChars)
}

func BuildReport_(text string) *BuildReport {
	value, rest := Header(text, "bot")
	found, ok := value.(*pyjson.Object)
	if !ok {
		return &BuildReport{Status: "unknown", Body: rest, SendBack: []SendBack{}, Options: []Option{}}
	}
	status := py.Lower(py.Str(found.GetOr("status", "")))
	sent := []SendBack{}
	if status == "send_back" {
		sent = sendBacks(found.Get("send_back"))
	}
	if status != "done" && status != "blocked" && (status != "send_back" || len(sent) == 0) {
		status = "unknown"
	}
	title := py.SliceTo(strings.Join(py.Split(py.Str(found.GetOr("title", ""))), " "), 200)
	question := py.SliceTo(py.Strip(py.Str(found.GetOr("question", ""))), 4000)
	nextModel := py.SliceTo(py.Lower(strings.Trim(py.Strip(py.OrStr(found.Get("next_model"), "")), "`")), 40)
	human := status == "blocked" && found.Get("human_required") == true
	local := py.SliceTo(py.Lower(py.Strip(py.OrStr(found.Get("ci_local"), ""))), 20)
	report := &BuildReport{status, title, question, rest, nextModel, human, sent, local, "", []Option{}, 0, ""}
	if status == "blocked" && !human {
		report.Problem = py.SliceTo(py.Strip(py.OrStr(found.Get("problem"), "")), ProblemChars)
		report.Options, report.Default, report.Why = options(found)
	}
	return report
}

type Finding struct {
	Severity string
	Where    string
	Claim    string
	Evidence string
}

func (x *Finding) ToDict() *pyjson.Object {
	return pyjson.New("severity", x.Severity, "where", x.Where, "claim", x.Claim, "evidence", x.Evidence)
}

func (x *Finding) Markdown() string {
	evidence := ""
	if x.Evidence != "" {
		evidence = " Evidence: " + x.Evidence
	}
	return fmt.Sprintf("- **%s** `%s`: %s%s", x.Severity, x.Where, x.Claim, evidence)
}

// Review is verdicts.Review. Verdict is "approve", "changes" or "unreadable".
type Review struct {
	Readable    bool
	Verdict     string
	Findings    []*Finding
	Body        string
	ReviewedSHA string
	// Error: the reviewer's call failed (`RunResult.error`): no answer to read.
	Error string
}

func (x *Review) Blocking() []*Finding {
	found := []*Finding{}
	for _, f := range x.Findings {
		if f.Severity == "blocking" {
			found = append(found, f)
		}
	}
	return found
}

func (x *Review) Notes() []*Finding {
	found := []*Finding{}
	for _, f := range x.Findings {
		if f.Severity != "blocking" {
			found = append(found, f)
		}
	}
	return found
}

// Approved is no blocking finding in a readable review; a `changes` verdict that names nothing
// blocking counts as approval too.
func (x *Review) Approved() bool {
	return x.Readable && len(x.Blocking()) == 0
}

func (x *Review) ToDict() *pyjson.Object {
	findings := []any{}
	for _, f := range x.Findings {
		findings = append(findings, f.ToDict())
	}
	found := pyjson.New("verdict", x.Verdict, "readable", x.Readable, "findings", findings,
		"body", py.SliceTo(x.Body, 20000))
	if x.Error != "" {
		found.Set("error", py.SliceTo(x.Error, 2000))
	}
	return found
}

// WhyUnreadable is why there was no verdict, for a reason or a finding.
func (x *Review) WhyUnreadable() string {
	if x.Error != "" {
		return "the reviewer's call failed: " + py.SliceTo(x.Error, 500)
	}
	return "the reviewer's answer could not be read twice in a row"
}

func Review_(text string) *Review {
	value, rest := Header(text, "review")
	found, ok := value.(*pyjson.Object)
	if !ok {
		return &Review{Readable: false, Verdict: "unreadable", Findings: []*Finding{}, Body: rest}
	}
	verdict := py.Lower(py.Str(found.GetOr("verdict", "")))
	findings := []*Finding{}
	if raw, ok := orNil(found.Get("findings")).([]any); ok {
		if len(raw) > MaxFindings {
			raw = raw[:MaxFindings]
		}
		for _, entry := range pyjson.Objs(raw) {
			severity := py.Lower(py.Str(entry.GetOr("severity", "blocking")))
			if severity != "note" {
				severity = "blocking"
			}
			findings = append(findings, &Finding{
				severity,
				py.SliceTo(py.Str(entry.GetOr("where", "?")), 300),
				py.SliceTo(py.Strip(py.Str(entry.GetOr("claim", ""))), 2000),
				py.SliceTo(py.Strip(py.Str(entry.GetOr("evidence", ""))), 2000),
			})
		}
	}
	if verdict != "approve" && verdict != "changes" {
		return &Review{Readable: false, Verdict: "unreadable", Findings: findings, Body: rest}
	}
	return &Review{Readable: true, Verdict: verdict, Findings: findings, Body: rest}
}

// Suggestion is one a survey proposes: its title, body and class, and `Salvages`, the number of the closed
// suggestion whose part the judge named worth building alone it builds (`declined.SalvageLines`), or 0.
type Suggestion struct {
	Title    string
	Body     string
	Kind     string
	Salvages int
}

func Suggestions(text string, limit int) []*Suggestion {
	value, _ := Header(text, "suggestions")
	entries, ok := value.([]any)
	if !ok {
		return []*Suggestion{}
	}
	found := []*Suggestion{}
	for _, e := range entries {
		entry, ok := e.(*pyjson.Object)
		if !ok {
			continue
		}
		title := py.SliceTo(strings.Join(py.Split(py.Str(entry.GetOr("title", ""))), " "), 200)
		body := py.Strip(py.Str(entry.GetOr("body", "")))
		kind := ""
		if k, ok := entry.Get("class").(string); ok {
			kind = py.Strip(k)
		}
		salvages, number := 0, entry.Get("salvages")
		if text, ok := number.(string); ok {
			number = strings.TrimPrefix(strings.TrimSpace(text), "#")
		}
		if n, err := py.Int(number); err == nil && n > 0 {
			salvages = n
		}
		if title != "" && body != "" {
			found = append(found, &Suggestion{title, body, kind, salvages})
		}
		if len(found) >= limit {
			break
		}
	}
	return found
}

func orNil(v any) any {
	if !pyjson.Truthy(v) {
		return []any{}
	}
	return v
}

// Judgement is the judge's word on one suggestion (`prompts/judge.md`): `N`, its number in the list
// it read (from 1), whether it would approve it, why, and, on a reject, the narrower part it names worth
// building alone (`Salvage`, "" for none), which the next survey may propose (`declined.SalvageLines`).
type Judgement struct {
	N       int
	Approve bool
	Why     string
	Salvage string
}

// WhyAsk is how long the judge is asked to keep a `why` or a `salvage` (`prompts/judge.md`'s `$why_chars`),
// and WhyChars where the harness cuts one that runs past it, with room to spare: the log of suggestions that
// came to nothing keeps a reason to `declined.ReasonChars`, so it keeps all of what the issue shows. The cut
// was 400 with no ask until #5483's first 19 rejections were read (#5979): 16 were cut, most just before the "but"
// that said why.
var (
	WhyAsk   = 300
	WhyChars = declined.ReasonChars
)

// Clip is `text` on one line, cut at the last word that fits in `limit` code points, with "…" where it was cut.
func Clip(text string, limit int) string {
	text = strings.Join(py.Split(text), " ")
	if len([]rune(text)) <= limit {
		return text
	}
	cut := py.SliceTo(text, limit-1)
	if at := strings.LastIndex(cut, " "); at > 0 {
		cut = cut[:at]
	}
	return strings.TrimRight(cut, " ,;:") + "…"
}

// Judgements reads the judge's `<!-- judgements: [...] -->` header: each entry's `n`, a `verdict` of
// "approve" (any other verdict, "reject" as #5483 asks, rejects it), its `why` and, on a reject, its
// `salvage`, each cut at `WhyChars`. An entry whose `n` is not a whole number from 1 to `count` is skipped.
func Judgements(text string, count int) map[int]*Judgement {
	value, _ := Header(text, "judgements")
	entries, ok := value.([]any)
	found := map[int]*Judgement{}
	if !ok {
		return found
	}
	for _, e := range entries {
		entry, ok := e.(*pyjson.Object)
		if !ok {
			continue
		}
		n, err := py.Int(entry.Get("n"))
		if err != nil || n < 1 || n > count || found[n] != nil {
			continue
		}
		verdict := py.Lower(py.Strip(py.Str(entry.GetOr("verdict", ""))))
		approve := verdict == "approve"
		salvage := ""
		if !approve {
			salvage = Clip(py.Str(entry.GetOr("salvage", "")), WhyChars)
		}
		found[n] = &Judgement{N: n, Approve: approve, Why: Clip(py.Str(entry.GetOr("why", "")), WhyChars), Salvage: salvage}
	}
	return found
}
