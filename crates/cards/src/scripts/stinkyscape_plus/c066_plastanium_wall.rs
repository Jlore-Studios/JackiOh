//! SPEC §8.12 S+ #66 Plastanium Wall (R1420, R3535000, R3555001, R5700009, R1878001, R3546002, R3935000, R8341000).
//! The Walls' shared embiggened text plus S+ #13's end of turn (R62): `grant_keyword` Divine Shield on
//! itself, which restores a spent shield and does nothing to a standing one (§6.1); embiggened, also
//! when it survives an attack (S #38's, R1026).

use jackioh_engine::prelude::*;

pub const ID: &str = "stinkyscapeplus-066";

fn shield() -> Vec<Effect> {
    vec![grant_keyword(json_as(json!({
        "target": { "of": "self" },
        "keyword": { "kind": "Divine Shield" },
    })))]
}

fn embiggened(ctx: &EffectContext<'_>) -> bool {
    ctx.live_self().is_some_and(|me| me.embiggened == Some(true))
}

pub(crate) fn plastanium_wall(text: Script, survives: bool) -> Script {
    Script {
        end_of_turn: Some(hook(|_ctx| shield())),
        after_attack: survives.then(|| {
            hook(|ctx| {
                let survived = after_attack_of(ctx).is_some_and(|facts| facts.survived);
                if survived && embiggened(ctx) { shield() } else { vec![] }
            })
        }),
        after_attacked: survives.then(|| {
            hook(|ctx| if !ctx.data.contains_key(SELF_KEY) && embiggened(ctx) { shield() } else { vec![] })
        }),
        ..text
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: plastanium_wall(super::c065_thorium_wall::embiggened_wall(), true),
        radiant: plastanium_wall(super::c065_thorium_wall::embiggened_wall(), true),
    }
}

/// R767000: before Stinkyscape++ Balance Changes VI, four times its face embiggened (R8341000).
pub fn script_before_balance_vi() -> CardScripts {
    CardScripts {
        base: plastanium_wall(super::c065_thorium_wall::embiggened_wall_before_balance_vi(), true),
        radiant: plastanium_wall(super::c065_thorium_wall::embiggened_wall_before_balance_vi(), true),
    }
}

/// R767000: replays through v0.6.5c, whose Walls' bonus a set or a Buff multiplied (#3935).
pub fn script_v0_6_5c() -> CardScripts {
    CardScripts {
        base: plastanium_wall(super::c065_thorium_wall::embiggened_wall_v0_6_5c(), false),
        radiant: plastanium_wall(super::c065_thorium_wall::embiggened_wall_v0_6_5c(), false),
    }
}

// S+ #66 Plastanium Wall — SPEC §8.12 row S+ 66 (R62, R3555001, R3935000).
#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::*;

    const TOUGH: &str = "stand-in (1) 2/30";

    fn shielded(s: &Scenario, id: &str) -> bool {
        s.stats(id).keywords.iter().any(|keyword| keyword.kind() == KeywordKind::DivineShield)
    }

    fn standing(radiant: bool, seed: &str) -> Scenario {
        weapon_board(
            seed,
            json!({ "field": [card_spec(ID, radiant)] }),
            json!({ "field": [TOUGH] }),
        )
    }

    #[test]
    fn r3935000_a_set_stands_at_the_stats_it_sets() {
        super::super::c065_thorium_wall::fixture::assert_a_set_stands_at_its_stats(ID);
    }

    #[test]
    fn r3935000_a_buff_counts_once() {
        super::super::c065_thorium_wall::fixture::assert_a_buff_counts_once(ID, [4, 8]);
    }

    fn shielded_after_a_hit(radiant: bool, embiggen: bool) -> bool {
        let mut s = weapon_board(
            &format!("s66-survives-{radiant}-{embiggen}"),
            json!({ "hand": [card_spec(ID, radiant)], "mana": 10 }),
            json!({ "field": [TOUGH] }),
        );
        s.play(ID, json!({ "zone": 1, "embiggen": embiggen }));
        s.end_turn();
        assert!(shielded(&s, ID));
        let attacker = s.unit_at(P2, 1).id;
        s.attack(attacker.as_str(), ID);
        s.expect_in_zone(ID, "field");
        shielded(&s, ID)
    }

    #[test]
    fn r5700009_embiggened_it_gains_divine_shield_whenever_it_survives_an_attack() {
        for radiant in [false, true] {
            assert!(shielded_after_a_hit(radiant, true), "radiant {radiant}");
            assert!(!shielded_after_a_hit(radiant, false), "radiant {radiant}: the hit spent it");
        }
        crate::under_kept(ID, crate::history::plastanium_wall_before_5700(), || {
            assert!(!shielded_after_a_hit(false, true), "not before #5700");
        });
    }

    #[test]
    fn r62_the_opponents_end_of_turn_never_restores_a_spent_shield() {
        crate::register_all();
        for radiant in [false, true] {
            let mut s = standing(radiant, "s66-p2-end");
            s.end_turn();
            assert!(shielded(&s, ID), "radiant {radiant}: its own end shielded it");
            let attacker = s.unit_at(P2, 1).id;
            s.attack(attacker.as_str(), ID);
            assert!(!shielded(&s, ID), "radiant {radiant}: the hit spent the shield");
            s.end_turn();
            assert_eq!(s.state().active, P1);
            assert!(!shielded(&s, ID), "radiant {radiant}: p2's end leaves the shield spent");
        }
    }

    mod base {
        use super::*;

        #[test]
        fn r62_it_gains_divine_shield_at_its_end_of_turn() {
            let mut s = standing(false, "s66-base");
            assert!(!shielded(&s, ID));
            s.end_turn();
            assert!(shielded(&s, ID));
        }

        #[test]
        fn r62_it_regains_a_spent_shield() {
            let mut s = standing(false, "s66-regain");
            s.end_turn();
            assert!(shielded(&s, ID));
            // P2's turn: their unit hits the wall and spends the shield.
            let attacker = s.unit_at(P2, 1).id;
            s.attack(attacker.as_str(), ID);
            assert!(!shielded(&s, ID), "the hit spent the shield");
            next_turn_of(&mut s, P1);
            s.end_turn();
            assert!(shielded(&s, ID), "the end of turn gave it back");
        }

        #[test]
        fn r3555001_r8341000_embiggened_it_is_giga_at_0_20() {
            let mut s = weapon_board(
                "s66-embiggened",
                json!({ "hand": [ID], "mana": 10 }),
                json!({}),
            );
            s.play(ID, json!({ "zone": 1, "embiggen": true }));
            assert_eq!(s.card(ID).giga, Some(true));
            s.expect_stats(ID, json!({ "attack": 0, "maxHealth": 20 }));
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn r62_it_gains_divine_shield_at_its_end_of_turn() {
            let mut s = standing(true, "s66-radiant");
            assert!(!shielded(&s, ID));
            s.end_turn();
            assert!(shielded(&s, ID));
        }

        #[test]
        fn r3555001_r8341000_embiggened_it_is_giga_at_0_40() {
            let mut s = weapon_board(
                "s66-radiant-embiggened",
                json!({ "hand": [card_spec(ID, true)], "mana": 10 }),
                json!({}),
            );
            s.play(ID, json!({ "zone": 1, "embiggen": true }));
            assert_eq!(s.card(ID).giga, Some(true));
            s.expect_stats(ID, json!({ "attack": 0, "maxHealth": 40 }));
            assert_eq!(s.stats(ID).armor, 2);
        }
    }
}
