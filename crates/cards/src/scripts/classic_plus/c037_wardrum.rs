//! C+ #37 Wardrum (SPEC §8.7 row 37).
//! A hand and deck trigger (B5 E26) on the play that is the threshold-th non-Unit play of the turn (casts
//! count, R70; a cast on draw is no play, R2179002) summons it into the leftmost open unit zone, else the
//! leftmost empty Locked one (R688), with no Cry; it glows in hand when that play would (R195, R5380002).
//! The end of turn casts fresh copies by definition and face (E12, R87), skipping cards that no longer
//! exist (R86).

use jackioh_engine::effects::{
    CastDef, CastHow, CastNewArgs, CastNewDef, ForEachCardArgs, cast_new, for_each_card, summon_this,
};
use jackioh_engine::prelude::*;

pub const ID: &str = "classicplus-037";

const NON_UNIT: &[CardType] = &[CardType::Spell, CardType::FieldSpell, CardType::Trap, CardType::FieldTrap];

/// The type a card was played as: its running face's. Not `played_type_of`: the end of turn casts copies
/// by definition and face (E12), so a Unit set by its Cloaked (a Trap play, R783005) is no candidate.
fn non_unit(state: &GameState, card: &CardInstance) -> bool {
    NON_UNIT.contains(&card_type_of_face(state, &card.def_id, card.radiant))
}

fn non_units_of(state: &GameState, played: &[String]) -> Vec<CardInstance> {
    played
        .iter()
        .filter_map(|id| find_instance(state, id))
        .filter(|card| non_unit(state, card))
        .cloned()
        .collect()
}

/// Plays before the turn's end began: another Wardrum's end-of-turn copies are none (R3800003).
fn non_unit_plays(state: &GameState, player: PlayerId) -> Vec<CardInstance> {
    non_units_of(state, &played_ids_before_this_end(state, player))
}

/// R767000: the pool through v0.6.3, an earlier Wardrum's copies included (`KEPT_SCRIPTS`).
fn non_unit_plays_v0_6_3(state: &GameState, player: PlayerId) -> Vec<CardInstance> {
    non_units_of(state, &played_ids_this_turn(state, player))
}

type Pool = fn(&GameState, PlayerId) -> Vec<CardInstance>;

/// R578: whether this play is the controller's threshold-th non-Unit play of the turn: the turn's count
/// less the plays logged after it (its own casts), so a 4th cast inside the 3rd's resolution is not the 3rd.
fn reaches_threshold(ctx: &EffectContext<'_>, event: &GameEvent) -> bool {
    let GameEvent::CardResolved { player, instance_id, .. } = event else {
        return false;
    };
    if *player != ctx.controller {
        return false;
    }
    let state: &GameState = ctx.state;
    // R783005: the play as it counts, so a Unit set by its Cloaked is a Trap.
    if !played_type_of(state, event).is_some_and(|played| NON_UNIT.contains(&played)) {
        return false;
    }
    let log = played_ids_this_turn(state, ctx.controller);
    let Some(at) = log.iter().rposition(|id| id == instance_id) else {
        return false;
    };
    // maxi-tail: a cast inside this resolution whose card has ceased to exist since is not taken off.
    let later = log[at + 1..]
        .iter()
        .filter(|id| find_instance(state, id).is_some_and(|card| non_unit(state, card)))
        .count() as i32;
    played_this_turn_of_type(state, ctx.controller, NON_UNIT) - later == param(ctx, "threshold")
}

fn summon_at_threshold() -> TriggerDef {
    // The condition is read in `run`, as a `when` would be for a trigger that is no trap (R2271000).
    TriggerDef::new("wardrum-summon", &[GameEventType::CardResolved], |ctx, event| {
        if reaches_threshold(ctx, event) { vec![summon_this()] } else { vec![] }
    })
}

/// R195: in hand, on your turn, whether your next Spell, Field Spell or Trap would summon it (R688, R5380002):
/// its whole fit as it stands in hand, a GIGA's four zones (R5966000).
fn next_play_summons(c: ConditionContext<'_>) -> bool {
    if c.zone != ConditionZone::Hand || !c.your_turn {
        return false;
    }
    let threshold = param(&c, "threshold");
    played_this_turn_of_type(c.state, c.controller, NON_UNIT) == threshold - 1
        && card_summon_lands(c.state, c.controller, c.self_)
}

/// R2476000: in hand, the count `reaches_threshold` reads; on the field, the pool its end of turn casts from.
/// Counts alone: setting a backrow card is a public non-Unit play.
fn preview() -> PreviewHook {
    condition_hook(|ctx: ConditionContext<'_>| -> Vec<PreviewValue> {
        if ctx.zone == ConditionZone::Hand {
            let played = played_this_turn_of_type(ctx.state, ctx.controller, NON_UNIT);
            return vec![count_preview("non-Units in a turn", played)];
        }
        let pool = non_unit_plays(ctx.state, ctx.controller).len() as i32;
        vec![count_preview("non-Unit you played this turn", pool)]
    })
}

fn cast_new_read(read: impl Fn(&mut EffectContext<'_>) -> Option<CastDef> + Send + Sync + 'static) -> Effect {
    cast_new(CastNewArgs {
        def: CastNewDef::Read(Arc::new(read)),
        radiant: None,
        how: CastHow::default(),
    })
}

fn copy_of(id: String) -> impl Fn(&mut EffectContext<'_>) -> Option<CastDef> + Send + Sync + 'static {
    move |ctx| {
        find_instance(ctx.state, &id).map(|card| CastDef {
            def_id: card.def_id.clone(),
            radiant: Some(card.radiant),
        })
    }
}

fn played_non_unit_ids(pool: Pool) -> impl Fn(&mut EffectContext<'_>) -> Vec<String> + Send + Sync + 'static {
    move |ctx| pool(ctx.state, ctx.controller).into_iter().map(|card| card.id).collect()
}

fn cast_copy_of(id: &str) -> Effect {
    cast_new_read(copy_of(id.to_string()))
}

fn wardrum(end_of_turn: Hook) -> Script {
    Script {
        static_flags: Some(StaticFlags {
            quickdraw: Some(true),
            ..StaticFlags::default()
        }),
        hand_triggers: vec![summon_at_threshold()],
        deck_triggers: vec![summon_at_threshold()],
        condition_met: Some(condition_hook(next_play_summons)),
        end_of_turn: Some(end_of_turn),
        preview: Some(preview()),
        ..Script::default()
    }
}

fn scripts(pool: Pool) -> CardScripts {
    let base = wardrum(hook(move |_ctx| {
        vec![cast_new_read(move |ctx| {
            let plays = pool(ctx.state, ctx.controller);
            ctx.rng.pick(&plays).map(|card| CastDef {
                def_id: card.def_id.clone(),
                radiant: Some(card.radiant),
            })
        })]
    }));

    let radiant = wardrum(hook(move |_ctx| {
        vec![for_each_card(ForEachCardArgs {
            cards: Arc::new(played_non_unit_ids(pool)),
            each: Arc::new(cast_copy_of),
        })]
    }));

    CardScripts { base, radiant }
}

pub fn script() -> CardScripts {
    scripts(non_unit_plays)
}

/// R767000, R3800003: through v0.6.3 each end of turn cast from every non-Unit played this turn.
pub fn script_v0_6_3() -> CardScripts {
    scripts(non_unit_plays_v0_6_3)
}

// C+ #37 Wardrum (SPEC §8.7): summoned with no Cry (R1); a Trap copy stays hidden (R33, R97).
#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use crate::events_json;
    use crate::js;
    use jackioh_engine::testkit::*;

    const P1: PlayerId = PlayerId::P1;
    const P2: PlayerId = PlayerId::P2;

    const WARDRUM: &str = "classicplus-037";
    const REPLENISH: &str = "core-010"; // Rapid Replenish
    const STOCKPILE: &str = "core-005"; // Stockpile
    const LUNAR: &str = "core-035"; // Lunar Eclipse
    const BONE_STORM: &str = "classicplus-036-1"; // Bone Storm
    const SHEEPISH: &str = "core-041"; // Sheepish
    const BREAD: &str = "core-018"; // Bread and Butter
    const MANA_WELL: &str = "core-006"; // Mana Well
    const VANILLA: &str = "stand-in (1) 4/4 R12/12";
    const MENACE: &str = "core-019";
    const POINTMASTER: &str = "stand-in (2) 6/1 Rush, First Strike R12/2 Rush, First Strike, Divine Shield";
    const TIMMY: &str = "core-011"; // Tempo Timmy
    const FOREVER: &str = "classicplus-014"; // Forever&
    const SPATULA: &str = "classicplus-012-8"; // Frostspatula
    const FILLER: &str = STOCKPILE;

    const LIBRARY: [&str; 8] = [FILLER, FILLER, FILLER, FILLER, FILLER, FILLER, FILLER, FILLER];

    use crate::scenario;

    fn hand(s: &Scenario, def_id: &str) -> String {
        match s.hand(P1).into_iter().find(|held| held.def_id == def_id) {
            Some(card) => card.id,
            None => panic!("no {def_id} in p1's hand"),
        }
    }

    fn play_three(s: &mut Scenario) -> &mut Scenario {
        let first = hand(s, REPLENISH);
        s.play(&first, json!({}));
        let second = hand(s, REPLENISH);
        s.play(&second, json!({}));
        let third = hand(s, REPLENISH);
        s.play(&third, json!({}));
        s
    }

    fn play_from_hand(s: &mut Scenario, def_id: &str, opts: Value) {
        let id = hand(s, def_id);
        s.play(&id, opts);
    }

    fn wardrum_in(s: &Scenario) -> ZoneName {
        s.card(WARDRUM).zone.z()
    }

    fn view(s: &Scenario, seat: PlayerId) -> Value {
        js(&s.view(seat))
    }

    fn view_text(s: &Scenario, seat: PlayerId) -> String {
        serde_json::to_string(&s.view(seat)).expect("a view is JSON")
    }

    fn glows(s: &Scenario) -> bool {
        let own = view(s, P1)["you"]["hand"].clone();
        let Some(cards) = own.as_array() else {
            panic!("own hand in full");
        };
        cards
            .iter()
            .find(|card| card["defId"] == WARDRUM)
            .is_some_and(|card| card["conditionActive"] == true)
    }

    fn index_of(list: &[String], item: &str) -> i64 {
        list.iter().position(|entry| entry == item).map_or(-1, |at| at as i64)
    }

    fn has_shield(s: &Scenario, card: &str) -> bool {
        s.stats(card).keywords.iter().any(|keyword| keyword.kind() == KeywordKind::DivineShield)
    }

    /// Costs (2) on both faces: played with 2, a 4/4 (Radiant 8/8).
    #[test]
    fn issue_3951_it_costs_2_and_issue_4440_enters_the_field_with_no_divine_shield_on_both_faces() {
        for (radiant, health) in [(false, 4), (true, 8)] {
            let mut s = scenario(json!({
                "p1": { "hand": [{ "def": WARDRUM, "radiant": radiant }, FILLER], "library": LIBRARY },
                "p2": { "hand": [FILLER] },
            }));
            crate::expect_costs(&mut s, WARDRUM, 2, json!({}));
            s.state_mut().players.p1.mana.current = 2;
            s.play(WARDRUM, json!({}));
            s.expect_mana(P1, 0);
            s.expect_stats(WARDRUM, json!({ "attack": health, "health": health, "maxHealth": health }));
            assert!(!has_shield(&s, WARDRUM), "radiant {radiant}: played with no shield");
        }
    }

    /// No Divine Shield on either face: the Menace's 9 kills a summoned Wardrum (4/4, Radiant 8/8).
    #[test]
    fn issue_4440_a_summoned_wardrum_has_no_divine_shield_and_its_first_hit_lands_on_both_faces() {
        let def = crate::card_def(WARDRUM);
        for face in [&def.base, &def.radiant] {
            assert!(face.keywords.is_empty(), "{:?}", face.keywords);
            assert!(!face.text.contains("Divine Shield"), "{}", face.text);
        }
        for radiant in [false, true] {
            let mut s = scenario(json!({
                "p1": {
                    "hand": [{ "def": WARDRUM, "radiant": radiant }, REPLENISH, REPLENISH, REPLENISH],
                    "library": LIBRARY,
                },
                "p2": { "hand": [FILLER] },
            }));
            play_three(&mut s);
            assert_eq!(wardrum_in(&s), ZoneName::Field, "radiant {radiant}");
            assert!(!has_shield(&s, WARDRUM), "radiant {radiant}: summoned with no shield");
        }
        for radiant in [false, true] {
            let mut s = scenario(json!({
                "p1": { "field": [{ "def": WARDRUM, "radiant": radiant }], "hand": [FILLER] },
                "p2": { "field": [{ "def": MENACE, "lane": 1 }], "hand": [FILLER] },
            }));
            let wardrum = s.card(WARDRUM).clone();
            s.end_turn();
            let menace = s.unit(P2, 1).expect("the Menace").id;
            s.attack(&menace, &wardrum);
            s.expect_in_zone(&wardrum, "graveyard");
        }
    }

    mod base {
        use super::*;

        #[test]
        fn quickdraw_dealt_a_deck_holding_it_it_starts_in_the_opening_hand_2_1() {
            crate::register_all();
            let others: Vec<String> = query(&CatalogQueryArgs::default())
                .iter()
                .map(|def| def.id.clone())
                .filter(|id| id != WARDRUM)
                .take((DECK_SIZE - 1) as usize)
                .collect();
            let mut deck = others;
            deck.push(WARDRUM.to_string());
            for seed in ["wd-q1", "wd-q2", "wd-q3"] {
                let options: CreateGameOptions = json_as(json!({ "seed": seed, "decks": [deck, deck] }));
                let begun = begin_game(&create_game(&options)).state;
                assert!(begun.players.p1.hand.iter().any(|card| card.def_id == WARDRUM), "{seed}");
                assert!(begun.players.p2.hand.iter().any(|card| card.def_id == WARDRUM), "{seed}");
            }
        }

        #[test]
        fn in_hand_once_the_3rd_spell_of_the_turn_has_resolved_it_is_summoned_into_the_leftmost_open_zone() {
            let mut s = scenario(json!({
                "p1": { "hand": [WARDRUM, REPLENISH, REPLENISH, REPLENISH], "field": [{ "def": MENACE, "lane": 1 }], "library": LIBRARY },
                "p2": { "hand": [FILLER] },
            }));
            play_from_hand(&mut s, REPLENISH, json!({}));
            play_from_hand(&mut s, REPLENISH, json!({}));
            assert_eq!(wardrum_in(&s), ZoneName::Hand);
            play_from_hand(&mut s, REPLENISH, json!({}));
            assert_eq!(s.unit(P1, 2).map(|card| card.def_id), Some(WARDRUM.to_string()));
            let events = events_json(&s);
            let resolved = events.iter().rposition(|event| event["type"] == "cardResolved").map_or(-1, |at| at as i64);
            let summoned = events
                .iter()
                .position(|event| event["type"] == "summoned" && event["defId"] == WARDRUM)
                .map_or(-1, |at| at as i64);
            assert!(summoned > resolved);
            assert!(!events.iter().any(|event| event["type"] == "cardPlayed" && event["defId"] == WARDRUM));
        }

        #[test]
        fn r783005_a_unit_set_face_down_by_its_cloaked_is_the_third_non_unit_that_summons_it() {
            let mut s = scenario(json!({
                "p1": {
                    "hand": [WARDRUM, REPLENISH, REPLENISH, crate::CLOAKED_UNIT],
                    "field": [{ "def": MENACE, "lane": 1 }],
                    "library": LIBRARY,
                    "mana": 10,
                },
                "p2": { "hand": [FILLER] },
            }));
            play_from_hand(&mut s, REPLENISH, json!({}));
            play_from_hand(&mut s, REPLENISH, json!({}));
            assert_eq!(wardrum_in(&s), ZoneName::Hand);
            crate::set_cloaked(&mut s, P1, crate::CLOAKED_UNIT, 1);
            assert_eq!(s.unit(P1, 2).map(|card| card.def_id), Some(WARDRUM.to_string()));
        }

        #[test]
        fn field_spells_traps_and_field_traps_count_units_do_not() {
            let mut s = scenario(json!({
                "p1": { "hand": [WARDRUM, VANILLA, VANILLA, SHEEPISH, BREAD, MANA_WELL, FILLER], "library": LIBRARY, "mana": 10 },
                "p2": { "hand": [FILLER] },
            }));
            play_from_hand(&mut s, VANILLA, json!({}));
            play_from_hand(&mut s, VANILLA, json!({}));
            play_from_hand(&mut s, SHEEPISH, json!({}));
            play_from_hand(&mut s, BREAD, json!({}));
            assert_eq!(wardrum_in(&s), ZoneName::Hand);
            play_from_hand(&mut s, MANA_WELL, json!({}));
            assert_eq!(wardrum_in(&s), ZoneName::Field);
        }

        #[test]
        fn r2179002_a_bone_storm_cast_on_draw_is_no_play_so_it_is_not_one_of_the_three() {
            let mut s = scenario(json!({
                "p1": { "hand": [WARDRUM, REPLENISH, REPLENISH, STOCKPILE], "library": [BONE_STORM, FILLER, FILLER, FILLER], "mana": 4 },
                "p2": { "hand": [FILLER] },
            }));
            play_from_hand(&mut s, REPLENISH, json!({}));
            play_from_hand(&mut s, STOCKPILE, json!({}));
            assert_eq!(wardrum_in(&s), ZoneName::Hand);
            play_from_hand(&mut s, REPLENISH, json!({})); // the 3rd
            assert_eq!(wardrum_in(&s), ZoneName::Field);
        }

        #[test]
        fn r578_a_cast_inside_the_3rd_play_is_the_4th_it_fires_on_the_3rds_resolution_after_the_casts() {
            let mut s = scenario(json!({
                "p1": { "hand": [WARDRUM, REPLENISH, REPLENISH, STOCKPILE], "library": [BONE_STORM, FILLER, FILLER, FILLER], "mana": 4 },
                "p2": { "hand": [FILLER] },
            }));
            play_from_hand(&mut s, REPLENISH, json!({}));
            play_from_hand(&mut s, REPLENISH, json!({}));
            let stockpile = hand(&s, STOCKPILE);
            s.play(&stockpile, json!({})); // its draw casts the Bone Storm (no play, R2179002) first
            assert_eq!(wardrum_in(&s), ZoneName::Field);
            let order: Vec<String> = events_json(&s)
                .iter()
                .filter_map(|event| {
                    if event["type"] == "cardResolved" {
                        event["instanceId"].as_str().map(str::to_string)
                    } else if event["type"] == "summoned" && event["defId"] == WARDRUM {
                        Some("wardrum".to_string())
                    } else {
                        None
                    }
                })
                .collect();
            assert!(index_of(&order, "wardrum") > index_of(&order, &stockpile));
        }

        #[test]
        fn r578_a_spell_played_again_this_turn_is_counted_at_each_play_forever_and_s_returning_spell_played_a_2nd_time_is_the_3rd() {
            let mut s = scenario(json!({
                "p1": { "hand": [WARDRUM, FOREVER, LUNAR, FILLER], "library": LIBRARY, "mana": 10 },
                "p2": { "hand": [FILLER], "library": LIBRARY },
            }));
            play_from_hand(&mut s, FOREVER, json!({})); // the 1st
            let lunar = hand(&s, LUNAR);
            s.play(&lunar, pick::targets(pick::hero("p2"))); // the 2nd; it comes back to hand
            assert_eq!(wardrum_in(&s), ZoneName::Hand);
            s.play(&lunar, pick::targets(pick::hero("p2"))); // the 3rd
            assert_eq!(s.unit(P1, 1).map(|card| card.def_id), Some(WARDRUM.to_string()));
        }

        #[test]
        fn r578_a_play_whose_card_has_since_ceased_to_exist_still_counts_a_frostspatula_that_died_as_a_unit_is_the_1st() {
            let mut s = scenario(json!({
                "p1": { "hand": [WARDRUM, SPATULA, REPLENISH, REPLENISH], "library": LIBRARY, "mana": 10 },
                "p2": { "hand": [FILLER], "field": [TIMMY], "library": LIBRARY },
            }));
            let spatula = s.card(SPATULA).id.clone();
            s.play(&spatula, json!({ "zone": 5 })); // the 1st: animates into zone 5
            s.attack(&spatula, TIMMY); // First Strike kills it: a dying token ceases to exist
            s.expect_in_zone(&spatula, "gone");
            play_from_hand(&mut s, REPLENISH, json!({})); // the 2nd
            assert_eq!(wardrum_in(&s), ZoneName::Hand);
            play_from_hand(&mut s, REPLENISH, json!({})); // the 3rd
            assert_eq!(wardrum_in(&s), ZoneName::Field);
        }

        #[test]
        fn the_4th_doesnt_a_zone_that_opens_only_for_the_4th_play_leaves_it_in_hand() {
            let mut s = scenario(json!({
                "p1": {
                    "hand": [WARDRUM, REPLENISH, REPLENISH, REPLENISH, LUNAR],
                    "field": [POINTMASTER, MENACE, MENACE, MENACE, MENACE],
                    "library": LIBRARY,
                    "mana": 4,
                },
                "p2": { "hand": [FILLER] },
            }));
            play_three(&mut s);
            assert_eq!(wardrum_in(&s), ZoneName::Hand); // the 3rd found the board full
            let pointmaster = s.card(POINTMASTER).id.clone();
            play_from_hand(&mut s, LUNAR, json!({ "targets": [{ "pick": "instance", "instanceId": pointmaster }] }));
            assert!(s.unit(P1, 1).is_none()); // the 4th opened lane 1
            assert_eq!(wardrum_in(&s), ZoneName::Hand);
        }

        #[test]
        fn from_the_deck_too_summoned_out_of_the_library() {
            let mut s = scenario(json!({
                "p1": { "hand": [LUNAR, LUNAR, LUNAR, FILLER], "library": [FILLER, WARDRUM, FILLER], "mana": 10 },
                "p2": { "hand": [FILLER] },
            }));
            for _ in 0..3 {
                play_from_hand(&mut s, LUNAR, pick::targets(pick::hero("p2")));
            }
            assert_eq!(s.unit(P1, 1).map(|card| card.def_id), Some(WARDRUM.to_string()));
            assert_eq!(s.pile(P1, "library").len(), 2);
        }

        #[test]
        fn with_no_open_unit_zone_it_stays_where_it_is() {
            let mut s = scenario(json!({
                "p1": { "hand": [WARDRUM, REPLENISH, REPLENISH, REPLENISH], "field": [MENACE, MENACE, MENACE, MENACE, MENACE], "library": LIBRARY },
                "p2": { "hand": [FILLER] },
            }));
            play_three(&mut s);
            assert_eq!(wardrum_in(&s), ZoneName::Hand);
        }

        #[test]
        fn r97_a_trigger_that_does_not_fire_shows_the_opponent_nothing_the_summon_is_the_first_they_see() {
            let mut s = scenario(json!({
                "p1": { "hand": [WARDRUM, REPLENISH, REPLENISH, REPLENISH], "library": LIBRARY },
                "p2": { "hand": [FILLER] },
            }));
            play_from_hand(&mut s, REPLENISH, json!({}));
            play_from_hand(&mut s, REPLENISH, json!({}));
            let id = s.card(WARDRUM).id.clone();
            assert!(!view_text(&s, P2).contains(WARDRUM));
            let their_events = serde_json::to_string(&view(&s, P2)["events"]).expect("events are JSON");
            assert!(!their_events.contains(&id));
            play_from_hand(&mut s, REPLENISH, json!({}));
            let theirs = view(&s, P2);
            assert_eq!(theirs["opponent"]["units"][0]["defId"], WARDRUM);
            let shown = theirs["events"].as_array().cloned().unwrap_or_default();
            assert!(shown.iter().any(|event| event["type"] == "summoned" && event["defId"] == WARDRUM));
        }

        #[test]
        fn r195_in_hand_it_glows_when_the_next_such_play_would_summon_it_and_the_play_then_does() {
            let mut s = scenario(json!({
                "p1": { "hand": [WARDRUM, REPLENISH, REPLENISH, REPLENISH], "library": LIBRARY },
                "p2": { "hand": [FILLER] },
            }));
            assert!(!glows(&s));
            play_from_hand(&mut s, REPLENISH, json!({}));
            assert!(!glows(&s));
            play_from_hand(&mut s, REPLENISH, json!({}));
            assert!(glows(&s));
            play_from_hand(&mut s, REPLENISH, json!({}));
            assert_eq!(wardrum_in(&s), ZoneName::Field);
        }

        #[test]
        fn r5380002_with_only_a_locked_zone_empty_it_glows_and_the_play_summons_it_there() {
            let mut s = scenario(json!({
                "p1": { "hand": [WARDRUM, REPLENISH, REPLENISH, REPLENISH], "field": [MENACE, MENACE, MENACE, MENACE], "library": LIBRARY },
                "p2": { "hand": [FILLER] },
            }));
            let locked = ZoneSlot { player: P1, row: Row::Units, lane: 5 };
            lock_zone(s.state_mut(), locked);
            play_from_hand(&mut s, REPLENISH, json!({}));
            play_from_hand(&mut s, REPLENISH, json!({}));
            assert!(glows(&s));
            play_from_hand(&mut s, REPLENISH, json!({}));
            assert_eq!(s.unit(P1, 5).map(|card| card.def_id), Some(WARDRUM.to_string()));
            assert!(is_locked(s.state(), locked), "the Lock outlasts the summon");
        }

        #[test]
        fn r195_it_does_not_glow_when_the_board_is_full_and_the_play_then_summons_nothing() {
            let mut s = scenario(json!({
                "p1": { "hand": [WARDRUM, REPLENISH, REPLENISH, REPLENISH], "field": [MENACE, MENACE, MENACE, MENACE, MENACE], "library": LIBRARY },
                "p2": { "hand": [FILLER] },
            }));
            play_from_hand(&mut s, REPLENISH, json!({}));
            play_from_hand(&mut s, REPLENISH, json!({}));
            assert!(!glows(&s));
            play_from_hand(&mut s, REPLENISH, json!({}));
            assert_eq!(wardrum_in(&s), ZoneName::Hand);
            assert!(!view_text(&s, P2).contains("conditionActive"));
        }

        #[test]
        fn r386_the_threshold_reads_through_param_an_upgrade_makes_it_2_and_never_below_2() {
            let mut s = scenario(json!({
                "p1": { "hand": [WARDRUM, REPLENISH, REPLENISH, REPLENISH], "library": LIBRARY },
                "p2": { "hand": [FILLER] },
            }));
            step_param(s.card_mut(WARDRUM), "threshold", -1);
            assert!(!glows(&s));
            play_from_hand(&mut s, REPLENISH, json!({}));
            assert!(glows(&s));
            play_from_hand(&mut s, REPLENISH, json!({}));
            assert_eq!(wardrum_in(&s), ZoneName::Field);

            let mut floor = scenario(json!({ "p1": { "hand": [WARDRUM, REPLENISH, REPLENISH], "library": LIBRARY }, "p2": { "hand": [FILLER] } }));
            step_param(floor.card_mut(WARDRUM), "threshold", -5);
            play_from_hand(&mut floor, REPLENISH, json!({}));
            assert_eq!(wardrum_in(&floor), ZoneName::Hand);
            play_from_hand(&mut floor, REPLENISH, json!({}));
            assert_eq!(wardrum_in(&floor), ZoneName::Field);
        }

        #[test]
        fn end_of_turn_casts_a_copy_of_the_one_spell_played_this_turn_by_definition_and_face() {
            let mut s = scenario(json!({
                "p1": { "hand": [{ "def": BONE_STORM, "radiant": true }, FILLER], "field": [WARDRUM], "library": LIBRARY },
                "p2": { "hand": [FILLER], "field": [MENACE], "library": LIBRARY },
            }));
            s.play(BONE_STORM, json!({})); // Radiant: Echo, 2 hits on each enemy.
            s.expect_stats(MENACE, json!({ "health": 7 }));
            s.end_turn(); // the copy: Radiant too, 2 more hits.
            s.expect_stats(MENACE, json!({ "health": 5 }));
            let copies: Vec<CardInstance> =
                s.pile(P1, "graveyard").into_iter().filter(|card| card.def_id == BONE_STORM).collect();
            assert_eq!(copies.len(), 2);
            assert!(copies.iter().all(|card| card.radiant));
        }

        #[test]
        fn end_of_turn_one_random_card_among_several_each_possible() {
            let mut seen: BTreeSet<String> = BTreeSet::new();
            for i in 0..12 {
                let mut s = scenario(json!({
                    "seed": format!("wd-r{i}"),
                    "p1": { "hand": [BONE_STORM, MANA_WELL, FILLER], "field": [WARDRUM], "library": LIBRARY, "mana": 6 },
                    "p2": { "hand": [FILLER], "library": LIBRARY },
                }));
                s.play(BONE_STORM, json!({}));
                s.play(MANA_WELL, json!({}));
                let from = s.events().len();
                s.end_turn();
                let casts: Vec<Value> = events_json(&s)[from..]
                    .iter()
                    .filter(|event| event["type"] == "cardAnnounced" && event["player"] == "p1")
                    .cloned()
                    .collect();
                assert_eq!(casts.len(), 1);
                if let Some(def_id) = casts[0]["defId"].as_str() {
                    seen.insert(def_id.to_string());
                }
            }
            let mut expected = vec![MANA_WELL.to_string(), BONE_STORM.to_string()];
            expected.sort();
            assert_eq!(seen.into_iter().collect::<Vec<_>>(), expected);
        }

        #[test]
        fn none_played_nothing_a_unit_played_is_not_a_candidate() {
            let mut s = scenario(json!({
                "p1": { "hand": [VANILLA, FILLER], "field": [WARDRUM], "library": LIBRARY },
                "p2": { "hand": [FILLER], "library": LIBRARY },
            }));
            s.play(VANILLA, json!({}));
            let from = s.events().len();
            s.end_turn();
            assert!(!events_json(&s)[from..].iter().any(|event| event["type"] == "cardAnnounced" && event["player"] == "p1"));
        }

        #[test]
        fn r783005_a_unit_set_face_down_by_its_cloaked_is_not_a_candidate() {
            let mut s = scenario(json!({
                "p1": { "hand": [crate::CLOAKED_UNIT, FILLER], "field": [WARDRUM], "library": LIBRARY, "mana": 10 },
                "p2": { "hand": [FILLER], "library": LIBRARY },
            }));
            crate::set_cloaked(&mut s, P1, crate::CLOAKED_UNIT, 1);
            let from = s.events().len();
            s.end_turn();
            assert!(!events_json(&s)[from..].iter().any(|event| event["type"] == "cardAnnounced" && event["player"] == "p1"));
        }

        #[test]
        fn r33_r97_a_trap_copy_is_set_face_down_hidden_from_the_opponent() {
            let mut s = scenario(json!({
                "p1": { "hand": [SHEEPISH, FILLER], "field": [WARDRUM], "library": LIBRARY },
                "p2": { "hand": [FILLER], "library": LIBRARY },
            }));
            s.play(SHEEPISH, json!({ "zone": 1 }));
            s.end_turn();
            let traps: Vec<i32> = (1..=5)
                .filter(|lane| s.backrow(P1, *lane).is_some_and(|card| card.def_id == SHEEPISH))
                .collect();
            assert_eq!(traps.len(), 2);
            for lane in &traps {
                assert!(s.backrow(P1, *lane).and_then(|card| card.face_up) != Some(true));
            }
            let theirs = view(&s, P2);
            for lane in &traps {
                assert_eq!(theirs["opponent"]["backrow"][(*lane - 1) as usize]["faceDown"], true);
            }
            assert!(!serde_json::to_string(&theirs).expect("a view is JSON").contains(SHEEPISH));
        }

        #[test]
        fn a_trap_copy_with_no_open_backrow_zone_fizzles_to_the_graveyard() {
            let mut s = scenario(json!({
                "p1": {
                    "hand": [SHEEPISH, FILLER],
                    "field": [WARDRUM],
                    "backrow": [MANA_WELL, MANA_WELL, MANA_WELL, MANA_WELL],
                    "library": LIBRARY,
                },
                "p2": { "hand": [FILLER], "library": LIBRARY },
            }));
            s.play(SHEEPISH, json!({ "zone": 5 }));
            s.end_turn();
            let in_graveyard = s.pile(P1, "graveyard").into_iter().filter(|card| card.def_id == SHEEPISH).count();
            assert_eq!(in_graveyard, 1);
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn casts_a_copy_of_each_spell_field_spell_and_trap_played_this_turn_in_play_order() {
            let mut s = scenario(json!({
                "p1": {
                    "hand": [BONE_STORM, MANA_WELL, SHEEPISH, VANILLA, FILLER],
                    "field": [{ "def": WARDRUM, "radiant": true }],
                    "library": LIBRARY,
                    "mana": 8,
                },
                "p2": { "hand": [FILLER], "field": [MENACE], "library": LIBRARY },
            }));
            s.play(BONE_STORM, json!({}));
            s.play(MANA_WELL, json!({}));
            s.play(SHEEPISH, json!({}));
            s.play(VANILLA, json!({}));
            let from = s.events().len();
            s.end_turn();
            let casts: Vec<String> = events_json(&s)[from..]
                .iter()
                .filter(|event| event["type"] == "cardAnnounced" && event["player"] == "p1")
                .filter_map(|event| event["defId"].as_str().map(str::to_string))
                .collect();
            assert_eq!(casts, vec![BONE_STORM, MANA_WELL, SHEEPISH]);
            s.expect_stats(MENACE, json!({ "health": 7 }));
        }

        /// R3800003 (fuzz seed 5763): each Radiant Wardrum casts copies of the non-Units played before the
        /// end began, not another's copies: two cast the two plays four times, not six.
        #[test]
        fn r3800003_two_radiant_wardrums_each_cast_the_plays_made_before_the_end_not_each_others_copies() {
            let mut s = scenario(json!({
                "p1": {
                    "hand": [BONE_STORM, MANA_WELL, FILLER],
                    "field": [{ "def": WARDRUM, "radiant": true, "lane": 1 }, { "def": WARDRUM, "radiant": true, "lane": 2 }],
                    "library": LIBRARY,
                    "mana": 8,
                },
                "p2": { "hand": [FILLER], "field": [MENACE], "library": LIBRARY },
            }));
            s.play(BONE_STORM, json!({}));
            s.play(MANA_WELL, json!({}));
            let from = s.events().len();
            s.end_turn();
            let casts: Vec<String> = events_json(&s)[from..]
                .iter()
                .filter(|event| event["type"] == "cardAnnounced" && event["player"] == "p1")
                .filter_map(|event| event["defId"].as_str().map(str::to_string))
                .collect();
            assert_eq!(casts, vec![BONE_STORM, MANA_WELL, BONE_STORM, MANA_WELL]);
        }

        /// R3800003, R767000: the pre-end play count is noted by the first card the end plays or casts, on
        /// that player's log, and cleared at game end, so a game ending inside an end of turn (the turn
        /// cap's draw) leaves `playedBeforeEnd` absent.
        #[test]
        fn r3800003_the_count_of_plays_before_the_end_is_kept_only_while_the_end_plays_a_card() {
            let board = |turn: i32, hand: Value| {
                scenario(json!({
                    "turn": turn,
                    "p1": {
                        "hand": hand,
                        "field": [{ "def": WARDRUM, "radiant": true }],
                        "library": LIBRARY,
                        "mana": 8,
                    },
                    "p2": { "hand": [FILLER], "field": [MENACE], "library": LIBRARY },
                }))
            };
            let counts = |s: &Scenario| [P1, P2].map(|player| s.state().players[player].turn_log.played_before_end);

            // Paused on the Lunar Eclipse copy after Bone Storm's: the count holds the two plays before the end.
            let mut paused = board(1, json!([BONE_STORM, LUNAR, FILLER]));
            paused.play(BONE_STORM, json!({}));
            paused.play(LUNAR, pick::targets(pick::hero("p2")));
            paused.end_turn();
            assert_eq!(paused.state().phase, Phase::End);
            assert_eq!(counts(&paused), [Some(2), None]);

            let cap = jackioh_engine::config::TURN_CAP_PLAYER_TURNS;
            for (hand, play) in [(json!([VANILLA, FILLER]), VANILLA), (json!([BONE_STORM, FILLER]), BONE_STORM)] {
                let mut over = board(cap, hand);
                over.play(play, json!({}));
                over.end_turn();
                assert_eq!(
                    over.state().result.as_ref().map(|result| result.reason),
                    Some(GameOverReason::TurnCap)
                );
                assert_eq!(counts(&over), [None, None], "{play}");
            }
        }

        #[test]
        fn a_copy_that_needs_a_target_asks_its_caster_the_paused_sequence_survives_json_and_goes_on() {
            let mut s = scenario(json!({
                "p1": { "hand": [LUNAR, BONE_STORM, FILLER], "field": [{ "def": WARDRUM, "radiant": true }], "library": LIBRARY, "mana": 8 },
                "p2": { "hand": [FILLER], "field": [MENACE], "library": LIBRARY },
            }));
            s.play(LUNAR, pick::targets(pick::hero("p2")));
            s.play(BONE_STORM, json!({}));
            s.end_turn();
            let pending = s.state().pending.clone();
            assert_eq!(pending.as_ref().map(|prompt| prompt.player_id), Some(P1));
            let thawed: GameState =
                serde_json::from_str(&serde_json::to_string(s.state()).expect("the state is JSON")).expect("and back");
            assert_eq!(&thawed, s.state());
            let action = Action::new(
                ActionBody::Answer {
                    choice_id: pending.map(|prompt| prompt.id).unwrap_or_default(),
                    selection: vec![Selection::Hero { player: P2 }],
                },
                P1,
                "wardrum-answer",
            );
            let live = reduce(s.state(), &action);
            let frozen = reduce(&thawed, &action);
            assert_eq!(live.error, None);
            assert_eq!(frozen.state, live.state);
            assert_eq!(live.state.players.p2.hero.health, 30 - 8);
        }
    }

    /// R2476000: in hand, the non-Units played this turn (0, 1, 2; the third summons it); on the field,
    /// the pool its end of turn casts from (3).
    #[test]
    fn r2476000_it_previews_the_non_units_played_this_turn_in_hand_and_its_cast_pool_on_the_field() {
        crate::register_all();
        for radiant in [false, true] {
            let mut s = scenario(json!({
                "p1": {
                    "hand": [{ "def": WARDRUM, "radiant": radiant }, REPLENISH, REPLENISH, REPLENISH],
                    "field": [{ "def": MENACE, "lane": 1 }],
                    "library": LIBRARY,
                },
                "p2": { "hand": [FILLER] },
            }));
            let drum = s.card(WARDRUM).id.clone();
            for played in 0..3 {
                assert_eq!(
                    crate::preview_seen(&s, P1, &drum),
                    vec![("non-Units in a turn".to_string(), played, None)],
                    "radiant {radiant}"
                );
                play_from_hand(&mut s, REPLENISH, json!({}));
            }
            assert_eq!(wardrum_in(&s), ZoneName::Field, "radiant {radiant}");
            let pool = vec![("non-Unit you played this turn".to_string(), 3, None)];
            assert_eq!(crate::preview_seen(&s, P1, &drum), pool, "radiant {radiant}");
            assert_eq!(crate::preview_seen(&s, P2, &drum), pool, "radiant {radiant}");
        }
    }

    /// p1 holds Wardrum and three Spells beside `menaces` Units, then FvH #100's lasting GIGA (R5700060).
    fn drumming_under_giga(menaces: usize) -> Scenario {
        let field: Vec<Value> = (0..menaces).map(|_| json!(MENACE)).collect();
        let mut s = scenario(json!({
            "p1": { "hand": [WARDRUM, REPLENISH, REPLENISH, REPLENISH], "field": field, "library": LIBRARY },
            "p2": { "hand": [FILLER] },
        }));
        crate::hold_lasting_giga(&mut s, P1);
        s
    }

    #[test]
    fn r5966000_under_the_lasting_giga_with_no_fit_it_does_not_glow_and_stays_in_hand() {
        let mut s = drumming_under_giga(4);
        play_from_hand(&mut s, REPLENISH, json!({}));
        play_from_hand(&mut s, REPLENISH, json!({}));
        assert!(!glows(&s));
        play_from_hand(&mut s, REPLENISH, json!({}));
        assert_eq!(wardrum_in(&s), ZoneName::Hand);
    }

    #[test]
    fn r5966000_with_a_fit_it_glows_and_lands_giga() {
        let mut s = drumming_under_giga(3);
        play_from_hand(&mut s, REPLENISH, json!({}));
        play_from_hand(&mut s, REPLENISH, json!({}));
        assert!(glows(&s));
        play_from_hand(&mut s, REPLENISH, json!({}));
        let drum = s.unit_at(P1, 4);
        assert_eq!(drum.def_id, WARDRUM);
        assert_eq!(drum.giga, Some(true));
    }
}
