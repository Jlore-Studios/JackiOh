package queue

// The bot's work on an item it handed to a person, archived (#3009, section 2). `human required`
// means the bot cannot do the item itself, so it forgets it: its queue state, holds, turns, lane
// reservations, owner, merge owner, CI fixes and kept session go (`ArchiveDrops`), and an
// `archived` entry stays (when, why, the branch, the pull request and its last head) on the item
// and on the thread it links. While it is there no sweep, housekeeping, CI fix, conflict revision,
// merge-queue requeue, turn or spot-check takes either up (`ArchivedOf`). A person who wants the
// bot back takes `human required` off and queues it: the claim drops the entries (`Unarchive`).

import (
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/py"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/pyjson"
)

var ArchivedKey = "archived"

// AlertVerdictKey is an alert's issue's record of the two reads that found it a false positive
// (`alerts.VerdictKey`, #10608), which a run that takes the item up again drops with its archive.
var AlertVerdictKey = "alert_verdict"

// WhyChars is how much of why a person must do it an `archived` entry keeps.
var WhyChars = 4000

// ArchiveDrops are what an archived item's records forget. The owner is released apart
// (`Archive`), as a handoff releases it.
var ArchiveDrops = []string{
	"kind", "queued_at", "forced", "failures", "source", "requested_by", "pending_request",
	"stop_requested", "verdict_rounds", "round_tier",
	"hold", "handoff_requested", "waiting_comment",
	WaitingTurnKey, TurnKey, BuildNextKey, InLaneKey, OwnReviewKey, FileWaitKey,
	"merge_owner", GaveUpKey,
	"ci_fixes", "ci_fixed_head", "ci_run_id", "ci_sha", "ci_reruns", "ci_early", "ci_on_head",
	MainRedKey, MainRedRerunKey,
	"session",
	"owner_since", "owner_why",
}

func ArchivedOf(record *pyjson.Object) *pyjson.Object {
	found, ok := record.Get(ArchivedKey).(*pyjson.Object)
	if !ok || found == nil || !found.Truthy("at") {
		return nil
	}
	return found
}

// Archive forgets thread `number` in `s` (`ArchiveDrops`, owner released) and keeps `entry` as its
// `archived`; likewise for `linked` (0 for none), its entry naming `number` back.
func Archive(s *pyjson.Object, number int, linked int, entry *pyjson.Object) {
	forget := func(n int, kept *pyjson.Object) {
		record := stateItem(s, n)
		for _, key := range ArchiveDrops {
			record.Pop(key)
		}
		if record.Has("owner") || record.Has("planned_by_id") {
			record.Set("owner", "") // released, as a handoff releases it (`OwnerOf`)
		}
		record.Set(ArchivedKey, kept)
	}
	forget(number, entry)
	if linked != 0 && linked != number {
		back := entry.Copy()
		back.Set("item", number)
		forget(linked, back)
	}
}

// Unarchive drops thread `number`'s `archived` entry, and that of each thread it links.
func Unarchive(s *pyjson.Object, number int) bool {
	entry := ArchivedOf(recordOf(s, number))
	if entry == nil {
		return false
	}
	drop := func(n int) {
		stateItem(s, n).Pop(ArchivedKey)
		stateItem(s, n).Pop(AlertVerdictKey)
	}
	drop(number)
	for _, key := range []string{"pr", "issue", "item"} {
		if other := py.MustInt(py.Or(entry.Get(key), 0)); other != 0 && other != number {
			if ArchivedOf(recordOf(s, other)) != nil {
				drop(other)
			}
		}
	}
	return true
}
