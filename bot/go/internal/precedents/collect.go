package precedents

// Collecting the decisions from GitHub (`harness precedents collect`).

import (
	"fmt"
	"regexp"
	"sort"
	"strconv"

	"github.com/Jlore-Studios/JackiOh/bot/go/internal/gh"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/py"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/pyjson"
)

// Searches are the issue searches that find every thread a question was asked on, or an option filed from
// one: GitHub's search reads comments, and a question's lead is in every one since the first (#2986). Each
// runs for issues and for pull requests (the search API asks for one of them).
var Searches = []string{`"need a decision before" in:comments`, `"needs a decision before" in:comments`,
	`"Decided by the judge" in:comments`, `"(option" in:title`}

// SearchLimit is the most threads one search reads (GitHub's search answers at most 1,000).
var SearchLimit = 1000

// CommentLimit is the most comments read on one thread.
var CommentLimit = 3000

var optionTitle = regexp.MustCompile(`\(option (\d+) of #(\d+)\)\s*$`)

// Collect finds every question `bots` asked in `repo` (owner/name) and how it ended.
func Collect(client gh.Client, repo string, bots []Bot, log func(string)) []*Decision {
	threads := map[int]*pyjson.Object{}
	for _, search := range Searches {
		for _, kind := range []string{"is:issue", "is:pull-request"} {
			q := fmt.Sprintf("repo:%s %s %s", repo, kind, search)
			items := client.Paginate("/search/issues", pyjson.New("q", q), "items", SearchLimit, false)
			log(fmt.Sprintf("%s: %d threads", q, len(items)))
			for _, raw := range items {
				item := pyjson.Obj(raw)
				if n := item.Int("number"); n > 0 {
					threads[n] = item
				}
			}
		}
	}
	numbers := make([]int, 0, len(threads))
	for n := range threads {
		numbers = append(numbers, n)
	}
	sort.Ints(numbers)
	var found []*Decision
	filed := map[int][]Filed{} // by the thread its option was filed from
	for _, n := range numbers {
		thread := threads[n]
		title := thread.Str("title")
		if m := optionTitle.FindStringSubmatch(title); m != nil {
			option, _ := strconv.Atoi(m[1])
			from, _ := strconv.Atoi(m[2])
			filed[from] = append(filed[from], Filed{Number: n, Option: option, State: thread.Str("state"),
				Reason: thread.Str("state_reason")})
			continue
		}
		var comments []Comment
		for _, raw := range client.ListComments(n, CommentLimit) {
			comments = append(comments, Comment{Login: raw.Obj("user").Str("login"),
				Association: raw.Str("author_association"), Body: raw.Str("body"), At: raw.Str("created_at"),
				URL: raw.Str("html_url")})
		}
		asked := 0
		for i, c := range comments {
			var asker *Bot
			for b := range bots {
				if bots[b].IsQuestion(c) {
					asker = &bots[b]
					break
				}
			}
			if asker == nil {
				continue
			}
			d := ParseQuestion(c.Body)
			d.Thread, d.Title, d.Bot, d.AskedAt, d.URL = n, py.SliceTo(title, 200), c.Login, c.At, c.URL
			if thread.Has("pull_request") {
				d.Kind = "revise"
			}
			Outcome(d, comments, i, bots)
			found = append(found, d)
			asked++
		}
		if asked > 0 {
			log(fmt.Sprintf("#%d: %d question(s)", n, asked))
		}
	}
	// Each filed option goes beside the latest question on its thread that went ahead on its default.
	for from, options := range filed {
		var last *Decision
		for _, d := range found {
			if d.Thread == from && d.Outcome == Default {
				last = d
			}
		}
		if last == nil {
			log(fmt.Sprintf("#%d: options filed from it, but no question of it went ahead on its default", from))
			continue
		}
		sort.Slice(options, func(i, j int) bool { return options[i].Option < options[j].Option })
		last.Filed = append(last.Filed, options...)
	}
	return found
}
