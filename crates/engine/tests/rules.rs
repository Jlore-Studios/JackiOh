//! One of three integration-test binaries for the engine's rule tests (SURFACE §1): modules of `rules/` from
//! `a` to `o` here, `p` through `r` in `rules_2`, the rest in `rules_3` (`rules/mod.rs`, #2090, #2957). Run
//! with `cargo test -p jackioh-engine --features testkit`.
//!
//! `#[path]` because `tests/rules.rs` and `tests/rules/mod.rs` would otherwise both be candidates for `mod
//! rules;`.

#[path = "rules/mod.rs"]
mod rules;
