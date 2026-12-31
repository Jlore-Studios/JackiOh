//! What a card script may name (SURFACE §7.1): the modules scripts read (research A §5.3), the effects,
//! `subsystems`, the wire types, `json!`, `Value`, `IndexMap`, `Arc` and `json_as`.
//!
//! `draw`, `turn` and `damage` stay out, their names colliding with the effects' verbs. Scripts read through
//! these helpers and write through effects, never `GameState` fields (CLAUDE.md rule 5).

pub use crate::animated::*;
pub use crate::book_swap::*;
pub use crate::cast_on_draw_now::*;
pub use crate::discard_this::*;
pub use crate::hand_growth::*;
pub use crate::trace::*;
// `catalog` but `register_catalog`: the testkit exports its twin, and a card's tests glob both.
pub use crate::catalog::{
    CatalogQueryArgs, DrawTally, FUSED_DIGEST_MARK, GlitchOdds, KEPT_INGREDIENT_MARK, PAST_ID_MARK, PastPool,
    PastVersions, RADIANT_INGREDIENT_MARK, catalog_version, def_by_index, def_of, excluding_def_id, find_def,
    fused_id_parts, fused_id_specs, glitch_or_not, held_out, identity_of, in_pool_format, is_digest_id,
    past_card_of, past_def, past_ids_of, pick_generated, pick_generated_unique, pick_unique, pool_format,
    prefer_format, prefer_format_by, query, query_cost, query_whole, register_past_versions,
    registered_catalog, roll_grape, roll_weighted, self_def_ids, split_past_id, standard_cost_cap,
    standard_mana_cap,
};
// R5239002, R5239009: a pool's hook filter, and whether a card is simple. R5558000: its complexity level.
pub use crate::catalog::{Complexity, HookFilter, complexity_of, is_simple};
pub use crate::combat::*;
pub use crate::config::*;
pub use crate::cost_rules::*;
pub use crate::damage_rules::{
    half_held, lane_ward_immune, no_enemy_unit_across, shares_lane_with_ally, standing_named, unit_on_right,
};
pub use crate::face_down::*;
pub use crate::faces::*;
pub use crate::float::*;
pub use crate::geometry::{
    casts_on_both_halves, chain_members, half_of_card, half_of_lane, in_hole, is_void, lane_in_half, reaches,
};
pub use crate::giga::{
    adjacent_slots, card_summon_lands, covering, enters_giga, filled_slots, is_giga, lanes_of, occupant_at,
    pool_summon_lands, summon_lands_for,
};
pub use crate::grants::*;
pub use crate::graveyard_play::*;
pub use crate::heroic::{
    HeroicMemory, MIGHTY, MightyTerms, granted_by, has_option, heroic_modes, heroic_option_effects,
    heroic_options, keywords_by_option, mighty, mighty_forced, mighty_open, option_cue, option_taken_cue,
    optional_mighty, rolled_only_mighty, spells,
};
pub use crate::items::*;
pub use crate::jlards::{
    PileKind, buys_of, draft_piles_of, is_jlards, mana_purchase, owned_cards_of, prophet_of, valor_of,
};
pub use crate::kill_credit::*;
pub use crate::layers::*;
pub use crate::mana::*;
pub use crate::numbers::*;
pub use crate::origin::*;
pub use crate::params::*;
pub use crate::plague::*;
pub use crate::play_rules::{
    PlayReplacement, pit_first_two_summoned, pit_first_two_units, second_unit_play, units_played_this_turn,
    units_summoned_this_turn,
};
pub use crate::preview::{
    NOTHING_REMEMBERED, card_preview, count_of, count_preview, met_preview, number_preview, plays_preview,
};
pub use crate::prompts::*;
// R8855000: for a `preview`.
pub use crate::card_on_card::keyword_kinds;
pub use crate::countering::countered_this_turn;
pub use crate::draw::draws_this_turn;
pub use crate::play_choices::paid_at_most;
pub use crate::query::*;
pub use crate::recursion_log::{
    DeathRecord, FaceUpPlay, RecursionLog, deaths_since_last_turn, deaths_this_game, deaths_this_turn,
    last_plays, last_unit_played, played_this_game, plays_last_turn, plays_this_turn, returned_by_reborn,
    units_played_by,
};
// R5865402: a player's Unlucky outcomes; R8907000: a failed chance roll's.
pub use crate::chance::{ChanceRoll, flip_counts, report_chance, report_hit, report_then};
pub use crate::unlucky::{note_failed_roll, unlucky_count};
// R5237002, R5237005: whether the game keeps Felinors vs Humans records.
pub use crate::recursion_log::fvh_kept;
// R7771000 to R7771006: the rank system's reads and its text (#7771, E29). `settle_ranks`, `fight` and the
// other engine steps are the engine's own.
pub use crate::ranks::{
    RankBonusSet, RankMemory, RankSource, RankText, bonus_at, bonus_of, highest_ranked_unit,
    last_played_rank, rank_of, rank_sources, ranks_on, units_by_rank,
};
pub use crate::replacements::*;
pub use crate::restrictions::*;
pub use crate::revealed_hand::*;
pub use crate::rng::*;
pub use crate::script::*;
pub use crate::secrets::*;
// R1839000–R1839002: Dormant's reads and "When this awakens" (`awaken` is the effects').
pub use crate::slumber::{is_slumbering, slumber_turns_of, when_this_awakens};
// R1852000–R1852007: the Starship's reads and "When launched"; R1859003: whether a card is a piece.
pub use crate::play_counts::{
    different_costs_played, face_up_play_before, mana_discounted_this_game, played_this_game_from_set,
};
pub use crate::starship::{
    STARSHIP_LAUNCH_ABILITY, building_a_ship, dormant_starship_of, dormant_starships_of, hand_launch_cost,
    hull_def_of, is_dormant_starship, is_launched_starship, is_starship_piece, launch_cost, launch_count,
    launched_starship_of, starship_pieces_of, when_launched,
};
pub use crate::state::*;
pub use crate::times_played::*;
// R1864002, R1864003: the trade cards' hand aura and the card a Trade put in the deck.
pub use crate::trade::{tradable_hand_aura, traded_card_of};
// R7760020: Disenchant's hand aura, the card a `disenchanted` names, and whether a card may be Disenchanted.
pub use crate::disenchant::{disenchant_hand_aura, disenchanted_card, is_disenchantable};
// R7783005, R7783006.
pub use crate::disenchant::{disenchanted_leftmost, send_leftmost_hand_card_to_graveyard};
// R7760010, R7760011: Disciple's reads of a Heroic card's Mighty and its "add X to your hand" from wherever.
pub use crate::disciple::{AddWhereverArgs, add_wherever, heroic_mighty, is_mighty, wherever_card};
// R7760000: Once Per Game's gate and read.
pub use crate::once_per_game::{once_per_game, once_per_game_spent};
pub use crate::traps::*;
pub use crate::tuning::*;
pub use crate::win_rates::*;
pub use crate::zones::*;

pub use crate::effects::*;
pub use crate::subsystems;
// R5236000: a card's Durability left and its spend.
pub use crate::subsystems::activate::{durability_left, spend_durability};
pub use crate::wire::*;

// The effects' verbs over `mana`'s, and `layers::UnitView` and `query::HeroView` over the view's (see
// `lib.rs`).
pub use crate::effects::{gain_mana, refresh_mana};
pub use crate::layers::UnitView;
pub use crate::query::HeroView;

pub use indexmap::IndexMap;
pub use serde_json::{Value, json};
pub use std::sync::Arc;

/// A JSON literal as a typed argument (SURFACE §6.6, §7.1): `json_as::<SummonArgs>(json!({ "defId":
/// "core-t-rush" }))`. A mismatch panics naming the type and the JSON, so every test of the card shows it.
pub fn json_as<T: serde::de::DeserializeOwned>(v: Value) -> T {
    match serde_json::from_value::<T>(v.clone()) {
        Ok(typed) => typed,
        Err(error) => panic!("json_as::<{}>({v}): {error}", std::any::type_name::<T>()),
    }
}
