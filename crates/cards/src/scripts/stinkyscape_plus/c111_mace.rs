//! SPEC §8.12 S+ #111 Mace (R1420, R3535000, R3540002, R5382004, R767000, R783000).
//! "Damage Burns" is the `damageAlsoBurns` flag (R9131007); before #9131 (`script_before_9131`) a number (R3540002).

use jackioh_engine::prelude::*;

pub const ID: &str = "stinkyscapeplus-111";

/// The printed Burns of each face, the catalog's `burns` (R386); the engine reads the flag via `declared_or`.
const BASE_BURNS: i32 = 1;
const RADIANT_BURNS: i32 = 2;

fn rides(burns: i32) -> Script {
    Script {
        static_flags: Some(StaticFlags {
            burns_on_damage: Some(burns),
            ..StaticFlags::default()
        }),
        ..Script::default()
    }
}

/// R9131007: "Damage Burns."
pub fn script() -> CardScripts {
    let face = || Script {
        static_flags: Some(StaticFlags {
            damage_also_burns: Some(true),
            ..StaticFlags::default()
        }),
        ..Script::default()
    };
    CardScripts {
        base: face(),
        radiant: face(),
    }
}

/// R767000: before #9131, "Damage also Burns N" (R3540002).
pub fn script_before_9131() -> CardScripts {
    CardScripts {
        base: rides(BASE_BURNS),
        radiant: rides(RADIANT_BURNS),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::*;

    const FODDER: &str = "stand-in (0) 1/1";
    const WALL: &str = "stand-in (0) 40/60"; // strikes back for 40: only Ranged saves an attacker
    const ARMORED: &str = "stand-in (0) 40/60 Armor 5";
    const ATTACK: [i32; 2] = [2, 4];
    const HEALTH: [i32; 2] = [2, 4];

    fn on_field(radiant: bool, enemies: Value) -> Scenario {
        crate::weapon_board("s111", json!({ "field": [card_spec(ID, radiant)] }), json!({ "field": enemies }))
    }

    /// In hand, with `fodder` units to pay its Tribute.
    fn in_hand(radiant: bool, fodder: usize) -> Scenario {
        crate::weapon_board(
            "s111",
            json!({ "hand": [card_spec(ID, radiant)], "field": vec![FODDER; fodder] }),
            json!({ "field": [WALL] }),
        )
    }

    /// Plays it into lane 1, paying the units in lanes 1..=`tribute`.
    fn play(s: &mut Scenario, tribute: i32) {
        let tributes: Vec<String> = (1..=tribute).map(|lane| s.unit_at(P1, lane).id).collect();
        let opts = if tributes.is_empty() { json!({ "zone": 1 }) } else { json!({ "zone": 1, "tributes": tributes }) };
        s.play(ID, opts);
    }

    fn burn_of(s: &Scenario, id: &str) -> i32 {
        query::burn_on(s.card(id))
    }

    fn burns(radiant: bool) -> i32 {
        if radiant { RADIANT_BURNS } else { BASE_BURNS }
    }

    #[test]
    fn ranged_takes_no_strike_back() {
        for radiant in [false, true] {
            let mut s = on_field(radiant, json!([WALL]));
            let wall = s.unit_at(P2, 1).id;
            s.attack(ID, wall.as_str());
            assert_eq!(s.stats(ID).health, HEALTH[usize::from(radiant)], "radiant {radiant}");
            assert_eq!(s.stats(wall.as_str()).health, 60 - ATTACK[usize::from(radiant)], "radiant {radiant}");
        }
    }

    #[test]
    fn r5382004_armor_takes_its_hit() {
        for radiant in [false, true] {
            let mut s = on_field(radiant, json!([ARMORED]));
            let wall = s.unit_at(P2, 1).id;
            s.attack(ID, wall.as_str());
            assert_eq!(s.stats(wall.as_str()).health, 60, "radiant {radiant}: Armor 5 takes the whole hit");
        }
    }

    #[test]
    fn r767000_r3540002_the_kept_script_burns_its_printed_number() {
        crate::under_kept(ID, script_before_9131(), || {
            for radiant in [false, true] {
                let mut s = on_field(radiant, json!([WALL]));
                let wall = s.unit_at(P2, 1).id;
                s.attack(ID, wall.as_str());
                assert_eq!(query::burn_on(s.card(wall.as_str())), burns(radiant), "radiant {radiant}");
            }
        });
    }

    #[test]
    fn r9131007_burns_the_hero_too() {
        for radiant in [false, true] {
            let mut s = on_field(radiant, json!([]));
            s.attack(ID, "hero");
            s.expect_health(P2, HERO_HEALTH - ATTACK[usize::from(radiant)]);
            assert_eq!(query::hero_burn_of(s.state(), P2), ATTACK[usize::from(radiant)], "radiant {radiant}");
        }
    }

    #[test]
    fn r5382004_a_spell_reaches_it_since_issue_5382() {
        crate::automa::checks::r5382004_a_spell_reaches_it(ID);
    }

    mod base {
        use super::*;

        #[test]
        fn cannot_attack_on_its_summon_turn() {
            let mut s = in_hand(false, 0);
            play(&mut s, 0);
            let wall = s.unit_at(P2, 1).id;
            s.expect_refused(|s| s.attack(ID, wall.as_str()));
        }
    }

    mod radiant {
        use super::*;

        /// The Radiant face has Rush.
        #[test]
        fn r5382004_rush_attacks_a_unit_the_turn_it_is_played() {
            let mut s = in_hand(true, 0);
            play(&mut s, 0);
            s.expect_refused(|s| s.attack(ID, "hero"));
            let wall = s.unit_at(P2, 1).id;
            s.attack(ID, wall.as_str());
            assert_eq!(s.stats(wall.as_str()).health, 60 - ATTACK[1]);
            assert_eq!(burn_of(&s, wall.as_str()), ATTACK[1]);
        }
    }
}
