//! SPEC §8.16 VG #106 Lyra (R5865100, R5865020, R5865403, R7758000, R7760030, R7770009, R7770010, R7770011,
//! R7782011, R8513000, R8846000, R767000; §6.3).
//! Heroic (E3), Mighty once its controller has played 3 Books this game (Radiant 1: E9's `books` term,
//! R7760030). Options, by key: Arcane Passage asks a zone of either side (`ask_move_zone`) and moves her there
//! (`move_to_any_zone`, R7770009); Principal Arcanum grants Windfury and Freezes the Unit she attacks; Imperial
//! Sigil asks a cell of her controller's unit row and throws a sigil at its lane (`throw_lane_sigil`,
//! R7770010); Bright Bulwark raises a bulwark over the Units in the 8 zones around her (`raise_bulwark`,
//! R7770011, R8846000).
//! R9023000: the Books cast so far show in hand.

use std::sync::Arc;

use jackioh_engine::effects::{
    AskMoveZoneArgs, MoveToAnyZoneArgs, RaiseBulwarkArgs, ThrowLaneSigilArgs, ask_move_zone, choose_cell,
    move_to_any_zone, raise_bulwark, throw_lane_sigil,
};
use jackioh_engine::heroic::books_played;
use jackioh_engine::prelude::*;

pub const ID: &str = "vainglorious-106";

const PASSAGE: &str = "arcanePassage";
const ARCANUM: &str = "principalArcanum";
const SIGIL: &str = "imperialSigil";
const BULWARK: &str = "brightBulwark";
const OPTIONS: [&str; 4] = [PASSAGE, ARCANUM, SIGIL, BULWARK];

/// E9's Books term, by face.
const BOOKS: i32 = 3;
const RADIANT_BOOKS: i32 = 1;
const SIGIL_DAMAGE: i32 = 4;
const SIGIL_HEAL: i32 = 4;
const SIGIL_TURNS: i32 = 3;
const BULWARK_TURNS: i32 = 3;
const PASSAGE_STEP: &str = "passage";
const SIGIL_STEP: &str = "sigil";

fn option_effects(option: &str, bulwark: RaiseBulwarkArgs) -> Vec<Effect> {
    match option {
        PASSAGE => vec![ask_move_zone(AskMoveZoneArgs { target: TargetSpec::SelfCard, step: PASSAGE_STEP.to_string() })],
        SIGIL => vec![choose_cell(json_as(json!({
            "step": SIGIL_STEP,
            "cells": { "side": "self", "rows": ["units"] },
            "prompt": "Choose a zone",
        })))],
        BULWARK => vec![raise_bulwark(bulwark)],
        _ => vec![],
    }
}

fn cry(ctx: &mut EffectContext<'_>, square: bool) -> Vec<Effect> {
    let turns = param_or(&*ctx, "bulwarkTurns", BULWARK_TURNS);
    heroic_option_effects(ctx, &OPTIONS, |option| option_effects(option, RaiseBulwarkArgs { turns, square }))
}

/// R7782011: Principal Arcanum's Freeze lands on the enemy Unit she attacks.
fn when_attacks(ctx: &mut EffectContext<'_>) -> Vec<Effect> {
    if !ctx.live_self().is_some_and(|card| has_option(card, ARCANUM)) {
        return vec![];
    }
    let Some(target) = ctx.data.get("targetId").and_then(Value::as_str).map(str::to_string) else {
        return vec![];
    };
    let enemy_unit = find_instance(ctx.state, &target)
        .is_some_and(|card| card.controller != ctx.controller && card.zone.z() == ZoneName::Field);
    if !enemy_unit {
        return vec![];
    }
    vec![freeze(json_as(json!({ "target": { "of": "instance", "instanceId": target } })))]
}

fn option_keywords() -> ConditionalKeywordsHook {
    Arc::new(|args: HookArgs<'_>| {
        if has_option(args.self_, ARCANUM) { vec![Keyword::Windfury] } else { vec![] }
    })
}

fn preview(books: i32) -> PreviewHook {
    condition_hook(move |ctx: ConditionContext<'_>| -> Vec<PreviewValue> {
        if ctx.zone != ConditionZone::Hand {
            return vec![];
        }
        let label = match (books, param_or(&ctx, "books", books)) {
            (RADIANT_BOOKS, _) => "cast a Book this game".to_string(),
            (_, 1) => "cast 1 Book this game".to_string(),
            (_, needed) => format!("cast {needed} Books this game"),
        };
        vec![count_preview(&label, books_played(ctx.state, ctx.controller))]
    })
}

/// `square`: her bulwark's reach (R8846000).
fn face(books: i32, square: bool) -> Script {
    Script {
        modes: vec![heroic_modes(&OPTIONS)],
        static_flags: Some(json_as(json!({ "mighty": { "books": books } }))),
        conditional_keywords: Some(option_keywords()),
        when_attacks: Some(hook(when_attacks)),
        cry: Some(hook(move |ctx| cry(ctx, square))),
        resume: IndexMap::from([
            (
                PASSAGE_STEP,
                hook(|_ctx| vec![move_to_any_zone(MoveToAnyZoneArgs { target: TargetSpec::SelfCard, zone: None })]),
            ),
            (
                SIGIL_STEP,
                hook(|ctx| {
                    vec![throw_lane_sigil(ThrowLaneSigilArgs {
                        lane: None,
                        damage: param_or(&*ctx, "damage", SIGIL_DAMAGE),
                        heal: param_or(&*ctx, "heal", SIGIL_HEAL),
                        turns: param_or(&*ctx, "sigilTurns", SIGIL_TURNS),
                    })]
                }),
            ),
        ]),
        preview: Some(preview(books)),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: face(BOOKS, true),
        radiant: face(RADIANT_BOOKS, true),
    }
}

/// R767000: before #8846, over the cards beside her.
pub fn script_before_8846() -> CardScripts {
    CardScripts {
        base: face(BOOKS, false),
        radiant: face(RADIANT_BOOKS, false),
    }
}

/// R767000, R8513000.
pub fn script_before_8513() -> CardScripts {
    optional_mighty(script_before_8846())
}

#[cfg(test)]
mod tests {
    use jackioh_engine::heroic::{MIGHTY, mighty_open};

    use crate::testing::*;

    use super::{ARCANUM, BULWARK, ID, PASSAGE, SIGIL, script_before_8513, script_before_8846};

    const WALL: &str = "stand-in (1) 1/9";
    const BOOK: &str = "classic-024";

    fn board(radiant: bool, hand: Vec<Value>) -> Scenario {
        let mut cards = vec![json!({ "def": ID, "radiant": radiant })];
        cards.extend(hand);
        scenario(json!({
            "p1": { "hand": cards, "field": [{ "def": WALL, "lane": 4 }], "mana": 10, "library": filler(6) },
            "p2": { "field": [{ "def": WALL, "lane": 2 }], "library": filler(6) },
        }))
    }

    fn zone(player: &str, lane: i32) -> Value {
        json!([{ "pick": "zone", "player": player, "row": "units", "lane": lane }])
    }

    fn lyra(s: &Scenario) -> CardInstance {
        s.card(ID).clone()
    }

    #[test]
    fn r7770009_arcane_passage_moves_her_to_any_zone() {
        let mut s = board(false, vec![]);
        s.play(ID, json!({ "modes": [PASSAGE], "zone": 1 }));
        s.answer(zone("p2", 5));
        assert_eq!(s.unit_at(P2, 5).id, lyra(&s).id);
        assert_eq!(lyra(&s).controller, P2, "control follows the side");
    }

    #[test]
    fn r7782011_principal_arcanum_windfury_and_freezes_its_target() {
        let mut s = board(false, vec![]);
        s.play(ID, json!({ "modes": [ARCANUM], "zone": 1 }));
        assert!(s.stats(lyra(&s).id.as_str()).keywords.contains(&Keyword::Windfury));
        s.end_turn();
        s.end_turn();
        let target = s.unit_at(P2, 2);
        s.attack(lyra(&s).id.as_str(), target.id.as_str());
        assert!(s.card(target.id.as_str()).frozen.is_some());
    }

    #[test]
    fn r7770010_imperial_sigil_throws_at_the_chosen_lane() {
        let mut s = board(false, vec![]);
        s.play(ID, json!({ "modes": [SIGIL], "zone": 1 }));
        s.answer(zone("p1", 2));
        let sigils = s.state().players[P1].lane_sigils.clone().expect("a sigil");
        assert_eq!(sigils[0].lane, 2);
        s.end_turn();
        assert_eq!(s.unit_at(P2, 2).damage, 4);
    }

    #[test]
    fn r7770010_imperial_sigil_heals_her_side_in_its_lane_4_for_3_turns() {
        let mut s = board(false, vec![]);
        let wall = s.unit_at(P1, 4);
        s.state_mut().players[P1].units[3].as_mut().expect("the wall")[0].damage = 6;
        s.play(ID, json!({ "modes": [SIGIL], "zone": 1 }));
        s.answer(zone("p1", 4));
        let sigils = s.state().players[P1].lane_sigils.clone().expect("a sigil");
        assert_eq!((sigils[0].lane, sigils[0].heal, sigils[0].turns_left), (4, 4, 3));
        s.end_turn();
        assert_eq!(s.card(wall.id.as_str()).damage, 2, "the sigil heals 4");
        s.end_turn();
        assert!(s.state().players[P1].lane_sigils.is_some(), "two turn ends: one left");
        s.end_turn();
        assert!(s.state().players[P1].lane_sigils.is_none(), "spent after 3 turn ends");
    }

    #[test]
    fn r7770011_bright_bulwark_stands_for_3_turn_ends() {
        let mut s = board(false, vec![]);
        let wall = s.unit_at(P1, 4);
        s.play(ID, json!({ "modes": [BULWARK], "zone": 3 }));
        let bulwarks = s.state().players[P1].bulwarks.clone().expect("a bulwark");
        assert_eq!(bulwarks[0].turns_left, 3);
        s.end_turn();
        s.end_turn();
        assert!(s.card(wall.id.as_str()).vanilla, "two turn ends: it still stands");
        s.end_turn();
        assert!(s.state().players[P1].bulwarks.is_none(), "spent after 3 turn ends");
        assert!(!s.card(wall.id.as_str()).vanilla, "its text comes back");
    }

    #[test]
    fn r7770011_bright_bulwark_vanillas_the_zones_beside_her() {
        let mut s = board(false, vec![]);
        s.play(ID, json!({ "modes": [BULWARK], "zone": 3 }));
        assert!(s.unit_at(P1, 4).vanilla);
    }

    /// Her at lane 3 between walls, a Field Spell behind her and an enemy Unit in every lane, her Bulwark up.
    fn bulwark_over(radiant: bool) -> Scenario {
        let wall = |lane: i32| json!({ "def": WALL, "lane": lane });
        let mut s = scenario(json!({
            "p1": {
                "hand": [{ "def": ID, "radiant": radiant }],
                "field": [wall(1), wall(2), wall(4)],
                "backrow": [{ "def": "stand-in (1) Field Spell", "lane": 2, "faceUp": true }],
                "mana": 10,
                "library": filler(6),
            },
            "p2": { "field": [wall(1), wall(2), wall(3), wall(4), wall(5)], "library": filler(6) },
        }));
        s.play(ID, json!({ "modes": [BULWARK], "zone": 3 }));
        s
    }

    fn vanilla_lanes(s: &Scenario, player: PlayerId) -> Vec<i32> {
        (1..=5).filter(|lane| s.unit(player, *lane).is_some_and(|unit| unit.vanilla)).collect()
    }

    #[test]
    fn r8846000_bright_bulwark_vanillas_the_units_in_the_8_zones_around_her() {
        for radiant in [false, true] {
            let s = bulwark_over(radiant);
            assert_eq!(vanilla_lanes(&s, P1), vec![2, 4], "radiant {radiant}: beside her, never herself");
            assert_eq!(vanilla_lanes(&s, P2), vec![2, 3, 4], "radiant {radiant}: the enemies across");
            assert!(!s.backrow(P1, 2).expect("the Field Spell").vanilla, "radiant {radiant}: Units alone");
        }
    }

    #[test]
    fn r8846000_r767000_the_script_kept_for_before_8846_vanillas_the_cards_beside_her() {
        crate::under_kept(ID, script_before_8846(), || {
            let s = bulwark_over(false);
            assert_eq!(vanilla_lanes(&s, P1), vec![2, 4]);
            assert_eq!(vanilla_lanes(&s, P2), Vec::<i32>::new(), "her side alone");
            assert!(s.backrow(P1, 2).expect("the Field Spell").vanilla, "both rows, any card");
        });
    }

    #[test]
    fn r7770011_bright_bulwark_leaves_a_dormant_card_alone() {
        let mut s = board(false, vec![]);
        let wall = s.unit_at(P1, 4);
        s.state_mut().players[P1].units[3].as_mut().expect("the wall")[0].slumber =
            Some(jackioh_engine::Slumber { turns: Some(2) });
        s.play(ID, json!({ "modes": [BULWARK], "zone": 3 }));
        assert!(!s.card(wall.id.as_str()).vanilla, "R1839000: no effect reaches a Dormant card");
    }

    #[test]
    fn r7760030_books_played_make_her_mighty() {
        let mut s = board(false, vec![json!(BOOK), json!(BOOK), json!(BOOK)]);
        let id = lyra(&s).id;
        assert!(!heroic_mighty(s.state(), P1, ID));
        for _ in 0..3 {
            let book = s.hand(P1).into_iter().find(|card| card.def_id == BOOK).expect("a Book");
            s.play(book.id.as_str(), json!({}));
        }
        assert!(heroic_mighty(s.state(), P1, ID));
        s.play(id.as_str(), json!({ "embiggen": true, "modes": [MIGHTY], "zone": 1 }));
        s.answer(zone("p1", 5));
        s.answer(zone("p1", 2));
        let held = lyra(&s);
        assert!(held.heroic.and_then(|memory| memory.options).is_some_and(|options| options.len() == 4));
    }

    #[test]
    fn r8513000_books_played_play_only_mighty() {
        for (radiant, books) in [(false, 3), (true, 1)] {
            let mut s = board(radiant, vec![json!(BOOK); books]);
            let id = lyra(&s).id;
            assert_eq!(embiggens_in(s.state(), P1, &id), vec![false], "radiant {radiant}: shut");
            for _ in 0..books {
                let book = s.hand(P1).into_iter().find(|card| card.def_id == BOOK).expect("a Book");
                s.play(book.id.as_str(), json!({}));
            }
            assert_eq!(embiggens_in(s.state(), P1, &id), vec![true], "radiant {radiant}: only Mighty");
            s.expect_refused_with(|s| s.play(id.as_str(), json!({ "modes": [BULWARK], "zone": 3 })), "is played Mighty now");
            s.play(id.as_str(), json!({ "embiggen": true, "modes": [MIGHTY], "zone": 1 }));
            s.answer(zone("p1", 5));
            s.answer(zone("p1", 2));
            let options = lyra(&s).heroic.and_then(|memory| memory.options).unwrap_or_default();
            assert_eq!(options.len(), 4, "radiant {radiant}: every option");
        }
    }

    #[test]
    fn r8513000_the_script_kept_for_before_8513_offers_the_choice() {
        crate::under_kept(ID, script_before_8513(), || {
            let mut s = board(true, vec![json!(BOOK)]);
            let id = lyra(&s).id;
            let book = s.hand(P1).into_iter().find(|card| card.def_id == BOOK).expect("a Book");
            s.play(book.id.as_str(), json!({}));
            assert_eq!(embiggens_in(s.state(), P1, &id), vec![false, true]);
            s.play(id.as_str(), json!({ "modes": [BULWARK], "zone": 3 }));
            assert!(s.unit_at(P1, 4).vanilla);
        });
    }

    #[test]
    fn r7760030_radiant_is_mighty_after_one_book() {
        let mut s = board(true, vec![json!(BOOK)]);
        let book = s.hand(P1).into_iter().find(|card| card.def_id == BOOK).expect("a Book");
        s.play(book.id.as_str(), json!({}));
        assert!(heroic_mighty(s.state(), P1, ID));
    }

    #[test]
    fn r9023000_the_label_follows_a_tuned_count() {
        let mut s = board(false, vec![]);
        for (books, label) in [(2, "cast 2 Books this game"), (1, "cast 1 Book this game")] {
            assert_eq!(crate::upgrade_number(&mut s, ID, "books"), books);
            assert_eq!(braced_in_hand(&s, P1, ID), format!("{label} {{0}}"));
            let printed = fill_params(&card_def(ID), FaceKind::Base, Some(&IndexMap::from([("books".to_string(), books)])));
            assert!(printed.contains(label), "{printed}");
        }
    }

    #[test]
    fn r9023000_in_hand_it_counts_the_books_mighty_then_reads() {
        for (radiant, label, needed) in [(false, "cast 3 Books this game", 3), (true, "cast a Book this game", 1)] {
            let mut s = board(radiant, vec![json!(BOOK), json!(BOOK), json!(BOOK), json!(FILLER)]);
            for cast in 0..=3 {
                assert_eq!(braced_in_hand(&s, P1, ID), format!("{label} {{{cast}}}"));
                assert_eq!(mighty_open(s.state(), &lyra(&s)), cast >= needed);
                if cast < 3 {
                    s.state_mut().players[P1].mana.current = 10;
                    s.play(BOOK, json!({}));
                }
            }
            let mut s = board(radiant, vec![]);
            s.play(ID, json!({ "modes": [ARCANUM], "zone": 1 }));
            assert_eq!(braced(&s, P1, ID), "", "on the field the count is spent");
        }
    }
}
