//! The engine's third rule-test binary: `rules/`'s modules from `s` on (`rules/mod_3.rs`; `tests/rules.rs`
//! has `a` to `o`, `tests/rules_2.rs` `p` through `r`, #2957). The module is `rules` here too, so a test's
//! path, `rules::<x>::…`, is the same in every binary.
//!
//! rustc reads a `#[path]` file's `mod` lines from its directory, as a `mod.rs`'s, so every module of
//! `rules/` is found.

#[path = "rules/mod_3.rs"]
mod rules;
