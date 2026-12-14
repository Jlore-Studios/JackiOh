//! The engine's rule tests from `s` on, in the `rules_3` binary (`tests/rules_3.rs`); `mod.rs` holds `a`
//! to `o`, `mod_2.rs` `p` through `r` (#2957). Both take `fixtures`, reached as `crate::rules::fixtures`
//! in either. (`mod_2.rs` says why there are three binaries.)

#[expect(
    dead_code,
    reason = "a fixture only another binary's modules use is dead code in this one"
)]
pub mod fixtures;
pub mod sandbox;
pub mod scorer;
pub mod scraper;
pub mod secrets;
pub mod self_tribute;
pub mod sets_not_shipped;
pub mod setup;
pub mod setup_aside;
pub mod shuffle_random;
pub mod sick_view;
pub mod singularity;
pub mod slumber;
pub mod spell_power;
pub mod spell_verbs;
pub mod spp_set;
pub mod staged_quests;
pub mod stand_in;
pub mod starscape;
pub mod starship;
pub mod starship_base_piece;
pub mod starship_made;
pub mod start_of_opponent_turn;
pub mod state;
pub mod statecheck;
pub mod stays;
pub mod steal_no_room;
pub mod stinkyscape_plus_plus_verbs;
pub mod stinkyscape_plus_s13;
pub mod stinkyscape_plus_s14;
pub mod stinkyscape_plus_s15;
pub mod stinkyscape_plus_s18;
pub mod stinkyscape_plus_s19;
pub mod stinkyscape_plus_s22;
pub mod stinkyscape_plus_s24;
pub mod stinkyscape_verbs;
pub mod switch_reason_view;
pub mod tallies;
pub mod targeting;
pub mod temporary;
pub mod terminus;
pub mod tg_spells;
pub mod tradable;
pub mod transform_riders;
pub mod transform_variants;
pub mod trap_cardresolved;
pub mod trap_window_pause;
pub mod tribute;
pub mod tribute_zones;
pub mod trigger_multipliers;
pub mod trigger_zones;
pub mod triggers;
pub mod turn;
pub mod turn_buff;
pub mod turn_cap;
pub mod turn_wiring;
pub mod twice_forward;
pub mod uncovered;
pub mod unique_draws;
pub mod unit_text;
pub mod untributable;
pub mod validator;
pub mod validator_drafts;
pub mod vg_attacks;
pub mod vg_board;
pub mod vg_cast_on_discard;
pub mod vg_chains;
pub mod vg_crit;
pub mod vg_heroic;
pub mod vg_items;
pub mod view_for;
pub mod view_hidden_ids;
pub mod view_marks;
pub mod weapon_kit;
pub mod when_attacks;
pub mod whenever_kills;
pub mod windfury;
pub mod woozy_warhero_refresh;
pub mod zones;
