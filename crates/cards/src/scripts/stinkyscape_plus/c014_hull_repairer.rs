//! SPEC §8.12 S+ #14 Hull Repairer mk1 (R1420, R3535000, R4334000, R1852000, R62, R767000).
//! Starship Piece is a catalog keyword; Equip was one through v0.6.7k (R4285001): Equipped onto a Unit
//! it fuses into it (R1086), which then takes the End-of-turn trigger and heals itself, the host a Starship
//! Piece only if it was one (R1852001). `heal` restores the declared number, read through `param` on the
//! face the piece fused on (R4334000), so a Radiant piece's copy in a Starship heals 8, while an Equipped
//! piece goes in on no mark (R469) and reads its host's face: 8 on a Radiant host, 4 on a base one; never
//! past full health (§6.3).

use jackioh_engine::prelude::*;

pub const ID: &str = "stinkyscapeplus-014";

fn repairer() -> Script {
    Script {
        end_of_turn: Some(hook(|ctx| {
            vec![heal(json_as(json!({
                "target": { "of": "self" },
                "amount": param(ctx, "health"),
            })))]
        })),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    let base = repairer();
    CardScripts {
        base: base.clone(),
        radiant: base,
    }
}

// S+ #14 Hull Repairer mk1 — SPEC §8.12 row 14 (§6.2, §6.3; R62, R1086, R1852000).
#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::*;

    const HEAL: i32 = 4;
    const RADIANT_HEAL: i32 = 8;

    const HOST: &str = "stand-in (1) 4/30 R8/60";
    const ENEMY: &str = "stand-in (1) 2/30";

    fn board(radiant: bool) -> Scenario {
        weapon_board(
            "s014",
            json!({ "field": [{ "def": ID, "radiant": radiant }] }),
            json!({ "field": [ENEMY] }),
        )
    }

    fn equipped(radiant: bool) -> (Scenario, String) {
        equipped_onto(radiant, radiant)
    }

    fn equipped_onto(piece: bool, host: bool) -> (Scenario, String) {
        let mut s = weapon_board(
            "s014-equip",
            json!({ "hand": [{ "def": ID, "radiant": piece }], "field": [{ "def": HOST, "radiant": host }], "mana": 10 }),
            json!({ "field": [ENEMY] }),
        );
        let host = s.unit_at(P1, 1).id;
        crate::give_equip(&mut s, ID);
        s.play(ID, json!({ "zone": 1, "equip": true }));
        (s, host)
    }

    /// R469, R4334000: the Equip fuse passes no Radiant mark, so the piece reads its host's face, whichever
    /// face the piece itself was: a Radiant piece on a base host heals 4, a base piece on a Radiant host 8.
    #[test]
    fn r4334000_an_equipped_piece_heals_by_its_hosts_face() {
        crate::register_all();
        for (piece, host_face, healed) in [(true, false, HEAL), (false, true, RADIANT_HEAL)] {
            let (mut s, host) = equipped_onto(piece, host_face);
            s.card_mut(host.as_str()).damage = 20;
            s.end_turn();
            assert_eq!(s.card(host.as_str()).damage, 20 - healed, "piece {piece}, host {host_face}");
        }
    }

    mod base {
        use super::*;

        #[test]
        fn r62_it_heals_4_at_the_end_of_its_turn_and_never_past_full() {
            let mut s = board(false);
            s.card_mut(ID).damage = 1;
            s.end_turn();
            assert_eq!(s.card(ID).damage, 0, "healed no more than the damage it had");
            s.expect_stats(ID, json!({ "attack": 1, "health": 4 }));
        }

        #[test]
        fn r62_it_heals_exactly_4_of_a_larger_wound() {
            let (mut s, host) = equipped(false);
            s.card_mut(host.as_str()).damage = HEAL + 3;
            s.end_turn();
            assert_eq!(s.card(host.as_str()).damage, 3);
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn r62_it_heals_8_at_the_end_of_its_turn() {
            let mut s = board(true);
            s.card_mut(ID).damage = 3;
            s.end_turn();
            assert_eq!(s.card(ID).damage, 0);
            s.expect_stats(ID, json!({ "attack": 2, "health": 8 }));
        }

        #[test]
        fn r62_r1086_an_equipped_host_heals_exactly_8() {
            let (mut s, host) = equipped(true);
            s.card_mut(host.as_str()).damage = RADIANT_HEAL + 5;
            s.end_turn();
            assert_eq!(s.card(host.as_str()).damage, 5);
        }
    }
}
