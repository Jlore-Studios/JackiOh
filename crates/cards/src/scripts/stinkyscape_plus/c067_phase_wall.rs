//! SPEC §8.12 S+ #67 Phase Wall (R1420, R3535000, R1878001, R3546002, R3935000, R23, R781001, R5700001,
//! R767000, R8341000). The Walls' shared embiggened text alone (R3555001); Immutable never stops its own text.

use jackioh_engine::prelude::*;

pub const ID: &str = "stinkyscapeplus-067";

pub fn script() -> CardScripts {
    let base = super::c065_thorium_wall::embiggened_wall();
    let radiant = super::c065_thorium_wall::embiggened_wall();
    CardScripts { base, radiant }
}

/// R767000: before Stinkyscape++ Balance Changes VI, four times its face embiggened (R8341000).
pub fn script_before_balance_vi() -> CardScripts {
    let base = super::c065_thorium_wall::embiggened_wall_before_balance_vi();
    let radiant = super::c065_thorium_wall::embiggened_wall_before_balance_vi();
    CardScripts { base, radiant }
}

/// R767000: replays through v0.6.5c, whose Walls' bonus a set or a Buff multiplied (#3935).
pub fn script_v0_6_5c() -> CardScripts {
    let base = super::c065_thorium_wall::embiggened_wall_v0_6_5c();
    let radiant = super::c065_thorium_wall::embiggened_wall_v0_6_5c();
    CardScripts { base, radiant }
}

// S+ #67 Phase Wall — SPEC §8.12 row S+ 67 (R23, R3555001, R3935000).
#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::*;
    use super::super::c065_thorium_wall::fixture;

    #[test]
    fn r8341000_r5700001_embiggened_it_is_giga_at_5_25_radiant_10_50() {
        for radiant in [false, true] {
            let mut s = weapon_board(
                &format!("s67-embiggened-{radiant}"),
                json!({ "hand": [card_spec(ID, radiant)], "mana": 10 }),
                json!({}),
            );
            s.play(ID, json!({ "zone": 1, "embiggen": true }));
            assert_eq!(s.card(ID).giga, Some(true), "radiant {radiant}");
            let (attack, health) = if radiant { (10, 50) } else { (5, 25) };
            s.expect_stats(ID, json!({ "attack": attack, "maxHealth": health }));
        }
    }

    #[test]
    fn r3555001_r5700001_normal_it_is_1_5_radiant_2_10() {
        for radiant in [false, true] {
            let mut s = weapon_board(
                &format!("s67-normal-{radiant}"),
                json!({ "hand": [card_spec(ID, radiant)], "mana": 10 }),
                json!({}),
            );
            s.play(ID, json!({ "zone": 1 }));
            assert_eq!(s.card(ID).giga, None, "radiant {radiant}");
            let (attack, health) = if radiant { (2, 10) } else { (1, 5) };
            s.expect_stats(ID, json!({ "attack": attack, "maxHealth": health }));
        }
    }

    #[test]
    fn immune_to_spells_no_spell_reaches_it() {
        for radiant in [false, true] {
            let s = weapon_board(
                "s67",
                json!({ "field": [card_spec(ID, radiant)], "hand": ["stand-in (0) Spell"] }),
                json!({}),
            );
            let card = s.unit_at(P1, 1);
            let spell = s.card("stand-in (0) Spell").clone();
            assert!(immune_to_spells(s.state(), &card), "radiant {radiant}");
            assert!(spell_cannot_reach(s.state(), Some(&spell), &card), "radiant {radiant}");
        }
    }

    #[test]
    fn r3935000_phase_wall_still_refuses_a_set() {
        for radiant in [false, true] {
            let mut s = fixture::embiggened(ID, radiant, &format!("s67-set-{radiant}"));
            fixture::set_all(&mut s, 3, 3);
            let (attack, health) = if radiant { (10, 50) } else { (5, 25) };
            s.expect_stats(ID, json!({ "attack": attack, "maxHealth": health }));
        }
    }

    #[test]
    fn r3935000_a_buff_counts_once() {
        for radiant in [false, true] {
            let mut s = fixture::embiggened(ID, radiant, &format!("s67-buff-{radiant}"));
            fixture::tune(&mut s, ID, json!({ "health": 5 }));
            let (attack, health) = if radiant { (10, 55) } else { (5, 30) };
            s.expect_stats(ID, json!({ "attack": attack, "maxHealth": health }));
        }
    }

    #[test]
    fn cant_attack() {
        for radiant in [false, true] {
            let mut s = weapon_board(
                &format!("s67-cant-{radiant}"),
                json!({ "field": [card_spec(ID, radiant)] }),
                json!({ "field": [VANILLA] }),
            );
            let wall = s.unit_at(P2, 1).id;
            s.expect_refused(|s| s.attack(ID, wall.as_str()));
        }
    }
}
