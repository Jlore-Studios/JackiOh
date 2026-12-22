package config

// The merge gates on a condition (#2986, section 1; `deliver.Deliverer.mergeGates`,
// `internal/mergegate`). No path waits for a person (#8695): a change to one on `review_paths`
// merges once a strong model's final audit has passed it. These need no such audit unless what
// they hold says otherwise:
//
//   - `migration_paths`: unless it loses data or changes who may read or write what, or edits or
//     deletes a migration `main` already has.
//   - `lock_files`: unless it gains a package name `main`'s lock lacks; a Cargo manifest a change
//     touches must name only packages its lock holds.
func init() {
	optional.Set("migration_paths", []any{})
	optional.Set("lock_files", []any{})
}
