//! SPEC §8.12 S+ #49 Metaglass (§4.3, §6.1, §6.3; R81, R783000, R1420, R3535000, R3547000, R4783024, R386, R656, R767000, R2261001, R8853000).
//! A declared target, any Unit (R81, R3547000), then `grant_keyword` Ranged (R783000) and a `buff` of
//! attack alone, the face's declared `attack` (R386, R4783024). Kept for replays (R767000):
//! `script_v0_6_13h` (base face gave Ranged alone, `attack` declared for Radiant only, `tunedOn`,
//! R2261001), `script_before_help_aim` and `script_before_balance_v` (no Disenchant). Disenchant is catalog
//! data (R7760020); Disenchanted, the same go to a random Unit in the deck (R7867001).

use jackioh_engine::prelude::*;

use crate::minerals::{MineralEffects, chosen, disenchant_cast};

pub const ID: &str = "stinkyscapeplus-049";

/// R81, R3547000: any Unit on either side. R656: Ranged only benefits its holder, so a random cast
/// that targets enemies aims this at friends.
fn targets() -> Vec<TargetDecl> {
    vec![TargetDecl { aim: Some(TargetAim::Help), ..TargetDecl::target(1, 1, json!({ "side": "any", "of": ["unit"] })) }]
}

fn effects(buffs: bool) -> MineralEffects {
    Arc::new(move |ctx, target, _in_deck| {
        let mut effects = vec![grant_keyword(json_as(json!({
            "target": target,
            "keyword": { "kind": "Ranged" },
        })))];
        if buffs {
            effects.push(buff(json_as(json!({
                "target": target,
                "attack": param(ctx, "attack"),
            }))));
        }
        effects
    })
}

fn metaglass(buffs: bool) -> Script {
    Script {
        targets: targets(),
        cry: Some(hook(move |ctx| effects(buffs)(&*ctx, chosen(), false))),
        ..Script::default()
    }
}

/// R7867001: Disenchanted, its grant and buff on a random Unit in the deck.
fn with_disenchant() -> Script {
    Script {
        graveyard_triggers: vec![disenchant_cast("splus-049-disenchanted", effects(true))],
        ..metaglass(true)
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: with_disenchant(),
        radiant: with_disenchant(),
    }
}

/// R767000: before Stinkyscape++ Balance Changes V gave it Disenchant.
pub fn script_before_balance_v() -> CardScripts {
    CardScripts {
        base: metaglass(true),
        radiant: metaglass(true),
    }
}

pub fn script_v0_6_13h() -> CardScripts {
    CardScripts {
        base: metaglass(false),
        radiant: metaglass(true),
    }
}

/// R767000: before the help aim shipped the target declared no aim.
pub fn script_before_help_aim() -> CardScripts {
    let old = vec![TargetDecl::target(1, 1, json!({ "side": "any", "of": ["unit"] }))];
    let then = script_v0_6_13h();
    CardScripts {
        base: Script { targets: old.clone(), ..then.base },
        radiant: Script { targets: old, ..then.radiant },
    }
}

#[cfg(test)]
mod tests {
    use crate::testing::*;

    const METAGLASS: &str = "stinkyscapeplus-049";
    const PALANTIR: &str = "classic-004"; // Palantir: steals the play and casts it at enemies (R831001).
    const MINE: &str = "stand-in (1) 3/3";
    const THEIRS: &str = "stand-in (1) 4/4";
    const STRIKER: &str = "stand-in (1) 3/10";

    fn board(radiant: bool, mine: Value, theirs: Value) -> Scenario {
        scenario(json!({
            "p1": { "hand": [card_spec(METAGLASS, radiant), FILLER], "field": mine },
            "p2": { "hand": [FILLER], "field": theirs },
        }))
    }

    fn keyword_count(s: &Scenario, card: &CardInstance, kind: KeywordKind) -> usize {
        s.stats(card).keywords.iter().filter(|keyword| keyword.kind() == kind).count()
    }

    fn glassed(radiant: bool) -> (usize, i32, i32) {
        let mut s = board(radiant, json!([VANILLA]), json!([]));
        let unit = s.unit_at(P1, 1);
        s.play(METAGLASS, pick::targets(pick::instance(&unit)));
        let stats = s.stats(&unit);
        (keyword_count(&s, &unit, KeywordKind::Ranged), stats.attack, stats.max_health)
    }

    mod base {
        use super::*;

        #[test]
        fn r3547000_it_offers_any_unit_on_either_side_and_no_hero() {
            let s = board(false, json!([VANILLA]), json!([VANILLA]));
            let offered = s.play_targets(METAGLASS);
            for unit in [s.unit_at(P1, 1), s.unit_at(P2, 1)] {
                assert!(offered.contains(&Selection::Instance { instance_id: unit.id }));
            }
            assert!(!offered.iter().any(|pick| matches!(pick, Selection::Hero { .. })));
        }

        #[test]
        fn r4783024_ranged_and_plus_1_attack_and_no_health_change() {
            assert_eq!(glassed(false), (1, 4 + 1, 4));
        }

        #[test]
        fn the_unit_takes_no_strike_back_from_a_defender_without_ranged() {
            let mut s = board(false, json!([VANILLA]), json!([STRIKER]));
            let (mine, theirs) = (s.unit_at(P1, 1), s.unit_at(P2, 1));
            s.play(METAGLASS, pick::targets(pick::instance(&mine)));
            s.attack(&mine, &theirs);
            assert_eq!(s.card(&mine).damage, 0, "R783000");
            assert_eq!(s.card(&theirs).damage, 4 + 1, "the new attack");
        }

        #[test]
        fn an_enemy_unit_takes_ranged_too() {
            let mut s = board(false, json!([]), json!([VANILLA]));
            let theirs = s.unit_at(P2, 1);
            s.play(METAGLASS, pick::targets(pick::instance(&theirs)));
            assert_eq!(keyword_count(&s, &theirs, KeywordKind::Ranged), 1);
            s.expect_stats(&theirs, json!({ "attack": 4 + 1, "health": 4 }));
        }

        #[test]
        fn ranged_once_on_a_unit_that_has_it() {
            let mut s = board(false, json!(["stand-in (1) 4/4 Ranged"]), json!([]));
            let unit = s.unit_at(P1, 1);
            s.play(METAGLASS, pick::targets(pick::instance(&unit)));
            assert_eq!(keyword_count(&s, &unit, KeywordKind::Ranged), 1);
        }

        #[test]
        fn r4783024_attack_reads_through_param() {
            let mut s = board(false, json!([VANILLA]), json!([]));
            assert_eq!(upgrade_number(&mut s, METAGLASS, "attack"), 2);
            let unit = s.unit_at(P1, 1);
            s.play(METAGLASS, pick::targets(pick::instance(&unit)));
            s.expect_stats(&unit, json!({ "attack": 4 + 2, "health": 4 }));
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn r4783024_r8853000_ranged_and_plus_3_attack_and_no_health_change() {
            assert_eq!(glassed(true), (1, 4 + 3, 4));
        }

        #[test]
        fn the_unit_takes_no_strike_back_and_hits_for_the_new_attack() {
            let mut s = board(true, json!([VANILLA]), json!([STRIKER]));
            let (mine, theirs) = (s.unit_at(P1, 1), s.unit_at(P2, 1));
            s.play(METAGLASS, pick::targets(pick::instance(&mine)));
            s.attack(&mine, &theirs);
            assert_eq!(s.card(&mine).damage, 0, "R783000");
            assert_eq!(s.card(&theirs).damage, 4 + 3);
        }

        #[test]
        fn r4783024_attack_reads_through_param() {
            let mut s = board(true, json!([VANILLA]), json!([]));
            assert_eq!(upgrade_number(&mut s, METAGLASS, "attack"), 4);
            let unit = s.unit_at(P1, 1);
            s.play(METAGLASS, pick::targets(pick::instance(&unit)));
            s.expect_stats(&unit, json!({ "attack": 4 + 4, "health": 4 }));
        }
    }

    /// R767000: the kept script for v0.6.13h and before, under its `attack`: 3, Radiant alone.
    mod kept_v0_6_13h {
        use super::super::script_v0_6_13h;
        use super::*;

        fn kept<T>(run: impl FnOnce() -> T) -> T {
            crate::under_kept_as(
                METAGLASS,
                script_v0_6_13h(),
                |def| {
                    def.params = serde_json::from_value(json!([
                        { "key": "attack", "base": 3, "radiant": 3, "better": "up", "step": 1, "min": 1, "tunedOn": "radiant" }
                    ]))
                    .expect("the v0.6.13h params");
                },
                run,
            )
        }

        #[test]
        fn r767000_the_base_face_gave_ranged_alone_and_the_radiant_face_plus_3() {
            kept(|| {
                assert_eq!(glassed(false), (1, 4, 4), "base: Ranged alone");
                assert_eq!(glassed(true), (1, 4 + 3, 4), "radiant: Ranged and +3");
            });
        }
    }

    /// A (1) Cost Spell, the Cost Palantir answers (R7203003): P1 plays it on their own Unit, P2's face-up
    /// Palantir steals it and casts it at enemies (R831001).
    fn stolen_rig() -> (Scenario, CardInstance, CardInstance) {
        let mut s = scenario(json!({
            "seed": "audit-aim",
            "p1": { "hand": [METAGLASS], "field": [{ "def": MINE, "lane": 1 }],
                    "library": [FILLER, FILLER, FILLER], "mana": 10 },
            "p2": { "hand": [FILLER], "field": [{ "def": THEIRS, "lane": 1 }],
                    "backrow": [{ "def": PALANTIR, "faceUp": true }], "library": [FILLER, FILLER, FILLER] },
        }));
        let mine = s.unit_at(P1, 1);
        let theirs = s.unit_at(P2, 1);
        let cast = s.hand(P1)[0].id.clone();
        s.play(cast.as_str(), pick::targets(pick::instance(&mine)));
        (s, mine, theirs)
    }

    #[test]
    fn r656_the_target_aims_help() {
        let scripts = super::script();
        for face in [&scripts.base, &scripts.radiant] {
            assert_eq!(
                serde_json::to_value(&face.targets).unwrap(),
                json!([{
                    "kind": "target",
                    "min": 1,
                    "max": 1,
                    "aim": "help",
                    "filter": { "side": "any", "of": ["unit"] },
                }]),
            );
        }
    }

    mod before_help_aim {
        use super::*;

        use crate::scripts::stinkyscape_plus::c049_metaglass::{ID, script_before_help_aim};

        /// R767000: a game from before the help aim gives the caster's enemy Ranged with a stolen cast.
        #[test]
        fn r767000_a_game_before_the_help_aim_gives_the_casters_enemy_ranged_with_a_stolen_cast() {
            crate::under_kept(ID, script_before_help_aim(), || {
                let (s, mine, theirs) = stolen_rig();
                assert!(s.pile(P2, "graveyard").iter().any(|card| card.def_id == METAGLASS), "P2 stole and cast it");
                assert_eq!(keyword_count(&s, &mine, KeywordKind::Ranged), 1, "the caster's enemy takes Ranged");
                assert_eq!(keyword_count(&s, &theirs, KeywordKind::Ranged), 0, "the caster's own Unit takes none");
            });
        }
    }

    mod disenchant {
        use super::*;
        use crate::minerals::testing::{disenchanted, granted_kinds, no_unit_changes_nothing, one_unit_deck, the_deck_unit};

        fn gains(radiant: bool, attack: i32) {
            let s = disenchanted(super::super::ID, radiant, one_unit_deck());
            let unit = the_deck_unit(&s);
            assert_eq!((unit.buffs.attack, unit.buffs.health), (attack, 0), "radiant {radiant}");
            assert_eq!(granted_kinds(&unit), [KeywordKind::Ranged], "radiant {radiant}");
        }

        #[test]
        fn r7867001_base_a_random_unit_in_the_deck_gains_ranged_and_1_attack() {
            gains(false, 1);
        }

        #[test]
        fn r7867001_radiant_a_random_unit_in_the_deck_gains_ranged_and_3_attack() {
            gains(true, 3);
        }

        #[test]
        fn r7867001_with_no_unit_in_the_deck_nothing_happens() {
            no_unit_changes_nothing(super::super::ID, false);
            no_unit_changes_nothing(super::super::ID, true);
        }
    }
}
