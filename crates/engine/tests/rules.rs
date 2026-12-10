//! One of three integration-test binaries for the rule tests (SURFACE §1): modules `a` to `o` of `rules/`
//! here, `p` through `r` in `rules_2`, the rest in `rules_3` (`rules/mod.rs`, #2090, #2957).
//!
//! `#[path]` because `tests/rules.rs` and `tests/rules/mod.rs` would both be candidates for `mod rules;`.

#[path = "rules/mod.rs"]
mod rules;
