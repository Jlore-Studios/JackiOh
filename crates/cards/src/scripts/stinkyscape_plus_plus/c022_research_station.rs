//! SPEC §8.15 S++ #22 Research Station (R384, R5236000, R5236002).
//! Two Activates, add a Scanning Probe mk1 or mk2; one Durability.

use jackioh_engine::prelude::*;

pub const ID: &str = "stinkyscapeplusplus-022";

const PROBE_MK1: &str = "stinkyscape-166";
const PROBE_MK2: &str = "stinkyscape-167";
const USES: i32 = 1;

fn add_probe(id: &str, label: &str, probe: &'static str, radiant: bool) -> ActivationDecl {
    ActivationDecl {
        id: id.to_string(),
        label: label.to_string(),
        uses: ActivationUses::Count(USES),
        cost: None,
        targets: Vec::new(),
        modes: Vec::new(),
        can_activate: None,
        has: None,
        run: hook(move |_ctx| {
            vec![add_to_hand(json_as(
                json!({ "defId": probe, "radiant": radiant }),
            ))]
        }),
    }
}

fn station(radiant: bool) -> Script {
    let (mk1, mk2) = if radiant {
        (
            "Add a Radiant Scanning Probe mk1 to your hand",
            "Add a Radiant Scanning Probe mk2 to your hand",
        )
    } else {
        (
            "Add a Scanning Probe mk1 to your hand",
            "Add a Scanning Probe mk2 to your hand",
        )
    };
    Script {
        activations: vec![
            add_probe("probeMk1", mk1, PROBE_MK1, radiant),
            add_probe("probeMk2", mk2, PROBE_MK2, radiant),
        ],
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: station(false),
        radiant: station(true),
    }
}

#[cfg(test)]
mod tests {
    use jackioh_engine::effects::refresh_activates;
    use jackioh_engine::prelude::durability_left;
    use jackioh_engine::testkit::PlayerId::{P1, P2};
    use jackioh_engine::testkit::*;

    use super::ID;
    use crate::{filler, scenario};

    const MK1: &str = "stinkyscape-166";
    const MK2: &str = "stinkyscape-167";

    fn station(radiant: bool) -> Scenario {
        let mut s = scenario(json!({
            "p1": { "backrow": [{ "def": ID, "radiant": radiant, "faceUp": true }], "library": filler(4) },
            "p2": { "library": filler(4) },
        }));
        for player in [P1, P2] {
            s.state_mut().players[player].auto_end_turn = Some(false);
        }
        s
    }

    fn abilities(s: &Scenario) -> Vec<String> {
        let mut found: Vec<String> = Vec::new();
        for action in s.activations_of(ID) {
            if let ActionBody::Activate {
                ability: Some(ability),
                ..
            } = action
                && !found.contains(&ability)
            {
                found.push(ability);
            }
        }
        found
    }

    /// Uses one Activate; the cards it added to p1's hand.
    fn use_ability(s: &mut Scenario, ability: &str) -> Vec<CardInstance> {
        let held: Vec<String> = s.hand(P1).into_iter().map(|card| card.id).collect();
        s.activate(ID, json!({ "ability": ability }));
        s.hand(P1)
            .into_iter()
            .filter(|card| !held.contains(&card.id))
            .collect()
    }

    fn both_used(s: &mut Scenario) -> Vec<CardInstance> {
        let offered = abilities(s);
        assert_eq!(offered.len(), 2, "two Activates: {offered:?}");
        let mut added = Vec::new();
        for ability in &offered {
            added.extend(use_ability(s, ability));
        }
        added
    }

    mod base {
        use super::*;

        #[test]
        fn its_two_activates_add_a_scanning_probe_mk1_and_a_scanning_probe_mk2() {
            let mut s = station(false);
            let mut added = crate::def_ids(&both_used(&mut s));
            added.sort();
            assert_eq!(added, [MK1, MK2]);
        }

        #[test]
        fn r384_each_activate_is_once_a_turn() {
            let mut s = station(false);
            let first = abilities(&s)[0].clone();
            assert_eq!(use_ability(&mut s, &first).len(), 1);
            assert!(
                !abilities(&s).contains(&first),
                "a used Activate is no longer offered"
            );
            s.expect_refused(|s| s.activate(ID, json!({ "ability": first.as_str() })));
            assert_eq!(abilities(&s).len(), 1, "the other Activate is still offered");
        }

        #[test]
        fn r5236002_durability_4_is_shared_and_at_0_it_goes_to_the_graveyard() {
            let mut s = station(false);
            let card = s.card(ID).clone();
            both_used(&mut s);
            crate::run_as(&mut s, refresh_activates(), P1);
            both_used(&mut s);
            s.expect_in_zone(&card, "graveyard");
        }

        #[test]
        fn r5236000_after_three_uses_it_stays_with_one_durability_left() {
            let mut s = station(false);
            let card = s.card(ID).clone();
            both_used(&mut s);
            crate::run_as(&mut s, refresh_activates(), P1);
            let next = abilities(&s)[0].clone();
            use_ability(&mut s, &next);
            assert_eq!(durability_left(s.state(), s.card(&card)), Some(1));
            s.expect_in_zone(&card, "field");
        }

        #[test]
        fn r5236000_used_up_it_offers_no_activate() {
            let mut s = station(false);
            both_used(&mut s);
            crate::run_as(&mut s, refresh_activates(), P1);
            both_used(&mut s);
            crate::run_as(&mut s, refresh_activates(), P1);
            assert!(
                s.activations_of(ID).is_empty(),
                "a refresh gives no Durability back"
            );
        }

        #[test]
        fn the_base_faces_probes_are_not_radiant() {
            let mut s = station(false);
            for card in nonempty(both_used(&mut s), "the added probes") {
                let def_id = &card.def_id;
                assert!(!card.radiant, "{def_id}");
            }
        }

        #[test]
        fn nothing_reaches_the_opponents_hand() {
            let mut s = station(false);
            both_used(&mut s);
            assert!(s.hand(P2).is_empty());
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn its_activates_add_radiant_probes() {
            let mut s = station(true);
            let added = both_used(&mut s);
            let mut kinds = crate::def_ids(&added);
            kinds.sort();
            assert_eq!(kinds, [MK1, MK2]);
            assert!(added.iter().all(|card| card.radiant));
        }
    }
}
