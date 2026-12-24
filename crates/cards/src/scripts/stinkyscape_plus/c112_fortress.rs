//! SPEC §8.12 S+ #112 Fortress (R1420, R3535000, R5382004, R3540002, R767000, R101, R783000, R4353021).
//! Its damage Burns (R9131007), before #9131 a number (R3540002, `script_before_9131`); the Cry is `crate::automa`'s Overload,
//! which a card with no Overload (S+ #129) does not pay. `script_before_5382` replays Tribute 1 (R101) with
//! no Burns or Overload (R767000).

use jackioh_engine::prelude::*;

use crate::automa::{automa, before_5382, burning};

pub const ID: &str = "stinkyscapeplus-112";

const BASE_BURNS: i32 = 2;
const RADIANT_BURNS: i32 = 4;
const TRIBUTE_BEFORE_5382: i32 = 1;

/// R9131007: "Damage Burns."
pub fn script() -> CardScripts {
    burning(None, true)
}

/// R767000: before #9131, "Damage also Burns N" (R3540002).
pub fn script_before_9131() -> CardScripts {
    CardScripts {
        base: automa(None, Some(BASE_BURNS), true),
        radiant: automa(None, Some(RADIANT_BURNS), true),
    }
}

/// R767000: the scripts through v0.7.0 (Tribute 1, no Burns or Overload).
pub fn script_before_5382() -> CardScripts {
    before_5382(Some(TRIBUTE_BEFORE_5382), None)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::*;

    use crate::automa::checks;

    const WALL: &str = "stand-in (0) 40/60"; // strikes back for 40: only Ranged saves an attacker
    const ARMORED: &str = "stand-in (0) 40/60 Armor 5";
    const ATTACK: [i32; 2] = [6, 12];
    const HEALTH: [i32; 2] = [3, 6];
    const ARMOR: [i32; 2] = [3, 6];
    const OVERLOAD: i32 = 1;

    fn on_field(radiant: bool, enemies: Value) -> Scenario {
        crate::weapon_board("s112", json!({ "field": [card_spec(ID, radiant)] }), json!({ "field": enemies }))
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
    fn r5382004_it_asks_no_tribute_since_issue_5382() {
        checks::r5382004_it_asks_no_tribute(ID);
    }

    #[test]
    fn r5382004_its_cry_overloads_1() {
        checks::r5382004_its_cry_overloads_its_controller(ID, OVERLOAD);
    }

    #[test]
    fn r5382004_added_with_no_overload_it_pays_none() {
        checks::r5382004_added_with_no_overload_its_cry_pays_none(ID);
    }

    #[test]
    fn r5382004_only_the_radiant_face_has_rush() {
        checks::r5382004_only_the_radiant_face_attacks_the_turn_it_is_played(ID, false);
    }

    #[test]
    fn r5382004_a_spell_reaches_it_since_issue_5382() {
        checks::r5382004_a_spell_reaches_it(ID);
    }

    #[test]
    fn armor_is_printed() {
        for radiant in [false, true] {
            assert_eq!(on_field(radiant, json!([])).stats(ID).armor, ARMOR[usize::from(radiant)], "radiant {radiant}");
        }
    }

    #[test]
    fn armor_reduces_a_hit() {
        let mut s = on_field(false, json!(["stand-in (0) 4/9"]));
        s.end_turn();
        let enemy = s.unit_at(P2, 1).id;
        s.attack(enemy.as_str(), ID);
        assert_eq!(s.stats(ID).health, HEALTH[0] - (4 - ARMOR[0]).max(0));
    }

    #[test]
    fn r5382004_r9131007_armor_takes_its_hit_and_it_burns_the_rest() {
        for radiant in [false, true] {
            let mut s = on_field(radiant, json!([ARMORED]));
            let wall = s.unit_at(P2, 1).id;
            s.attack(ID, wall.as_str());
            let armored = (ATTACK[usize::from(radiant)] - 5).max(0);
            assert_eq!(s.stats(wall.as_str()).health, 60 - armored, "radiant {radiant}");
            assert_eq!(query::burn_on(s.card(wall.as_str())), armored, "radiant {radiant}: a hit Armor stops Burns nothing");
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

    /// R767000: the kept scripts ask Tribute 1 and give no Burns.
    #[test]
    fn r767000_the_kept_script_asks_tribute_1_and_burns_nothing() {
        let kept = script_before_5382();
        for face in [&kept.base, &kept.radiant] {
            let flags = face.flags();
            assert_eq!(flags.tribute, Some(TRIBUTE_BEFORE_5382));
            assert_eq!(flags.burns_on_damage, None);
            assert!(face.cry.is_none());
        }
    }
}
