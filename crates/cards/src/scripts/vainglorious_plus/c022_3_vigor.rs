//! SPEC §8.19 VG+ #22.3 Vigor (R9663000, R9663010, R7781002). Its aura is `StaticFlags.takes_friendly_damage`: the
//! damage another friendly Unit would take, read once Armor, shields and the rest are settled, is prevented and
//! gained as Attack and Health, `multiple` times. In hand it costs `step` less at each of its holder's turn ends
//! (`cheapens_in_hand`). Trample and Lifesteal are catalog data.

use jackioh_engine::prelude::*;

use super::c022_the_otherworlds_champions::cheapens_in_hand;

pub const ID: &str = "vaingloriousplus-022-3";

/// Each face's printed `multiple`, which the flag carries and a Tune moves.
const MULTIPLE: [i32; 2] = [1, 2];

fn vigor(multiple: i32) -> Script {
    Script {
        static_flags: Some(StaticFlags {
            takes_friendly_damage: Some(multiple),
            ..StaticFlags::default()
        }),
        hand_triggers: vec![cheapens_in_hand("vigor-cheapens")],
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    let [base, radiant] = MULTIPLE;
    CardScripts {
        base: vigor(base),
        radiant: vigor(radiant),
    }
}

#[cfg(test)]
mod tests {
    use super::ID;
    use crate::scripts::vainglorious_plus::c022_the_otherworlds_champions::proof::*;
    use crate::testing::*;

    const BODY: &str = "stand-in (1) 2/5";
    const ARMORED: &str = "stand-in (1) 2/5 Armor 2";

    /// p1's turn: `mine` against p2's Vigor in lane 1 beside `ward` in lane 2.
    fn table(radiant: bool, mine: &str, ward: &str) -> Scenario {
        let mut s = scenario(json!({
            "p1": { "field": [{ "def": mine, "lane": 2 }], "hand": [FILLER], "library": filler(4) },
            "p2": {
                "field": [{ "def": ID, "radiant": radiant, "lane": 1 }, { "def": ward, "lane": 2 }],
                "hand": [FILLER],
                "library": filler(4),
            },
        }));
        s.state_mut().players[P1].auto_end_turn = Some(false);
        s
    }

    fn gained(s: &Scenario) -> (i32, i32) {
        let buffs = s.card(ID).buffs;
        (buffs.attack, buffs.health)
    }

    fn takes_a_friends_damage(radiant: bool, times: i32) {
        let mut s = table(radiant, "stand-in (1) 9/9", ARMORED);
        let (hitter, ward) = (s.unit_at(P1, 2).id, s.unit_at(P2, 2).id);
        s.attack(hitter.as_str(), ward.as_str());
        assert_eq!(s.card(ward.as_str()).damage, 0, "prevented, lethal or not");
        assert_eq!(gained(&s), (7 * times, 7 * times), "9 less its Armor 2");
        assert_eq!(s.card(hitter.as_str()).damage, 2, "the ward still strikes back");
        let hits = s.last_events_of("damage").len();
        assert_eq!(hits, 1, "the prevented hit is no damage event");
    }

    #[test]
    fn r9663010_base_it_takes_a_friends_damage_past_armor_as_stats() {
        takes_a_friends_damage(false, 1);
    }

    #[test]
    fn r9663010_radiant_it_gains_twice_the_damage() {
        takes_a_friends_damage(true, 2);
    }

    #[test]
    fn r9663010_its_own_damage_is_its_own() {
        let mut s = table(false, "stand-in (1) 4/9", BODY);
        let hitter = s.unit_at(P1, 2).id;
        s.attack(hitter.as_str(), ID);
        assert_eq!((s.card(ID).damage, gained(&s)), (4, (0, 0)));
    }

    #[test]
    fn r9663010_a_tramples_excess_goes_on_to_the_hero() {
        let mut s = table(false, "stand-in (1) 9/9 Trample", BODY);
        let hero = s.state().players[P2].hero.health;
        let (hitter, ward) = (s.unit_at(P1, 2).id, s.unit_at(P2, 2).id);
        s.attack(hitter.as_str(), ward.as_str());
        assert_eq!(gained(&s), (5, 5), "the ward's 5 Health of it");
        assert_eq!(s.state().players[P2].hero.health, hero - 4);
        assert_eq!(s.card(ward.as_str()).damage, 0);
    }

    #[test]
    fn r7781002_in_hand_it_costs_1_less_at_each_of_its_holders_turn_ends() {
        costs_less_each_of_its_holders_turns(ID, 6);
    }
}
