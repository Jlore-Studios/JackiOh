//! SPEC §8.12 S+ #37 Scorch (R1420; R3550001, R9131007, R3540002, R783000, R346, R767000).
//! `attacksOnlyAcross` (R3550001): only the enemy Unit in its lane, never a hero, declared or forced.
//! Its damage Burns (`damageAlsoBurns`, R9131007), before #9131 a number (R3540002). Keywords are catalog
//! data (Ranged R783000, Pierce R346). `script_v0_6_4c` keeps the old ten attacks a turn for replays
//! of v0.6.4c and before (R767000).

use jackioh_engine::prelude::*;

pub const ID: &str = "stinkyscapeplus-037";

const BASE_BURNS: i32 = 5;
const RADIANT_BURNS: i32 = 10;
/// Through v0.6.4c: "Can attack 10 times per turn" on both faces (R386).
const ATTACKS_V0_6_4C: i32 = 10;

fn scorch(burns: i32) -> Script {
    Script {
        static_flags: Some(StaticFlags {
            attacks_only_across: Some(true),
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
            attacks_only_across: Some(true),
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
        base: scorch(BASE_BURNS),
        radiant: scorch(RADIANT_BURNS),
    }
}

/// R767000: both faces through v0.6.4c, ten attacks a turn and no Burn.
pub fn script_v0_6_4c() -> CardScripts {
    let face = Script {
        static_flags: Some(StaticFlags {
            attacks_per_turn: Some(ATTACKS_V0_6_4C),
            attacks_only_across: Some(true),
            ..StaticFlags::default()
        }),
        ..Script::default()
    };
    CardScripts {
        base: face.clone(),
        radiant: face,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::*;

    const TOUGH: &str = "stand-in (1) 0/40";
    const ARMORED: &str = "stand-in (1) 5/40 Armor 3";

    const ATTACK: i32 = 3;
    const HEALTH: i32 = 5;
    const RADIANT_ATTACK: i32 = 6;
    const RADIANT_HEALTH: i32 = 10;

    fn board(radiant: bool, seed: &str, p2: Value) -> Scenario {
        weapon_board(
            seed,
            json!({ "field": [{ "def": ID, "radiant": radiant, "lane": 2 }] }),
            json!({ "field": p2 }),
        )
    }

    fn targets(s: &Scenario) -> Vec<String> {
        legal_actions(s.state(), P1)
            .into_iter()
            .filter_map(|action| match action {
                ActionBody::Attack {
                    attacker_id,
                    target_id,
                } if attacker_id == s.card(ID).id => Some(target_id),
                _ => None,
            })
            .collect()
    }

    fn burn_of(s: &Scenario, id: &str) -> i32 {
        query::burn_on(s.card(id))
    }

    mod base {
        use super::*;

        #[test]
        fn r3550001_it_attacks_only_the_unit_across_never_the_hero() {
            let mut s = board(
                false,
                "s037-across",
                json!([{ "def": TOUGH, "lane": 2 }, { "def": TOUGH, "lane": 3 }]),
            );
            let (across, beside) = (s.unit_at(P2, 2).id, s.unit_at(P2, 3).id);
            assert_eq!(targets(&s), vec![across.clone()], "only lane 2's Unit is offered");
            s.expect_refused(|s| s.attack(ID, "hero"));
            s.expect_refused(|s| s.attack(ID, beside.as_str()));
            s.attack(ID, across.as_str());
            assert_eq!(s.card(across.as_str()).damage, ATTACK);
        }

        #[test]
        fn r3550001_with_no_unit_across_it_attacks_nothing() {
            let s = board(false, "s037-empty", json!([{ "def": TOUGH, "lane": 3 }]));
            assert!(targets(&s).is_empty(), "no hero, no neighbour");
        }

        /// One attack a turn, piercing, unharmed, and its hit Burns 5.
        #[test]
        fn r9131007_it_attacks_once_piercing_unharmed_and_burns_as_much_as_it_deals() {
            let mut s = board(false, "s037-once", json!([{ "def": ARMORED, "lane": 2 }]));
            let target = s.unit_at(P2, 2).id;
            s.attack(ID, target.as_str());
            assert_eq!(s.card(target.as_str()).damage, ATTACK, "Pierce: Armor 3 takes nothing");
            assert_eq!(burn_of(&s, target.as_str()), ATTACK);
            assert_eq!(s.card(ID).damage, 0, "Ranged: no strike back");
            s.expect_refused(|s| s.attack(ID, target.as_str()));
            let view = s.stats(ID);
            assert_eq!((view.attack, view.health), (ATTACK, HEALTH));
        }

        #[test]
        fn r9131007_a_buffed_attack_burns_one_more() {
            let mut s = board(false, "s037-buff", json!([{ "def": TOUGH, "lane": 2 }]));
            s.card_mut(ID).buffs.attack = 1;
            let target = s.unit_at(P2, 2).id;
            s.attack(ID, target.as_str());
            assert_eq!(burn_of(&s, target.as_str()), ATTACK + 1);
        }

        #[test]
        fn r767000_r3540002_the_kept_script_burns_5_and_10() {
            crate::under_kept(ID, script_before_9131(), || {
                for (radiant, burns) in [(false, BASE_BURNS), (true, RADIANT_BURNS)] {
                    let mut s = board(radiant, "s037-kept", json!([{ "def": TOUGH, "lane": 2 }]));
                    let target = s.unit_at(P2, 2).id;
                    s.attack(ID, target.as_str());
                    assert_eq!(burn_of(&s, target.as_str()), burns, "radiant {radiant}");
                }
            });
        }

        #[test]
        fn r3550001_it_attacks_again_next_turn() {
            let mut s = board(false, "s037-turn", json!([{ "def": TOUGH, "lane": 2 }]));
            let target = s.unit_at(P2, 2).id;
            s.attack(ID, target.as_str());
            s.expect_refused(|s| s.attack(ID, target.as_str()));
            crate::next_turn_of(&mut s, P1);
            s.attack(ID, target.as_str());
            // Two hits, and the Burn the first left ticked at the start of p2's turn (R3540000).
            assert_eq!(s.card(target.as_str()).damage, 2 * ATTACK + ATTACK);
        }

        /// R767000: through v0.6.4c it attacked ten times a turn and burned nothing.
        #[test]
        fn r767000_the_script_kept_for_v0_6_4c_attacks_ten_times_and_burns_nothing() {
            crate::under_kept(ID, script_v0_6_4c(), || {
                let mut s = board(false, "s037-kept", json!([{ "def": TOUGH, "lane": 2 }]));
                let target = s.unit_at(P2, 2).id;
                for _ in 0..ATTACKS_V0_6_4C {
                    s.attack(ID, target.as_str());
                }
                s.expect_refused(|s| s.attack(ID, target.as_str()));
                assert_eq!(burn_of(&s, target.as_str()), 0);
            });
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn r9131007_it_burns_as_much_as_it_deals_and_is_not_cloaked() {
            let mut s = board(true, "s037-radiant", json!([{ "def": ARMORED, "lane": 2 }]));
            let target = s.unit_at(P2, 2).id;
            let kinds: Vec<KeywordKind> = s.stats(ID).keywords.iter().map(Keyword::kind).collect();
            assert!(!kinds.contains(&KeywordKind::Cloaked), "{kinds:?}");
            s.attack(ID, target.as_str());
            assert_eq!(s.card(target.as_str()).damage, RADIANT_ATTACK);
            assert_eq!(burn_of(&s, target.as_str()), RADIANT_ATTACK);
            s.expect_refused(|s| s.attack(ID, target.as_str()));
            s.expect_refused(|s| s.attack(ID, "hero"));
        }

        #[test]
        fn its_stats_are_doubled() {
            let s = board(true, "s037-health", json!([]));
            let view = s.stats(ID);
            assert_eq!((view.attack, view.health), (RADIANT_ATTACK, RADIANT_HEALTH));
        }
    }
}
