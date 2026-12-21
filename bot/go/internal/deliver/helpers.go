package deliver

import (
	"fmt"
	"slices"
	"strings"

	"github.com/Jlore-Studios/JackiOh/bot/go/internal/clock"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/config"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/gates"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/git"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/herr"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/mergegate"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/py"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/pyjson"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/queue"
	statemod "github.com/Jlore-Studios/JackiOh/bot/go/internal/state"
)

func (x *Deliverer) try(action func()) string {
	if exc, ok := herr.Catch[*herr.GitHubError](action); ok {
		return exc.Error()
	}
	return ""
}

// What the branch changes against the default branch, as it now stands on GitHub.
func (x *Deliverer) changed(branch string) []string {
	ref := x.branchRef(branch)
	if ref == "" {
		return []string{}
	}
	return x.Repo.ChangedPaths("origin/"+x.Cfg.DefaultBranch, ref)
}

// The review rule approved the head but GitHub would not take auto-merge (#8695): no person merges it. The
// sweep tries again (`sweep.MergeRetries`) up to `MergeRetries` times at the same head, then hands it over
// (`human required`). A setting only a person can change (`auto_merge` off, `main` not protecting its checks)
// hands it over at once.
func (x *Deliverer) mergeLater(pull *pyjson.Object, why string, expectedHead string) string {
	number := py.MustInt(py.Or(pull.Get("number"), 0))
	if number == 0 {
		return "Auto-merge could not turn on because " + why + "."
	}
	head := expectedHead
	if head == "" {
		head = py.OrStr(pull.Obj("head").Get("sha"), "")
	}
	x.remember(number, pyjson.New(queue.MergeRetryKey, pyjson.New("sha", head, "why", why, "tries", 1,
		"at", clock.ISO(x.Ctx.Now()))))
	return fmt.Sprintf("Auto-merge could not turn on because %s. The sweep tries again, up to %d times at "+
		"this commit, before it hands it to a person.", why, queue.MergeRetries)
}

// mergeNeedsPerson is a setting only a person can change keeping auto-merge off: the item is handed over.
func (x *Deliverer) mergeNeedsPerson(pull *pyjson.Object, why string) string {
	number := py.MustInt(py.Or(pull.Get("number"), 0))
	if number != 0 {
		x.NeedsPerson(number, "Auto-merge cannot turn on because "+why+", a setting only a person can change.",
			"merge this", "", "")
	}
	return "Auto-merge cannot turn on because " + why + ", so I handed it to a person."
}

// Turn on auto-merge once nothing holds it, CI must pass first, pinned to `expected_head` (the approved
// commit) when given. No person merges a bot pull request (#8695): a change that loosens the checks that judge
// it goes back for a revision (`mergegate.Loosens`), and one a person used to read (`review_paths`, the merge
// gates) first needs a strong model's final audit (`auditFirst`).
func (x *Deliverer) autoMerge(pull *pyjson.Object, expectedHead string /* = "" */) string {
	if !x.Cfg.AutoMerge {
		return x.mergeNeedsPerson(pull, "`auto_merge` is off in the bot's `config.json`")
	}
	if !pull.Truthy("node_id") {
		return ""
	}
	branch := py.OrStr(py.Or(pull.Obj("head").Get("ref"), x.Plan.Get("branch")), "")
	number := py.MustInt(py.Or(pull.Get("number"), 0))
	if why := x.loosened(branch); why != "" && number != 0 {
		return x.sendBack(number, why)
	}
	var audit []string
	var review []string
	for _, p := range x.changed(branch) {
		if git.Matches(p, x.Cfg.ReviewPaths) {
			review = append(review, p)
		}
	}
	if len(review) > 0 {
		audit = append(audit, fmt.Sprintf("it touches %s", ticked(headN(review, 8))))
	}
	held, gated := x.mergeGates(branch)
	if held != "" {
		audit = append(audit, held)
	}
	if len(audit) > 0 && number != 0 {
		if line := x.auditFirst(number, strings.Join(audit, "; ")); line != "" {
			return line
		}
	}
	conditions := ""
	if len(gated) > 0 {
		conditions = " It merges by itself though it changes " + strings.Join(gated, "; ") + "."
	}
	if len(audit) > 0 {
		conditions += " A strong model's final audit approved it, though " + strings.Join(audit, "; ") + "."
	}
	var required map[string]bool
	if exc, ok := herr.Catch[*herr.GitHubError](func() {
		required = x.GH.RequiredChecks(x.Cfg.DefaultBranch)
	}); ok {
		return x.mergeLater(pull, fmt.Sprintf("I could not read the branch protection (%s)", exc.Error()), expectedHead)
	}
	missing := []string{}
	for _, c := range x.Cfg.RequiredChecks {
		if _, ok := required[c]; !ok {
			missing = append(missing, c)
		}
	}
	if required == nil || len(missing) > 0 {
		what := "is not protected"
		if required != nil {
			what = "does not require " + py.Repr(missing)
		}
		return x.mergeNeedsPerson(pull, fmt.Sprintf("`%s` %s, so auto-merge would not wait for CI",
			x.Cfg.DefaultBranch, what))
	}
	headline := x.mergeTitle(pull)
	refused := x.try(func() {
		x.GH.EnableAutoMerge(py.Str(pull.Get("node_id")), x.Cfg.MergeMethod, expectedHead, headline)
	})
	if refused == "" {
		if number != 0 {
			x.forgetRetry(number)
			queue.Merging(x.Ctx, number, queue.LabelNames(pull)) // while CI and the merge queue run (#2748)
		}
		return "Auto-merge is on: it merges when every required check passes." + conditions
	}
	if strings.Contains(strings.ToLower(refused), "clean status") {
		// Every required check has already passed, so GitHub will not wait; merge it now.
		merged := x.try(func() {
			x.GH.MergePull(number, x.Cfg.MergeMethod, headline)
		})
		if merged == "" {
			x.forgetRetry(number)
			return "Every required check had already passed, so I merged it." + conditions
		}
	}
	return x.mergeLater(pull, fmt.Sprintf("GitHub refused it (%s)", refused), expectedHead)
}

func (x *Deliverer) forgetRetry(number int) {
	if x.Record(number).Has(queue.MergeRetryKey) {
		x.Ctx.Store.Update(func(s *pyjson.Object) any {
			statemod.Item(s, number).Pop(queue.MergeRetryKey)
			return nil
		}, fmt.Sprintf("#%d merges", number))
	}
}

// auditFirst holds pull request `number` for a strong model's final audit (#8695) unless one already approved
// its head: `review_floor` strong, so the review run takes an Opus seat, another subscription's first
// (`plan.ReviewSeat`). Returns the comment's line, or "" when the audit has approved it.
func (x *Deliverer) auditFirst(number int, why string) string {
	votes := pyjson.Obj(x.Record(number).Get("votes"))
	if x.audited(votes) {
		return ""
	}
	x.remember(number, pyjson.New("review_floor", "strong"))
	return fmt.Sprintf("No person merges it, but %s, so a strong model audits it first. ", why) +
		x.waitForReview(number, votes, x.Labels(number), "hard")
}

// audited is whether a strong model approved this very head, from a subscription other than the one that
// built it whenever another can give a strong review (#8695): a clearance carried across a conflict resolution
// does not count, and neither does the builder's own lane while another subscription could audit it.
func (x *Deliverer) audited(votes *pyjson.Object) bool {
	if !x.RuleMet(votes, "hard") {
		return false
	}
	builtBy := py.OrStr(votes.Get("built_by"), "")
	other := builtBy != "" && x.strongElsewhere(builtBy)
	reviews, _ := votes.Get("reviews").([]any)
	for _, r := range pyjson.Objs(reviews) {
		tier := py.OrStr(r.Get("tier"), "")
		if tier == "" {
			tier = x.Cfg.Pool.FamilyTier(py.OrStr(r.Get("family"), ""))
		}
		if tier == "strong" && (!other || py.OrStr(r.Get("provider"), "") != builtBy) {
			return true
		}
	}
	return false
}

// strongElsewhere is whether a set-up subscription other than `builtBy` can give a strong review.
func (x *Deliverer) strongElsewhere(builtBy string) bool {
	for _, provider := range x.Cfg.Pool.Ordered() {
		if provider.ID == builtBy || !provider.Enabled || !slices.Contains(provider.Roles, "review") {
			continue
		}
		if provider.Login != "machine" {
			if has := x.Cfg.Secrets.Has(provider.Secret); has != nil && !*has {
				continue
			}
		}
		for _, seat := range x.Cfg.Pool.Seats(provider) {
			if seat.Tier == "strong" {
				return true
			}
		}
	}
	return false
}

// loosened is why the branch's change weakens a check that judges it (`mergegate.Loosens`), or "".
func (x *Deliverer) loosened(branch string) string {
	ref := x.branchRef(branch)
	if ref == "" {
		return ""
	}
	base := "origin/" + x.Cfg.DefaultBranch
	for _, entry := range x.Repo.ChangedStatus(base, ref) {
		p := entry[1]
		before, existed := x.Repo.Show(base, p)
		after, there := x.Repo.Show(ref, p)
		if why := mergegate.Loosens(p, before, existed, after, there); why != "" {
			return why
		}
	}
	return ""
}

// sendBack queues a revision of pull request `number` that puts back the check its change loosened (#8695).
func (x *Deliverer) sendBack(number int, why string) string {
	x.holdAutoMerge(number)
	finding := pyjson.New("severity", "blocking", "where", "", "claim", "The change loosens a check that "+
		"judges the bot's own work: "+why+". Put the check back; fix the code the check finds instead "+
		"(CLAUDE.md rules 12 and 15).")
	queue.SetStateLabel(x.Ctx, number, x.Labels(number), config.LabelRevise)
	x.remember(number, pyjson.New("source", queue.SourceLoosened, "kind", "revise", "queued_at", clock.ISO(x.Ctx.Now()),
		"failures", 0, "last_findings", []any{finding}))
	return fmt.Sprintf("It does not merge: %s, and no change loosens a check that judges its own work "+
		"(CLAUDE.md rules 12 and 15). A revision is queued to put it back (`%s`).", why, config.LabelRevise)
}

func (x *Deliverer) mergeTitle(pull *pyjson.Object) string {
	return queue.MergeTitle(pull, x.Cfg.MergeMethod)
}

func (x *Deliverer) rerunCI(number int) {
	runID := x.Record(number).Get("ci_run_id")
	if pyjson.Truthy(runID) {
		x.try(func() { x.Ctx.Act().RerunFailedJobs(runID) })
	}
}

// The first blocking finding's claim, cut short, for a strike's reason.
func (x *Deliverer) firstFinding() string {
	findings := pyjson.List(py.Or(x.Result.Get("findings"), []any{}))
	if len(findings) == 0 {
		return ""
	}
	first, ok := findings[0].(*pyjson.Object)
	if !ok {
		return ""
	}
	where := py.OrStr(first.Get("where"), "")
	claim := py.SliceTo(strings.Join(strings.Fields(py.OrStr(first.Get("claim"), "")), " "), 140)
	if where != "" {
		return fmt.Sprintf("`%s`: %s", where, claim)
	}
	return claim
}

func (x *Deliverer) findingsMd() string {
	findings := x.Result.Get("findings")
	if !pyjson.Truthy(findings) {
		return "_No findings were recorded._"
	}
	lines := []string{"**Open findings:**"}
	for _, f := range headN(objList(findings), 20) {
		lines = append(lines, fmt.Sprintf("- `%s`: %s", py.Str(f.GetOr("where", "?")), py.Str(f.GetOr("claim", ""))))
	}
	return strings.Join(lines, "\n")
}

func (x *Deliverer) pullBody(number int, approved bool, chained bool) string {
	cycles := objList(x.Result.Get("cycles"))
	review := pyjson.Obj(x.Result.Get("review"))
	report := py.OrStr(x.Result.Get("report"), "_The builder wrote no description._")
	parts := []string{fmt.Sprintf("Closes #%d", number), "", py.SliceTo(report, ReportChars), ""}
	if built := x.defaultMd(number); built != "" {
		parts = append(parts, "### Built on its default\n\n"+built, "")
	}
	if approved {
		parts = append(parts, fmt.Sprintf("### Adversarial review\n\nApproved on round %d of "+
			"%d.", len(cycles), x.CyclesCap()))
		var notes []*pyjson.Object
		for _, f := range objList(review.Get("findings")) {
			if f.Get("severity") == "note" {
				notes = append(notes, f)
			}
		}
		if len(notes) > 0 {
			parts = append(parts, "\nNotes the reviewer left (not blocking):\n")
			for _, f := range headN(notes, 20) {
				parts = append(parts, fmt.Sprintf("- `%s`: %s", py.Str(f.Get("where")), py.Str(f.Get("claim"))))
			}
		}
	} else if chained {
		parts = append(parts, fmt.Sprintf("### Its own review\n\nBuilt and checked on `%s`. This is "+
			"a draft while its own review run, on the same subscription, reviews it adversarially and "+
			"fixes what it finds (up to %d rounds); CI runs on it meanwhile. Once that review approves "+
			"it, it is marked ready and auto-merge turns on.", x.Provider.ID, x.CyclesCap()))
	} else {
		parts = append(parts, fmt.Sprintf("### Not approved\n\n%s, so this is a draft "+
			"and will not merge by itself.", x.notApprovedHead()))
		parts = append(parts, "")
		parts = append(parts, x.findingsMd())
	}
	rows := []string{"| Round | Builder | Checks | Review |", "|---|---|---|---|"}
	for _, c := range cycles {
		builder := c.Obj("builder")
		var red []string
		for _, g := range objList(c.Get("gates")) {
			if !g.Truthy("ok") && !g.Truthy("pre_existing") && !g.Truthy("inconclusive") {
				red = append(red, py.Str(g.Get("name")))
			}
		}
		verdict := py.Str(c.Obj("review").GetOr("verdict", "-"))
		blocking := 0
		for _, f := range objList(c.Obj("review").Get("findings")) {
			if f.Get("severity") == "blocking" {
				blocking++
			}
		}
		checks := "green"
		if len(red) > 0 {
			checks = "red: " + strings.Join(red, ", ")
		}
		blocked := ""
		if blocking > 0 {
			blocked = fmt.Sprintf(" (%d blocking)", blocking)
		}
		rows = append(rows, fmt.Sprintf("| %s | %s, %s min | %s | %s%s |", py.Str(c.Get("n")),
			py.Str(builder.Get("role")), py.Str(builder.Get("minutes")), checks, verdict, blocked))
	}
	var results []*gates.GateResult
	for _, g := range objList(x.Result.Get("gates")) {
		results = append(results, gates.FromDict(g))
	}
	parts = append(parts, "", "<details><summary>Rounds and checks</summary>", "")
	parts = append(parts, rows...)
	parts = append(parts, "", gates.Table(results), "", "</details>", "")
	run := ""
	if url := x.Cfg.RunURL(); url != "" {
		run = fmt.Sprintf(" ([run](%s))", url)
	}
	parts = append(parts, fmt.Sprintf("---\nBuilt overnight by @%s%s; every run on it, "+
		"step by step, is in its %s. Comment "+
		"`@%s <what to change>` or `%s revise <notes>` to ask "+
		"for a revision, or `%s stop` to stop it.", x.Cfg.BotLogin, run, x.journalLink(number),
		x.Cfg.BotLogin, config.Slash, config.Slash))
	return strings.Join(parts, "\n")
}
