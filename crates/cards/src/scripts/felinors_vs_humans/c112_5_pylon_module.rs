//! FvH #112.5 Pylon Module (SPEC §8.14 row 112.5; §10.4, R1081000, R5700001, R386).
//! Aura (§10.4): every other Unit its controller has on the field (the backrow too, R1081000) has
//! +`buff`/+`buff`, as TG #3's. Fused, it runs as the fused card (`fused_aura`), so "other" is every Unit
//! but the fused card.

use jackioh_engine::prelude::*;

pub const ID: &str = "felinorsvshumans-112-5";

/// The declared "+{buff}/+{buff}" (`params`).
const BUFF_KEY: &str = "buff";

fn pylon() -> Script {
    Script {
        aura: Some(aura_hook(|ctx| {
            let amount = param(&ctx, BUFF_KEY);
            vec![AuraEntry {
                applies: Box::new(move |unit: &CardInstance| {
                    unit.controller == ctx.self_.controller
                        && in_units_row_or_standing(ctx.state, unit)
                        && unit.id != ctx.self_.id
                }),
                mod_: StatMod {
                    attack: Some(amount),
                    max_health: Some(amount),
                    ..StatMod::default()
                },
            }]
        })),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    // Same script: the Radiant face's 2 is its declared `buff`, which `param` reads.
    let base = pylon();
    let radiant = base.clone();
    CardScripts { base, radiant }
}

#[cfg(test)]
mod tests {
    use crate::testing::*;

    use super::ID;
    use crate::scripts::felinors_vs_humans::c112_jilliax_deluxe::tests::fused_with;

    const BODY: &str = "stand-in (1) 3/3";
    /// FvH #112.4 Starpiece Module, the other module fused in.
    const STARPIECE: &str = "felinorsvshumans-112-4";

    fn board(radiant: bool) -> Scenario {
        scenario(json!({
            "p1": { "hand": ["core-005"], "field": [{ "def": ID, "lane": 1, "radiant": radiant }, { "def": BODY, "lane": 2 }] },
            "p2": { "hand": ["core-005"], "field": [{ "def": BODY, "lane": 1 }] },
        }))
    }

    fn stats_at(s: &Scenario, player: PlayerId, lane: i32) -> (i32, i32) {
        let view = s.stats(s.unit_at(player, lane).id.as_str());
        (view.attack, view.health)
    }

    fn powers(radiant: bool, buff: i32, own: (i32, i32)) {
        let s = board(radiant);
        assert_eq!(stats_at(&s, P1, 2), (3 + buff, 3 + buff), "your other Unit");
        assert_eq!(stats_at(&s, P2, 1), (3, 3), "an enemy Unit");
        assert_eq!(stats_at(&s, P1, 1), own, "the Pylon itself");
    }

    /// Fused into FvH #112 Jilliax Deluxe for X 3 beside Starpiece Module: the fused card's other Units have
    /// +`buff`/+`buff`, the fused card none (`fused_aura`), the enemy's none.
    fn fused_it_powers_every_other_unit(radiant: bool, buff: i32, fused_stats: (i32, i32)) {
        let mut s = fused_with(&format!("pylon-fused-{radiant}"), radiant, 3, ID, STARPIECE);
        for player in [P1, P2] {
            run_as(
                &mut s,
                jackioh_engine::effects::summon(json_as(json!({ "defId": BODY }))),
                player,
            );
        }
        assert_eq!(
            stats_at(&s, P1, 1),
            fused_stats,
            "the fused card: Jilliax, Pylon and Starpiece summed, unbuffed"
        );
        assert_eq!(stats_at(&s, P1, 2), (3 + buff, 3 + buff), "your other Unit");
        assert_eq!(stats_at(&s, P2, 1), (3, 3), "an enemy Unit");
    }

    mod base {
        use super::*;

        #[test]
        fn fused_into_jilliax_your_other_units_have_plus_1_plus_1() {
            // 0/1 + Pylon 2/3 + Starpiece 2/2.
            fused_it_powers_every_other_unit(false, 1, (4, 6));
        }

        #[test]
        fn r5700001_s10_4_your_other_units_have_plus_1_plus_1_it_is_2_3() {
            powers(false, 1, (2, 3));
        }

        #[test]
        fn r386_a_buff_of_the_number_raises_the_aura() {
            let mut s = board(false);
            step_param(s.card_mut(ID), "buff", 1);
            assert_eq!(stats_at(&s, P1, 2), (5, 5));
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn fused_into_jilliax_your_other_units_have_plus_2_plus_2() {
            // 0/1 + Radiant Pylon 4/6 + Radiant Starpiece 4/4.
            fused_it_powers_every_other_unit(true, 2, (8, 11));
        }

        #[test]
        fn r5700001_s10_4_your_other_units_have_plus_2_plus_2_it_is_4_6() {
            powers(true, 2, (4, 6));
        }
    }
}
