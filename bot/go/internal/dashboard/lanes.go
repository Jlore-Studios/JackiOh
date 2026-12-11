package dashboard

import (
	"fmt"
	"slices"
	"sort"
	"strconv"
	"strings"

	"github.com/Jlore-Studios/JackiOh/bot/go/internal/config"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/hctx"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/providers"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/py"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/pyjson"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/waiting"
)

// LaneOrder is the lanes table's order after the Claude accounts (by number): the AWS boxes'
// subscriptions, then any other by name, the other bots' last.
var LaneOrder = []string{"agy", "gpt", "muse"}

// LanesMark is how a bot's section carries its lanes to the night bot's table: JSON in an HTML
// comment, which GitHub draws for nobody.
var LanesMark = "<!-- jackioh-bot:lanes "

// ClaudeSecret is what the Claude accounts' secrets are named (`providers.SECRETS`).
var ClaudeSecret = "CLAUDE_CODE_OAUTH_TOKEN"

func lanesWhere(pool *providers.Pool, provider *providers.Provider) string {
	if !pool.OnMachine(provider.ID) {
		return "GitHub's runners"
	}
	var places []string
	for _, slot := range BoxSlots {
		if slices.Contains(slot.Owners, provider.ID) || slices.Contains(slot.Extras, provider.ID) {
			places = append(places, "the "+slot.Place)
		}
	}
	if len(places) == 0 {
		return "`" + provider.RunsOn + "`"
	}
	return strings.Join(places, " and ")
}

// LaneRows is each subscription's lanes, in `LANE_ORDER`: how many it has now (`plan.Lanes.lanes_of`:
// a Claude account's by its 5-hour cap, #2748), how many its runs hold (`plan.Lanes.used`),
// whether it is switched off or may start a build or a plan now (`waiting.held_by`; nothing while
// `halted`), its secret and where it runs. A fill-in's runs (`FillIn`) count in the lanes they
// fill; a planning run the planning lane holds counts beside its lanes (`planning`). Each row is
// an object with the Python's keys in order, since `lanes_mark` writes them as JSON.
func LaneRows(ctx *hctx.Context, state *pyjson.Object, live *pyjson.Object,
	halted string /* = "" */) []*pyjson.Object {
	pool, cfg := ctx.Cfg.Pool, ctx.Cfg
	lanes := waiting.LanesOf(ctx, state, live)
	rows := pyjson.New() // provider id -> row
	for _, p := range pool.Ordered() {
		off := !p.Enabled || providers.SwitchedOffByDate(p, ctx.Now(), cfg.Timezone) ||
			(p.Login == "secret" && isFalse(cfg.Secrets.Has(p.Secret)))
		counted := p.QuietCheck || p.Limits.Stops().Len() > 0
		secret := ""
		if p.Login == "secret" {
			secret = p.Secret
		}
		where, github := lanesWhere(pool, p), !pool.OnMachine(p.ID)
		startable := !(off || halted != "") && waiting.HeldBy(ctx, state, p, false, true) == nil
		used := lanes.Used(p)
		planning := 0
		if !counted {
			planning = lanes.PlanningBy(p.ID)
		}
		rows.Set(p.ID, pyjson.New("id", p.ID, "bot", "", "claude", p.Family == "claude",
			"where", where, "github", github, "secret", secret, "startable", startable,
			"lanes", lanes.LanesOf(p), "used", used, "off", off, "planning", planning,
			"runs", lanes.AllBy(p.ID), "filling", lanes.FillingBy(p.ID),
			"fills", pyjson.ListOf(pool.FilledBy(p)), "filled", 0, "filler", ""))
	}
	for _, filler := range pool.Ordered() {
		left := rows.Obj(filler.ID).Int("filling")
		for _, owner := range pool.FilledBy(filler) {
			row := rows.Obj(owner)
			if row == nil {
				panic(fmt.Errorf("KeyError: %s", py.Repr(owner)))
			}
			took := min(left, max(0, row.Int("lanes")-row.Int("used")))
			fillerID := ""
			if took != 0 {
				fillerID = filler.ID
			}
			row.Set("filled", took)
			row.Set("filler", fillerID)
			left -= took
		}
	}

	type key struct {
		group, rank int
		id          string
	}
	order := func(row *pyjson.Object) key {
		id := row.Str("id")
		number := strings.TrimPrefix(id, "claude-")
		if row.Truthy("claude") && py.IsDecimal(number) {
			n, _ := strconv.Atoi(number)
			return key{0, n, ""}
		}
		if i := slices.Index(LaneOrder, id); i >= 0 {
			return key{1, i, ""}
		}
		return key{2, 0, id}
	}
	var out []*pyjson.Object
	rows.Items(func(_ string, v any) bool {
		out = append(out, v.(*pyjson.Object))
		return true
	})
	keys := make(map[*pyjson.Object]key, len(out))
	for _, row := range out {
		keys[row] = order(row)
	}
	sort.SliceStable(out, func(i, j int) bool {
		a, b := keys[out[i]], keys[out[j]]
		if a.group != b.group {
			return a.group < b.group
		}
		if a.rank != b.rank {
			return a.rank < b.rank
		}
		return a.id < b.id
	})
	return out
}

func isFalse(b *bool) bool { return b != nil && !*b }

// LanesMark_ is this bot's lanes for the night bot's table (`marked_lanes`).
func LanesMark_(ctx *hctx.Context, state *pyjson.Object, live *pyjson.Object,
	halted string /* = "" */) string {
	var rows []any
	for _, row := range LaneRows(ctx, state, live, halted) {
		rows = append(rows, row.Copy().Set("bot", config.Title))
	}
	if rows == nil {
		rows = []any{}
	}
	// No `>` inside, so nothing in it can close the comment.
	return LanesMark + strings.ReplaceAll(pyjson.Dumps(rows), ">", `>`) + " -->"
}

// MarkedLanes is the other bots' lanes their sections carry (`lanes_mark`), in their order; a
// section with none, or an unreadable one, adds no row.
func MarkedLanes(parts []string) []*pyjson.Object {
	var found []*pyjson.Object
	for _, part := range parts {
		start := strings.Index(part, LanesMark)
		if start < 0 {
			continue
		}
		end := strings.Index(part[start:], " -->")
		if end < 0 {
			continue // part.index's ValueError
		}
		end += start
		text := ""
		if end > start+len(LanesMark) {
			text = part[start+len(LanesMark) : end]
		}
		data, err := pyjson.LoadsString(text)
		if err != nil {
			continue
		}
		if rows, ok := markedRows(data); ok {
			found = append(found, rows...)
		}
	}
	return found
}

// markedRows is `marked_lanes`'s comprehension over one section's JSON: every row, or false where
// the Python raises, so the whole section adds none.
func markedRows(data any) ([]*pyjson.Object, bool) {
	var items []any
	switch x := data.(type) {
	case []any:
		items = x
	case *pyjson.Object: // iterating a dict yields its keys, and `"key"["id"]` raises
		return nil, x.Len() == 0
	case string:
		return nil, x == ""
	default:
		return nil, false
	}
	var rows []*pyjson.Object
	for _, item := range items {
		r, ok := item.(*pyjson.Object)
		if !ok || r == nil {
			return nil, false
		}
		id, has := r.Lookup("id")
		if !has {
			return nil, false
		}
		row := pyjson.New("id", py.Str(id), "bot", py.OrStr(r.Get("bot"), ""),
			"claude", r.Truthy("claude"), "where", py.OrStr(r.Get("where"), ""),
			"github", r.Truthy("github"), "off", r.Truthy("off"),
			"secret", py.OrStr(r.Get("secret"), ""), "startable", r.Truthy("startable"))
		for _, k := range []string{"lanes", "used", "planning", "runs", "filling", "filled"} {
			n := 0
			if v := r.Get(k); pyjson.Truthy(v) {
				var err error
				if n, err = py.Int(v); err != nil {
					return nil, false
				}
			}
			row.Set(k, n)
		}
		fills, ok := iterStrs(r.Get("fills"))
		if !ok {
			return nil, false
		}
		row.Set("fills", fills)
		row.Set("filler", py.OrStr(r.Get("filler"), ""))
		rows = append(rows, row)
	}
	return rows, true
}

func iterStrs(v any) ([]any, bool) {
	out := []any{}
	if !pyjson.Truthy(v) {
		return out, true
	}
	switch x := v.(type) {
	case []any:
		for _, o := range x {
			out = append(out, py.Str(o))
		}
	case string:
		for _, r := range x {
			out = append(out, string(r))
		}
	case *pyjson.Object:
		for _, k := range x.Keys() {
			out = append(out, k)
		}
	default:
		return nil, false
	}
	return out, true
}

func Open(row *pyjson.Object) int {
	if row.Truthy("off") {
		return 0
	}
	return max(0, row.Int("lanes")-row.Int("used")-row.Int("filled"))
}

func inUse(row *pyjson.Object) string {
	var fills []string
	for _, owner := range pyjson.Strings(row.Get("fills")) {
		fills = append(fills, "`"+owner+"`'s")
	}
	var notes []string
	if filled := row.Int("filled"); filled != 0 {
		notes = append(notes, fmt.Sprintf("%d of them `%s`'s", filled, row.Str("filler")))
	}
	if filling := row.Int("filling"); filling != 0 {
		notes = append(notes, fmt.Sprintf("+%d filling in %s", filling, strings.Join(fills, " or ")))
	}
	if planning := row.Int("planning"); planning != 0 {
		notes = append(notes, fmt.Sprintf("+%d planning, on the planning lane", planning))
	}
	text := strconv.Itoa(row.Int("used") + row.Int("filled"))
	if len(notes) > 0 {
		text += " <sub>(" + strings.Join(notes, ", ") + ")</sub>"
	}
	return text
}
