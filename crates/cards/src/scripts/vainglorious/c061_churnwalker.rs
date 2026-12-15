//! SPEC §8.16 VG #61 Churnwalker (R5865100, R5865211, R5865212, R3554007). Armor 2 (Radiant 4) is catalog
//! data. Aura while it acts: every enemy Unit is chained (`StaticFlags.chains_enemies`), so a hit on one is
//! dealt to each other enemy Unit too (Radiant: twice it); every Unit on its side is chained
//! (`StaticFlags.chains_allies`), so a hit on one is split among them, rounded down (Radiant: the Armored
//! ones are fed their Armor first, then the rest is split evenly).

use jackioh_engine::prelude::*;

pub const ID: &str = "vainglorious-061";

/// What a chained enemy takes, in hits: once, Radiant twice.
const ECHO: i32 = 1;
const RADIANT_ECHO: i32 = 2;

fn churn(radiant: bool) -> Script {
    Script {
        static_flags: Some(StaticFlags {
            chains_enemies: Some(if radiant { RADIANT_ECHO } else { ECHO }),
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
        base: churn(false),
        radiant: churn(true),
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
    fn base_a_hit_on_one_enemy_is_dealt_to_every_other_enemy() {
        let mut s = board(false, json!([]), json!([BIG, BIG, BIG]));
        let first = s.unit_at(P2, 1).id;
        hit(&mut s, first.as_str(), 3);
        assert_eq!([1, 2, 3].map(|lane| damage_at(&s, P2, lane)), [3, 3, 3]);
    }

    #[test]
    fn radiant_every_other_enemy_takes_twice_the_hit() {
        let mut s = board(true, json!([]), json!([BIG, BIG, BIG]));
        let middle = s.unit_at(P2, 2).id;
        hit(&mut s, middle.as_str(), 3);
        assert_eq!([1, 2, 3].map(|lane| damage_at(&s, P2, lane)), [6, 3, 6]);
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
        // Radiant Churnwalker (Armor 4) and the Armor 5 ally take their Armor first: 21 left, 7 each.
        let mut s = board(true, json!([BIG, ARMORED]), json!([]));
        let ally = s.unit_at(P1, 1).id;
        hit(&mut s, ally.as_str(), 30);
        let rest = (30 - 4 - 5) / 3;
        assert_eq!(damage_at(&s, P1, 1), rest);
        assert_eq!(damage_at(&s, P1, 2), rest);
        assert_eq!(damage_at(&s, P1, 5), rest);
    }
}
