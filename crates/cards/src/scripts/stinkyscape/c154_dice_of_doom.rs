//! S #154 Dice of Doom (SPEC §8.10 row S 154; §2.4, §6.1 Lucky, §6.3 Embiggen, R62, R153, R155, R386,
//! R640, R1178001, R1438, R1440, R1857002, R1870007, R3869000, R1748003, R9663162, R416, R11).
//! A luck-based roll (§6.1) of 1 to `SIDES`, a hit on `HIT`; the card's Lucky (`lucky_on`) and its
//! player's Luck roll it again, any `HIT` a hit (R1440). Radiant rolls `RADIANT_ROLLS` dice of
//! `RADIANT_SIDES`, either a hit. Every roll is made, hit or not, so the draws never hang on the faces.
//! Embiggened, the instance first gains Lucky +1 for good (`gain_keyword_for_good`, R386, kept in every
//! zone, R1438), counting toward this roll. A hit puts the rest of the hand in the
//! graveyard, no discard (R416, R9663162), then adds one of each Terminus card (`query::terminus_cards`,
//! R3869000) at `costOverride` 0, a full hand burning the rest (§2.4). `script_before_9663` keeps the hand;
//! `script_v0_6_3b` adds the seven S #4 named by id too (R1857002, R767000). The dice are reported to both
//! players as one batch before the Lucky gain and the Terminus cards, every roll of each die with the one
//! it kept (R2652001).

use jackioh_engine::effects::{add_to_hand, clear_hand_to_replace, gain_keyword_for_good};
use jackioh_engine::prelude::*;

use crate::scripts::stinkyscape::c004_olivian_expanse::TERMINUS_CARDS_V0_6_3B;

pub const ID: &str = "stinkyscape-154";

const SIDES: i32 = 100;
const RADIANT_SIDES: i32 = 80;
const RADIANT_ROLLS: i32 = 2;
const HIT: i32 = 67;
const LUCKY_GAIN: i32 = 1;

/// What a hit does: `script()`'s, or one of the kept scripts'.
#[derive(Clone, Copy, PartialEq)]
enum Hit {
    /// R9663162.
    ReplacesHand,
    /// R767000: through v0.10.1c, the pool on top of the hand.
    AddsPool,
    /// R767000: through v0.6.3b, the seven by id.
    AddsSeven,
}

fn roll(ctx: &mut EffectContext<'_>, on_hit: Hit) -> Vec<Effect> {
    let gain = if ctx.embiggened { LUCKY_GAIN } else { 0 };
    let lucky = ctx.live_self().map_or(0, |me| lucky_on(&*ctx.state, me)) + luck_of(&*ctx.state, ctx.controller) + gain;
    let (rolls, sides) = if ctx.radiant {
        (RADIANT_ROLLS, RADIANT_SIDES)
    } else {
        (1, SIDES)
    };
    let dice: Vec<RollResult> = (0..rolls)
        .map(|_| roll_die(ctx, sides, lucky, |face| face == HIT))
        .collect();
    let hit = dice.iter().any(|die| die.kept_face() == HIT);
    // R2652001: the dice are shown, every Lucky roll of each, before anything they decided; R4707000: with
    // the face they are checked for, which the game record splits them by.
    let mut effects = vec![report_die_hits(sides, dice, RollHit { from: HIT, to: HIT })];
    if gain > 0 {
        effects.push(gain_keyword_for_good(json_as(
            json!({ "keyword": { "kind": "Lucky", "n": gain } }),
        )));
    }
    if hit {
        if on_hit == Hit::ReplacesHand {
            effects.push(clear_hand_to_replace());
        }
        // R3869000: the Terminus pool, one of each.
        let cards = if on_hit == Hit::AddsSeven {
            TERMINUS_CARDS_V0_6_3B.map(str::to_string).to_vec()
        } else {
            crate::query::pool_ids(&crate::query::terminus_cards())
        };
        effects.extend(cards.iter().map(|def_id| add_to_hand(json_as(json!({ "defId": def_id, "costOverride": 0 })))));
    }
    effects
}

/// Core #31's return without the cost raise: only from the graveyard on the turn it was played
/// (R153, R155). A full hand burns the bounce back (§2.4).
fn return_to_hand(ctx: &mut EffectContext<'_>) -> Vec<Effect> {
    let Some(self_) = ctx.live_self().cloned() else {
        return vec![];
    };
    if self_.zone.z() != ZoneName::Graveyard || !was_played_this_turn(ctx.state, self_.owner, &self_) {
        return vec![];
    }
    vec![bounce(json_as(json!({ "target": { "of": "self" } })))]
}

fn faces(on_hit: Hit) -> CardScripts {
    let base = Script {
        static_flags: Some(StaticFlags {
            quickdraw: Some(true),
            ..StaticFlags::default()
        }),
        cry: Some(hook(move |ctx| roll(ctx, on_hit))),
        end_of_turn: Some(hook(return_to_hand)),
        ..Script::default()
    };
    let radiant = base.clone();
    CardScripts { base, radiant }
}

pub fn script() -> CardScripts { faces(Hit::ReplacesHand) }

/// R767000, R9663162: through v0.10.1c a hit left the hand as it was; `KEPT_SCRIPTS`.
pub fn script_before_9663() -> CardScripts { faces(Hit::AddsPool) }

/// R767000: through v0.6.3b, the seven S #4 cards by id; `KEPT_SCRIPTS`.
pub fn script_v0_6_3b() -> CardScripts { faces(Hit::AddsSeven) }

#[cfg(test)]
mod tests {
    use super::{HIT, ID, RADIANT_SIDES, script_before_9663, script_v0_6_3b};
    use crate::scripts::stinkyscape::c004_olivian_expanse::TERMINUS_CARDS_V0_6_3B;
    use jackioh_engine::rng::Rng;
    use crate::testing::*;
    use jackioh_engine::zones::move_to_zone;

    fn board_with(seed: &str, radiant: bool, fillers: usize) -> Scenario {
        let mut hand = vec![json!(card_spec(ID, radiant))];
        hand.extend(std::iter::repeat_n(json!(FILLER), fillers));
        let mut s = scenario(json!({
            "seed": seed,
            "p1": { "hand": hand, "library": [FILLER, FILLER, FILLER, FILLER], "mana": 10 },
            "p2": { "hand": [FILLER], "library": [FILLER, FILLER, FILLER, FILLER] },
        }));
        s.state_mut().players.p1.auto_end_turn = Some(false);
        s.state_mut().players.p2.auto_end_turn = Some(false);
        s
    }

    fn board(seed: &str, radiant: bool) -> Scenario {
        board_with(seed, radiant, 1)
    }

    fn dice(s: &Scenario) -> CardInstance {
        s.state()
            .players
            .p1
            .hand
            .iter()
            .chain(&s.state().players.p1.graveyard)
            .find(|card| card.def_id == ID)
            .cloned()
            .expect("the dice are in hand or in the graveyard")
    }

    fn terminus() -> Vec<String> {
        crate::register_all();
        crate::query::pool_ids(&crate::query::terminus_cards())
    }

    fn added(s: &Scenario) -> Vec<CardInstance> {
        let pool = terminus();
        s.hand(P1).into_iter().filter(|card| pool.contains(&card.def_id)).collect()
    }

    fn rolled(seed: &str, radiant: bool, play: Value) -> Scenario {
        let mut s = board(seed, radiant);
        s.play(ID, play);
        s
    }

    fn hits(seed: &str, radiant: bool) -> bool {
        !added(&rolled(seed, radiant, json!({}))).is_empty()
    }

    mod r1870007_dice_of_doom {
        use super::*;

        #[test]
        fn r1870007_r3869000_r9663162_rolls_once_and_a_67_makes_the_hand_the_terminus_pool_at_zero() {
            let seed = seed_where("dice-of-doom-hit", |seed| hits(seed, false));
            let mut s = board(&seed, false);
            let cursor = s.state().rng_cursor;
            s.play(ID, json!({}));
            assert_eq!(s.state().rng_cursor, cursor + 1, "one roll, one draw");
            let defs: Vec<String> = added(&s).into_iter().map(|card| card.def_id).collect();
            let room = HAND_CAP as usize;
            assert!(terminus().len() > room, "the pool outgrows a hand");
            assert_eq!(defs, terminus()[..room].to_vec(), "one of each, in pool order, till the hand is full");
            assert_eq!(s.hand(P1).len(), room, "nothing else is left in it");
            for card in added(&s) {
                assert_eq!(card.cost_override, Some(0), "{} costs (0)", card.def_id);
                assert!(!card.radiant);
            }
            assert_eq!(Rng::new(&seed, cursor).int(100) + 1, HIT);
        }

        #[test]
        fn r1870007_a_miss_adds_nothing() {
            let seed = seed_where("dice-of-doom-miss", |seed| !hits(seed, false));
            let s = rolled(&seed, false, json!({}));
            assert!(added(&s).is_empty());
            assert_eq!(s.hand(P1).len(), 1, "the filler alone");
        }

        /// The Terminus cards past `room` that a full hand burns; R11: a burned Unit token ceases to exist.
        fn burned_past(room: usize) -> Vec<String> {
            terminus()[room..]
                .iter()
                .filter(|id| {
                    let def = crate::card_def(id);
                    !(def.is_token() && def.type_ == CardType::Unit)
                })
                .cloned()
                .collect()
        }

        fn in_graveyard(s: &Scenario) -> Vec<String> {
            let pool = terminus();
            let graveyard = s.pile(P1, "graveyard");
            graveyard.into_iter().map(|card| card.def_id).filter(|def_id| pool.contains(def_id)).collect()
        }

        /// R9663162, R416, R11: the hand goes to the graveyard, no discard, a Unit token of it ceasing to exist;
        /// then the pool comes, the cards past a full hand burned.
        #[test]
        fn r9663162_a_hit_moves_the_hand_to_the_graveyard_undiscarded_and_burns_past_ten() {
            const SHEEP: &str = "core-t-sheep";
            for radiant in [false, true] {
                let holding = |seed: &str| {
                    let mut s = board_with(seed, radiant, 5);
                    s.state_mut().players.p1.hand[1].def_id = SHEEP.to_string();
                    s
                };
                let hit = |s: &mut Scenario| {
                    s.play(ID, json!({}));
                    !added(s).is_empty()
                };
                let seed = seed_where("dice-of-doom-replaces", |seed| hit(&mut holding(seed)));
                let mut s = holding(&seed);
                assert!(hit(&mut s));
                let defs: Vec<String> = s.hand(P1).into_iter().map(|card| card.def_id).collect();
                assert_eq!(defs, terminus()[..HAND_CAP as usize].to_vec(), "radiant {radiant}");
                let graveyard = s.pile(P1, "graveyard");
                assert_eq!(graveyard.iter().filter(|card| card.def_id == FILLER).count(), 4);
                assert!(graveyard.iter().all(|card| card.def_id != SHEEP), "a Unit token ceases");
                assert_eq!(in_graveyard(&s), burned_past(HAND_CAP as usize), "the rest burn");
                let discards = s.events().iter().filter(|event| event.event_type() == GameEventType::Discarded);
                assert_eq!(discards.count(), 0, "a replace is no discard");
            }
        }

        /// R767000, R9663162: through v0.10.1c the hand stayed and the pool filled the room left.
        #[test]
        fn r767000_r9663162_through_v0_10_1c_a_hit_adds_to_the_hand_and_burns_the_rest() {
            crate::under_kept(ID, script_before_9663(), || {
                let fillers = 5;
                let seed = seed_where("dice-of-doom-full", |seed| {
                    let mut s = board_with(seed, false, fillers);
                    s.play(ID, json!({}));
                    !added(&s).is_empty()
                });
                let mut s = board_with(&seed, false, fillers);
                s.play(ID, json!({}));
                assert_eq!(s.hand(P1).len(), HAND_CAP as usize);
                let room = HAND_CAP as usize - fillers;
                let defs: Vec<String> = added(&s).into_iter().map(|card| card.def_id).collect();
                assert_eq!(defs, terminus()[..room].to_vec());
                assert_eq!(in_graveyard(&s), burned_past(room), "the rest burn");
            });
        }

        #[test]
        fn r1870007_back_in_hand_at_end_of_turn() {
            let mut s = rolled("dice-of-doom-back", false, json!({}));
            let card = dice(&s);
            s.expect_in_zone(&card, "graveyard");
            s.end_turn();
            s.expect_in_zone(&card, "hand");
            assert_eq!(s.hand(P1).iter().filter(|held| held.def_id == ID).count(), 1);
        }

        #[test]
        fn r1870007_embiggened_costs_one_and_gains_lucky_kept_in_hand_deck_and_graveyard() {
            let mut s = board("dice-of-doom-embiggened", false);
            s.state_mut().players.p1.mana.current = 1;
            s.play(ID, json!({ "embiggen": true }));
            s.expect_mana(P1, 0);
            let card = dice(&s);
            s.expect_in_zone(&card, "graveyard");
            assert_eq!(lucky_on(s.state(), &card), 1, "in the graveyard");
            s.end_turn();
            let card = dice(&s);
            s.expect_in_zone(&card, "hand");
            assert_eq!(lucky_on(s.state(), &card), 1, "in the hand");
            let mut moved = card.clone();
            let _ = move_to_zone(s.state_mut(), &mut moved, OffFieldZone::Library, Default::default());
            let in_deck = s.card(card.id.as_str()).clone();
            s.expect_in_zone(&in_deck, "library");
            assert_eq!(lucky_on(s.state(), &in_deck), 1, "in the deck");
        }

        #[test]
        fn r1870007_embiggened_rolls_once_more() {
            // A hit fills the hand with Terminus cards (R3869000), which would burn the bounce back; this
            // test counts rolls, so it clears them after each play.
            let clear = |s: &mut Scenario| {
                let pool = terminus();
                s.state_mut().players.p1.hand.retain(|card| !pool.contains(&card.def_id));
            };
            let mut s = board("dice-of-doom-more", false);
            let cursor = s.state().rng_cursor;
            s.play(ID, json!({ "embiggen": true }));
            clear(&mut s);
            assert_eq!(s.state().rng_cursor, cursor + 2, "its new Lucky rolls again this play");
            s.end_turn();
            s.end_turn();
            s.state_mut().players.p1.mana.current = 10;
            let cursor = s.state().rng_cursor;
            s.play(ID, json!({ "embiggen": true }));
            assert_eq!(s.state().rng_cursor, cursor + 3, "Lucky 2: three rolls");
            clear(&mut s);
            assert_eq!(lucky_on(s.state(), &dice(&s)), 2, "every Embiggened play makes it luckier");
            s.end_turn();
            s.end_turn();
            let cursor = s.state().rng_cursor;
            s.play(ID, json!({}));
            assert_eq!(s.state().rng_cursor, cursor + 3);
            assert_eq!(lucky_on(s.state(), &dice(&s)), 2);
        }

        #[test]
        fn r1870007_quickdraw() {
            let scripts = super::super::script();
            for face in [&scripts.base, &scripts.radiant] {
                assert_eq!(face.static_flags.as_ref().and_then(|flags| flags.quickdraw), Some(true));
            }
            crate::register_all();
            assert!(crate::card_def(ID).tags.contains(&Tag::Quickdraw));
        }

        fn report(s: &Scenario) -> (i32, Vec<RollResult>) {
            let at = |kind: GameEventType| s.last_events().iter().position(|event| event.event_type() == kind);
            let batches: Vec<&GameEvent> =
                s.last_events().iter().filter(|event| event.event_type() == GameEventType::Rolled).collect();
            assert_eq!(batches.len(), 1, "one batch");
            if let Some(added) = at(GameEventType::AddedToHand) {
                assert!(at(GameEventType::Rolled) < Some(added), "the dice show before the cards they won");
            }
            let GameEvent::Rolled { def_id, kind, sides, rolls, face_down, .. } = batches[0] else {
                unreachable!("filtered to rolled");
            };
            assert_eq!((def_id.as_str(), *kind, *face_down), (ID, RollKind::Die, None));
            (*sides, rolls.clone())
        }

        /// R2652001: the base d100 is reported with its one face; a hit keeps the 67 and adds the Terminus cards.
        #[test]
        fn r2652001_base_one_d100_reported_and_a_67_kept_on_a_hit() {
            let seed = seed_where("dice-of-doom-reported-hit", |seed| hits(seed, false));
            let s = rolled(&seed, false, json!({}));
            let (sides, rolls) = report(&s);
            assert_eq!(sides, 100);
            assert_eq!(rolls, vec![RollResult { faces: vec![HIT], kept: 0 }]);
            assert_eq!(added(&s).len(), HAND_CAP as usize, "the hand fills");

            let seed = seed_where("dice-of-doom-reported-miss", |seed| !hits(seed, false));
            let cursor = board(&seed, false).state().rng_cursor;
            let face = Rng::new(&seed, cursor).int(100) + 1;
            let s = rolled(&seed, false, json!({}));
            assert_eq!(report(&s), (100, vec![RollResult { faces: vec![face], kept: 0 }]));
            assert_ne!(face, HIT);
            assert!(added(&s).is_empty());
        }

        /// R2652001: the Radiant two d80s are one batch of two dice, each its face in draw order.
        #[test]
        fn r2652001_radiant_two_d80s_are_one_batch() {
            let seed = "dice-of-doom-reported-radiant";
            let cursor = board(seed, true).state().rng_cursor;
            let mut rng = Rng::new(seed, cursor);
            let faces = [rng.int(RADIANT_SIDES) + 1, rng.int(RADIANT_SIDES) + 1];
            let s = rolled(seed, true, json!({}));
            assert_eq!(
                report(&s),
                (
                    RADIANT_SIDES,
                    faces.iter().map(|face| RollResult { faces: vec![*face], kept: 0 }).collect()
                )
            );
            assert_eq!(added(&s).is_empty(), !faces.contains(&HIT));
        }

        /// R1438, R2652001: Embiggened's Lucky rolls the die once more; both faces in draw order.
        #[test]
        fn r2652001_embiggened_each_die_reports_two_faces() {
            for radiant in [false, true] {
                let seed = format!("dice-of-doom-reported-embiggened-{radiant}");
                let cursor = board(&seed, radiant).state().rng_cursor;
                let sides = if radiant { RADIANT_SIDES } else { 100 };
                let mut rng = Rng::new(&seed, cursor);
                let s = rolled(&seed, radiant, json!({ "embiggen": true }));
                let (reported_sides, rolls) = report(&s);
                assert_eq!(reported_sides, sides);
                assert_eq!(rolls.len(), if radiant { 2 } else { 1 });
                for die in &rolls {
                    let faces = vec![rng.int(sides) + 1, rng.int(sides) + 1];
                    let kept = i32::from(faces[0] != HIT && faces[1] == HIT);
                    assert_eq!(die, &RollResult { faces, kept });
                }
                assert_eq!(s.state().rng_cursor, cursor + 2 * rolls.len() as u32);
            }
        }

        #[test]
        fn r1870007_radiant_two_rolls_of_80() {
            let seed = seed_where("dice-of-doom-radiant", |seed| {
                let cursor = board(seed, true).state().rng_cursor;
                let mut rng = Rng::new(seed, cursor);
                rng.int(RADIANT_SIDES) + 1 != HIT && rng.int(RADIANT_SIDES) + 1 == HIT
            });
            let mut s = board(&seed, true);
            let cursor = s.state().rng_cursor;
            s.play(ID, json!({}));
            assert_eq!(s.state().rng_cursor, cursor + 2, "two dice");
            assert_eq!(added(&s).len(), HAND_CAP as usize, "the second die's 67 hits");
            let seed = seed_where("dice-of-doom-radiant-miss", |seed| !hits(seed, true));
            assert!(added(&rolled(&seed, true, json!({}))).is_empty());
        }
    }

    mod r3869000_the_terminus_pool {
        use super::*;

        #[test]
        fn r3869000_a_hit_on_an_empty_hand_keeps_the_pools_first_ten_stinkyscape_plus_cards_among_them() {
            let seed = seed_where("dice-of-doom-plus", |seed| {
                let mut s = board_with(seed, false, 0);
                s.play(ID, json!({}));
                !added(&s).is_empty()
            });
            let mut s = board_with(&seed, false, 0);
            s.play(ID, json!({}));
            let pool = terminus();
            let defs: Vec<String> = added(&s).into_iter().map(|card| card.def_id).collect();
            assert_eq!(defs, pool[..HAND_CAP as usize].to_vec(), "an empty hand fills with the first ten");
            assert!(pool.iter().any(|id| id.starts_with("stinkyscapeplus-")), "the pool holds S+ cards");
            for id in TERMINUS_CARDS_V0_6_3B {
                assert!(pool.contains(&id.to_string()), "{id}");
            }
        }

        #[test]
        fn r767000_the_script_kept_for_v0_6_3b_adds_the_seven_it_named() {
            crate::under_kept(ID, script_v0_6_3b(), || {
                let seed = seed_where("dice-of-doom-kept", |seed| hits(seed, false));
                let s = rolled(&seed, false, json!({}));
                let defs: Vec<String> = s
                    .hand(P1)
                    .into_iter()
                    .map(|card| card.def_id)
                    .filter(|def_id| TERMINUS_CARDS_V0_6_3B.contains(&def_id.as_str()))
                    .collect();
                assert_eq!(defs, TERMINUS_CARDS_V0_6_3B.map(str::to_string).to_vec(), "one of each, in order");
                assert_eq!(s.hand(P1).len(), 1 + TERMINUS_CARDS_V0_6_3B.len(), "the filler and the seven");
            });
        }
    }
}
