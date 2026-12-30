//! SPEC §8.11 Training Grounds #57 Legacy: Recycling Initiative (R1420, R2194000, R2195003, R2511000, R2511001, R2476000, R767000).
//! A copy of Core #39's code (SPEC §8.2, §8 Conventions; R4, R57, R65, R71, R78, R86, R126, R127, R133, R215, R275).
//! A delayed effect, not an `endOfTurn` hook: the card is in exile then and `turn.triggerOrder` walks only units
//! and the backrow. R71: the log is read when it RUNS, so cards played after this one are copied too. R127 (as
//! R76 gives #50 K-Pop Fanatic): a delayed continuation re-enters by stored def id with `ctx.self` null once the
//! card is exiled, so the id it needs travels in `data`. R126: it registers its continuation once, in the
//! `resume` table, passing `hook: RESUME_HOOK` to `delay`. R86: an id whose instance ceased to exist (a unit
//! token, R11) is skipped, one that merely changed zone is not, so nothing filters on `zone`. R57: `addToHand`
//! makes a fresh copy carrying only the radiant flag; the Radiant face's copies are always Radiant (§5.2).
//! R133: `turnLog.playedIds` has one entry per play, so each id is copied once: the loop dedupes ahead of R86's skip.
//! The discount is R65's `costMod`, not a `costOverride`, which would replace the printed cost and make an
//! X-cost copy free; `setCostMod` cannot name a card that does not exist yet, so the -1 is `addToHand`'s
//! `costMod`, kept in every zone (R78). A copy a full hand burns reaches the graveyard Radiant and undiscounted
//! (§2.4, R4, R215).
//! R8973000: each copy keeps the numbers printed on its card, as it does its Chinese (R1300). The copies arrive in
//! the turn that ends (R62); the discount tunes (R386); in hand it previews how many cards it would copy (R2476000).

use indexmap::IndexSet;
use jackioh_engine::effects::{add_to_hand, delay, exile};
use jackioh_engine::prelude::*;
use jackioh_engine::prompts::RESUME_HOOK;
use jackioh_engine::query::played_ids_this_turn;
use jackioh_engine::state::find_instance;

pub const ID: &str = "traininggrounds-057";

/// What a face does to each copy: Radiant regardless, and cheaper. Base: a plain copy, flag kept (R57). Radiant: Radiant, costing the declared `discount` (R386) less.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct CopyTerms {
    radiant: bool,
}

const BASE_TERMS: CopyTerms = CopyTerms { radiant: false };

const RADIANT_TERMS: CopyTerms = CopyTerms { radiant: true };

/// The step the delayed effect re-enters (§10.6).
const COPY_STEP: &str = "copies";

/// Captures which play was this card's own (R71).
const SELF_KEY: &str = "selfId";

/// Base: no discount; Radiant: the card's `discount` as it stands in exile (R386), else the printed one (R127).
fn discount_of(ctx: &EffectContext<'_>, terms: CopyTerms) -> i32 {
    if terms.radiant { param(ctx, "discount") } else { 0 }
}

fn excluded_id(ctx: &EffectContext<'_>) -> Option<String> {
    if let Some(Value::String(captured)) = ctx.data.get(SELF_KEY) {
        return Some(captured.clone());
    }
    ctx.self_.as_ref().map(|card| card.id.clone())
}

/// R71, R86, R133: the other cards `player` played this turn that still exist, once each, in play order: what the end of turn copies and its preview counts (R2476000).
fn other_plays(state: &GameState, player: PlayerId, self_id: Option<&str>) -> Vec<CardInstance> {
    let mut seen: IndexSet<String> = IndexSet::new();
    let mut out = Vec::new();
    for id in played_ids_this_turn(state, player) {
        let id: String = id.to_string();
        if self_id == Some(id.as_str()) || !seen.insert(id.clone()) {
            continue;
        }
        if let Some(card) = find_instance(state, &id) {
            out.push(card.clone());
        }
    }
    out
}

/// R2476000: the words the count follows on both faces.
const OTHER_PLAYS: &str = "each other card you played this turn";

/// R2476000: in hand, the copies its end of turn would add were it played now: a floor, as later plays are copied too (R71); plays are public.
fn preview() -> PreviewHook {
    condition_hook(|ctx: ConditionContext<'_>| -> Vec<PreviewValue> {
        if ctx.zone != ConditionZone::Hand {
            return vec![];
        }
        let count = other_plays(ctx.state, ctx.controller, Some(ctx.self_.id.as_str())).len();
        vec![count_preview(OTHER_PLAYS, count as i32)]
    })
}

/// R71: the log is read when the delayed effect runs, so later plays are in it (play order, `playedIdsThisTurn`). R86: ceased ids are skipped. R133: one copy per id; deduping leaves R86's skip untouched.
fn copies_of_other_plays(ctx: &EffectContext<'_>, terms: CopyTerms) -> Vec<Effect> {
    let discount = discount_of(ctx, terms);
    let mut out: Vec<Effect> = Vec::new();
    for card in other_plays(&*ctx.state, ctx.controller, excluded_id(ctx).as_deref()) {
        let mut args = json!({
            "defId": card.def_id,
            "player": "self",
            // R57: a fresh copy carries the radiant flag and nothing else; the radiant face sets it.
            "radiant": terms.radiant || card.radiant,
            "copiedStamp": numbers_of(&card),
        });
        if discount != 0 {
            args["costMod"] = json!(-discount);
        }
        // R1300: a copy of a Chinese card is Chinese.
        if card.chinese == Some(true) {
            args["chinese"] = json!(true);
        }
        out.push(add_to_hand(json_as(args)));
    }

    out
}

fn recycling_initiative(terms: CopyTerms) -> Script {
    // R62's continuation, registered once: the `resume` step table the `delay` below names.
    let copy_step: Hook = hook(move |ctx| copies_of_other_plays(ctx, terms));

    Script {
        cry: Some(hook(|ctx| {
            let mut args = json!({
                "at": { "phase": "end", "player": "self" },
                "step": COPY_STEP,
                "hook": RESUME_HOOK,
            });
            if let Some(self_) = ctx.self_.as_ref() {
                args["data"] = json!({});
                args["data"][SELF_KEY] = json!(self_.id);
            }
            vec![
                // Armed before the exile, so the continuation records this instance while it still exists.
                delay(json_as(args)),
                exile(json_as(json!({ "target": { "of": "self" } }))),
            ]
        })),
        resume: IndexMap::from([(COPY_STEP, copy_step)]),
        preview: Some(preview()),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: recycling_initiative(BASE_TERMS),
        radiant: recycling_initiative(RADIANT_TERMS),
    }
}

#[cfg(test)]
mod tests {
    use crate::testing::*;

    const RECYCLING: &str = "traininggrounds-057"; // Legacy: Recycling Initiative: a Spell
    const TIMMY: &str = "core-011"; // Tempo Timmy: Rush, First Strike, no Cry
    const BIG_D: &str = "core-001"; // Big D-fender: an aura and no Cry: nothing to fire on a replay
    const BREAD: &str = "core-018"; // Bread and Butter: a Field Trap, fires in the end-of-turn trap window (R62)
    const RUSH_TOKEN: &str = "core-t-rush"; // Rush Token: the unit-token CARD, playable from a hand (#75), Rush
    const POSTDOC: &str = "core-061"; // Prejudiced Postdoc: library filler

    /// Both sides keep a card in hand and the library, so no turn auto-ends (§2.5, R82).
    fn spare() -> Value {
        json!({ "hand": [SPELL, TIMMY], "library": [MENACE, POSTDOC] })
    }

    fn with_spare(mut side: Value) -> Value {
        if let Value::Object(spare) = spare() {
            for (key, value) in spare {
                side[key.as_str()] = value;
            }
        }
        side
    }

    /// `scenario` with the shipped cards registered (the testkit cannot name the cards crate).
    fn scn(opts: Value) -> Scenario {
        scenario(opts)
    }

    fn count_in(s: &Scenario, player: &str, zone: &str, def_id: &str) -> usize {
        def_ids(&s.pile(player, zone)).iter().filter(|id| *id == def_id).count()
    }

    fn index_of(s: &Scenario, matches: impl Fn(&GameEvent) -> bool) -> i64 {
        s.events().iter().position(matches).map_or(-1, |at| at as i64)
    }

    fn added_to_hand_of(player: PlayerId, def_id: &'static str) -> impl Fn(&GameEvent) -> bool {
        move |event: &GameEvent| {
            matches!(
                event,
                GameEvent::AddedToHand { player: who, def_id: def, .. } if *who == player && def == def_id
            )
        }
    }

    /// What the client is told a card costs (§10.8): `effectiveCost`, with R65's `costMod`.
    fn view_cost(s: &Scenario, player: &str, instance_id: &str) -> i64 {
        let view = js(&s.view(player));
        let hand = view["you"]["hand"]
            .as_array()
            .expect("viewCost: the viewer's own hand should be cards, not a count");
        let card = hand
            .iter()
            .find(|entry| entry["instanceId"] == instance_id)
            .unwrap_or_else(|| panic!("viewCost: {instance_id} is not in {player}'s hand view"));
        card["cost"].as_i64().expect("a hand card's cost is a number")
    }

    fn copy_in_hand(s: &Scenario, def_id: &str) -> CardInstance {
        s.pile("p1", "hand")
            .into_iter()
            .find(|card| card.def_id == def_id)
            .unwrap_or_else(|| panic!("no copy of {def_id} in p1's hand"))
    }

    /// R2476000: in hand, the preview counts "each other card you played this turn": 0, then 1 after Timmy; the end of turn adds that one.
    #[test]
    fn r2476000_in_hand_it_previews_the_other_cards_played_this_turn_and_copies_that_many() {
        for radiant in [false, true] {
            let mut s = scn(json!({
                "p1": {
                    "hand": [TIMMY, { "def": RECYCLING, "radiant": radiant }, SPELL],
                    "library": [MENACE, POSTDOC],
                    "mana": 10,
                },
                "p2": spare(),
            }));
            let spell = s.card(RECYCLING).id.clone();
            let seen = |s: &Scenario| crate::preview_seen(s, PlayerId::P1, &spell);
            let label = "each other card you played this turn".to_string();
            assert_eq!(seen(&s), vec![(label.clone(), 0, None)], "radiant {radiant}");
            s.play(TIMMY, json!({ "zone": 1 }));
            assert_eq!(seen(&s), vec![(label.clone(), 1, None)], "radiant {radiant}");
            s.play(spell.as_str(), json!({}));
            assert!(seen(&s).is_empty(), "radiant {radiant}: no preview in exile");
            s.end_turn();
            assert_eq!(count_in(&s, "p1", "hand", TIMMY), 1, "radiant {radiant}");
        }
    }

    mod base {
        use super::*;

        #[test]
        fn sec8_2_exile_this_on_play_the_spell_goes_to_exile_never_to_the_graveyard() {
            let mut s = scn(json!({
                "p1": { "hand": [RECYCLING, TIMMY], "library": [MENACE, POSTDOC] },
                "p2": spare(),
            }));
            let spell = s.hand("p1").into_iter().next().expect("p1 holds the spell");

            s.play(&spell, json!({}));

            s.expect_in_zone(&spell, "exile").expect_events(json!(["cardPlayed", "exiled"]));
            assert!(def_ids(&s.pile("p1", "graveyard")).is_empty());
        }

        #[test]
        fn r71_at_end_of_turn_it_copies_every_other_card_played_this_turn_including_one_played_after_it() {
            let mut s = scn(json!({
                "p1": { "hand": [TIMMY, RECYCLING, MR_TOKEN, SPELL], "library": [MENACE, POSTDOC] },
                "p2": spare(),
            }));

            s.play(TIMMY, json!({ "zone": 1 }));
            s.play(RECYCLING, json!({}));
            s.play(MR_TOKEN, json!({ "zone": 2 })); // played AFTER the spell, and still copied (R71)
            s.end_turn();

            // A copy is the only way either def reaches the hand.
            assert_eq!(count_in(&s, "p1", "hand", TIMMY), 1);
            assert_eq!(count_in(&s, "p1", "hand", MR_TOKEN), 1);
        }

        #[test]
        fn sec8_2_every_other_card_it_never_copies_itself() {
            let mut s = scn(json!({
                "p1": { "hand": [TIMMY, RECYCLING, SPELL], "library": [MENACE, POSTDOC] },
                "p2": spare(),
            }));

            s.play(TIMMY, json!({ "zone": 1 }));
            s.play(RECYCLING, json!({}));
            s.end_turn();

            assert_eq!(count_in(&s, "p1", "hand", RECYCLING), 0);
            assert_eq!(count_in(&s, "p1", "hand", TIMMY), 1);
        }

        /// R133 (`seen` dedupe): Timmy played, bounced by Flood, played again: two log entries, one copy.
        #[test]
        fn r133_a_card_played_twice_in_one_turn_is_copied_once() {
            let mut s = scn(json!({
                "p1": { "hand": [TIMMY, RECYCLING, FLOOD, SPELL], "library": [MENACE, POSTDOC], "mana": 10 },
                "p2": spare(),
            }));

            s.play(TIMMY, json!({ "zone": 1 }));
            let timmy = s.unit("p1", 1).expect("Timmy in lane 1").id;
            s.play(RECYCLING, json!({}));
            s.play(FLOOD, json!({}));
            s.expect_in_zone(timmy.as_str(), "hand");
            s.play(timmy.as_str(), json!({ "zone": 1 }));
            let played = &s.state().players.p1.turn_log.played_ids;
            assert_eq!(played.iter().filter(|id| **id == timmy).count(), 2, "{played:?}");
            s.end_turn();

            s.expect_in_zone(timmy.as_str(), "field");
            assert_eq!(count_in(&s, "p1", "hand", TIMMY), 1);
            assert_eq!(count_in(&s, "p1", "hand", FLOOD), 1);
        }

        #[test]
        fn r57_the_copy_is_a_fresh_instance_so_the_original_stays_where_it_is() {
            let mut s = scn(json!({
                "p1": { "hand": [TIMMY, RECYCLING, SPELL], "library": [MENACE, POSTDOC] },
                "p2": spare(),
            }));

            s.play(TIMMY, json!({ "zone": 1 }));
            let original = s.unit("p1", 1).expect("Timmy in lane 1");
            s.play(RECYCLING, json!({}));
            s.end_turn();

            s.expect_in_zone(&original, "field");
            let copy = s.pile("p1", "hand").into_iter().find(|card| card.def_id == TIMMY);
            let copy = copy.expect("a copy of Timmy in hand");
            assert_ne!(copy.id, original.id);
            assert!(!copy.radiant);
        }

        #[test]
        fn r62_the_copies_arrive_during_the_turn_that_ends_before_the_next_turn_starts() {
            let mut s = scn(json!({
                "p1": { "hand": [TIMMY, RECYCLING, SPELL], "library": [MENACE, POSTDOC] },
                "p2": spare(),
            }));

            s.play(TIMMY, json!({ "zone": 1 }));
            s.play(RECYCLING, json!({}));
            s.end_turn();

            let copied = index_of(&s, added_to_hand_of(PlayerId::P1, TIMMY));
            let next_turn = index_of(&s, |event| matches!(event, GameEvent::TurnStarted { .. }));
            assert!(copied >= 0);
            assert!(next_turn >= 0);
            // `turnStarted` is the first event after cleanup: the delayed effect ran inside the ending turn.
            assert!(copied < next_turn);
        }

        #[test]
        fn r62_the_end_of_turn_trap_window_fires_first_then_this_delayed_effect() {
            let mut s = scn(json!({
                "p1": { "hand": [TIMMY, RECYCLING, SPELL], "backrow": [BREAD], "library": [MENACE, POSTDOC] },
                "p2": spare(),
            }));

            s.play(TIMMY, json!({ "zone": 1 })); // 1 mana, as #57: 3 of the 5 stay unspent for #18
            s.play(RECYCLING, json!({}));
            s.end_turn();

            let fired = index_of(&s, |event| matches!(event, GameEvent::TrapFired { .. }));
            let copied = index_of(&s, added_to_hand_of(PlayerId::P1, TIMMY));
            assert!(fired >= 0);
            assert!(copied >= 0);
            assert!(fired < copied);
        }

        #[test]
        fn r86_an_instance_that_has_ceased_to_exist_is_skipped_and_the_rest_of_the_pool_still_arrives() {
            let mut s = scn(json!({
                "p1": { "hand": [RUSH_TOKEN, TIMMY, RECYCLING, SPELL], "library": [MENACE, POSTDOC] },
                "p2": with_spare(json!({ "field": [FELINORS] })),
            }));

            s.play(RUSH_TOKEN, json!({ "zone": 1 })); // a unit-token card played from hand (§5, #75)
            s.play(TIMMY, json!({ "zone": 2 }));
            s.play(RECYCLING, json!({}));

            let token = s.unit("p1", 1).expect("the Rush Token in lane 1");
            // Rush lets it attack on arrival; the 3/4 kills it, and R11 removes a unit token that leaves the field.
            let felinors = s.unit("p2", 1).expect("Felinors in p2's lane 1");
            s.attack(&token, &felinors);
            s.expect_in_zone(&token, "gone");

            s.end_turn();

            assert_eq!(count_in(&s, "p1", "hand", RUSH_TOKEN), 0);
            assert_eq!(count_in(&s, "p1", "hand", TIMMY), 1);
        }

        #[test]
        fn r57_the_base_face_keeps_the_played_cards_flag_a_radiant_cards_copy_is_radiant() {
            let mut s = scn(json!({
                "p1": {
                    "hand": [{ "def": TIMMY, "radiant": true }, RECYCLING, SPELL],
                    "library": [MENACE, POSTDOC],
                },
                "p2": spare(),
            }));

            s.play(TIMMY, json!({ "zone": 1 }));
            s.play(RECYCLING, json!({}));
            s.end_turn();

            let copy = copy_in_hand(&s, TIMMY);
            assert!(copy.radiant);
            assert_eq!(copy.cost_mod, 0);
        }

        #[test]
        fn r1300_a_copy_of_a_chinese_card_is_chinese() {
            for chinese in [true, false] {
                let mut s = scn(json!({
                    "p1": { "hand": [TIMMY, RECYCLING, SPELL], "library": [MENACE, POSTDOC] },
                    "p2": spare(),
                }));
                let played = s.card(TIMMY).id.clone();
                if chinese && let Some(card) = find_instance_mut(s.state_mut(), &played) {
                    card.chinese = Some(true);
                }

                s.play(TIMMY, json!({ "zone": 1 }));
                s.play(RECYCLING, json!({}));
                s.end_turn();

                assert_eq!(copy_in_hand(&s, TIMMY).chinese, chinese.then_some(true));
            }
        }

        #[test]
        fn the_base_face_gives_no_discount_the_copy_costs_the_printed_price() {
            let mut s = scn(json!({
                "p1": { "hand": [BIG_D, RECYCLING, SPELL], "library": [MENACE, POSTDOC] },
                "p2": spare(),
            }));

            s.play(BIG_D, json!({ "zone": 1 })); // #1 Big D-fender, printed cost 2
            s.play(RECYCLING, json!({}));
            s.end_turn();

            let copy = copy_in_hand(&s, BIG_D);
            assert_eq!(copy.cost_mod, 0);
            assert_eq!(view_cost(&s, "p1", &copy.id), 2);
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn sec8_conventions_the_radiant_cell_restates_only_the_price_so_it_is_still_exiled_on_play() {
            let mut s = scn(json!({
                "p1": { "hand": [{ "def": RECYCLING, "radiant": true }, TIMMY], "library": [MENACE, POSTDOC] },
                "p2": spare(),
            }));
            let spell = s.hand("p1").into_iter().next().expect("p1 holds the spell");

            s.play(&spell, json!({}));

            s.expect_in_zone(&spell, "exile");
            assert!(def_ids(&s.pile("p1", "graveyard")).is_empty());
        }

        #[test]
        fn sec8_conventions_it_still_copies_every_other_card_played_this_turn() {
            let mut s = scn(json!({
                "p1": {
                    "hand": [TIMMY, { "def": RECYCLING, "radiant": true }, MR_TOKEN, SPELL],
                    "library": [MENACE, POSTDOC],
                },
                "p2": spare(),
            }));

            s.play(TIMMY, json!({ "zone": 1 }));
            s.play(RECYCLING, json!({}));
            s.play(MR_TOKEN, json!({ "zone": 2 }));
            s.end_turn();

            assert_eq!(count_in(&s, "p1", "hand", TIMMY), 1);
            assert_eq!(count_in(&s, "p1", "hand", MR_TOKEN), 1);
            assert_eq!(count_in(&s, "p1", "hand", RECYCLING), 0);
        }

        #[test]
        fn r275_the_copy_of_a_non_radiant_card_is_radiant_and_one_cheaper() {
            let mut s = scn(json!({
                "p1": {
                    "hand": [TIMMY, { "def": RECYCLING, "radiant": true }, MR_TOKEN, SPELL],
                    "library": [MENACE, POSTDOC],
                },
                "p2": spare(),
            }));

            s.play(TIMMY, json!({ "zone": 1 })); // printed cost 1, played as the base 3/3
            s.play(RECYCLING, json!({}));
            s.play(MR_TOKEN, json!({ "zone": 2 })); // printed cost 1, played after it (R71)
            s.end_turn();

            for def_id in [TIMMY, MR_TOKEN] {
                let copy = copy_in_hand(&s, def_id);
                assert!(copy.radiant);
                assert_eq!(copy.cost_mod, -1);
                assert_eq!(view_cost(&s, "p1", &copy.id), 0);
            }
            assert_eq!(s.unit("p1", 1).map(|card| card.radiant), Some(false));
        }

        #[test]
        fn r386_an_upgrade_makes_the_copies_cost_2_less_kept_in_exile_and_a_degrade_finds_the_discount_at_its_floor() {
            let mut s = scn(json!({
                "p1": {
                    "hand": [BIG_D, { "def": RECYCLING, "radiant": true }, SPELL],
                    "library": [MENACE, POSTDOC],
                },
                "p2": spare(),
            }));
            assert!(!crate::can_degrade_number(&s, RECYCLING, "discount"));
            assert_eq!(crate::upgrade_number(&mut s, RECYCLING, "discount"), 2);

            s.play(BIG_D, json!({ "zone": 1 })); // printed cost 2
            s.play(RECYCLING, json!({}));
            s.end_turn();

            let copy = copy_in_hand(&s, BIG_D);
            assert_eq!(copy.cost_mod, -2);
            assert_eq!(view_cost(&s, "p1", &copy.id), 0);
        }

        #[test]
        fn r275_the_radiant_copy_plays_as_its_radiant_face() {
            let mut s = scn(json!({
                "p1": {
                    "hand": [TIMMY, { "def": RECYCLING, "radiant": true }, SPELL],
                    "library": [MENACE, POSTDOC],
                },
                "p2": spare(),
            }));

            s.play(TIMMY, json!({ "zone": 1 }));
            s.play(RECYCLING, json!({}));
            s.end_turn();
            let copy = copy_in_hand(&s, TIMMY);
            s.end_turn(); // back to p1

            s.play(&copy, json!({ "zone": 2 }));
            // Radiant Timmy is 6/6 (§8.1), for 0 mana.
            s.expect_stats(&copy, json!({ "attack": 6, "health": 6, "maxHealth": 6 }));
            s.expect_mana("p1", 5);
        }

        #[test]
        fn r65_the_copies_cost_1_less_is_a_cost_mod_so_the_copy_is_offered_at_one_less_than_its_price() {
            let mut s = scn(json!({
                "p1": {
                    "hand": [BIG_D, { "def": RECYCLING, "radiant": true }, SPELL],
                    "library": [MENACE, POSTDOC],
                },
                "p2": spare(),
            }));

            s.play(BIG_D, json!({ "zone": 1 })); // printed cost 2
            s.play(RECYCLING, json!({}));
            s.end_turn();

            let copy = copy_in_hand(&s, BIG_D);
            assert_eq!(copy.cost_mod, -1);
            assert_eq!(view_cost(&s, "p1", &copy.id), 1);
        }

        #[test]
        fn r65_the_discount_is_what_the_player_actually_pays_on_a_later_turn() {
            let mut s = scn(json!({
                "p1": {
                    "hand": [BIG_D, { "def": RECYCLING, "radiant": true }, SPELL],
                    "library": [MENACE, POSTDOC],
                },
                "p2": spare(),
            }));

            s.play(BIG_D, json!({ "zone": 1 }));
            s.play(RECYCLING, json!({}));
            s.end_turn(); // p1's copies arrive; p2's turn starts
            let copy = copy_in_hand(&s, BIG_D);
            s.end_turn(); // p2 ends; p1's turn starts, mana back to MAX_MANA 5

            s.expect_mana("p1", 5);
            s.play(&copy, json!({ "zone": 2 }));
            s.expect_mana("p1", 4); // 2 printed − 1 = 1 paid (R65, R78: the costMod survived the zone change)
        }

        #[test]
        fn r57_the_copy_of_a_radiant_card_is_radiant_too_and_the_flag_is_all_it_carries() {
            let mut s = scn(json!({
                "p1": {
                    "hand": [{ "def": BIG_D, "radiant": true }, { "def": RECYCLING, "radiant": true }, SPELL],
                    "library": [MENACE, POSTDOC],
                },
                "p2": spare(),
            }));

            s.play(BIG_D, json!({ "zone": 1 }));
            s.play(RECYCLING, json!({}));
            s.end_turn();

            let copy = copy_in_hand(&s, BIG_D);
            assert!(copy.radiant);
            assert_eq!(copy.damage, 0);
            assert_eq!(js(&copy.buffs), json!({ "attack": 0, "health": 0 }));
        }
    }

    /// R2195003: plays exactly as core-039 on both faces.
    #[test]
    fn r2195003_plays_exactly_as_core_039() {
        use crate::scripts::core::c039_recycling_initiative;
        crate::register_all();
        let legacy = crate::card_def(super::ID);
        let at_its_numbers = |core: &mut CardDef| {
            assert_ne!((&core.cost, &core.params), (&legacy.cost, &legacy.params), "the numbers are apart");
            core.cost = legacy.cost;
            core.params = legacy.params.clone();
        };
        crate::under_kept_as(c039_recycling_initiative::ID, c039_recycling_initiative::script(), at_its_numbers, || {
            for radiant in [false, true] {
                crate::expect_plays_as(
                    c039_recycling_initiative::ID,
                    super::ID,
                    |id| {
                        json!({ "p1": {
                            "hand": [{ "def": id, "radiant": radiant }, "core-005", "core-011"],
                            "library": crate::filler(6),
                        } })
                    },
                    |s, id| {
                        s.play(id, json!({}));
                        s.play("core-005", json!({}));
                        s.play("core-011", json!({}));
                        s.end_turn();
                    },
                );
            }
        });
    }

    #[test]
    fn r8973000_the_copies_keep_the_numbers_of_the_cards_played() {
        for radiant in [false, true] {
            let mut s = scn(json!({
                "p1": {
                    "hand": [crate::JOLT, { "def": RECYCLING, "radiant": radiant }, SPELL],
                    "library": [MENACE, POSTDOC],
                    "mana": 10,
                },
                "p2": spare(),
            }));
            let jolt = crate::numbered_jolt(&mut s, crate::JOLT);
            s.play(&jolt, pick::targets(pick::hero(P2)));
            s.play(RECYCLING, json!({}));
            s.end_turn();
            crate::expect_numbers(&copy_in_hand(&s, crate::JOLT), Some(4));
        }
    }
}
