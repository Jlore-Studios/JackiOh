//! What a card's text can do, read off its script once: a bit for each hook and flag a face declares and for
//! each event its triggers answer. The rules ask "does anything in play do X" on nearly every step, and most
//! games hold no card that does, so a walk of the board first asks the game's bits (`GameState::may_have`).
//!
//! Derived, never state. The bits only say where to look: a set bit still reads the script, and a clear one is
//! a hook no text in the game declares.

use crate::script::{Script, StaticFlags, TriggerDef};
use crate::state::{CardInstance, GameState};
use crate::triggers::TriggerZone;
use crate::wire::GameEventType;

/// Whether a script's field declares anything.
trait Declared {
    fn declared(&self) -> bool;
}

impl Declared for bool {
    fn declared(&self) -> bool {
        *self
    }
}

impl<T> Declared for Option<T> {
    fn declared(&self) -> bool {
        self.is_some()
    }
}

impl<T> Declared for Vec<T> {
    fn declared(&self) -> bool {
        !self.is_empty()
    }
}

impl<K, V> Declared for indexmap::IndexMap<K, V> {
    fn declared(&self) -> bool {
        !self.is_empty()
    }
}

macro_rules! features {
    (script: $($hook:ident),* $(,)?; flags: $($flag:ident),* $(,)?) => {
        /// A hook of `Script` or a flag of `StaticFlags`, by its field's name.
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        #[repr(u8)]
        #[expect(non_camel_case_types, reason = "each is named as the field it stands for")]
        pub enum Feature { $($hook,)* $($flag,)* }

        /// Every feature `script` declares. Both patterns name every field, so a new one is listed here.
        fn features_of(script: &Script) -> Features {
            let mut found = Features::default();
            let Script { static_flags, $($hook,)* } = script;
            $(if $hook.declared() { found.add(Feature::$hook); })*
            if let Some(StaticFlags { $($flag,)* }) = static_flags {
                $(if $flag.declared() { found.add(Feature::$flag); })*
            }
            found
        }
    };
}

features! {
    script:
        cost, cry, revealed, death, death_when, start_of_game, enters_hand, fused_into, resume, delayed,
        set_stat, start_of_turn, end_of_turn, grants, aura, triggers, on_play_hook, hand_triggers, targets,
        modes, mode_allowed, play_allowed, secret_modes, secret_option_counts, chaos_table, condition_met,
        preview, preview_private, mode_preview, tallies, mode_cards, activations, activation_sources,
        target_checks, cost_aura, graveyard_play, reveal_echo, resolves_set_spells, targeting_discards,
        records_play_as, draw_limit, discard_guard, replacements, hero_guard, attack_mods,
        conditional_keywords, combat_keywords_follow, when_attacks, after_attack,
        after_attack_even_if_gone, after_attacked, evolve, evolves_when, evolve_extra, stat_line_when,
        stays_sick, ally_attacked, ally_attack, ally_attacks, plague_multiplier, echo_x,
        echo_keeps_targets, deck_triggers, graveyard_triggers, quests, stages, tribute_when, would_counter,
        start_of_opponent_turn, turn_hook_extra, cry_death_extra, death_extra, reborn_extra,
        hand_buff_extra, live_face_down, exile_auras, radiant_at_keywords, trades_per_turn,
        cost_drop_when_traded, hand_aura, cast_from_deck_when, ranks;
    flags:
        cast_on_draw, cast_on_discard, discard_cast_rolls_modes, hand_growth, hand_growth_printed,
        unplayable, exiles_costing_at_most, quickdraw, starts_at_bottom, pays_credits, infinite_reserves,
        warhero_draws, never_defense, echo, echo_grant, quickstriker, gifted_program, tribute,
        tribute_worth, tributed_like_a_unit, tribute_enemies, enemy_tribute_hands_over,
        summon_for_opponent, plays_on_either_side, anti_oneshot, hero_armor, counts_plays,
        return_keeps_price, carrier, fuses_carried, radiant_plays_tagged, copies_last_spell, copy_fallback,
        cant_be_attacked, attacked_only_from_lane, cant_attack_or_be_attacked, opponent_attack_limit,
        immune_to_tribal_hate, harm_ignores_tags, immune_to_tag, log2_utility, never_berserk,
        heal_to_damage, random_targets, attack_from_hand, bounce_attacker, attack_joiners, judges_plays,
        hears_emotes, exiles_on_damage, stack_base, stacks_on_target, stack_base_buffs, end_of_each_turn,
        stack_base_damage, stacked_attacked_burn, plays_in_lanes, tribute_cheap, lane_multiplier,
        sweep_lane, sweep_adjacent, tune_multiplier, credit_line, credit_instalments, credit_lapses,
        no_natural_mana, mana_per_turn, random_opponent_spell_targets, feng_shui, luck, spell_damage_aura,
        doubles_healing, answers_targeted_spells, embiggen_garden, slumber, starship_hull, no_hand_launch,
        starship_yard, immune_to_spell_damage, immune_to_toxic, destroyed_exiled, enemy_destroyed_exiled,
        reflects_damage, reflects_to_attacker, own_turn_redirect, gauntlet, units_never_defense,
        reveal_chance, face_down_ward, reveals_opponents_hand, face_down_indestructible, pilots_actions,
        pilots_turn, hints_plays, scouts_plays, lends_equip, burns_on_damage, toxic_on_damage,
        infinite_mana, damage_burns, damage_is_toxic, damage_also_burns, damage_also_toxic,
        flashback_without_cry, attacks_per_turn, attacks_only_across, freezes_damaged, counts_subdued,
        damage_pool, counters_ranged, counters_ranged_all, graveyard_price, ignores_taunt, spell_echo_aura,
        activate_uses_aura, disenchants_unit_tokens, endless_evolve, reads_play_discounts,
        reads_play_before, x_can_be_zero, tribute_x, hit_cap_percent, hero_damage_cut_percent,
        hero_health_aura, hero_immune_to_spells, heal_bonus_percent, attackable_only_by,
        reads_damage_turns, chains_enemies, spreads_enemies, chains_allies, delays_attack_damage,
        chains_attack_damage, first_attack_rider, crits_freeze, affected_by_spell_damage, stands_wide,
        mighty, credit_bonus_percent, market_shape, holds_at_half, lane_ward, indestructible_is_immutable,
        near_attack_armor, replaces_plays, cant_be_frozen, cant_be_exiled,
}

/// A set of `Feature`s.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Features([u64; 4]);

impl Features {
    fn add(&mut self, feature: Feature) {
        let at = feature as usize;
        self.0[at / 64] |= 1 << (at % 64);
    }

    fn join(&mut self, other: &Features) {
        for (word, more) in self.0.iter_mut().zip(other.0) {
            *word |= more;
        }
    }

    pub(crate) fn has(&self, feature: Feature) -> bool {
        let at = feature as usize;
        self.0[at / 64] >> (at % 64) & 1 == 1
    }

    fn within(&self, whole: &Features) -> bool {
        self.0.iter().zip(whole.0).all(|(part, all)| part & !all == 0)
    }
}

const _: () = assert!(
    GameEventType::ALL.len() <= u128::BITS as usize,
    "an event type past `Wakes`' bits"
);

/// The events a list of triggers answers.
type Wakes = u128;

fn wake(event: GameEventType) -> Wakes {
    1 << (event as u32)
}

fn wakes_of(triggers: &[TriggerDef]) -> Wakes {
    triggers
        .iter()
        .flat_map(|trigger| &trigger.on)
        .fold(0, |wakes, event| wakes | wake(*event))
}

/// What one face's text declares.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct FaceText {
    features: Features,
    /// What its field or backrow, hand, library and graveyard triggers answer.
    wakes: [Wakes; 4],
}

/// Which of `FaceText.wakes` a zone's cards answer by (`triggers::registered_triggers`).
fn wakes_at(zone: TriggerZone) -> usize {
    match zone {
        TriggerZone::Field | TriggerZone::Backrow => 0,
        TriggerZone::Hand => 1,
        TriggerZone::Library => 2,
        TriggerZone::Graveyard => 3,
    }
}

impl FaceText {
    pub(crate) fn of(script: &Script) -> FaceText {
        FaceText {
            features: features_of(script),
            wakes: [
                wakes_of(&script.triggers),
                wakes_of(&script.hand_triggers),
                wakes_of(&script.deck_triggers),
                wakes_of(&script.graveyard_triggers),
            ],
        }
    }

    pub(crate) fn join(&mut self, other: &FaceText) {
        self.features.join(&other.features);
        for (wakes, more) in self.wakes.iter_mut().zip(other.wakes) {
            *wakes |= more;
        }
    }

    pub(crate) fn has(&self, feature: Feature) -> bool {
        self.features.has(feature)
    }

    /// Whether its printed triggers in `zone` answer `event`.
    pub(crate) fn answers(&self, zone: TriggerZone, event: GameEventType) -> bool {
        self.wakes[wakes_at(zone)] & wake(event) != 0
    }

    fn within(&self, whole: &FaceText) -> bool {
        self.features.within(&whole.features)
            && self
                .wakes
                .iter()
                .zip(whole.wakes)
                .all(|(part, all)| part & !all == 0)
    }
}

/// A definition's two faces, and both as one: a card may turn Radiant (§5.2) or back.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct CardText {
    pub(crate) base: FaceText,
    pub(crate) radiant: FaceText,
    pub(crate) either: FaceText,
}

impl CardText {
    pub(crate) fn of(base: &Script, radiant: &Script) -> CardText {
        let (base, radiant) = (FaceText::of(base), FaceText::of(radiant));
        let mut either = base;
        either.join(&radiant);
        CardText {
            base,
            radiant,
            either,
        }
    }

    pub(crate) fn face(&self, radiant: bool) -> &FaceText {
        if radiant { &self.radiant } else { &self.base }
    }
}

/// What the texts of every card a game holds declare between them; unknown until `index_texts`, when any may be
/// there. It only grows, each text joined as it enters the game (`note_text`), so a clear bit is a hook no card
/// here has. A copy of a state forgets it, since whoever changes a state by hand copied it first.
#[derive(Default)]
pub struct GameTexts(Option<Box<FaceText>>);

impl Clone for GameTexts {
    fn clone(&self) -> GameTexts {
        GameTexts::default()
    }
}

impl PartialEq for GameTexts {
    fn eq(&self, _other: &GameTexts) -> bool {
        true
    }
}

impl std::fmt::Debug for GameTexts {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("GameTexts")
    }
}

impl GameState {
    /// Whether some card of the game may declare `feature`.
    pub fn may_have(&self, feature: Feature) -> bool {
        self.texts.0.as_ref().is_none_or(|texts| texts.has(feature))
    }

    /// Whether some card of the game may answer `event` from `zone` by a printed trigger.
    pub(crate) fn may_answer(&self, zone: TriggerZone, event: GameEventType) -> bool {
        self.texts
            .0
            .as_ref()
            .is_none_or(|texts| texts.answers(zone, event))
    }
}

/// Every text a walk of the zones can meet.
fn texts_held(state: &GameState) -> FaceText {
    let mut held = FaceText::default();
    for card in crate::state::every_instance(state) {
        crate::scripts::join_card_text(state, card, &mut held);
    }
    for def_id in state.transient_defs.keys() {
        crate::scripts::join_def_text(state, def_id, &mut held);
    }
    held
}

/// Reads what the game's texts declare, so `may_have` can say no. The state's owner keeps it to rules reads and
/// the engine's own changes from here on (`forget_texts` before handing it out to be changed).
pub fn index_texts(state: &mut GameState) {
    let held = texts_held(state);
    match state.texts.0.as_mut() {
        Some(texts) => **texts = held,
        None => state.texts.0 = Some(Box::new(held)),
    }
}

/// Back to unknown, for a state others may change.
pub fn forget_texts(state: &mut GameState) {
    state.texts = GameTexts::default();
}

/// Joins `def_id`'s text to the game's as a card of it is made or given.
pub(crate) fn note_text(state: &mut GameState, def_id: &str) {
    if let Some(mut texts) = state.texts.0.take() {
        crate::scripts::join_def_text(state, def_id, &mut texts);
        state.texts.0 = Some(texts);
    }
}

/// `note_text` of the text `card` runs and its own, for one that comes back from outside the zones.
pub(crate) fn note_card_text(state: &mut GameState, card: &CardInstance) {
    if let Some(mut texts) = state.texts.0.take() {
        crate::scripts::join_card_text(state, card, &mut texts);
        state.texts.0 = Some(texts);
    }
}

/// Fails when a card in some zone has a text the game's index was never told of. Every debug build's `reduce`
/// ends on it, so each test and debug fuzz game proves the index whole.
#[cfg(any(debug_assertions, feature = "testkit"))]
pub(crate) fn assert_texts_whole(state: &GameState) {
    if let Some(texts) = state.texts.0.as_ref() {
        for card in crate::state::every_instance(state) {
            let mut own = FaceText::default();
            crate::scripts::join_card_text(state, card, &mut own);
            assert!(
                own.within(texts),
                "{} ({}) entered the game without `note_text`",
                card.id,
                card.def_id
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::script::empty_script;

    #[test]
    fn a_face_has_the_hooks_flags_and_events_it_declares_and_no_other() {
        assert_eq!(FaceText::of(&empty_script()), FaceText::default());
        let mut script = empty_script();
        script.live_face_down = true;
        script.triggers = vec![TriggerDef::new("t", &[GameEventType::Summoned], |_, _| {
            Vec::new()
        })];
        script.static_flags = Some(StaticFlags {
            gauntlet: Some(true),
            ..StaticFlags::default()
        });
        let text = FaceText::of(&script);
        for feature in [Feature::live_face_down, Feature::triggers, Feature::gauntlet] {
            assert!(text.has(feature), "{feature:?}");
        }
        for feature in [Feature::cost, Feature::aura, Feature::cant_be_exiled] {
            assert!(!text.has(feature), "{feature:?}");
        }
        assert!(text.answers(TriggerZone::Field, GameEventType::Summoned));
        assert!(text.answers(TriggerZone::Backrow, GameEventType::Summoned));
        assert!(!text.answers(TriggerZone::Hand, GameEventType::Summoned));
        assert!(!text.answers(TriggerZone::Field, GameEventType::Damage));

        let both = CardText::of(&empty_script(), &script);
        assert!(!both.face(false).has(Feature::gauntlet) && both.face(true).has(Feature::gauntlet));
        assert!(both.either.has(Feature::gauntlet));
        assert!(text.within(&both.either) && !both.either.within(&both.base));
    }
}
