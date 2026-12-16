//! SPEC §8.12 S+ #50 Graphite (§4.2, §6.1; R81, R1420, R3535000, R3543003, R3547000, R656, R767000).
//! A declared target, any Unit (R81, R3547000), then `grant_keyword` Pierce, Deft and Frenzy, Radiant
//! also First Strike. "Frenzy this may attack again" is E3's Frenzy (R3543003). Disenchant is catalog data
//! (R7760020); Disenchanted, the same grants go to a random Unit in the deck (R7867001).

use jackioh_engine::prelude::*;

use crate::minerals::{MineralEffects, chosen, disenchant_cast};

pub const ID: &str = "stinkyscapeplus-050";

/// R81, R3547000: any Unit on either side. R656: these keywords only benefit their holder, so a
/// random cast that targets enemies aims this at friends.
fn targets() -> Vec<TargetDecl> {
    vec![TargetDecl { aim: Some(TargetAim::Help), ..TargetDecl::target(1, 1, json!({ "side": "any", "of": ["unit"] })) }]
}

fn effects(radiant: bool) -> MineralEffects {
    Arc::new(move |_ctx, target, _in_deck| {
        let mut kinds = vec!["Pierce", "Deft", "Frenzy"];
        if radiant {
            kinds.push("First Strike");
        }
        kinds
            .into_iter()
            .map(|kind| grant_keyword(json_as(json!({ "target": target, "keyword": { "kind": kind } }))))
            .collect()
    })
}

/// `disenchant` false: through Stinkyscape++ Balance Changes V (R767000).
fn graphite(radiant: bool, disenchant: bool) -> Script {
    Script {
        targets: targets(),
        cry: Some(hook(move |ctx| effects(radiant)(&*ctx, chosen(), false))),
        graveyard_triggers: if disenchant {
            vec![disenchant_cast("splus-050-disenchanted", effects(radiant))]
        } else {
            Vec::new()
        },
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: graphite(false, true),
        radiant: graphite(true, true),
    }
}

/// R767000: before Stinkyscape++ Balance Changes V gave it Disenchant.
pub fn script_before_balance_v() -> CardScripts {
    CardScripts {
        base: graphite(false, false),
        radiant: graphite(true, false),
    }
}

/// R767000: before the help aim shipped the target declared no aim.
pub fn script_before_help_aim() -> CardScripts {
    let old = vec![TargetDecl::target(1, 1, json!({ "side": "any", "of": ["unit"] }))];
    let now = script_before_balance_v();
    CardScripts {
        base: Script { targets: old.clone(), ..now.base },
        radiant: Script { targets: old, ..now.radiant },
    }
}

#[cfg(test)]
mod tests {
    use crate::testing::*;

    const GRAPHITE: &str = "stinkyscapeplus-050";
    const PALANTIR: &str = "classic-004"; // Palantir: steals the play and casts it at enemies (R831001).
    const MINE: &str = "stand-in (1) 3/3";
    const THEIRS: &str = "stand-in (1) 4/4";
    const FRAIL: &str = "stand-in (1) 1/1";

    fn board(radiant: bool, mine: Value, theirs: Value) -> Scenario {
        scenario(json!({
            "p1": { "hand": [card_spec(GRAPHITE, radiant), FILLER], "field": mine },
            "p2": { "hand": [FILLER], "field": theirs },
        }))
    }

    fn keyword_count(s: &Scenario, card: &CardInstance, kind: KeywordKind) -> usize {
        s.stats(card).keywords.iter().filter(|keyword| keyword.kind() == kind).count()
    }

    mod base {
        use super::*;

        #[test]
        fn r3547000_it_offers_any_unit_on_either_side_and_no_hero() {
            let s = board(false, json!([VANILLA]), json!([VANILLA]));
            let offered = s.play_targets(GRAPHITE);
            for unit in [s.unit_at(P1, 1), s.unit_at(P2, 1)] {
                assert!(offered.contains(&Selection::Instance { instance_id: unit.id }));
            }
            assert!(!offered.iter().any(|pick| matches!(pick, Selection::Hero { .. })));
        }

        #[test]
        fn pierce_deft_frenzy_and_no_first_strike() {
            let mut s = board(false, json!([VANILLA]), json!([]));
            let unit = s.unit_at(P1, 1);
            s.play(GRAPHITE, pick::targets(pick::instance(&unit)));
            for kind in [KeywordKind::Pierce, KeywordKind::Deft, KeywordKind::Frenzy] {
                assert_eq!(keyword_count(&s, &unit, kind), 1, "{kind:?}");
            }
            assert_eq!(keyword_count(&s, &unit, KeywordKind::FirstStrike), 0);
            s.expect_stats(&unit, json!({ "attack": 4, "health": 4 }));
        }

        #[test]
        fn a_kill_frees_another_attack_and_each_kill_the_next() {
            let mut s = board(false, json!([VANILLA]), json!([FRAIL, FRAIL, FRAIL]));
            let unit = s.unit_at(P1, 1);
            let frail: Vec<CardInstance> = (1..=3).map(|lane| s.unit_at(P2, lane)).collect();
            s.play(GRAPHITE, pick::targets(pick::instance(&unit)));

            s.attack(&unit, &frail[0]);
            assert!(s.unit(P2, 1).is_none(), "the first frail died");
            assert!(!s.card(&unit).exertion.attacked, "the kill frees a second attack (R3543003)");
            s.attack(&unit, &frail[1]);
            assert!(!s.card(&unit).exertion.attacked, "and a third");
            s.attack(&unit, &frail[2]);
            assert!(s.unit(P2, 3).is_none());
        }

        #[test]
        fn without_a_kill_there_is_no_second_attack() {
            let mut s = board(false, json!([VANILLA]), json!(["stand-in (1) 1/30"]));
            let unit = s.unit_at(P1, 1);
            let wall = s.unit_at(P2, 1);
            s.play(GRAPHITE, pick::targets(pick::instance(&unit)));
            s.attack(&unit, &wall);
            assert!(s.card(&unit).exertion.attacked);
            s.expect_refused(|s| s.attack(&unit, &wall));
        }

        #[test]
        fn an_enemy_unit_takes_all_three() {
            let mut s = board(false, json!([]), json!([VANILLA]));
            let theirs = s.unit_at(P2, 1);
            s.play(GRAPHITE, pick::targets(pick::instance(&theirs)));
            for kind in [KeywordKind::Pierce, KeywordKind::Deft, KeywordKind::Frenzy] {
                assert_eq!(keyword_count(&s, &theirs, kind), 1, "{kind:?}");
            }
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn pierce_deft_frenzy_and_first_strike() {
            let mut s = board(true, json!([VANILLA]), json!([]));
            let unit = s.unit_at(P1, 1);
            s.play(GRAPHITE, pick::targets(pick::instance(&unit)));
            for kind in [KeywordKind::Pierce, KeywordKind::Deft, KeywordKind::Frenzy, KeywordKind::FirstStrike] {
                assert_eq!(keyword_count(&s, &unit, kind), 1, "{kind:?}");
            }
        }

        #[test]
        fn first_strike_kills_the_defender_before_it_strikes_back_and_frees_another_attack() {
            let mut s = board(true, json!([VANILLA]), json!(["stand-in (1) 4/4", FRAIL]));
            let unit = s.unit_at(P1, 1);
            let (killer, frail) = (s.unit_at(P2, 1), s.unit_at(P2, 2));
            s.play(GRAPHITE, pick::targets(pick::instance(&unit)));

            s.attack(&unit, &killer);

            assert!(s.unit(P2, 1).is_none(), "the 4/4 died to the 4 attack");
            assert_eq!(s.card(&unit).damage, 0, "First Strike: it died before it struck back");
            assert!(!s.card(&unit).exertion.attacked);
            s.attack(&unit, &frail);
        }
    }

    /// A (1) Cost Spell, the Cost Palantir answers (R7203003): P1 plays it on their own Unit, P2's face-up
    /// Palantir steals it and casts it at enemies (R831001).
    fn stolen_rig() -> (Scenario, CardInstance, CardInstance) {
        let mut s = scenario(json!({
            "seed": "audit-aim",
            "p1": { "hand": [GRAPHITE], "field": [{ "def": MINE, "lane": 1 }],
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

        use crate::scripts::stinkyscape_plus::c050_graphite::{ID, script_before_help_aim};

        /// R767000: a game from before the help aim graphites the caster's enemy with a stolen cast.
        #[test]
        fn r767000_a_game_before_the_help_aim_graphites_the_casters_enemy_with_a_stolen_cast() {
            crate::under_kept(ID, script_before_help_aim(), || {
                let (s, mine, theirs) = stolen_rig();
                assert!(s.pile(P2, "graveyard").iter().any(|card| card.def_id == GRAPHITE), "P2 stole and cast it");
                for kind in [KeywordKind::Pierce, KeywordKind::Deft, KeywordKind::Frenzy] {
                    assert_eq!(keyword_count(&s, &mine, kind), 1, "the caster's enemy takes {kind:?}");
                    assert_eq!(keyword_count(&s, &theirs, kind), 0, "the caster's own Unit takes none");
                }
            });
        }
    }

    mod disenchant {
        use super::*;
        use crate::minerals::testing::{disenchanted, granted_kinds, no_unit_changes_nothing, one_unit_deck, the_deck_unit};

        #[test]
        fn r7867001_base_a_random_unit_in_the_deck_gains_pierce_deft_and_frenzy() {
            let s = disenchanted(super::super::ID, false, one_unit_deck());
            assert_eq!(
                granted_kinds(&the_deck_unit(&s)),
                [KeywordKind::Pierce, KeywordKind::Deft, KeywordKind::Frenzy]
            );
        }

        #[test]
        fn r7867001_radiant_a_random_unit_in_the_deck_gains_first_strike_too() {
            let s = disenchanted(super::super::ID, true, one_unit_deck());
            assert_eq!(
                granted_kinds(&the_deck_unit(&s)),
                [KeywordKind::Pierce, KeywordKind::Deft, KeywordKind::Frenzy, KeywordKind::FirstStrike]
            );
        }

        #[test]
        fn r7867001_with_no_unit_in_the_deck_nothing_happens() {
            no_unit_changes_nothing(super::super::ID, false);
            no_unit_changes_nothing(super::super::ID, true);
        }
    }
}
