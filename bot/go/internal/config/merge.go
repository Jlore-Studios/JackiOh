package config

// The merge gates on a condition (#2986, section 1; `deliver.Deliverer.mergeGates`,
// `internal/mergegate`). A path on `review_paths` always waits for a person; these merge
// themselves unless what they hold says otherwise:
//
//   - `migration_paths`: unless it loses data or changes who may read or write what, or edits or
//     deletes a migration `main` already has.
//   - `lock_files`: unless it gains a package name `main`'s lock lacks; a Cargo manifest a change
//     touches must name only packages its lock holds.
func init() {
	optional.Set("migration_paths", []any{})
	optional.Set("lock_files", []any{})
}
