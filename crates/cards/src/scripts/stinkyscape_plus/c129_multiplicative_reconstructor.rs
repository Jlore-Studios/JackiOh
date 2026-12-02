//! SPEC §8.12 S+ #129 Multiplicative Reconstructor (§2.4, §5.1; R62, R65, R78, R215, R382, R1420, R3535000,
//! R3563000, R3565000, R3565001, R5382004).
//! At its controller's turn start (R62), before their draw, one `addRandomFromCatalog` from the Stinkyscape+
//! cards with any of the six Automa tags (R3565001), tokens out (§5.1, R382), cost read out of play (R65): Fortress
//! and Zenith. "It has no Overload" is the add's `noOverload` rider (R5382004): the card's Cry pays nothing
//! when played, and the field's reset (R78) or a graveyard (R215) takes the rider off. `script_before_5382`
//! replays the "no Tribute" rider, the add's `tribute` set to 0 (R3565000, R767000). Radiant adds it Radiant.
//! A full hand burns it (§2.4).

use jackioh_engine::prelude::*;

pub const ID: &str = "stinkyscapeplus-129";

const COST: i32 = 2;
/// R3565000: "it has no Tribute condition", through v0.7.0.
const NO_TRIBUTE: i32 = 0;

/// R3565001: "Automa" is any of the six Automa tags.
const AUTOMA: [Tag; 6] = [
    Tag::AutomaAlpha,
    Tag::AutomaBeta,
    Tag::AutomaGamma,
    Tag::AutomaDelta,
    Tag::AutomaOmega,
    Tag::AutomaZeta,
];

fn automa_cards() -> CatalogQueryArgs {
    json_as(json!({ "set": SetName::StinkyscapePlus, "anyTags": AUTOMA, "cost": COST }))
}

/// One face: `kept` adds the card with no Tribute, as v0.7.0 did, else with no Overload (R5382004).
fn reconstructor(radiant: bool, kept: bool) -> Script {
    Script {
        start_of_turn: Some(hook(move |_ctx| {
            let mut add = json!({ "query": automa_cards(), "radiant": radiant });
            if kept {
                add["tribute"] = json!(NO_TRIBUTE);
            } else {
                add["noOverload"] = json!(true);
            }
            vec![add_random_from_catalog(json_as(add))]
        })),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: reconstructor(false, false),
        radiant: reconstructor(true, false),
    }
}

/// R767000: the scripts through v0.7.0, whose add asked no Tribute; `KEPT_SCRIPTS` folds those replays under it.
pub fn script_before_5382() -> CardScripts {
    CardScripts {
        base: reconstructor(false, true),
        radiant: reconstructor(true, true),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use jackioh_engine::play_choices::{overload_waived_on, tribute_cost_of};
    use jackioh_engine::testkit::*;

    use crate::{filler, weapon_board};

    const P1: PlayerId = PlayerId::P1;
    const FILLER: &str = "core-005";
    const POOL: [&str; 2] = ["stinkyscapeplus-112", "stinkyscapeplus-117"];
    /// "Cry: Overload (1)", what each costs its controller's next refresh when nothing waived it (R5382004).
    const PRINTED_OVERLOAD: i32 = 1;

    fn reconstructing(radiant: bool, seed: &str) -> Scenario {
        weapon_board(
            seed,
            json!({
                "hand": [FILLER],
                "library": filler(6),
                "backrow": [{ "def": ID, "radiant": radiant }],
            }),
            json!({ "hand": [FILLER], "library": filler(6) }),
        )
    }

    /// The Stinkyscape+ cards p1 gained in the last step (the turn's draw adds a Core filler).
    fn gained(s: &Scenario) -> Vec<CardInstance> {
        s.last_events()
            .iter()
            .filter_map(|event| match event {
                GameEvent::AddedToHand { player: P1, instance_id, .. } => Some(s.card(instance_id).clone()),
                _ => None,
            })
            .filter(|card| crate::card_def(&card.def_id).set == SetName::StinkyscapePlus)
            .collect()
    }

    /// p1's next turn start, from their main phase; the one card it adds.
    fn next_turn(s: &mut Scenario) -> CardInstance {
        s.end_turn().end_turn();
        let mut cards = gained(s);
        assert_eq!(cards.len(), 1, "one card");
        cards.remove(0)
    }

    fn check_added(card: &CardInstance, radiant: bool) {
        assert!(POOL.contains(&card.def_id.as_str()), "{}", card.def_id);
        assert!(!crate::card_def(&card.def_id).is_token(), "{}", card.def_id);
        assert_eq!(card.zone.z(), ZoneName::Hand);
        assert_eq!(card.radiant, radiant, "{}", card.def_id);
    }

    /// R5382004: the card was added with no Overload: played, its Cry costs nothing next turn.
    fn check_pays_no_overload(s: &mut Scenario, card: &CardInstance) {
        assert!(overload_waived_on(s.card(card)), "{}", card.def_id);
        assert_eq!(tribute_cost_of(s.state(), s.card(card)), 0, "{}", card.def_id);
        s.state_mut().players.p1.mana.current = MAX_MANA;
        s.play(card.id.as_str(), json!({ "zone": 1 }));
        s.expect_in_zone(card.id.as_str(), "field");
        assert_eq!(s.state().players.p1.mana.next_turn_mod, 0, "{}", card.def_id);
    }

    #[test]
    fn r3565001_the_pool_is_fortress_and_zenith() {
        let _registered = reconstructing(false, "s129-pool");
        let mut found: Vec<String> =
            crate::query::pool(ID, &automa_cards()).iter().map(|def| def.id.clone()).collect();
        found.sort();
        let expected: Vec<String> = POOL.iter().map(|id| id.to_string()).collect();
        assert_eq!(found, expected);
    }

    #[test]
    fn nothing_at_the_opponents_start_of_turn() {
        let mut s = reconstructing(false, "s129-opponent");
        s.end_turn();
        assert!(gained(&s).is_empty());
    }

    mod base {
        use super::*;

        #[test]
        fn r3565001_adds_a_2_cost_automa_card() {
            let mut kinds: IndexSet<String> = IndexSet::new();
            for i in 0..30 {
                let mut s = reconstructing(false, &format!("s129-{i}"));
                let card = next_turn(&mut s);
                assert!(s.state().pending.is_none(), "no prompt opens");
                check_added(&card, false);
                kinds.insert(card.def_id.clone());
            }
            assert_eq!(kinds.len(), POOL.len(), "both are added: {kinds:?}");
        }

        #[test]
        fn r5382004_it_pays_no_overload() {
            for i in 0..4 {
                let mut s = reconstructing(false, &format!("s129-tribute-{i}"));
                let card = next_turn(&mut s);
                check_added(&card, false);
                check_pays_no_overload(&mut s, &card);
            }
        }

        #[test]
        fn r5382004_the_overload_comes_back_when_it_leaves_the_field() {
            let mut s = reconstructing(false, "s129-back");
            let card = next_turn(&mut s);
            check_pays_no_overload(&mut s, &card);
            crate::run_as(
                &mut s,
                bounce(json_as(json!({ "target": { "of": "instance", "instanceId": card.id } }))),
                P1,
            );
            s.expect_in_zone(card.id.as_str(), "hand");
            assert!(!overload_waived_on(s.card(&card)));
            s.state_mut().players.p1.mana.current = MAX_MANA;
            s.play(card.id.as_str(), json!({ "zone": 1 }));
            assert_eq!(s.state().players.p1.mana.next_turn_mod, -PRINTED_OVERLOAD);
        }

        /// R3565000, R767000: the kept script adds the card with its Tribute set to none.
        #[test]
        fn r3565000_the_kept_script_adds_it_with_no_tribute_and_its_overload() {
            crate::under_kept(ID, script_before_5382(), || {
                let mut s = reconstructing(false, "s129-kept");
                let card = next_turn(&mut s);
                assert_eq!(jackioh_engine::play_choices::tribute_set_on(s.card(&card)), Some(0));
                assert!(!overload_waived_on(s.card(&card)));
            });
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn r3565001_radiant_adds_a_radiant_2_cost_automa_card() {
            for i in 0..10 {
                let mut s = reconstructing(true, &format!("s129-r{i}"));
                let card = next_turn(&mut s);
                check_added(&card, true);
            }
        }

        #[test]
        fn r5382004_radiant_it_pays_no_overload() {
            for i in 0..4 {
                let mut s = reconstructing(true, &format!("s129-rtribute-{i}"));
                let card = next_turn(&mut s);
                check_added(&card, true);
                check_pays_no_overload(&mut s, &card);
            }
        }
    }
}
