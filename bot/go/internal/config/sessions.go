package config

// `resume_sessions` (#2748): whether a run on a Claude account keeps its Claude Code session for
// the item's next run on the same account (`internal/sessions`).
func init() {
	optional.Set("resume_sessions", false)
}
