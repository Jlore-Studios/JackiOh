//! M #45.1 Knowledge Breaker Prime (SPEC §8.8 row 45.1, §7; R1043, R1176000, R380, R3563000, R33, R64, R13,
//! R46, R1421, R1042). Five `summon_random` Traps then `destroy_all` (Radiant: `exile_all`), a Chinese card
//! counting as CN (R1176000), then Knowledge Breaker's Aura, Cloaked for the Units in its controller's hand
//! (`cloak_hand_aura`, R1043).

use jackioh_engine::alt_play::cloak_hand_aura;
use jackioh_engine::prelude::*;

use crate::query::TRAP_TYPES;

pub const ID: &str = "meditative-045-1";

fn prime(radiant: bool) -> Script {
    Script {
        cry: Some(hook(move |ctx| {
            let count = param(&*ctx, "traps");
            let mut effects: Vec<Effect> = (0..count)
                .map(|_| {
                    let mut args = json!({
                        "query": { "type": TRAP_TYPES },
                        "player": "self",
                    });
                    if radiant {
                        args["radiant"] = json!(true);
                    }
                    summon_random(json_as(args))
                })
                .collect();
            let scope = json!({
                "side": "any",
                "rows": ["units", "backrow"],
                "tags": ["CN", "KY"],
                "excludeSelf": true,
            });
            if radiant {
                effects.push(exile_all(json_as(scope)));
            } else {
                effects.push(destroy_all(json_as(scope)));
            }
            effects
        })),
        aura: Some(cloak_hand_aura(CardType::Unit)),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: prime(false),
        radiant: prime(true),
    }
}

#[cfg(test)]
mod tests {
    use jackioh_engine::prelude::keywords_of;
    use crate::testing::*;

    const PRIME: &str = "meditative-045-1";
    const BREAKER: &str = "meditative-045";
    const CN_UNIT: &str = "meditative-039";
    const KY_UNIT: &str = "meditative-079";
    const VANILLA: &str = "core-008";
    const BEAUTY: &str = "meditative-039-5";

    fn trap_count(s: &Scenario, player: PlayerId) -> usize {
        s.state().players[player]
            .backrow
            .iter()
            .flatten()
            .filter(|card| {
                matches!(
                    jackioh_engine::faces::card_type_of(s.state(), card),
                    CardType::Trap | CardType::FieldTrap
                )
            })
            .count()
    }

    fn translated_board(seed: &str, radiant_face: bool) -> (Scenario, Vec<String>, String) {
        let mut s = scenario(json!({
            "seed": seed,
            "p1": {
                "mana": 8,
                "hand": [{ "def": PRIME, "radiant": radiant_face }],
                "field": [{ "def": VANILLA, "lane": 1 }, { "def": VANILLA, "lane": 2 }],
                "library": [VANILLA],
            },
            "p2": { "hand": [VANILLA], "field": [{ "def": VANILLA, "lane": 1 }], "library": [VANILLA] },
        }));
        let translated = vec![
            s.unit(P1, 1).expect("p1's Vanilla").id,
            s.unit(P2, 1).expect("p2's Vanilla").id,
        ];
        for id in &translated {
            s.card_mut(id).chinese = Some(true);
        }
        let english = s.unit(P1, 2).expect("p1's other Vanilla").id;
        (s, translated, english)
    }

    mod base {
        use super::*;

        #[test]
        fn cry_sets_five_random_traps_fewer_on_a_full_backrow() {
            // The Traps are random and one may leave at once (C #88 Siphon Squad Tributes itself while the
            // opponent has no Units, R403): each scene is the first seed where none does (#848).
            let played = |seed: &str, backrow: Value| {
                let mut s = scenario(json!({
                    "seed": seed,
                    "p1": { "mana": 8, "hand": [PRIME], "backrow": backrow, "library": [VANILLA] },
                    "p2": { "hand": [VANILLA], "library": [VANILLA] },
                }));
                let prime = s.hand(P1).iter().find(|card| card.def_id == PRIME).cloned().unwrap();
                s.play(&prime.id, json!({ "zone": 1 }));
                s
            };
            let stays = |s: &Scenario| {
                !s.last_events()
                    .iter()
                    .any(|event| matches!(event, GameEvent::Destroyed { .. }))
            };
            let seed = seed_where("prime-traps", |seed| stays(&played(seed, json!([]))));
            assert_eq!(trap_count(&played(&seed, json!([])), P1), 5);

            // Three backrow zones taken by Field Spells (no Trap count sees them): only two Traps fit.
            let wells = json!([{ "def": MANA_WELL }, { "def": MANA_WELL }, { "def": MANA_WELL }]);
            let seed = seed_where("prime-traps-full", |seed| stays(&played(seed, wells.clone())));
            assert_eq!(trap_count(&played(&seed, wells), P1), 2);
        }

        #[test]
        fn r1042_destroys_other_cn_ky_permanents_face_down_included_indestructible_stays() {
            // The kept Aura (v0.6.13h) Cloaks the spare CN Unit in hand.
            crate::under_kept(
                BREAKER,
                crate::scripts::meditative::c045_knowledge_breaker::script_v0_6_13h(),
                || {
                    let mut s = scenario(json!({
                        "seed": "prime-destroy",
                        "p1": {
                            "mana": 8,
                            "hand": [PRIME, CN_UNIT],
                            "field": [
                                { "def": BREAKER, "lane": 1 },
                                { "def": KY_UNIT, "lane": 2 },
                                { "def": ROCK, "lane": 3 },
                            ],
                            "library": [VANILLA],
                        },
                        "p2": {
                            "hand": [VANILLA],
                            "field": [
                                { "def": CN_UNIT, "lane": 1 },
                                { "def": BEAUTY, "lane": 2 },
                            ],
                            "library": [VANILLA],
                        },
                    }));
                    // The Beauty is given Indestructible: the CN permanent that stays.
                    let beauty = s.unit(P2, 2).expect("the Beauty").id;
                    s.card_mut(beauty.as_str()).granted_keywords.push(Keyword::Indestructible);
                    // A CN/KY unit set face-down is a permanent too: set the spare CN Unit first, Cloaked by the
                    // kept Aura.
                    let spare = s.hand(P1).iter().find(|card| card.def_id == CN_UNIT).cloned().unwrap();
                    s.play(&spare.id, json!({ "zone": 1, "row": "backrow", "faceDown": "cloaked" }));
                    let prime = s.hand(P1).iter().find(|card| card.def_id == PRIME).cloned().unwrap();
                    s.play(&prime.id, json!({ "zone": 4 }));
                    // Every other CN or KY permanent is gone, the set CN Unit and the Breaker too.
                    assert!(s.unit(P1, 1).is_none());
                    assert!(s.unit(P1, 2).is_none());
                    assert!(s.unit(P2, 1).is_none());
                    assert!(s.backrow(P1, 1).is_none());
                    // The given-Indestructible CN Jade Beauty stays (R46); the untagged Rock is not reached; the
                    // Prime is not "other".
                    assert_eq!(s.unit(P2, 2).map(|card| card.def_id), Some(BEAUTY.to_string()));
                    assert_eq!(s.unit(P1, 3).map(|card| card.def_id), Some(ROCK.to_string()));
                    assert_eq!(s.unit(P1, 4).map(|card| card.def_id), Some(PRIME.to_string()));
                },
            );
        }

        #[test]
        fn r1176000_destroys_a_translated_permanent_and_spares_an_english_one() {
            let (mut s, translated, english) = translated_board("prime-translated", false);
            let prime = s.hand(P1).iter().find(|card| card.def_id == PRIME).cloned().unwrap();
            s.play(&prime.id, json!({ "zone": 3 }));
            // A Trap the Cry set may return one (Classic #14 on this seed, #1884): check the destruction, not the zone.
            let destroyed: Vec<String> = collect_events!(s.events(), GameEvent::Destroyed { instance_id, .. } => instance_id.clone());
            for id in &translated {
                assert!(destroyed.contains(id), "{id} destroyed: {destroyed:?}");
            }
            assert_eq!(s.unit(P1, 2).expect("the English Vanilla stands").id, english);
        }

        #[test]
        fn r1043_its_aura_cloaks_the_units_in_your_hand_as_the_breakers_does() {
            let s = scenario(json!({
                "seed": "prime-aura",
                "p1": {
                    "mana": 8,
                    "hand": [VANILLA],
                    "field": [{ "def": PRIME, "lane": 1 }],
                    "library": [VANILLA],
                },
                "p2": { "hand": [VANILLA], "library": [VANILLA] },
            }));
            let unit = s.hand(P1).iter().find(|card| card.def_id == VANILLA).cloned().unwrap();
            assert!(
                keywords_of(s.state(), s.card(&unit.id))
                    .iter()
                    .any(|keyword| keyword.kind() == KeywordKind::Cloaked)
            );
            let set_plays: Vec<_> = s
                .plays_of(&unit)
                .into_iter()
                .filter(|action| matches!(action, ActionBody::Play { face_down: Some(_), .. }))
                .collect();
            assert!(!set_plays.is_empty());
            assert!(
                set_plays
                    .iter()
                    .all(|action| matches!(action, ActionBody::Play { face_down: Some(RevealAt::Cloaked), .. }))
            );
        }

        #[test]
        fn r1043_both_faces_print_the_cloaked_aura() {
            let def = crate::card_def(PRIME);
            for face in [&def.base, &def.radiant] {
                assert!(face.text.ends_with("\nAura: Your Units have Cloaked."), "{}", face.text);
            }
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn r1176000_radiant_exiles_a_translated_permanent_and_spares_an_english_one() {
            let (mut s, translated, english) = translated_board("prime-translated-radiant", true);
            let prime = s.hand(P1).iter().find(|card| card.def_id == PRIME).cloned().unwrap();
            s.play(&prime.id, json!({ "zone": 3 }));
            for id in &translated {
                s.expect_in_zone(id, "exile");
            }
            assert_eq!(s.unit(P1, 2).expect("the English Vanilla stands").id, english);
        }

        #[test]
        fn r1042_radiant_exiles_with_radiant_traps() {
            let def = crate::card_def(PRIME);
            // Rush alone, as the base.
            assert_eq!(def.radiant.keywords, vec![Keyword::Rush]);
            assert_eq!(def.base.keywords, def.radiant.keywords);
            let played = |seed: &str| {
                let mut s = scenario(json!({
                    "seed": seed,
                    "p1": {
                        "mana": 8,
                        "hand": [card_spec(PRIME, true)],
                        "field": [{ "def": CN_UNIT, "lane": 1 }],
                        "library": [VANILLA],
                    },
                    "p2": {
                        "hand": [VANILLA],
                        "field": [{ "def": KY_UNIT, "lane": 1 }, { "def": BEAUTY, "lane": 2 }],
                        "library": [VANILLA],
                    },
                }));
                let prime = s.hand(P1).iter().find(|card| card.def_id == PRIME).cloned().unwrap();
                s.play(&prime.id, json!({ "zone": 2 }));
                s
            };
            // As in the base face's scene, a Trap may leave at once (C #88 Siphon Squad Tributes itself once the
            // exile leaves the opponent no Units, R403): this is the first seed where none does (#848), since the
            // pool's draws move as sets ship (R8144000).
            let seed = seed_where("prime-exile", |seed| {
                !played(seed)
                    .last_events()
                    .iter()
                    .any(|event| matches!(event, GameEvent::Destroyed { .. }))
            });
            let s = played(&seed);
            let prime = s.card(PRIME).clone();
            let worn = keywords_of(s.state(), s.card(&prime.id));
            assert!(worn.contains(&Keyword::Rush) && !worn.contains(&Keyword::Poisonous), "{worn:?}");
            // Exiled, not destroyed: neither graveyard holds them, and exile beats an Indestructible Jade Beauty
            // (through v0.6.7k) as any card.
            assert!(s.unit(P1, 1).is_none());
            assert!(s.unit(P2, 1).is_none());
            assert!(s.unit(P2, 2).is_none());
            for player in [P1, P2] {
                assert!(
                    !s.state().players[player]
                        .graveyard
                        .iter()
                        .any(|card| [CN_UNIT, KY_UNIT, BEAUTY].contains(&card.def_id.as_str()))
                );
            }
            assert!(
                s.state().players[P1]
                    .exile
                    .iter()
                    .any(|card| card.def_id == CN_UNIT)
            );
            assert!(
                s.state().players[P2]
                    .exile
                    .iter()
                    .any(|card| card.def_id == KY_UNIT)
            );
            assert_eq!(trap_count(&s, P1), 5);
            assert!(s.state().players[P1].backrow.iter().flatten().all(|card| card.radiant));
        }
    }
}
