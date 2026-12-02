//! Stinkyscape #82 Phalanx (SPEC §8.10 row 82, R1862002, R1841002, R1420, R1857000, R1751000, R77, R1852001, R1852000, R4285001).
//! `equip_picks`: 2 Discovers of three in turn from the Weapon-tagged cards of the rarity, the pool
//! naming its set so it reaches them whether or not the set ships. Each pick is a fresh copy, not made
//! Radiant, fused into this with its Activate: no Cry, no hand, never a Weapon it holds. The fusion
//! wears its kept host's face (R77), so a Radiant Phalanx wields Radiant Weapons, and its Armor, a
//! catalog keyword, is kept. No Starship Piece, and its Weapons, each a piece, leave it none, so its
//! death fuses nothing. The Weapons print no Equip, which the pick never read.

use jackioh_engine::effects::equip_picks;
use jackioh_engine::prelude::*;

pub const ID: &str = "stinkyscape-082";

/// "Discover 2": the declared `weapons` (R2657006); `param_or` serves replays of older versions.
const PICKS: i32 = 2;

/// R1862002: discover `PICKS` `rarity` Weapons and equip them into this.
fn arm(rarity: Rarity) -> Script {
    Script {
        cry: Some(hook(move |ctx| {
            vec![equip_picks(json_as(json!({
                "query": crate::query::weapons_of(rarity),
                "times": param_or(&*ctx, "weapons", PICKS),
            })))]
        })),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: arm(Rarity::Rare),
        radiant: arm(Rarity::Epic),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::weapon_board;
    use jackioh_engine::effects::EQUIP_PICK_STEP;
    use jackioh_engine::subsystems::activate::activate_actions_for;
    use jackioh_engine::testkit::*;

    const P1: PlayerId = PlayerId::P1;

    const VANILLA: &str = "stand-in (1) 4/4 R12/12";
    const FILLER: &str = "core-005"; // Stockpile
    const HIT_JOB: &str = "core-016"; // Hit Job

    /// The Rare and the Epic Weapons.
    const RARE: [&str; 6] = [
        "stinkyscape-050",
        "stinkyscape-051",
        "stinkyscape-052",
        "stinkyscape-053",
        "stinkyscape-140",
        "stinkyscape-141",
    ];
    const EPIC: [&str; 6] = [
        "stinkyscape-054",
        "stinkyscape-055",
        "stinkyscape-056",
        "stinkyscape-057",
        "stinkyscape-142",
        "stinkyscape-143",
    ];

    fn arms(radiant: bool, pool: &[&str]) -> (Scenario, String) {
        let mut s = weapon_board(
            "s082",
            json!({ "hand": [{ "def": ID, "radiant": radiant }] }),
            json!({ "field": [VANILLA] }),
        );
        s.play(ID, json!({ "zone": 1 }));
        let host = s.unit_at(P1, 1).id;
        let mut held: Vec<String> = Vec::new();
        for _ in 0..PICKS {
            let pending = s.state().pending.clone().expect("a Discover is open");
            assert_eq!((pending.kind, pending.player_id), (PromptKind::Discover, P1));
            assert_eq!(pending.resume.step, EQUIP_PICK_STEP);
            let offered = s.prompt_modes();
            assert_eq!(
                offered.len(),
                (DISCOVER_OPTIONS as usize).min(pool.len() - held.len()),
                "{offered:?}"
            );
            assert!(
                offered
                    .iter()
                    .all(|id| pool.contains(&id.as_str()) && !held.contains(id)),
                "radiant {radiant}: {offered:?}"
            );
            let before = s.stats(host.as_str()).health;
            s.answer(json!(offered[0]));
            // R77: the fusion wears its kept host's face: a Radiant host takes its picks' Radiant health.
            let def = crate::card_def(&offered[0]);
            let gained = if radiant {
                def.radiant.health
            } else {
                def.base.health
            }
            .unwrap_or_default();
            assert_eq!(s.stats(host.as_str()).health, before + gained, "{}", offered[0]);
            held.push(offered[0].clone());
        }
        assert!(s.state().pending.is_none());
        (s, host)
    }

    /// The host takes its Weapons' Activates that turn, with its `armor`, and is no Starship Piece (R1852001).
    fn armed(s: &Scenario, host: &str, armor: i32) {
        let card = s.card(host).clone();
        assert_eq!(s.stats(host).armor, armor);
        assert!(!activate_actions_for(s.state(), P1, &card).is_empty());
        assert!(!unit_has(s.state(), &card, KeywordKind::StarshipPiece));
    }

    mod base {
        use super::*;

        #[test]
        fn r1862002_the_cry_discovers_n_weapons_of_its_rarity_in_turn_and_equips_each() {
            let (s, host) = arms(false, &RARE);
            armed(&s, &host, 2);
        }

        /// R4285001: each pick fuses in a Weapon that prints no Equip.
        #[test]
        fn r4285001_its_picks_still_fuse_and_print_no_equip() {
            crate::register_all();
            for weapon in RARE.iter().chain(EPIC.iter()) {
                let def = crate::card_def(weapon);
                for face in [&def.base, &def.radiant] {
                    assert!(!face.keywords.iter().any(|keyword| keyword.kind() == KeywordKind::Equip), "{weapon}");
                }
            }
            let (s, host) = arms(false, &RARE);
            let fusions = s
                .events()
                .iter()
                .filter(|event| matches!(event, GameEvent::Fused { result_instance_id, .. } if *result_instance_id == host))
                .count();
            assert_eq!(fusions, PICKS as usize);
            armed(&s, &host, 2);
        }

        /// 3/1, from 3/3, before its Weapons.
        #[test]
        fn it_is_a_3_1_and_radiant_6_2() {
            for (radiant, stats) in [(false, (3, 1)), (true, (6, 2))] {
                let s = crate::scenario(json!({
                    "p1": { "field": [{ "def": ID, "radiant": radiant }], "library": crate::filler(4) },
                    "p2": { "library": crate::filler(4) },
                }));
                let me = s.stats(ID);
                assert_eq!((me.attack, me.health), stats, "radiant {radiant}");
            }
        }

        #[test]
        fn its_death_fuses_nothing_it_is_no_starship_piece() {
            let mut s = crate::scenario(json!({
                "p1": { "hand": [HIT_JOB, FILLER], "field": [ID], "library": crate::filler(4) },
                "p2": { "hand": [FILLER], "library": crate::filler(4) },
            }));
            let me = s.card(ID).clone();
            assert!(!unit_has(s.state(), &me, KeywordKind::StarshipPiece));
            s.play(HIT_JOB, json!({ "targets": pick::instance(&me) }));
            s.expect_in_zone(&me, "graveyard");
            assert!(dormant_starship_of(s.state(), P1).is_none(), "no Dormant Starship");
            assert!(!s.events().iter().any(|event| matches!(event, GameEvent::StarshipFused { .. })));
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn r1862002_the_cry_discovers_n_epic_weapons_in_turn_and_equips_each() {
            let (s, host) = arms(true, &EPIC);
            armed(&s, &host, 4);
        }
    }
}
