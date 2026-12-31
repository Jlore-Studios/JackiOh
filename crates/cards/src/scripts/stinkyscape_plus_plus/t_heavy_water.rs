//! SPEC §8.15 S++ T-heavy-water Heavy Water (R5680002, R5683001, R5683002, R5681002, R6216000, R692, R2250001, R767000).
//! Bounce a permanent, (1) more up to its declared `costLimit`, (5) since R10343000.

use crate::query::TRAP_TYPES;
use jackioh_engine::effects::{BoardScope, BounceArgs, TargetSpec, adjacent_permanents_to_aimed, bounce};
use jackioh_engine::prelude::*;

pub const ID: &str = "stinkyscapeplusplus-t-heavy-water";

const RAISE: i32 = 1;

/// The cap of a definition from before `costLimit` was declared.
const CAP: i32 = 4;

const FACE_UP: &str = "faceUp";

/// R5681000: neither Cloaked-set nor an armed Trap, revealed or not.
fn face_up(state: &GameState, card: &CardInstance) -> bool {
    let trap = TRAP_TYPES.contains(&card_type_of(state, card));
    card.set_as.is_none() && (!trap || card.face_up == Some(true))
}

fn back(ctx: &EffectContext<'_>, target: TargetSpec, cap: Option<i32>) -> Effect {
    bounce(BounceArgs {
        target,
        cost_mod: Some(param_or(ctx, "surcharge", RAISE)),
        cost_mod_up_to: cap,
        radiant: None,
    })
}

fn face(radiant: bool) -> Script {
    Script {
        targets: vec![TargetDecl::target(
            1,
            1,
            json!({ "side": "any", "of": ["unit", "backrow"], "check": FACE_UP }),
        )],
        target_checks: IndexMap::from([(
            FACE_UP,
            target_check(|args| args.candidate.is_some_and(|card| face_up(args.state, card))),
        )]),
        cry: Some(hook(move |ctx| {
            let chosen = TargetSpec::Chosen { index: None };
            if !radiant {
                return vec![back(ctx, chosen, Some(param_or(&*ctx, "costLimit", CAP)))];
            }
            let scope = BoardScope::default();
            let beside = adjacent_permanents_to_aimed(&*ctx, &chosen, &scope, TargetAim::Harm);
            let mut effects = vec![back(ctx, chosen, None)];
            for card in beside {
                if face_up(&*ctx.state, &card) {
                    effects.push(back(ctx, TargetSpec::Instance { instance_id: card.id }, None));
                }
            }
            effects
        })),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: face(false),
        radiant: face(true),
    }
}

#[cfg(test)]
mod tests {
    use crate::testing::*;
    use jackioh_engine::effects::{GainResourcesArgs, gain_resources};

    use super::ID;

    const WATER: &str = "stinkyscapeplusplus-t-water";
    /// R6216000: a sale's draw from its range.
    const CREDITS: std::ops::RangeInclusive<i32> = 9..=13;
    const RADIANT_CREDITS: std::ops::RangeInclusive<i32> = 18..=26;
    const RAISE: i32 = 1;
    const CAP: i32 = 5;
    const TWO: &str = "stand-in (2) 2/2";
    const THREE: &str = "stand-in (3) 3/3";
    const FOUR: &str = "stand-in (4) 4/4";
    const FIVE: &str = "stand-in (5) 5/5";
    const SIX: &str = "stand-in (6) 6/6";
    const FIELD_SPELL: &str = "stand-in (1) Field Spell";
    const FIELD_SPELL_COST: i32 = 1;
    const TRAP: &str = "stand-in (1) Trap";
    /// Stinkyscape #62 to #66, Miner mk1 to mk5.
    const MINERS: [&str; 5] = [
        "stinkyscape-062",
        "stinkyscape-063",
        "stinkyscape-064",
        "stinkyscape-065",
        "stinkyscape-066",
    ];
    /// The Resources that roll: one gain of this many under unique draws reaches every one.
    const ROLLS: i32 = 6;
    const ROLL_SEEDS: usize = 12;

    /// p1 holds the Heavy Water; each side's field and backrow as given.
    fn holding(radiant: bool, mut p1: Value, p2: Value) -> Scenario {
        p1["hand"] = json!([{ "def": ID, "radiant": radiant }]);
        crate::weapon_board("spp-heavy-water", p1, p2)
    }

    fn face_up(def: &str) -> Value {
        json!({ "def": def, "faceUp": true })
    }

    /// What playing `player`'s held `def_id` costs now.
    fn cost_in_hand(s: &Scenario, player: PlayerId, def_id: &str) -> i32 {
        let card = s
            .hand(player)
            .into_iter()
            .find(|card| card.def_id == def_id)
            .unwrap_or_else(|| panic!("{def_id} is in {player}'s hand"));
        jackioh_engine::mana::play_cost(s.state(), &card)
    }

    fn credits(s: &Scenario) -> Option<i32> {
        s.state().players[P1].market_credits
    }

    /// Bounces p2's lone Unit `def` and returns what it costs in hand.
    fn bounced_cost(def: &str) -> i32 {
        let mut s = holding(false, json!({}), json!({ "field": [def] }));
        let target = s.unit_at(P2, 1);
        s.play(ID, pick::targets(pick::instance(&target)));
        assert!(s.unit(P2, 1).is_none(), "{def} left the field");
        cost_in_hand(&s, P2, def)
    }

    mod base {
        use super::*;

        #[test]
        fn r5681002_it_bounces_an_enemy_unit_which_then_costs_1_more() {
            assert_eq!(bounced_cost(TWO), 2 + RAISE);
        }

        #[test]
        fn r5681002_r10343000_a_raise_may_reach_5() {
            assert_eq!(bounced_cost(FOUR), CAP);
        }

        #[test]
        fn r5681002_r10343000_a_card_at_5_takes_no_raise() {
            assert_eq!(bounced_cost(FIVE), CAP);
        }

        #[test]
        fn r5681002_r10343000_a_card_above_5_takes_no_raise() {
            assert_eq!(bounced_cost(SIX), 6);
        }

        #[test]
        fn r692_it_bounces_an_enemy_face_up_backrow_card() {
            let mut s = holding(false, json!({}), json!({ "backrow": [face_up(FIELD_SPELL)] }));
            let target = must(s.backrow(P2, 1), "p2's Field Spell");
            s.play(ID, pick::targets(pick::instance(&target)));
            assert!(s.backrow(P2, 1).is_none());
            assert_eq!(cost_in_hand(&s, P2, FIELD_SPELL), FIELD_SPELL_COST + RAISE);
        }

        #[test]
        fn r692_it_bounces_a_friendly_permanent_to_its_owners_hand() {
            let mut s = holding(
                false,
                json!({ "field": [TWO], "backrow": [face_up(FIELD_SPELL)] }),
                json!({ "field": [THREE] }),
            );
            let unit = s.unit_at(P1, 1);
            s.play(ID, pick::targets(pick::instance(&unit)));
            assert!(s.unit(P1, 1).is_none());
            assert_eq!(cost_in_hand(&s, P1, TWO), 2 + RAISE);
            assert_eq!(s.unit_at(P2, 1).def_id, THREE);

            let mut s = holding(false, json!({ "backrow": [face_up(FIELD_SPELL)] }), json!({}));
            let spell = must(s.backrow(P1, 1), "p1's Field Spell");
            s.play(ID, pick::targets(pick::instance(&spell)));
            assert!(s.backrow(P1, 1).is_none());
            assert_eq!(cost_in_hand(&s, P1, FIELD_SPELL), FIELD_SPELL_COST + RAISE);
        }

        #[test]
        fn r5683001_a_face_down_backrow_card_is_refused() {
            let trap = json!({ "def": TRAP, "faceUp": false });
            let mut s = holding(false, json!({}), json!({ "field": [TWO], "backrow": [trap] }));
            let set = must(s.backrow(P2, 1), "p2's set Trap");
            s.expect_refused(|s| s.play(ID, pick::targets(pick::instance(&set))));
            assert!(s.backrow(P2, 1).is_some());
            assert!(s.hand(P2).is_empty());
            assert_eq!(credits(&s), None);
        }

        #[test]
        fn r5683001_a_hero_is_refused() {
            let mut s = holding(false, json!({}), json!({ "field": [TWO] }));
            s.expect_refused(|s| s.play(ID, pick::targets(pick::hero(P2))));
            s.expect_refused(|s| s.play(ID, pick::targets(pick::hero(P1))));
            assert_eq!(s.unit_at(P2, 1).def_id, TWO);
        }

        #[test]
        fn the_permanents_beside_it_stay() {
            let backrow = json!([face_up(FIELD_SPELL), face_up(FIELD_SPELL)]);
            let mut s = holding(
                false,
                json!({}),
                json!({ "field": [TWO, THREE, FOUR], "backrow": backrow }),
            );
            let target = s.unit_at(P2, 2);
            s.play(ID, pick::targets(pick::instance(&target)));
            assert_eq!(crate::def_ids(&s.hand(P2)), vec![THREE.to_string()]);
            assert_eq!(s.unit_at(P2, 1).def_id, TWO);
            assert_eq!(s.unit_at(P2, 3).def_id, FOUR);
            assert!(s.backrow(P2, 1).is_some() && s.backrow(P2, 2).is_some());
        }

        #[test]
        fn r2250001_played_it_pays_9_to_13_credits() {
            let mut s = holding(false, json!({}), json!({ "field": [TWO] }));
            assert_eq!(credits(&s), None);
            let target = s.unit_at(P2, 1);
            s.play(ID, pick::targets(pick::instance(&target)));
            assert!(
                credits(&s).is_some_and(|paid| CREDITS.contains(&paid)),
                "{:?}",
                credits(&s)
            );
        }

        #[test]
        fn r5680002_heavy_water_never_rolls_over_every_resource() {
            crate::register_all();
            let rolling = jackioh_engine::resources::resource_def_ids();
            assert!(!rolling.is_empty());
            assert!(!rolling.contains(&ID.to_string()), "{rolling:?}");
        }

        #[test]
        fn r5680002_a_gain_over_every_resource_never_gives_a_water_of_either_kind() {
            for n in 0..ROLL_SEEDS {
                let seed = format!("spp-heavy-roll-{n}");
                let mut s = crate::weapon_board(&seed, json!({}), json!({}));
                let gain = GainResourcesArgs {
                    count: ROLLS,
                    ..GainResourcesArgs::default()
                };
                crate::run_as(&mut s, gain_resources(gain), P1);
                let gained = resources_in_hand_of(s.state(), P1);
                assert_eq!(gained.len(), ROLLS as usize, "{seed}");
                assert!(
                    gained
                        .iter()
                        .all(|card| card.def_id != ID && card.def_id != WATER),
                    "{seed}: {:?}",
                    crate::def_ids(&gained)
                );
            }
        }

        #[test]
        fn r5680002_no_miner_mk1_to_mk5_ever_gains_a_heavy_water() {
            let mut gained = 0;
            for miner in MINERS {
                for n in 0..ROLL_SEEDS {
                    let seed = format!("spp-heavy-{miner}-{n}");
                    let mut s = crate::weapon_board(&seed, json!({ "field": [miner] }), json!({}));
                    s.activate(miner, json!({ "ability": "mine" }));
                    for card in resources_in_hand_of(s.state(), P1) {
                        assert_ne!(card.def_id, ID, "{seed}");
                        gained += 1;
                    }
                }
            }
            assert!(gained > 0, "the Miners gained nothing");
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn r5683002_it_bounces_the_unit_and_those_beside_it_each_1_more_with_no_cap() {
            let mut s = holding(true, json!({}), json!({ "field": [FOUR, SIX, TWO, THREE] }));
            let target = s.unit_at(P2, 2);
            s.play(ID, pick::targets(pick::instance(&target)));
            for lane in 1..=3 {
                assert!(s.unit(P2, lane).is_none(), "lane {lane}");
            }
            assert_eq!(cost_in_hand(&s, P2, FOUR), 4 + RAISE);
            assert_eq!(cost_in_hand(&s, P2, SIX), 6 + RAISE);
            assert_eq!(cost_in_hand(&s, P2, TWO), 2 + RAISE);
            assert_eq!(s.unit_at(P2, 4).def_id, THREE, "lane 4 is not beside lane 2");
            assert_eq!(s.hand(P2).len(), 3);
        }

        #[test]
        fn r5683002_it_bounces_a_backrow_card_and_those_beside_it_in_its_row() {
            let row = json!([
                face_up(FIELD_SPELL),
                face_up(FIELD_SPELL),
                face_up(FIELD_SPELL),
                face_up(FIELD_SPELL)
            ]);
            let mut s = holding(true, json!({}), json!({ "field": [TWO, THREE], "backrow": row }));
            let target = must(s.backrow(P2, 2), "p2's Field Spell in lane 2");
            s.play(ID, pick::targets(pick::instance(&target)));
            for lane in 1..=3 {
                assert!(s.backrow(P2, lane).is_none(), "backrow lane {lane}");
            }
            assert!(s.backrow(P2, 4).is_some(), "backrow lane 4 is not beside lane 2");
            let held = s.hand(P2);
            assert_eq!(held.len(), 3);
            for card in &held {
                assert_eq!(card.def_id, FIELD_SPELL);
                assert_eq!(
                    jackioh_engine::mana::play_cost(s.state(), card),
                    FIELD_SPELL_COST + RAISE
                );
            }
            assert_eq!(s.unit_at(P2, 1).def_id, TWO, "the unit row is not its row");
            assert_eq!(s.unit_at(P2, 2).def_id, THREE, "the unit row is not its row");
        }

        #[test]
        fn a_unit_target_leaves_the_backrow_and_the_other_side_alone() {
            let backrow = json!([face_up(FIELD_SPELL), face_up(FIELD_SPELL)]);
            let mut s = holding(
                true,
                json!({ "field": [TWO, THREE, FOUR] }),
                json!({ "field": [TWO, THREE, FOUR], "backrow": backrow }),
            );
            let target = s.unit_at(P2, 2);
            s.play(ID, pick::targets(pick::instance(&target)));
            assert_eq!(s.hand(P2).len(), 3);
            assert!(s.backrow(P2, 1).is_some() && s.backrow(P2, 2).is_some());
            for lane in 1..=3 {
                assert!(s.unit(P1, lane).is_some(), "p1's lane {lane}");
            }
        }

        #[test]
        fn r2250001_radiant_played_it_pays_18_to_26_credits() {
            let mut s = holding(true, json!({}), json!({ "field": [TWO] }));
            let target = s.unit_at(P2, 1);
            s.play(ID, pick::targets(pick::instance(&target)));
            assert!(
                credits(&s).is_some_and(|paid| RADIANT_CREDITS.contains(&paid)),
                "{:?}",
                credits(&s)
            );
        }

        #[test]
        fn r5683001_radiant_a_face_down_backrow_card_or_a_hero_is_refused() {
            let trap = json!({ "def": TRAP, "faceUp": false });
            let mut s = holding(true, json!({}), json!({ "field": [TWO], "backrow": [trap] }));
            let set = must(s.backrow(P2, 1), "p2's set Trap");
            s.expect_refused(|s| s.play(ID, pick::targets(pick::instance(&set))));
            s.expect_refused(|s| s.play(ID, pick::targets(pick::hero(P2))));
            assert!(s.backrow(P2, 1).is_some());
            assert_eq!(s.unit_at(P2, 1).def_id, TWO);
            assert_eq!(credits(&s), None);
        }
    }

    #[test]
    fn r5683001_radiant_a_face_down_card_beside_the_pick_stays() {
        let trap = json!({ "def": TRAP, "faceUp": false });
        let mut s = holding(
            true,
            json!({}),
            json!({ "backrow": [face_up(FIELD_SPELL), trap] }),
        );
        let spell = must(s.backrow(P2, 1), "p2's Field Spell");
        s.play(ID, pick::targets(pick::instance(&spell)));
        assert!(s.backrow(P2, 1).is_none());
        assert!(s.backrow(P2, 2).is_some(), "the set Trap stays");
        assert_eq!(crate::def_ids(&s.hand(P2)), [FIELD_SPELL]);
    }
}
