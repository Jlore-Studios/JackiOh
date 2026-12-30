//! SPEC §8.19 VG+ #22.3 Vigor (R9663000, R9663010, R7781002, R9966009, R767000). Its aura is `StaticFlags.takes_friendly_damage`: the
//! damage another friendly Unit would take, read once Armor, shields and the rest are settled, is prevented and
//! gained as Attack and Health, `multiple` times, no shown stat past `MULTIPLIED_STAT_CAP`. In hand it costs `step` less at each of its holder's turn ends
//! (`cheapens_in_hand`). Trample and Lifesteal are catalog data.

use jackioh_engine::prelude::*;

use super::c022_the_otherworlds_champions::cheapens_in_hand;

pub const ID: &str = "vaingloriousplus-022-3";

/// Each face's printed `multiple`, which the flag carries and a Tune moves.
const MULTIPLE: [i32; 2] = [1, 2];

fn vigor(multiple: i32, past_cap: Option<bool>) -> Script {
    Script {
        static_flags: Some(StaticFlags {
            takes_friendly_damage: Some(multiple),
            gains_past_stat_cap: past_cap,
            ..StaticFlags::default()
        }),
        hand_triggers: vec![cheapens_in_hand("vigor-cheapens")],
        ..Script::default()
    }
}

fn faces(past_cap: Option<bool>) -> CardScripts {
    let [base, radiant] = MULTIPLE;
    CardScripts {
        base: vigor(base, past_cap),
        radiant: vigor(radiant, past_cap),
    }
}

pub fn script() -> CardScripts {
    faces(None)
}

/// R767000: before R9966009, its gain with no cap.
pub fn script_before_9966() -> CardScripts {
    faces(Some(true))
}

#[cfg(test)]
mod tests {
    use super::{ID, script_before_9966};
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

    /// The two sides' Vigors hit the ward beside the other in turn, p1's first. Each one's shown stats after.
    fn feud(s: &mut Scenario, blows: usize) -> [(i32, i32); 2] {
        let [mine, theirs] = [P1, P2].map(|side| s.unit_at(side, 1).id);
        let [my_ward, their_ward] = [P1, P2].map(|side| s.unit_at(side, 2).id);
        for blow in 0..blows {
            let (from, to) = if blow % 2 == 0 { (&mine, &their_ward) } else { (&theirs, &my_ward) };
            let at = s.card(from.as_str()).zone.player();
            if s.state().active != at {
                s.end_turn();
            }
            s.attack(from.as_str(), to.as_str());
            assert_eq!(s.card(to.as_str()).damage, 0, "still prevented");
        }
        [mine, theirs].map(|id| {
            let view = s.stats(id.as_str());
            (view.attack, view.max_health)
        })
    }

    fn rivals() -> Scenario {
        let side = json!([{ "def": ID, "radiant": true, "lane": 1 }, { "def": "stand-in (1) 0/9999", "lane": 2 }]);
        let mut s = scenario(json!({
            "p1": { "field": side, "hand": [FILLER], "library": filler(20) },
            "p2": { "field": side, "hand": [FILLER], "library": filler(20) },
        }));
        for player in [P1, P2] {
            s.state_mut().players[player].auto_end_turn = Some(false);
        }
        s
    }

    #[test]
    fn r9966009_two_radiant_vigors_stop_growing_each_other_at_the_cap() {
        let cap = (MULTIPLIED_STAT_CAP, MULTIPLIED_STAT_CAP);
        let mut s = rivals();
        // 12 gives 24, 36 gives 72, 84 gives 168, 204 gives 408: below the cap it is all of twice the damage.
        assert_eq!(feud(&mut s, 4), [(492, 492), (204, 204)]);
        assert_eq!(feud(&mut s, 6), [cap, cap]);
        let buffed = s.count("buffed");
        assert_eq!(feud(&mut s, 2), [cap, cap]);
        assert_eq!(s.count("buffed"), buffed, "a gain of nothing is no Buff");
    }

    #[test]
    fn r9966009_a_stat_at_the_cap_leaves_the_other_to_grow() {
        for (attack, health, gain) in [(MULTIPLIED_STAT_CAP, 12, (0, 14)), (12, MULTIPLIED_STAT_CAP + 5, (14, 0))] {
            let mut s = table(true, "stand-in (1) 9/9", ARMORED);
            let before = AttackHealth { attack: attack - 12, health: health - 12 };
            s.card_mut(ID).buffs = before;
            let (hitter, ward) = (s.unit_at(P1, 2).id, s.unit_at(P2, 2).id);
            s.attack(hitter.as_str(), ward.as_str());
            let now = gained(&s);
            assert_eq!((now.0 - before.attack, now.1 - before.health), gain);
        }
    }

    #[test]
    fn r9966009_r767000_a_game_before_it_gains_past_the_cap() {
        crate::under_kept(ID, script_before_9966(), || {
            let mut s = rivals();
            let [_, theirs] = feud(&mut s, 7);
            assert!(theirs.0 > MULTIPLIED_STAT_CAP * 2, "{theirs:?}");
        });
    }

    #[test]
    fn r7781002_in_hand_it_costs_1_less_at_each_of_its_holders_turn_ends() {
        costs_less_each_of_its_holders_turns(ID, 6);
    }
}
