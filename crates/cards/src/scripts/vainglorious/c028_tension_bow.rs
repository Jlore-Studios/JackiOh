//! SPEC §8.16 VG #28 Tension Bow (R5865100, R5865002, R5865217, R5865850). Aura: the first attack its
//! controller declares each turn, a Unit's or the hero's, is a sure crit (`StaticFlags.first_attack_rider`).
//! Radiant: that strike also deals `bonus` (1) more, before the crit doubles it, and the attacker has
//! Trample for the turn.

use jackioh_engine::prelude::*;

pub const ID: &str = "vainglorious-028";

/// The Radiant face's printed `bonus`.
const RADIANT_BONUS: i32 = 1;

fn bow(radiant: bool) -> Script {
    let rider = if radiant {
        FirstAttackRider {
            damage: Some(RADIANT_BONUS),
            crit: Some(true),
            keywords: vec![Keyword::Trample],
            ..FirstAttackRider::default()
        }
    } else {
        FirstAttackRider {
            crit: Some(true),
            ..FirstAttackRider::default()
        }
    };
    Script {
        static_flags: Some(StaticFlags {
            first_attack_rider: Some(rider),
            ..StaticFlags::default()
        }),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: bow(false),
        radiant: bow(true),
    }
}

#[cfg(test)]
mod tests {
    use crate::testing::*;

    use super::ID;

    fn board(radiant: bool) -> Scenario {
        let unit = json!({ "def": VANILLA, "position": "ATK" });
        let mut s = crate::scenario(json!({
            "seed": "tension-bow",
            "p1": { "field": [unit.clone(), unit], "backrow": [{ "def": ID, "radiant": radiant }],
                    "hand": [FILLER], "library": crate::filler(4) },
            "p2": { "hand": [FILLER], "library": crate::filler(4) },
        }));
        for player in [P1, P2] {
            s.state_mut().players[player].auto_end_turn = Some(false);
        }
        s
    }

    fn dealt(s: &mut Scenario, lane: i32) -> i32 {
        let attacker = s.unit_at(P1, lane).id;
        let before = s.state().players[P2].hero.health;
        s.attack(attacker.as_str(), "hero");
        before - s.state().players[P2].hero.health
    }

    fn trample(s: &Scenario, lane: i32) -> bool {
        let unit = s.unit_at(P1, lane);
        has_keyword(
            &jackioh_engine::layers::unit_view(s.state(), &unit).keywords,
            KeywordKind::Trample,
        )
    }

    #[test]
    fn base_the_first_attack_each_turn_crits_and_the_second_does_not() {
        let mut s = board(false);
        assert_eq!(dealt(&mut s, 1), 8);
        assert!(!trample(&s, 1));
        assert_eq!(dealt(&mut s, 2), 4);
    }

    #[test]
    fn base_it_rides_again_next_turn() {
        let mut s = board(false);
        assert_eq!(dealt(&mut s, 1), 8);
        s.end_turn().end_turn();
        assert_eq!(dealt(&mut s, 2), 8);
    }

    #[test]
    fn radiant_the_first_attack_deals_one_more_before_the_doubling_and_tramples() {
        let mut s = board(true);
        assert_eq!(dealt(&mut s, 1), (4 + 1) * 2);
        assert!(trample(&s, 1));
        assert_eq!(dealt(&mut s, 2), 4);
        assert!(!trample(&s, 2));
    }

    #[test]
    fn r5865850_an_upgraded_bonus_moves_the_riders_damage() {
        let mut s = board(true);
        let bow = s.state().players[P1].backrow[0]
            .clone()
            .expect("the bow stands")
            .id;
        step_param(s.card_mut(bow.as_str()), "bonus", 1);
        assert_eq!(dealt(&mut s, 1), (4 + 2) * 2);
    }
}
