//! One of three integration-test binaries for the engine's rule tests (SURFACE §1): the modules of `rules/`
//! from `a` to `o` here, `p` through `r` in `rules_2`, the rest in `rules_3` (`rules/mod.rs` says why, #2090,
//! #2957). Run with `cargo test -p jackioh-engine --features testkit` (Cargo.toml's `required-features`).
//!
//! `#[path]` because `tests/rules.rs` and `tests/rules/mod.rs` would otherwise both be candidates for `mod
//! rules;` at this binary's crate root.

#[path = "rules/mod.rs"]
mod rules;
