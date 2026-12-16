//! SPEC §8.12 S+ #45 Surge Alloy (§6.1, §6.3; R81, R83, R1420, R3535000, R3547000, R767000, R656).
//! A declared target, any Unit (R81, R3547000), then `grant_keyword` of each of the face's keywords
//! (R5691007). Disenchant is catalog data (R7760020); Disenchanted, the same grants go to a random Unit in
//! the deck (R7867001).

use jackioh_engine::prelude::*;

use crate::minerals::{MineralEffects, chosen, disenchant_cast};

pub const ID: &str = "stinkyscapeplus-045";

/// R81, R3547000: any Unit on either side. R656: these keywords only benefit their holder, so a
/// random cast that targets enemies aims this at friends.
fn targets() -> Vec<TargetDecl> {
    vec![TargetDecl { aim: Some(TargetAim::Help), ..TargetDecl::target(1, 1, json!({ "side": "any", "of": ["unit"] })) }]
}

/// The Unit at `target` gains each of `keywords`, in order.
fn effects(keywords: &'static [&'static str]) -> MineralEffects {
    Arc::new(move |_ctx, target, _in_deck| {
        keywords
            .iter()
            .map(|kind| grant_keyword(json_as(json!({ "target": target, "keyword": { "kind": kind } }))))
            .collect()
    })
}

/// The face: the chosen Unit gains each of `keywords`, in order.
fn surge_alloy(keywords: &'static [&'static str]) -> Script {
    Script {
        targets: targets(),
        cry: Some(hook(move |ctx| effects(keywords)(&*ctx, chosen(), false))),
        ..Script::default()
    }
}

/// R7867001: Disenchanted, its grants on a random Unit in the deck.
fn with_disenchant(keywords: &'static [&'static str]) -> Script {
    Script {
        graveyard_triggers: vec![disenchant_cast("splus-045-disenchanted", effects(keywords))],
        ..surge_alloy(keywords)
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: with_disenchant(&["Windfury"]),
        radiant: with_disenchant(&["Windfury", "First Strike"]),
    }
}

/// R767000: before Stinkyscape++ Balance Changes V gave it Disenchant.
pub fn script_before_balance_v() -> CardScripts {
    CardScripts {
        base: surge_alloy(&["Windfury"]),
        radiant: surge_alloy(&["Windfury", "First Strike"]),
    }
}

/// R767000: before #5691.
pub fn script_before_5691() -> CardScripts {
    CardScripts {
        base: surge_alloy(&["Rush", "Windfury"]),
        radiant: surge_alloy(&["Charge", "Windfury"]),
    }
}

/// R767000: before the help aim shipped the target declared no aim.
pub fn script_before_help_aim() -> CardScripts {
    let old = vec![TargetDecl::target(1, 1, json!({ "side": "any", "of": ["unit"] }))];
    let now = script_before_5691();
    CardScripts {
        base: Script { targets: old.clone(), ..now.base },
        radiant: Script { targets: old, ..now.radiant },
    }
}

#[cfg(test)]
mod tests {
    use crate::testing::*;

    const ALLOY: &str = "stinkyscapeplus-045";
    const PALANTIR: &str = "classic-004"; // Palantir: steals the play and casts it at enemies (R831001).
    const MINE: &str = "stand-in (1) 3/3";
    const THEIRS: &str = "stand-in (1) 4/4";
    const WALL: &str = "stand-in (1) 1/30";

    fn board(radiant: bool) -> Scenario {
        scenario(json!({
            "p1": { "hand": [card_spec(ALLOY, radiant), VANILLA, FILLER], "mana": 8 },
            "p2": { "hand": [FILLER], "field": [WALL] },
        }))
    }

    fn keyword_count(s: &Scenario, card: &CardInstance, kind: KeywordKind) -> usize {
        s.stats(card).keywords.iter().filter(|keyword| keyword.kind() == kind).count()
    }

    /// R5691007: since issue #5691 the base face gives Windfury alone.
    mod base {
        use super::*;

        #[test]
        fn r3547000_it_offers_any_unit_on_either_side_and_no_hero() {
            let s = scenario(json!({
                "p1": { "hand": [ALLOY, FILLER], "field": [VANILLA] },
                "p2": { "hand": [FILLER], "field": [WALL] },
            }));
            let offered = s.play_targets(ALLOY);
            for unit in [s.unit_at(P1, 1), s.unit_at(P2, 1)] {
                assert!(offered.contains(&Selection::Instance { instance_id: unit.id }));
            }
            assert!(!offered.iter().any(|pick| matches!(pick, Selection::Hero { .. })));
        }

        #[test]
        fn r5691007_windfury_and_no_rush_or_charge() {
            let mut s = board(false);
            s.play(VANILLA, json!({ "zone": 1 }));
            let unit = s.unit_at(P1, 1);
            s.play(ALLOY, pick::targets(pick::instance(&unit)));
            assert_eq!(keyword_count(&s, &unit, KeywordKind::Windfury), 1);
            assert_eq!(keyword_count(&s, &unit, KeywordKind::Rush), 0);
            assert_eq!(keyword_count(&s, &unit, KeywordKind::Charge), 0);
            assert_eq!(keyword_count(&s, &unit, KeywordKind::FirstStrike), 0);
        }

        #[test]
        fn r5691007_a_unit_that_just_landed_still_cannot_attack() {
            let mut s = board(false);
            s.play(VANILLA, json!({ "zone": 1 }));
            let unit = s.unit_at(P1, 1);
            let wall = s.unit_at(P2, 1);
            s.play(ALLOY, pick::targets(pick::instance(&unit)));
            s.expect_refused(|s| s.attack(&unit, &wall));
            s.expect_refused(|s| s.attack(&unit, "hero"));
        }

        #[test]
        fn r5691007_a_ready_unit_attacks_twice() {
            let mut s = scenario(json!({
                "p1": { "hand": [ALLOY, FILLER], "field": [VANILLA] },
                "p2": { "hand": [FILLER] },
            }));
            let unit = s.unit_at(P1, 1);
            s.play(ALLOY, pick::targets(pick::instance(&unit)));
            s.attack(&unit, "hero");
            s.attack(&unit, "hero");
            s.expect_health(P2, HERO_HEALTH - 8);
            s.expect_refused(|s| s.attack(&unit, "hero"));
        }

        #[test]
        fn an_enemy_unit_takes_windfury_too() {
            let mut s = board(false);
            let wall = s.unit_at(P2, 1);
            s.play(ALLOY, pick::targets(pick::instance(&wall)));
            assert_eq!(keyword_count(&s, &wall, KeywordKind::Windfury), 1);
        }

        #[test]
        fn windfury_once_on_a_unit_that_has_it() {
            let mut s = scenario(json!({
                "p1": { "hand": [ALLOY, FILLER], "field": ["stand-in (1) 4/4 Windfury"] },
                "p2": { "hand": [FILLER] },
            }));
            let unit = s.unit_at(P1, 1);
            s.play(ALLOY, pick::targets(pick::instance(&unit)));
            assert_eq!(keyword_count(&s, &unit, KeywordKind::Windfury), 1);
        }
    }

    /// R5691007: since issue #5691 the Radiant face gives Windfury and First Strike.
    mod radiant {
        use super::*;

        #[test]
        fn r5691007_windfury_and_first_strike_and_no_charge_or_rush() {
            let mut s = board(true);
            s.play(VANILLA, json!({ "zone": 1 }));
            let unit = s.unit_at(P1, 1);
            s.play(ALLOY, pick::targets(pick::instance(&unit)));
            assert_eq!(keyword_count(&s, &unit, KeywordKind::Windfury), 1);
            assert_eq!(keyword_count(&s, &unit, KeywordKind::FirstStrike), 1);
            assert_eq!(keyword_count(&s, &unit, KeywordKind::Charge), 0);
            assert_eq!(keyword_count(&s, &unit, KeywordKind::Rush), 0);
            s.expect_refused(|s| s.attack(&unit, "hero"));
        }
    }

    /// R767000: the faces before issue #5691, under `script_before_5691`.
    mod base_before_5691 {
        use super::*;

        #[test]
        fn r767000_kept_rush_and_windfury_and_no_charge() {
            crate::under_kept(ALLOY, crate::scripts::stinkyscape_plus::c045_surge_alloy::script_before_5691(), || {
                let mut s = board(false);
                s.play(VANILLA, json!({ "zone": 1 }));
                let unit = s.unit_at(P1, 1);
                s.play(ALLOY, pick::targets(pick::instance(&unit)));
                assert_eq!(keyword_count(&s, &unit, KeywordKind::Rush), 1);
                assert_eq!(keyword_count(&s, &unit, KeywordKind::Windfury), 1);
                assert_eq!(keyword_count(&s, &unit, KeywordKind::Charge), 0);
            });
        }

        #[test]
        fn r767000_kept_a_unit_that_just_landed_may_then_attack_a_unit_twice_but_never_the_hero() {
            crate::under_kept(ALLOY, crate::scripts::stinkyscape_plus::c045_surge_alloy::script_before_5691(), || {
                let mut s = board(false);
                s.play(VANILLA, json!({ "zone": 1 }));
                let unit = s.unit_at(P1, 1);
                let wall = s.unit_at(P2, 1);
                s.expect_refused(|s| s.attack(&unit, &wall));
                s.play(ALLOY, pick::targets(pick::instance(&unit)));

                s.expect_refused(|s| s.attack(&unit, "hero"));
                s.attack(&unit, &wall);
                s.attack(&unit, &wall);

                assert_eq!(s.card(&wall).damage, 8, "two attacks of 4");
                s.expect_health(P2, HERO_HEALTH);
                s.expect_refused(|s| s.attack(&unit, &wall));
            });
        }

        #[test]
        fn r767000_kept_an_enemy_unit_takes_both_keywords_too() {
            crate::under_kept(ALLOY, crate::scripts::stinkyscape_plus::c045_surge_alloy::script_before_5691(), || {
                let mut s = board(false);
                let wall = s.unit_at(P2, 1);
                s.play(ALLOY, pick::targets(pick::instance(&wall)));
                assert_eq!(keyword_count(&s, &wall, KeywordKind::Rush), 1);
                assert_eq!(keyword_count(&s, &wall, KeywordKind::Windfury), 1);
            });
        }

    }

    mod radiant_before_5691 {
        use super::*;

        #[test]
        fn r767000_kept_charge_and_windfury_and_no_rush() {
            crate::under_kept(ALLOY, crate::scripts::stinkyscape_plus::c045_surge_alloy::script_before_5691(), || {
                let mut s = board(true);
                s.play(VANILLA, json!({ "zone": 1 }));
                let unit = s.unit_at(P1, 1);
                s.play(ALLOY, pick::targets(pick::instance(&unit)));
                assert_eq!(keyword_count(&s, &unit, KeywordKind::Charge), 1);
                assert_eq!(keyword_count(&s, &unit, KeywordKind::Windfury), 1);
                assert_eq!(keyword_count(&s, &unit, KeywordKind::Rush), 0);
            });
        }

        #[test]
        fn r767000_kept_a_unit_that_just_landed_may_then_attack_the_hero_twice() {
            crate::under_kept(ALLOY, crate::scripts::stinkyscape_plus::c045_surge_alloy::script_before_5691(), || {
                let mut s = board(true);
                s.play(VANILLA, json!({ "zone": 1 }));
                let unit = s.unit_at(P1, 1);
                s.expect_refused(|s| s.attack(&unit, "hero"));
                s.play(ALLOY, pick::targets(pick::instance(&unit)));

                s.attack(&unit, "hero");
                s.attack(&unit, "hero");

                s.expect_health(P2, HERO_HEALTH - 8);
                s.expect_refused(|s| s.attack(&unit, "hero"));
            });
        }
    }

    /// A (1) Cost Spell, the Cost Palantir answers (R7203003): P1 plays it on their own Unit, P2's face-up
    /// Palantir steals it and casts it at enemies (R831001).
    fn stolen_rig() -> (Scenario, CardInstance, CardInstance) {
        let mut s = scenario(json!({
            "seed": "audit-aim",
            "p1": { "hand": [ALLOY], "field": [{ "def": MINE, "lane": 1 }],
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

        use crate::scripts::stinkyscape_plus::c045_surge_alloy::{ID, script_before_help_aim};

        /// R767000: a game from before the help aim rushes the caster's enemy with a stolen cast.
        #[test]
        fn r767000_a_game_before_the_help_aim_rushes_the_casters_enemy_with_a_stolen_cast() {
            crate::under_kept(ID, script_before_help_aim(), || {
                let (s, mine, theirs) = stolen_rig();
                assert!(s.pile(P2, "graveyard").iter().any(|card| card.def_id == ALLOY), "P2 stole and cast it");
                assert_eq!(keyword_count(&s, &mine, KeywordKind::Rush), 1, "the caster's enemy takes Rush");
                assert_eq!(keyword_count(&s, &mine, KeywordKind::Windfury), 1);
                assert_eq!(keyword_count(&s, &theirs, KeywordKind::Rush), 0, "the caster's own Unit takes none");
                assert_eq!(keyword_count(&s, &theirs, KeywordKind::Windfury), 0);
            });
        }
    }

    mod disenchant {
        use super::*;
        use crate::minerals::testing::{disenchanted, granted_kinds, no_unit_changes_nothing, one_unit_deck, the_deck_unit};

        #[test]
        fn r7867001_base_a_random_unit_in_the_deck_gains_windfury() {
            let s = disenchanted(super::super::ID, false, one_unit_deck());
            assert_eq!(granted_kinds(&the_deck_unit(&s)), [KeywordKind::Windfury]);
        }

        #[test]
        fn r7867001_radiant_a_random_unit_in_the_deck_gains_windfury_and_first_strike() {
            let s = disenchanted(super::super::ID, true, one_unit_deck());
            assert_eq!(granted_kinds(&the_deck_unit(&s)), [KeywordKind::Windfury, KeywordKind::FirstStrike]);
        }

        #[test]
        fn r7867001_with_no_unit_in_the_deck_nothing_happens() {
            no_unit_changes_nothing(super::super::ID, false);
            no_unit_changes_nothing(super::super::ID, true);
        }
    }
}
