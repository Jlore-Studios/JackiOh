package config

// `usage_history` (#2749): whether the status loop records every subscription's usage over time on
// the identity's usage branch (`_bot-usage`, `internal/usage`): each run's readings and the run
// itself, handed on by deliver, and the loop's own ticks, sessions and weeks.
func init() {
	optional.Set("usage_history", false)
}

// RecordsUsage is: `usage_history` on, and the identity names a usage branch.
func (x *Config) RecordsUsage() bool { return x.UsageHistory && Identity.UsageBranch != "" }
