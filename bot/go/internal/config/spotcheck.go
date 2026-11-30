package config

// `spot_check_every` (#2748, section 5): the after-merge spot-check. Every Nth medium or hard bot
// pull request that merges (counted in the state file; no fullsend reconcile or follow-up) gets
// one review run by a strong model on another subscription than its builder's, which blocks and
// reverts nothing; its findings open one follow-up issue (`internal/spotcheck`).
func init() {
	optional.Set("spot_check_every", 0)
}

// SpotChecks is: `spot_check_every` above 0.
func (x *Config) SpotChecks() bool { return x.SpotCheckEvery > 0 }
