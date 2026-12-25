//! SPEC §8.14 FvH #16.2 Living Travertine (R5235000, R386, R5382010, R767000, R5235002, R7372001).
//! A self-aura read live (§10.4 layer 5): +x Attack and Armor x (§6.1 Armor X), x = min(`cap`,
//! `float_last_turn`) of its controller (R5237002: mana left unspent at the cleanup of their last ended
//! turn, 0 before any; R1563000's Float), Radiant three times it before the cap. At x 0 it has no Armor.
//! R7186000: entering a game that held no Felinors card, it still reads the Float before it.

use jackioh_engine::prelude::*;

pub const ID: &str = "felinorsvshumans-016-2";

/// A printed word, a term of the formula (R1748003).
const THRICE: i32 = 3;

fn golem(times: i32) -> Script {
    Script {
        aura: Some(aura_hook(move |ctx| {
            let cap = param(&ctx, "cap");
            let x = float_last_turn(ctx.state, ctx.self_.controller)
                .saturating_mul(param_or(&ctx, "floatTimes", times))
                .min(cap)
                .max(0);
            if x == 0 {
                return Vec::new();
            }
            let me = ctx.self_.id.clone();
            vec![AuraEntry {
                applies: Box::new(move |unit: &CardInstance| unit.id == me),
                mod_: StatMod {
                    attack: Some(x),
                    keywords: Some(vec![Keyword::Armor { n: x }]),
                    ..StatMod::default()
                },
            }]
        })),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: golem(1),
        radiant: golem(THRICE),
    }
}

#[cfg(test)]
mod tests {
    use super::ID;
    use crate::testing::*;

    const ATTACKER: &str = "stand-in (1) 4/4";

    /// p1's Golem out with `mana` to leave unspent; p2's 4/4 across.
    fn golem_board(seed: &str, radiant: bool, mana: i32) -> Scenario {
        weapon_board(
            seed,
            json!({ "field": [card_spec(ID, radiant)], "hand": [FILLER], "mana": mana }),
            json!({ "field": [ATTACKER], "hand": [FILLER] }),
        )
    }

    /// Health stays the printed 5.
    fn attack_and_armor(s: &mut Scenario) -> (i32, i32) {
        s.expect_stats(ID, json!({ "health": 5, "maxHealth": 5 }));
        let view = s.stats(ID);
        (view.attack, view.armor)
    }

    mod base {
        use super::*;

        #[test]
        fn r5237002_before_any_turn_has_ended_it_is_a_0_5_without_armor() {
            let mut s = golem_board("fvh016-2-none", false, 3);
            assert_eq!(attack_and_armor(&mut s), (0, 0));
        }

        #[test]
        fn r5237002_attack_and_armor_are_your_float_last_turn_read_live() {
            let mut s = golem_board("fvh016-2-float", false, 3);
            s.end_turn();
            assert_eq!(attack_and_armor(&mut s), (3, 3));
            // It holds through p1's next turn, until that turn's end writes the new one.
            next_turn_of(&mut s, P1);
            assert_eq!(attack_and_armor(&mut s), (3, 3));
            s.end_turn();
            assert_eq!(attack_and_armor(&mut s), (MAX_MANA, MAX_MANA));
        }

        #[test]
        fn r7186000_a_golem_entering_a_game_with_no_felinors_card_reads_its_controllers_last_float() {
            let mut s = weapon_board(
                "fvh016-2-late",
                json!({ "hand": [FILLER], "mana": 3 }),
                json!({ "field": [ATTACKER], "hand": [FILLER] }),
            );
            s.end_turn();
            assert!(!jackioh_engine::recursion_log::fvh_kept(s.state()), "no Felinors card yet");
            // On p2's turn, as a cross-set generator would bring it.
            let summon = jackioh_engine::effects::summon(json_as(json!({ "defId": ID })));
            run_as(&mut s, summon, P1);
            assert_eq!(attack_and_armor(&mut s), (3, 3));
            next_turn_of(&mut s, P1);
            assert_eq!(attack_and_armor(&mut s), (3, 3), "through p1's next turn");
        }

        #[test]
        fn its_armor_takes_x_off_each_hit() {
            let mut s = golem_board("fvh016-2-armor", false, 3);
            s.end_turn();
            s.attack(ATTACKER, ID);
            // 4 less Armor 3.
            s.expect_stats(ID, json!({ "health": 4 }));
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn r5237002_three_times_your_float_last_turn() {
            let mut s = golem_board("fvh016-2-thrice", true, 3);
            s.end_turn();
            assert_eq!(attack_and_armor(&mut s), (9, 9));
        }

        #[test]
        fn the_cap_applies_after_the_three_times() {
            let mut s = golem_board("fvh016-2-cap", true, 6);
            s.end_turn();
            // 18 capped at 10.
            assert_eq!(attack_and_armor(&mut s), (10, 10));
        }

        #[test]
        fn r386_the_cap_moves_with_a_nerf() {
            let mut s = golem_board("fvh016-2-nerf", true, 6);
            assert_eq!(crate::degrade_number(&mut s, ID, "cap"), 8);
            s.end_turn();
            assert_eq!(attack_and_armor(&mut s), (8, 8));
        }
    }
}
