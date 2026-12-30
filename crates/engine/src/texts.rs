//! A bit for each hook and flag a card's script declares and each event its triggers answer, so a walk of the
//! board for a hook no card of the game has is skipped (`GameState::may_have`). Derived, never state.

use crate::script::{Script, StaticFlags, TriggerDef};
use crate::state::{CardInstance, GameState};
use crate::triggers::TriggerZone;
use crate::wire::GameEventType;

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
        would_allure,
        start_of_opponent_turn, turn_hook_extra, cry_death_extra, death_extra, reborn_extra,
        hand_buff_extra, live_face_down, exile_auras, radiant_at_keywords, trades_per_turn,
        cost_drop_when_traded, hand_aura, cast_from_deck_when, ranks;
    flags:
        cast_on_draw, cast_on_discard, discard_cast_rolls_modes, hand_growth, hand_growth_printed,
        unplayable, exiles_costing_at_most, quickdraw, starts_at_bottom, pays_credits, infinite_reserves,
        warhero_draws, never_defense, echo, echo_grant, quickstriker, gifted_program, tribute,
        tribute_worth, tributed_like_a_unit, tribute_enemies, tribute_backrow, enemy_tribute_hands_over,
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
        starship_yard, launches_starship_at, keeps_piece_gains, immune_to_spell_damage, immune_to_toxic, destroyed_exiled, enemy_destroyed_exiled,
        reflects_damage, reflects_to_attacker, own_turn_redirect, gauntlet, units_never_defense,
        reveal_chance, face_down_ward, reveals_opponents_hand, face_down_indestructible, pilots_actions,
        pilots_turn, hints_plays, scouts_plays, lends_equip, burns_on_damage, toxic_on_damage,
        infinite_mana, damage_burns, damage_is_toxic, damage_also_burns, damage_also_toxic,
        flashback_without_cry, attacks_per_turn, attacks_only_across, freezes_damaged, counts_subdued,
        counts_launches, deck_cast_from_hand, counts_hits, counts_summons,
        damage_pool, counters_ranged, counters_ranged_all, graveyard_price, ignores_taunt, spell_echo_aura,
        activate_uses_aura, disenchants_unit_tokens, endless_evolve, reads_play_discounts,
        reads_played_costs,
        reads_play_before, x_can_be_zero, tribute_x, hit_cap_percent, hero_damage_cut_percent,
        hero_health_aura, hero_immune_to_spells, heal_bonus_percent, attackable_only_by,
        reads_damage_turns, chains_enemies, spreads_enemies, chains_allies, delays_attack_damage,
        chains_attack_damage, first_attack_rider, crits_freeze, affected_by_spell_damage, stands_wide,
        mighty, credit_bonus_percent, market_shape, holds_at_half, lane_ward, indestructible_is_immutable,
        near_attack_armor, takes_friendly_damage, gains_past_stat_cap, replaces_plays, cant_be_frozen, cant_be_exiled, death_name,
        tells_death_places, weighs_coins, hears_enemy_attacks,
}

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

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct FaceText {
    features: Features,
    /// What its field or backrow, hand, library and graveyard triggers answer.
    wakes: [Wakes; 4],
}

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

/// What the texts of a game's cards declare between them, each joined as it enters (`note_text`). Unknown until
/// `index_texts` and in every copy but a step's own (`carry_texts`), when any hook may be there.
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

/// Reads what the game's texts declare, so `may_have` can say no while the engine alone changes the state
/// (`forget_texts` before others may).
pub fn index_texts(state: &mut GameState) {
    let held = texts_held(state);
    match state.texts.0.as_mut() {
        Some(texts) => **texts = held,
        None => state.texts.0 = Some(Box::new(held)),
    }
}

/// `to`, a step's copy of `from`, starts from what `from` knew: a text gone since costs a look, no rule.
pub(crate) fn carry_texts(from: &GameState, to: &mut GameState) {
    match &from.texts.0 {
        Some(texts) => to.texts.0 = Some(texts.clone()),
        None => index_texts(to),
    }
}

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

/// Fails when the index was never told of a text `texts_held` finds; every debug step and real move ends on it.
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
        for def_id in state.transient_defs.keys() {
            let mut own = FaceText::default();
            crate::scripts::join_def_text(state, def_id, &mut own);
            assert!(own.within(texts), "{def_id} was made without `note_text`");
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

/// The index over a search's steps, on fixtures: `tx-caller`, a Spell whose Cry summons `tx-late`, the one card
/// here with a trigger, and `tx-idle`, a plain Unit.
#[cfg(all(test, feature = "testkit"))]
mod step_tests {
    use super::*;
    use crate::effects::{damage, summon};
    use crate::prelude::json_as;
    use crate::reduce::{reduce, reduce_searching, reduce_unpiloted};
    use crate::script::{CardScripts, hook};
    use crate::testkit::{register_catalog, register_scripts, scenario};
    use crate::wire::{Action, ActionBody, CardDef, CardDefs, PlayerId};
    use serde_json::json;

    fn def(id: &str, extra: serde_json::Value) -> (String, CardDef) {
        let mut def = json!({
            "id": id, "index": id, "name": id, "set": "Core", "tags": [], "rarity": "Common",
            "token": false, "cost": 0,
        });
        def.as_object_mut()
            .expect("an object")
            .extend(extra.as_object().expect("an object").clone());
        (id.to_string(), json_as(def))
    }

    fn unit(id: &str) -> (String, CardDef) {
        let face = json!({ "keywords": [], "text": "", "attack": 1, "health": 5 });
        def(id, json!({ "type": "Unit", "base": face, "radiant": face }))
    }

    fn table() -> GameState {
        let face = json!({ "keywords": [], "text": "" });
        let caller = def(
            "tx-caller",
            json!({ "type": "Spell", "base": face, "radiant": face }),
        );
        // The scenario fills its decks from the catalog.
        let fillers = (0..25).map(|n| unit(&format!("tx-filler-{n}")));
        register_catalog(CardDefs::from_iter(
            [caller, unit("tx-late"), unit("tx-idle")]
                .into_iter()
                .chain(fillers),
        ));
        let caller = Script {
            cry: Some(hook(|_| vec![summon(json_as(json!({ "defId": "tx-late" })))])),
            ..Script::default()
        };
        let late = Script {
            triggers: vec![TriggerDef::new("late", &[GameEventType::TurnEnded], |_, _| {
                vec![damage(json_as(
                    json!({ "to": { "of": "enemyHero" }, "amount": 1 }),
                ))]
            })],
            ..Script::default()
        };
        let both = |script: Script| CardScripts {
            base: script.clone(),
            radiant: script,
        };
        register_scripts(
            [
                ("tx-caller".to_string(), both(caller)),
                ("tx-late".to_string(), both(late)),
            ]
            .into_iter()
            .collect(),
        );
        let side = json!({ "hand": ["tx-caller"], "field": ["tx-idle"], "library": ["tx-idle", "tx-idle"] });
        scenario(json!({ "p1": side, "p2": side })).state().clone()
    }

    fn call(state: &GameState) -> Action {
        let play = json!({ "type": "play", "instanceId": state.players.p1.hand[0].id });
        Action::new(json_as::<ActionBody>(play), PlayerId::P1, "call")
    }

    fn end_turn() -> Action {
        Action::new(ActionBody::EndTurn, PlayerId::P1, "end")
    }

    fn searched(state: &GameState, action: &Action) -> GameState {
        let stepped = reduce_searching(state, action);
        assert!(stepped.error.is_none(), "{:?}", stepped.error);
        stepped.state
    }

    #[test]
    fn a_search_step_starts_from_the_last_steps_index() {
        let start = table();
        let mut first = searched(&start, &call(&start));
        // Of no card here, so a step that read the cards again would not know it.
        let known = first.texts.0.as_mut().expect("a search's result keeps its index");
        assert!(!known.has(Feature::gauntlet));
        known.features.add(Feature::gauntlet);

        let second = searched(&first, &end_turn());
        let known = second.texts.0.as_ref().expect("and so does the next");
        assert!(known.has(Feature::gauntlet));

        // What others may write to starts without one.
        assert!(first.clone().texts.0.is_none());
        assert!(reduce(&first, &end_turn()).state.texts.0.is_none());
        assert!(reduce_unpiloted(&first, &end_turn()).state.texts.0.is_none());
    }

    #[test]
    fn a_card_that_enters_in_a_search_step_is_known_to_the_next() {
        let mut start = table();
        index_texts(&mut start);
        let answers = |state: &GameState| {
            state.may_have(Feature::triggers)
                && state.may_answer(TriggerZone::Field, GameEventType::TurnEnded)
        };
        assert!(!answers(&start));

        let first = searched(&start, &call(&start));
        assert!(answers(&first));
        let second = searched(&first, &end_turn());
        assert!(answers(&second));
        let health = |state: &GameState| state.players.p2.hero.health;
        assert_eq!(health(&second), health(&first) - 1, "its trigger ran");
    }

    #[test]
    #[cfg(debug_assertions)]
    #[should_panic(expected = "entered the game without `note_text`")]
    fn a_card_the_index_was_never_told_of_fails_the_next_search_step() {
        let mut start = table();
        index_texts(&mut start);
        // Its mint is noted in the copy alone, which has no index.
        let mut copy = start.clone();
        let zone = crate::wire::Zone::Hand { player: PlayerId::P2 };
        let late = crate::state::new_instance(&mut copy, "tx-late", PlayerId::P2, zone);
        start.players.p2.hand.push(late);
        searched(&start, &end_turn());
    }

    #[test]
    #[cfg(debug_assertions)]
    #[should_panic(expected = "tx-made was made without `note_text`")]
    fn a_definition_the_index_was_never_told_of_fails_the_next_search_step() {
        let mut start = table();
        index_texts(&mut start);
        let mut made = unit("tx-made").1;
        made.ingredients = Some(json_as(json!([{ "defId": "tx-late", "radiant": false }])));
        start.transient_defs.insert(made.id.clone(), made);
        searched(&start, &end_turn());
    }
}
