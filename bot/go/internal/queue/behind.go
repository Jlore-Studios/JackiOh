package queue

// Waiting behind work that edits the same files (#6085; `plan/behind.go` has the rules). A planned
// item about to be built whose **Files to touch** table shares a path with an open bot pull
// request, or with an item being built now, is not built yet: its record holds `file_wait` (since
// when, until when at most (`overlap_minutes`), what it waits behind and the paths they share), and
// it holds no lane. It starts once nothing ahead of it shares a path any more, or its wait runs
// out; the entry stays, `lifted`, so the item's whole wait is bounded once.

import (
	"sort"
	"strconv"
	"time"

	"github.com/Jlore-Studios/JackiOh/bot/go/internal/clock"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/pyjson"
)

// FileWaitKey is the record's wait behind work that edits the same files.
const FileWaitKey = "file_wait"

// FileWaitOf is the record's wait behind work that edits the same files, lifted or not, or nil.
func FileWaitOf(record *pyjson.Object) *pyjson.Object {
	if record == nil {
		return nil
	}
	found, ok := record.Get(FileWaitKey).(*pyjson.Object)
	if !ok || found == nil || !found.Truthy("since") {
		return nil
	}
	return found
}

// FileWaiting is: the record's item waits behind work that edits the same files at `now`: not
// lifted, and its wait not run out (`ends`).
func FileWaiting(record *pyjson.Object, now time.Time) bool {
	found := FileWaitOf(record)
	if found == nil || found.Truthy("lifted") {
		return false
	}
	ends := clock.ParseISOValue(found.Get("ends"))
	return !ends.IsZero() && now.Before(ends)
}

// FileWaits is the items whose wait behind work that edits the same files is not lifted, by number.
func FileWaits(s *pyjson.Object) []int {
	var out []int
	items := s.Obj("items")
	for _, key := range items.Keys() {
		if found := FileWaitOf(items.Obj(key)); found == nil || found.Truthy("lifted") {
			continue
		}
		if n, err := strconv.Atoi(key); err == nil {
			out = append(out, n)
		}
	}
	sort.Ints(out)
	return out
}
