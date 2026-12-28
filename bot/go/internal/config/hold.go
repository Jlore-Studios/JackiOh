package config

// The bounded hold (#2748, section 1): a queued item whose owner (the subscription that planned
// it or took it up last) cannot start now only because of its 5-hour window, and can start again
// within `hold_minutes`, waits for that owner (`bot:waiting`, `plan.Owning`). `hold_exempt` names
// the subscriptions an item never waits for (Muse, whose 5-hour headroom rule does not apply).
// `overlap_minutes` bounds the other wait, behind work that changes the same files, which lasts as long as
// that work takes to merge (#9822); with none it is `hold_minutes`.
func init() {
	optional.Set("hold_minutes", 0)
	optional.Set("hold_exempt", []any{})
	optional.Set("overlap_minutes", nil)
}

// Holds is: `hold_minutes` above 0.
func (x *Config) Holds() bool { return x.HoldMinutes > 0 }

// HoldsFor is: an item `providerID` owns may wait for it.
func (x *Config) HoldsFor(providerID string) bool {
	if !x.Holds() {
		return false
	}
	for _, id := range x.HoldExempt {
		if id == providerID {
			return false
		}
	}
	return true
}
