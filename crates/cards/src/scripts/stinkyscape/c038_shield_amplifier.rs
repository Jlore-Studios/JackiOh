//! SPEC §8.10 Stinkyscape 38 Shield Amplifier (R1860000, R1852001).
//! It prints no Equip (R4285001): an Equip pick, a lent Equip (S #16) or a granted one (R1086) fuses it into a host, the host keeping its zone and taking its
//! stats, keywords and text (R77, R102), Starship Piece only into a piece (R1852001); played alone its
//! death fuses a copy into its owner's Dormant Starship (R1852000). Survival is read by `after_attack`
//! (its facts say `survived`) and `after_attacked` (R1026): still standing after that combat's state check,
//! read as the absence of `SELF_KEY` in the hook's data (present means the defender died and runs on its
//! snapshot, R78, R89); a Cleave splash is no attack on it. Then `buff` +N/+N on itself, lasting; the
//! numbers are the declared `buff` (R386).

use jackioh_engine::prelude::*;

pub const ID: &str = "stinkyscape-038";

fn amplifier() -> Script {
    Script {
        after_attack: Some(hook(|ctx| {
            let survived = after_attack_of(ctx).is_some_and(|facts| facts.survived);
            if !survived {
                return vec![];
            }
            let n = param(ctx, "buff");
            vec![buff(json_as(json!({
                "target": { "of": "self" },
                "attack": n,
                "health": n,
            })))]
        })),
        after_attacked: Some(hook(|ctx| {
            if ctx.data.contains_key(SELF_KEY) {
                return vec![];
            }
            let n = param(ctx, "buff");
            vec![buff(json_as(json!({
                "target": { "of": "self" },
                "attack": n,
                "health": n,
            })))]
        })),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    // One script: the Radiant face's +4/+4 is its declared `buff`.
    let base = amplifier();
    CardScripts {
        base: base.clone(),
        radiant: base,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use jackioh_engine::testkit::*;

    use crate::scenario;
    use crate::filler;
    use crate::stinkyscape_family as fam;

    const AMPLIFIER: &str = "stinkyscape-038";
    const MENACE: &str = "core-019"; // Midrange Menace
    const VANILLA: &str = "stand-in (1) 4/4 R12/12";
    const CLEAVER: &str = "classic-073"; // Nurse Cleaver
    const ANCHOR: &str = "core-010"; // Rapid Replenish: a Spell (§2.5)

    fn buffed_on(s: &Scenario, id: &str) -> usize {
        s.events()
            .iter()
            .filter(|event| {
                matches!(event, GameEvent::Buffed { instance_id, .. } if instance_id == id)
            })
            .count()
    }

    fn buffs_of(s: &Scenario, card: &str) -> (i32, i32) {
        let stats = s.stats(card);
        let def = crate::card_def(AMPLIFIER);
        let base = if s.card(card).radiant { &def.radiant } else { &def.base };
        let (printed_attack, printed_health) = (
            base.attack.unwrap_or(0),
            base.health.unwrap_or(0),
        );
        (stats.attack - printed_attack, stats.health - printed_health)
    }

    mod base {
        use super::*;

        #[test]
        fn r1860000_survives_an_attack_it_made_gains_2_2() {
            let mut s = scenario(json!({
                "p1": { "hand": [AMPLIFIER, ANCHOR], "library": filler(4) },
                "p2": { "hand": [ANCHOR], "library": filler(4) },
            }));
            s.play(AMPLIFIER, json!({ "zone": 1 }));
            s.end_turn();
            s.end_turn();
            s.attack(AMPLIFIER, "hero");

            assert_eq!(buffs_of(&s, AMPLIFIER), (2, 2));
            s.expect_health(PlayerId::P2, 29);
        }

        #[test]
        fn r1860000_survives_one_made_on_it_its_divine_shield_taking_the_hit_gains_2_2() {
            let mut s = scenario(json!({
                "active": "p2",
                "p1": { "hand": [ANCHOR], "field": [AMPLIFIER], "library": filler(4) },
                "p2": { "hand": [ANCHOR], "field": [VANILLA], "library": filler(4) },
            }));
            s.attack(VANILLA, AMPLIFIER);

            s.expect_in_zone(AMPLIFIER, "field");
            assert_eq!(buffs_of(&s, AMPLIFIER), (2, 2));
        }

        #[test]
        fn r1860000_dies_in_the_combat_nothing() {
            let mut s = scenario(json!({
                "p1": { "hand": [ANCHOR], "field": [AMPLIFIER], "library": filler(4) },
                "p2": { "hand": [ANCHOR], "field": [MENACE], "library": filler(4) },
            }));
            let id = s.card(AMPLIFIER).id.clone();
            s.attack(AMPLIFIER, MENACE);
            s.expect_in_zone(AMPLIFIER, "field");
            assert_eq!(buffed_on(&s, &id), 1);
            s.end_turn();
            s.end_turn();
            s.attack(AMPLIFIER, MENACE);

            s.expect_in_zone(AMPLIFIER, "graveyard");
            assert_eq!(buffed_on(&s, &id), 1);
            let ship = dormant_starship_of(s.state(), PlayerId::P1).cloned();
            assert!(ship.is_some(), "a piece that died fuses a copy into a Dormant Starship");
            assert_eq!(
                starship_pieces_of(&ship.expect("the ship"))
                    .iter()
                    .map(|piece| piece.def_id.as_str())
                    .collect::<Vec<_>>(),
                vec![AMPLIFIER]
            );
        }

        #[test]
        fn r1860000_a_cleave_splash_it_survives_is_no_attack_on_it() {
            let mut s = scenario(json!({
                "seed": "amplifier-cleave",
                "active": "p2",
                "p1": {
                    "hand": [ANCHOR],
                    "field": [{ "def": AMPLIFIER, "lane": 1 }, { "def": VANILLA, "lane": 2 }],
                    "library": filler(4),
                },
                "p2": { "hand": [ANCHOR], "field": [{ "def": CLEAVER, "lane": 2 }], "library": filler(4) },
            }));
            let cleaver = s.unit(PlayerId::P2, 2).expect("cleaver").clone();
            let vanilla = s.unit(PlayerId::P1, 2).expect("vanilla").clone();
            s.attack(&cleaver, &vanilla);

            assert!(s.card(AMPLIFIER).damage == 0, "the splash is absorbed by Divine Shield");
            assert_eq!(buffs_of(&s, AMPLIFIER), (0, 0));
        }

        #[test]
        fn r1852001_equipped_onto_a_unit_the_host_gains_the_text_and_divine_shield_and_stays_no_piece() {
            let mut s = scenario(json!({
                "p1": { "hand": [VANILLA, AMPLIFIER, ANCHOR], "library": filler(4) },
                "p2": { "hand": [ANCHOR] },
            }));
            s.play(VANILLA, json!({ "zone": 1 }));
            crate::give_equip(&mut s, AMPLIFIER);
            s.play(AMPLIFIER, json!({ "zone": 1, "equip": true }));

            let host = s.unit(PlayerId::P1, 1).expect("the fused host");
            let stats = s.stats(host.id.as_str());
            assert_eq!((stats.attack, stats.health), (5, 5));
            let kinds: Vec<String> = stats
                .keywords
                .iter()
                .map(|keyword| keyword.kind().as_str().to_string())
                .collect();
            assert!(kinds.contains(&"Divine Shield".to_string()), "{kinds:?}");
            // A piece equipped onto a non-piece leaves it no piece (R1852001).
            assert!(!kinds.contains(&"Starship Piece".to_string()), "{kinds:?}");
        }

        #[test]
        fn buff_reads_through_param() {
            let mut s = scenario(json!({
                "p1": { "hand": [ANCHOR], "field": [AMPLIFIER], "library": filler(4) },
                "p2": { "hand": [ANCHOR], "library": filler(4) },
            }));
            let buff = crate::upgrade_number(&mut s, AMPLIFIER, "buff");
            s.attack(AMPLIFIER, "hero");

            assert_eq!(buffs_of(&s, AMPLIFIER), (buff, buff));
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn r1860000_radiant_survives_an_attack_it_made_gains_4_4() {
            let mut s = scenario(json!({
                "p1": { "hand": [{ "def": AMPLIFIER, "radiant": true }, ANCHOR], "library": filler(4) },
                "p2": { "hand": [ANCHOR], "library": filler(4) },
            }));
            s.play(AMPLIFIER, json!({ "zone": 1 }));
            s.end_turn();
            s.end_turn();
            s.attack(AMPLIFIER, "hero");

            assert_eq!(buffs_of(&s, AMPLIFIER), (4, 4));
            s.expect_health(PlayerId::P2, 28);
        }

        #[test]
        fn r1860000_radiant_dies_in_the_combat_nothing() {
            let mut s = scenario(json!({
                "p1": { "hand": [ANCHOR], "field": [{ "def": AMPLIFIER, "radiant": true }], "library": filler(4) },
                "p2": {
                    "hand": [ANCHOR],
                    "field": [{ "def": MENACE, "lane": 1 }, { "def": MENACE, "lane": 2 }],
                    "library": filler(4),
                },
            }));
            let id = s.card(AMPLIFIER).id.clone();
            let first = s.unit(PlayerId::P2, 1).expect("first Menace").clone();
            s.attack(AMPLIFIER, &first);
            s.expect_in_zone(AMPLIFIER, "field");
            assert_eq!(buffed_on(&s, &id), 1);
            s.end_turn();
            s.end_turn();
            let second = s.unit(PlayerId::P2, 2).expect("second Menace").clone();
            s.attack(AMPLIFIER, &second);

            s.expect_in_zone(AMPLIFIER, "graveyard");
            assert_eq!(buffed_on(&s, &id), 1);
            let ship = dormant_starship_of(s.state(), PlayerId::P1).cloned();
            assert!(ship.is_some(), "a piece that died fuses a copy into a Dormant Starship");
        }

        const RADIANT_BUFF: i32 = 4;

        /// R4334000: a launched Starship holding a Radiant copy gains the Radiant `buff` on surviving an attack.
        #[test]
        fn r4334000_a_starship_holding_a_radiant_copy_uses_its_radiant_number() {
            let (mut s, ship) = fam::piece_ship(
                ID,
                "s038-piece-ship",
                true,
                json!({}),
                json!({ "field": [{ "def": fam::DURABLE, "lane": 1 }] }),
            );
            assert_eq!(fam::shown_number(&s, &ship, "buff"), Some(RADIANT_BUFF));
            crate::next_turn_of(&mut s, PlayerId::P1);
            let target = s.unit_at(PlayerId::P2, 1);
            let before = s.stats(ship.as_str());
            s.attack(ship.as_str(), &target);
            let after = s.stats(ship.as_str());
            assert_eq!(after.attack, before.attack + RADIANT_BUFF);
            assert_eq!(after.max_health, before.max_health + RADIANT_BUFF);
        }
    }
}
