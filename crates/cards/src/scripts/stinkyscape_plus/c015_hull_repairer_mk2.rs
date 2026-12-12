//! SPEC §8.12 S+ #15 Hull Repairer mk2 (R1420, R3535000, R1852000, R62, R2261001, R767000, R5691005,
//! R4334000). Starship Piece is a catalog keyword; Equip was one through v0.6.7k (R4285001): Equipped onto a
//! Unit it fuses into it (R1086), which then takes the End-of-turn trigger, the host a Starship Piece only if
//! it was one (R1852001). The heal is `heal` with `toFull` (as C #19 Midrange Menace's); the Radiant face
//! then `buff`s its health alone, which raises current and maximum health together (as S+ #47 Plastanium's),
//! in the text's order.

use jackioh_engine::prelude::*;

pub const ID: &str = "stinkyscapeplus-015";

fn heal_to_full() -> Effect {
    heal(json_as(json!({ "target": { "of": "self" }, "toFull": true })))
}

pub fn script() -> CardScripts {
    CardScripts {
        base: Script {
            end_of_turn: Some(hook(|_ctx| vec![heal_to_full()])),
            ..Script::default()
        },
        radiant: Script {
            end_of_turn: Some(hook(|ctx| {
                vec![
                    heal_to_full(),
                    buff(json_as(json!({ "target": { "of": "self" }, "health": param(&*ctx, "health") }))),
                ]
            })),
            ..Script::default()
        },
    }
}

// S+ #15 Hull Repairer mk2 — SPEC §8.12 row 15 (§6.2, §6.3; R62, R1086, R1852000).
#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::*;

    /// 8 (Radiant 16) since issue #5691 (R5691005).
    const HEALTH: i32 = 8;
    const RADIANT_HEALTH: i32 = 16;
    const MAX_HEALTH_GAIN: i32 = 2;
    const HOST: &str = "stand-in (1) 4/30 R8/60";
    const ENEMY: &str = "stand-in (1) 2/30";

    fn board(radiant: bool) -> Scenario {
        weapon_board(
            "s015",
            json!({ "field": [{ "def": ID, "radiant": radiant }] }),
            json!({ "field": [ENEMY] }),
        )
    }

    fn equipped(radiant: bool) -> (Scenario, String) {
        equipped_onto(radiant, radiant)
    }

    fn equipped_onto(piece: bool, host: bool) -> (Scenario, String) {
        let mut s = weapon_board(
            "s015-equip",
            json!({ "hand": [{ "def": ID, "radiant": piece }], "field": [{ "def": HOST, "radiant": host }], "mana": 10 }),
            json!({ "field": [ENEMY] }),
        );
        let host = s.unit_at(P1, 1).id;
        crate::give_equip(&mut s, ID);
        s.play(ID, json!({ "zone": 1, "equip": true }));
        (s, host)
    }

    /// R469, R4334000: the Equip fuse passes no Radiant mark, so the piece runs its host's face, whichever
    /// face the piece itself was: a Radiant piece on a base host gains no max health, a base piece on a
    /// Radiant host gains 2.
    #[test]
    fn r4334000_an_equipped_piece_runs_its_hosts_face() {
        crate::register_all();
        for (piece, host_face, gain) in [(true, false, 0), (false, true, MAX_HEALTH_GAIN)] {
            let (mut s, host) = equipped_onto(piece, host_face);
            let max = s.stats(host.as_str()).max_health;
            s.card_mut(host.as_str()).damage = 20;
            s.end_turn();
            let max = max + gain;
            s.expect_stats(host.as_str(), json!({ "health": max, "maxHealth": max }));
        }
    }

    mod base {
        use super::*;

        #[test]
        fn r62_it_heals_to_full_at_the_end_of_its_turn_and_gains_no_max_health() {
            let mut s = board(false);
            s.card_mut(ID).damage = 3;
            s.end_turn();
            assert_eq!(s.card(ID).damage, 0);
            s.expect_stats(ID, json!({ "attack": 1, "health": HEALTH, "maxHealth": HEALTH }));
        }

        #[test]
        fn r62_r1086_an_equipped_host_heals_to_full() {
            let (mut s, host) = equipped(false);
            let max = s.stats(host.as_str()).max_health;
            s.card_mut(host.as_str()).damage = 25;
            s.end_turn();
            s.expect_stats(host.as_str(), json!({ "health": max, "maxHealth": max }));
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn r62_it_heals_to_full_and_gains_2_max_health_each_end_of_turn() {
            let mut s = board(true);
            s.card_mut(ID).damage = 5;
            s.end_turn();
            let max = RADIANT_HEALTH + MAX_HEALTH_GAIN;
            s.expect_stats(ID, json!({ "health": max, "maxHealth": max }));
            s.end_turn();
            s.end_turn();
            let max = max + MAX_HEALTH_GAIN;
            s.expect_stats(ID, json!({ "health": max, "maxHealth": max }));
        }

        #[test]
        fn r62_r1086_an_equipped_host_heals_to_full_and_gains_2_max_health() {
            let (mut s, host) = equipped(true);
            let max = s.stats(host.as_str()).max_health + MAX_HEALTH_GAIN;
            s.card_mut(host.as_str()).damage = 25;
            s.end_turn();
            s.expect_stats(host.as_str(), json!({ "health": max, "maxHealth": max }));
        }
    }
}
