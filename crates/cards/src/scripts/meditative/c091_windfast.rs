//! M #91 Windfast (SPEC §8.8 row 91, R831006, R1202, R101, R391, R636, R80, R64, R1, R53, R692, R11).
//! `attack_from_hand` on both faces, `bounce_attacker` on the base only (R1202; the match rng picks
//! the Unit, R831006); a `death` hook shuffles in `meditative-091-1`, Radiant on the Radiant face. A
//! forced attack its substitute makes spends Windfast's exertion, not the substitute's (R7167000).

use jackioh_engine::effects::shuffle_into;
use jackioh_engine::prelude::*;

pub const ID: &str = "meditative-091";
pub const PRIME: &str = "meditative-091-1";

fn windfast(radiant_prime: bool) -> Script {
    Script {
        static_flags: Some(StaticFlags {
            tribute: Some(1),
            attack_from_hand: Some(true),
            bounce_attacker: if radiant_prime { None } else { Some(true) },
            ..Default::default()
        }),
        death: Some(hook(move |_| {
            vec![shuffle_into(json_as(json!({
                "defId": PRIME,
                "count": 1,
                "radiant": radiant_prime,
            })))]
        })),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: windfast(false),
        radiant: windfast(true),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    use crate::testing::*;

    const WINDFAST: &str = "meditative-091";
    const UNIT: &str = "core-011"; // Tempo Timmy: A plain Unit for the hand.
    const OTHER: &str = "stand-in (4) 14/14 R42/42"; // so two different Units can be held
    const GRUNT: &str = "core-011";
    const MUTATE: &str = "classic-078";

    mod m91_windfast {
        use super::*;

        mod base {
            use super::*;

            #[test]
            fn is_an_epic_catalyst_1_cost_1_1_with_tribute_1_rush_and_windfury() {
                crate::register_all();
                let def = crate::card_def(ID);
                assert_eq!(def.cost, CardCost::Fixed(1));
                assert_eq!(def.rarity, Rarity::Epic);
                assert!(def.tags.contains(&Tag::Catalyst));
                assert_eq!(
                    [def.base.attack, def.base.health, def.radiant.attack, def.radiant.health],
                    [Some(1), Some(1), Some(2), Some(2)]
                );
                assert!(def.base.keywords.contains(&Keyword::Windfury));
                assert!(def.radiant.keywords.contains(&Keyword::Windfury));
                assert_eq!(
                    def.base.text,
                    "Tribute 1, Rush, Windfury\nA random hand Unit is summoned to make each of its attacks, then Bounced.\nDeath: Shuffle a Windfurious Prime into your deck."
                );
                assert_eq!(def.refs, Some(vec![PRIME.to_string()]));
                let all = registered_scripts();
                let flags = all[ID].base.static_flags.as_ref().expect("flags");
                assert_eq!(flags.tribute, Some(1));
                assert_eq!(flags.attack_from_hand, Some(true));
                assert_eq!(flags.bounce_attacker, Some(true));
            }

            #[test]
            fn r1202_one_unit_in_hand_makes_the_attack_and_is_bounced() {
                let mut s = scenario(json!({
                    "p1": { "hand": [UNIT, FILLER], "field": [WINDFAST] },
                    "p2": { "hand": [FILLER] },
                }));
                s.attack(WINDFAST, "hero");
                s.expect_health(P2, HERO_HEALTH - 3);
                // The 3/3 survived (heroes strike nothing back), so it went home.
                s.expect_in_zone(UNIT, "hand");
                // Windfast spent its exertion without emitting its own declaration.
                let windfast = s.card(WINDFAST).id.clone();
                assert!(
                    find_instance(s.state(), &windfast)
                        .expect("Windfast")
                        .exertion
                        .attacked
                );
                let declarations: Vec<(String, Option<String>)> = s
                    .events()
                    .iter()
                    .filter_map(|event| match event {
                        GameEvent::AttackDeclared {
                            attacker_id,
                            instead_of,
                            ..
                        } => Some((attacker_id.clone(), instead_of.clone())),
                        _ => None,
                    })
                    .collect();
                assert_eq!(declarations.len(), 1);
                assert_eq!(declarations[0].1.as_deref(), Some(windfast.as_str()));
                assert_ne!(declarations[0].0, windfast);
            }

            #[test]
            fn r1202_windfury_summons_its_own_for_each_attack() {
                let mut s = scenario(json!({
                    "p1": { "hand": [UNIT, FILLER], "field": [WINDFAST] },
                    "p2": { "hand": [FILLER] },
                }));
                s.attack(WINDFAST, "hero");
                s.attack(WINDFAST, "hero");
                s.expect_health(P2, HERO_HEALTH - 6);
                s.expect_in_zone(UNIT, "hand");
            }

            #[test]
            fn r831006_several_units_ask_nothing_a_random_one_makes_the_attack() {
                let mut s = scenario(json!({
                    "p1": { "hand": [UNIT, OTHER, FILLER], "field": [WINDFAST] },
                    "p2": { "hand": [FILLER] },
                }));
                s.attack(WINDFAST, "hero");
                assert!(s.state().pending.is_none(), "no hand pick opens");
                assert!(s.state().players[P2].hero.health < HERO_HEALTH);
                s.expect_in_zone(UNIT, "hand");
                s.expect_in_zone(OTHER, "hand");
            }

            #[test]
            fn rush_and_windfury_on_both_faces() {
                crate::register_all();
                let def = crate::card_def(ID);
                for face in [&def.base, &def.radiant] {
                    let kinds: Vec<String> = face.keywords.iter().map(|keyword| keyword.kind().to_string()).collect();
                    assert_eq!(kinds, ["Rush", "Windfury"]);
                }
            }

            #[test]
            fn r1202_with_no_unit_in_hand_it_attacks_itself() {
                let mut s = scenario(json!({
                    "p1": { "hand": [FILLER], "field": [WINDFAST] },
                    "p2": { "hand": [FILLER] },
                }));
                s.attack(WINDFAST, "hero");
                s.expect_health(P2, HERO_HEALTH - 1);
            }

            #[test]
            fn death_shuffles_a_windfurious_prime_into_the_deck() {
                let mut s = scenario(json!({
                    "p1": { "hand": [FILLER], "field": [WINDFAST] },
                    "p2": { "hand": [FILLER], "field": [GRUNT] },
                }));
                s.end_turn();
                s.attack(GRUNT, WINDFAST);
                s.expect_in_zone(WINDFAST, "graveyard");
                let prime = s.state().players[P1]
                    .library
                    .iter()
                    .find(|card| card.def_id == PRIME)
                    .expect("the Prime in the deck");
                assert!(!prime.radiant, "the base face shuffles the base Prime");
            }
        }

        mod radiant {
            use super::*;

            #[test]
            fn r1202_radiant_is_2_2_and_keeps_the_substitute() {
                crate::register_all();
                let def = crate::card_def(ID);
                assert_eq!(
                    def.radiant.text,
                    "Tribute 1, Rush, Windfury\nA random hand Unit is summoned to make each of its attacks.\nDeath: Shuffle a Radiant Windfurious Prime into your deck."
                );
                let all = registered_scripts();
                let flags = all[ID].radiant.static_flags.as_ref().expect("flags");
                assert_eq!(flags.attack_from_hand, Some(true));
                assert_eq!(flags.bounce_attacker, None);
                let mut s = scenario(json!({
                    "p1": { "hand": [UNIT, FILLER], "field": [{ "def": WINDFAST, "radiant": true }] },
                    "p2": { "hand": [FILLER] },
                }));
                s.attack(WINDFAST, "hero");
                s.expect_health(P2, HERO_HEALTH - 3);
                s.expect_in_zone(UNIT, "field");
            }

            #[test]
            fn r7167000_r1202_windfasts_forced_attack_spends_windfast_not_its_substitute() {
                // C #78 Mutate Spell forces Windfast, its Plague Counter's carrier, to attack the enemy hero.
                let mut s = scenario(json!({
                    "p1": {
                        "hand": [UNIT, FILLER],
                        "field": [{ "def": WINDFAST, "radiant": true, "counters": { "plague": 1 } }],
                        "backrow": [MUTATE],
                    },
                    "p2": { "hand": [FILLER] },
                }));
                let windfast = s.card(WINDFAST).clone();
                s.activate(MUTATE, json!({ "targets": pick::instance(&windfast) }));
                let declared: Vec<(String, Option<String>, bool)> = s
                    .last_events()
                    .iter()
                    .filter_map(|event| match event {
                        GameEvent::AttackDeclared {
                            attacker_id,
                            instead_of,
                            forced,
                            ..
                        } => Some((attacker_id.clone(), instead_of.clone(), *forced)),
                        _ => None,
                    })
                    .collect();
                let substitute = s.card(UNIT).id.clone();
                assert_eq!(declared, vec![(substitute.clone(), Some(windfast.id.clone()), true)]);
                s.expect_health(P2, HERO_HEALTH - 3);
                s.expect_in_zone(substitute.as_str(), "field");
                // The attack is Windfast's (R1202): one of its two spent, the substitute's untouched.
                let spent = &s.card(windfast.id.as_str()).exertion;
                assert!(spent.attacked && spent.attacks.is_none());
                assert!(has_exertion(s.state(), s.card(windfast.id.as_str()), ExertionKind::Attack));
                assert_eq!(s.card(substitute.as_str()).exertion, Exertion::default());
            }

            #[test]
            fn radiant_death_shuffles_a_radiant_prime() {
                let mut s = scenario(json!({
                    "p1": { "hand": [FILLER], "field": [{ "def": WINDFAST, "radiant": true }] },
                    "p2": { "hand": [FILLER], "field": [GRUNT] },
                }));
                s.end_turn();
                s.attack(GRUNT, WINDFAST);
                let prime = s.state().players[P1]
                    .library
                    .iter()
                    .find(|card| card.def_id == PRIME)
                    .expect("the Prime in the deck");
                assert!(prime.radiant, "the Radiant face shuffles the Radiant Prime");
            }
        }
    }
}
