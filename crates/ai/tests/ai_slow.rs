//! The AI integration tests too slow to share the `ai` binary (#873): full `play_match` games (`match_`),
//! the shadow-ban sweeps (`shadow_ban`), the tutorial tier's games (`tutorial_tier`), the lethal solver's
//! walks over played games (`lethal`) and the Duos gate's games (`duos_gate`, #936 B32), at
//! AI_GATE_BUDGET, the Duos gate's at DUOS_GATE_BUDGET (R6467000). Locally
//! `cargo test -p jackioh-ai --test ai_slow`.
//!
//! Its slow tests carry `#[ignore = "daily: off per-PR CI by owner decision (#4093), no per-PR stand-in"]`
//! and run in super.yml's daily tests (`cargo test -p jackioh-ai --test ai_slow -- --ignored` here). The
//! fast tests still run per pull request as `rust (test ai slow)`.
//!
//! `#[path]` because the modules live beside the rest in `tests/ai/`, whose `mod.rs` does not name them,
//! so that each runs in one binary only.

#[path = "ai/duos_gate.rs"]
mod duos_gate;
#[path = "ai/lethal.rs"]
mod lethal;
#[path = "ai/match_.rs"]
mod match_;
#[path = "ai/shadow_ban.rs"]
mod shadow_ban;
#[expect(dead_code, reason = "the slow tests take only some of the shared helpers")]
#[path = "ai/support.rs"]
mod support;
#[path = "ai/tutorial_tier.rs"]
mod tutorial_tier;
