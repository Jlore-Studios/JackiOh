//! SPEC §8.12 S+ #139 Operation Omega (§2.4, §5.1, §6.3; R60, R65, R78, R215, R382, R1181003, R1420, R3535000,
//! R3563000, R3565000, R3565001, R5382005, R5700010, R1175000).
//! Its Cry is one `addRandomFromCatalog` of `automa` cards (R386) from `query::AUTOMA_OMEGA` (R3565001, R8851000),
//! each a draw from the match rng (R60), unique while `UNIQUE_RANDOM_DRAWS` holds (R3563000). They keep their
//! printed Tribute unless the play was embiggened, when the add's `tribute` rider sets it to none (R3565000,
//! R5382005; `script_before_9280` sets 1, R5700010, R767000), kept in the hand and deck until the field's
//! reset (R78) or a graveyard (R215) takes it. Radiant adds them Radiant. A full hand burns the overflow (§2.4).

use jackioh_engine::prelude::*;

pub const ID: &str = "stinkyscapeplus-139";

/// R5382005: "Embiggened: they have no Tribute cost".
const EMBIGGENED_TRIBUTE: i32 = 0;
/// R5700010: "Their Tribute cost is 1 less", of the 2 printed until #9280.
const EMBIGGENED_TRIBUTE_BEFORE_9280: i32 = 1;
/// R3565000: "Embiggened: they have Tribute 2", through v0.7.0.
const EMBIGGENED_TRIBUTE_BEFORE_5382: i32 = 2;

fn automa_cards() -> CatalogQueryArgs {
    json_as(json!({ "set": SetName::StinkyscapePlus, "defId": crate::query::AUTOMA_OMEGA }))
}

/// One face; `embiggened_tribute` is the Tribute the cards have when the play was embiggened.
fn definition(radiant: bool, embiggened_tribute: i32) -> Script {
    Script {
        cry: Some(hook(move |ctx| {
            vec![add_random_from_catalog(AddRandomFromCatalogArgs {
                query: Some(automa_cards()),
                count: Some(param(ctx, "automa")),
                radiant: Some(radiant),
                tribute: ctx.embiggened.then(|| (embiggened_tribute + 1 - param_or(ctx, "tributeCut", 1)).max(0)),
                ..AddRandomFromCatalogArgs::default()
            })]
        })),
        ..Script::default()
    }
}

fn scripts(embiggened_tribute: i32) -> CardScripts {
    CardScripts {
        base: definition(false, embiggened_tribute),
        radiant: definition(true, embiggened_tribute),
    }
}

pub fn script() -> CardScripts {
    scripts(EMBIGGENED_TRIBUTE)
}

pub fn script_before_9280() -> CardScripts {
    scripts(EMBIGGENED_TRIBUTE_BEFORE_9280)
}

/// R767000: the scripts through v0.7.0, whose embiggened cards had Tribute 2.
pub fn script_before_5382() -> CardScripts {
    scripts(EMBIGGENED_TRIBUTE_BEFORE_5382)
}

pub fn script_before_5700() -> CardScripts {
    scripts(EMBIGGENED_TRIBUTE)
}

#[cfg(test)]
mod tests {
    use super::*;
    use jackioh_engine::play_choices::tribute_cost_of;
    use crate::testing::*;

    const COUNT: usize = 2;
    /// The embiggened price.
    const EMBIGGENED_MANA: i32 = 5;
    const POOL: [&str; 5] = ["stinkyscapeplus-114", "stinkyscapeplus-119", "stinkyscapeplus-123", "stinkyscapeplus-125", "stinkyscapeplus-127"];
    /// What each asks for when nothing has set it (R101).
    const PRINTED_TRIBUTE: i32 = 1;

    fn defining(radiant: bool, seed: &str, others: usize) -> Scenario {
        let mut hand = vec![json!(card_spec(ID, radiant))];
        hand.extend((0..others).map(|_| json!(FILLER)));
        scenario(json!({
            "seed": seed,
            "p1": { "hand": hand, "library": filler(4), "mana": EMBIGGENED_MANA },
            "p2": idle(),
        }))
    }

    fn added(s: &Scenario) -> Vec<CardInstance> {
        collect_events!(s.last_events(), GameEvent::AddedToHand { player: P1, instance_id, .. } => s.card(instance_id).clone())
    }

    fn check_added(cards: &[CardInstance], radiant: bool) {
        assert_eq!(cards.len(), COUNT, "{COUNT} cards");
        for card in cards {
            assert!(POOL.contains(&card.def_id.as_str()), "{}", card.def_id);
            let def = crate::card_def(&card.def_id);
            assert!(!def.is_token(), "{}", card.def_id);
            assert_eq!(card.zone.z(), ZoneName::Hand);
            assert_eq!(card.radiant, radiant, "{}", card.def_id);
        }
    }

    #[test]
    fn declared_automa_is_2() {
        let s = defining(false, "s139-declared", 0);
        let def = crate::card_def(ID);
        let param = def.params.as_ref().and_then(|params| params.first()).expect("a declared number");
        assert_eq!(param.key, "automa");
        assert_eq!((param.base, param.radiant), (COUNT as i32, COUNT as i32));
        assert_eq!(param_value(s.state(), Some(s.card(ID)), "automa", ParamValueOptions::default()), COUNT as i32);
    }

    #[test]
    fn r3565001_r8851000_the_pool_is_the_five_automa_omega_cards() {
        let _registered = defining(false, "s139-pool", 0);
        let found: Vec<String> = jackioh_engine::testkit::with_pool_shift(0, || {
            crate::query::pool(ID, &automa_cards()).iter().map(|def| def.id.clone()).collect()
        });
        assert_eq!(found, POOL);
    }

    mod base {
        use super::*;

        #[test]
        fn r3565001_adds_2_automa_omega_cards_keeping_their_tribute() {
            let mut kinds: IndexSet<String> = IndexSet::new();
            for i in 0..30 {
                let mut s = defining(false, &format!("s139-{i}"), 0);
                s.state_mut().players.p1.mana.current = 2;
                s.play(ID, json!({}));
                assert!(s.state().pending.is_none(), "no prompt opens");
                let cards = added(&s);
                check_added(&cards, false);
                for card in &cards {
                    assert_eq!(tribute_cost_of(s.state(), card), PRINTED_TRIBUTE, "{}", card.def_id);
                    assert!(!card.memory.contains_key(TRIBUTE_SET_KEY), "{}", card.def_id);
                    kinds.insert(card.def_id.clone());
                }
            }
            assert!(kinds.len() >= 3, "the cards vary: {kinds:?}");
        }

        #[test]
        fn r3565000_r5382005_embiggened_they_have_no_tribute_cost() {
            for i in 0..10 {
                let mut s = defining(false, &format!("s139-big-{i}"), 0);
                s.play(ID, json!({ "embiggen": true }));
                let cards = added(&s);
                check_added(&cards, false);
                for card in &cards {
                    assert_eq!(tribute_cost_of(s.state(), card), EMBIGGENED_TRIBUTE, "{}", card.def_id);
                }
            }
        }

        #[test]
        fn s2_4_a_full_hand_burns_the_overflow() {
            let mut s = defining(false, "s139-full", HAND_CAP as usize - 1);
            s.state_mut().players.p1.mana.current = 2;
            s.play(ID, json!({}));
            assert_eq!(added(&s).len(), 1, "one fits");
            let burned = s.last_events().iter().filter(|event| matches!(event, GameEvent::Burned { .. })).count();
            assert_eq!(burned, COUNT - 1);
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn r3565001_radiant_adds_2_radiant_automa_omega_cards() {
            for i in 0..10 {
                let mut s = defining(true, &format!("s139-r{i}"), 0);
                s.state_mut().players.p1.mana.current = 2;
                s.play(ID, json!({}));
                let cards = added(&s);
                check_added(&cards, true);
                for card in &cards {
                    assert_eq!(tribute_cost_of(s.state(), card), PRINTED_TRIBUTE, "{}", card.def_id);
                }
            }
        }

        #[test]
        fn r3565000_r5382005_radiant_embiggened_they_have_no_tribute_cost() {
            for i in 0..10 {
                let mut s = defining(true, &format!("s139-rbig-{i}"), 0);
                s.play(ID, json!({ "embiggen": true }));
                let cards = added(&s);
                check_added(&cards, true);
                for card in &cards {
                    assert_eq!(tribute_cost_of(s.state(), card), EMBIGGENED_TRIBUTE, "{}", card.def_id);
                }
            }
        }

        /// R5700010, R767000: until #9280 the embiggened play set their Tribute to 1.
        #[test]
        fn r5700010_r767000_before_9280_embiggened_their_tribute_cost_was_set_to_1() {
            crate::under_kept(ID, script_before_9280(), || {
                for radiant in [false, true] {
                    let mut s = defining(radiant, &format!("s139-kept-9280-{radiant}"), 0);
                    s.play(ID, json!({ "embiggen": true }));
                    let cards = added(&s);
                    check_added(&cards, radiant);
                    for card in &cards {
                        assert!(card.memory.contains_key(TRIBUTE_SET_KEY), "{}: set, not printed", card.def_id);
                        let tribute = tribute_cost_of(s.state(), card);
                        assert_eq!(tribute, EMBIGGENED_TRIBUTE_BEFORE_9280, "{}", card.def_id);
                    }
                }
            });
        }

        #[test]
        fn r5382005_r767000_before_5700_embiggened_they_had_no_tribute_cost() {
            crate::under_kept(ID, script_before_5700(), || {
                for radiant in [false, true] {
                    let mut s = defining(radiant, &format!("s139-kept-{radiant}"), 0);
                    s.play(ID, json!({ "embiggen": true }));
                    let cards = added(&s);
                    check_added(&cards, radiant);
                    for card in &cards {
                        assert_eq!(tribute_cost_of(s.state(), card), 0, "{}", card.def_id);
                    }
                }
            });
        }
    }
}
