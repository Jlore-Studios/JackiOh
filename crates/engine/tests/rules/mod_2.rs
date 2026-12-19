//! The engine's rule tests from `p` through `r`, the `rules_2` binary; `mod.rs` holds `a` to `o` and
//! `mod_3.rs` the rest (#2957). All three take `fixtures`, reached as `crate::rules::fixtures`.

#[expect(
    dead_code,
    reason = "a fixture only another binary's modules use is dead code in this one"
)]
pub mod fixtures;
pub mod papaya;
pub mod params;
pub mod pareto;
pub mod pauses;
pub mod perfect_hand;
pub mod play_choices;
pub mod play_choices_filters;
pub mod play_counts;
pub mod play_gate;
pub mod play_pipeline_b_replay;
pub mod play_reason;
pub mod play_step3;
pub mod play_watch;
pub mod pool_format;
pub mod pool_hold;
pub mod pools;
pub mod preview;
pub mod preview_ids;
pub mod prompt_kinds;
pub mod prompts;
pub mod puzzle_policy;
pub mod puzzle_position;
pub mod puzzle_stop;
pub mod puzzle_view;
pub mod query;
pub mod quests;
pub mod queued_when;
pub mod random_entries;
pub mod ranged_flying;
pub mod recruit_variants;
pub mod recursion_log;
pub mod reduce;
pub mod replacements;
pub mod replay;
pub mod replay_scripted;
pub mod replay_steps;
pub mod resources;
pub mod restrictions;
pub mod rng;
pub mod rotation;
pub mod rounds;
pub mod rule_benders;
pub mod rulings_a;
pub mod rulings_b;
pub mod rulings_c;
pub mod rulings_config;
