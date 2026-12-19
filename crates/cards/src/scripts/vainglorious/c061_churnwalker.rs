//! SPEC §8.16 VG #61 Churnwalker (R5865100, R5865211, R5865212, R3554007, R8389007, R767000). Aura while it
//! acts: a hit on one enemy Unit is dealt again (Radiant: twice over), split among every enemy Unit, the hit
//! one included, rounded down (R8389007, `spreadsEnemies`); a hit on a Unit on its side is split among them,
//! rounded down (Radiant: the Armored ones fed their Armor first, the rest split evenly).
//! `script_before_balance_vg_i` keeps the echo to each other enemy (`chainsEnemies`, R5865211) for replays.

use jackioh_engine::prelude::*;

pub const ID: &str = "vainglorious-061";

/// What the chained enemies share, in hits: once, Radiant twice (before issue #8389: what each other takes).
const ECHO: i32 = 1;
const RADIANT_ECHO: i32 = 2;

/// `spread`: issue #8389's split of the hit among them all (R8389007), else the echo to each other.
fn churn(radiant: bool, spread: bool) -> Script {
    let times = if radiant { RADIANT_ECHO } else { ECHO };
    Script {
        static_flags: Some(StaticFlags {
            chains_enemies: (!spread).then_some(times),
            spreads_enemies: spread.then_some(times),
            chains_allies: Some(if radiant {
                AllySplit::ArmorFirst
            } else {
                AllySplit::Even
            }),
            ..StaticFlags::default()
        }),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: churn(false, true),
        radiant: churn(true, true),
    }
}

/// R767000: before Vainglorious Balance Changes I (issue #8389), each other enemy took the hit again.
pub fn script_before_balance_vg_i() -> CardScripts {
    CardScripts {
        base: churn(false, false),
        radiant: churn(true, false),
    }
}

#[cfg(test)]
mod tests {
    use crate::testing::*;

    use super::ID;

    const BIG: &str = "stand-in (1) 0/20";
    const ARMORED: &str = "stand-in (0) 1/30 Armor 5";

    fn board(radiant: bool, mine: Value, theirs: Value) -> Scenario {
        let atk = |list: Value| -> Value {
            Value::Array(
                list.as_array()
                    .cloned()
                    .unwrap_or_default()
                    .into_iter()
                    .map(|def| json!({ "def": def, "position": "ATK" }))
                    .collect(),
            )
        };
        let mut field = vec![json!({ "def": ID, "radiant": radiant, "position": "ATK", "lane": 5 })];
        field.extend(atk(mine).as_array().cloned().unwrap_or_default());
        let mut s = crate::scenario(json!({
            "seed": "churnwalker",
            "p1": { "field": field, "hand": [FILLER], "library": crate::filler(4) },
            "p2": { "field": atk(theirs), "hand": [FILLER], "library": crate::filler(4) },
        }));
        for player in [P1, P2] {
            s.state_mut().players[player].auto_end_turn = Some(false);
        }
        s
    }

    fn hit(s: &mut Scenario, id: &str, amount: i32) {
        let effect = jackioh_engine::effects::damage(json_as(json!({
            "to": { "of": "instance", "instanceId": id },
            "amount": amount,
        })));
        run_as(s, effect, P2);
    }

    fn damage_at(s: &Scenario, player: PlayerId, lane: i32) -> i32 {
        s.unit_at(player, lane).damage
    }

    #[test]
    fn r8389007_base_a_hit_on_one_enemy_is_dealt_again_split_among_them_all() {
        // 3 on the first, then 3 more split three ways: 1 each, the first's included.
        let mut s = board(false, json!([]), json!([BIG, BIG, BIG]));
        let first = s.unit_at(P2, 1).id;
        hit(&mut s, first.as_str(), 3);
        assert_eq!([1, 2, 3].map(|lane| damage_at(&s, P2, lane)), [4, 1, 1]);
    }

    #[test]
    fn r8389007_radiant_twice_the_hit_is_split_among_them_all() {
        // 3 on the middle one, then 6 split three ways: 2 each.
        let mut s = board(true, json!([]), json!([BIG, BIG, BIG]));
        let middle = s.unit_at(P2, 2).id;
        hit(&mut s, middle.as_str(), 3);
        assert_eq!([1, 2, 3].map(|lane| damage_at(&s, P2, lane)), [2, 5, 2]);
    }

    #[test]
    fn r8389007_the_split_rounds_down() {
        // 4 on the first, then 4 split three ways: 1 each, rounded down.
        let mut s = board(false, json!([]), json!([BIG, BIG, BIG]));
        let first = s.unit_at(P2, 1).id;
        hit(&mut s, first.as_str(), 4);
        assert_eq!([1, 2, 3].map(|lane| damage_at(&s, P2, lane)), [5, 1, 1]);
    }

    #[test]
    fn base_a_hit_on_an_ally_is_split_evenly_rounded_down() {
        // Churnwalker (Armor 2) and two allies: 10 split three ways is 3 each, Armor taking 2 of its own.
        let mut s = board(false, json!([BIG, BIG]), json!([]));
        let ally = s.unit_at(P1, 1).id;
        hit(&mut s, ally.as_str(), 10);
        assert_eq!([1, 2].map(|lane| damage_at(&s, P1, lane)), [3, 3]);
        assert_eq!(damage_at(&s, P1, 5), 1);
    }

    #[test]
    fn radiant_the_armored_allies_are_fed_their_armor_first() {
        // Radiant Churnwalker (Armor 4) and the Armor 5 ally take their Armor first: 20 left, 6 each.
        let mut s = board(true, json!([BIG, ARMORED]), json!([]));
        let ally = s.unit_at(P1, 1).id;
        hit(&mut s, ally.as_str(), 29);
        let rest = (29 - 4 - 5) / 3;
        assert_eq!(damage_at(&s, P1, 1), rest);
        assert_eq!(damage_at(&s, P1, 2), rest);
        assert_eq!(damage_at(&s, P1, 5), rest);
    }
}
