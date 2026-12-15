//! SPEC §8.16 VG #52 Koshka (R5865100, R380, R4, R5865752).
//! Cry: add a random non-token Crystal-Item of the pool's sets (R380; Radiant: Radiant), a full hand burning
//! it (R4). Aura: it has Poisonous (§10.4 layer 5) while its controller has an acting Crystal-Item (R5865752).

use jackioh_engine::prelude::*;

pub const ID: &str = "vainglorious-052";

/// R5865752: an acting permanent of `card`'s controller tagged Crystal-Item (none Dormant); a card with no
/// definition (an AI's redacted hidden card) is none.
fn controls_crystal_item(state: &GameState, card: &CardInstance) -> bool {
    enemy_permanents(state, opponent_of(card.controller)).iter().any(|permanent| {
        jackioh_engine::catalog::find_def(Some(state), &permanent.def_id).is_some()
            && tags_of(state, permanent).contains(&Tag::CrystalItem)
    })
}

fn koshka(radiant: bool) -> Script {
    Script {
        cry: Some(hook(move |_ctx| {
            vec![add_random_from_catalog(json_as(json!({
                "query": { "tags": ["Crystal-Item"] },
                "radiant": radiant,
            })))]
        })),
        aura: Some(aura_hook(|args| {
            if !controls_crystal_item(args.state, args.self_) {
                return Vec::new();
            }
            let id = args.self_.id.clone();
            vec![AuraEntry {
                applies: Box::new(move |unit: &CardInstance| unit.id == id),
                mod_: StatMod { keywords: Some(vec![Keyword::Poisonous]), ..StatMod::default() },
            }]
        })),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts { base: koshka(false), radiant: koshka(true) }
}

#[cfg(test)]
mod tests {
    use super::ID;
    use crate::testing::*;

    /// VG #64 Void Battery, a Crystal-Item Field Spell.
    const BATTERY: &str = "vainglorious-064";

    fn poisonous(s: &Scenario) -> bool {
        s.stats(ID).keywords.iter().any(|keyword| keyword.kind() == KeywordKind::Poisonous)
    }

    fn adds_a_crystal_item(radiant: bool) {
        let _preview = preview_sets(&[SetName::Vainglorious]);
        for seed in 0..6 {
            let mut s = scenario(json!({
                "seed": format!("koshka-{seed}"),
                "p1": { "hand": [{ "def": ID, "radiant": radiant }, FILLER], "mana": 10 },
                "p2": { "hand": [FILLER] },
            }));
            s.play(ID, json!({}));
            let added: Vec<CardInstance> = s.hand(P1).into_iter().filter(|card| card.def_id != FILLER).collect();
            assert_eq!(added.len(), 1, "seed {seed}: one card added");
            assert!(card_def(&added[0].def_id).tags.contains(&Tag::CrystalItem), "{}", added[0].def_id);
            assert!(!card_def(&added[0].def_id).token);
            assert_eq!(added[0].radiant, radiant);
        }
    }

    fn koshka_beside(radiant: bool, mine: bool) -> Scenario {
        let (own, enemy) = if mine { (json!([BATTERY]), json!([])) } else { (json!([]), json!([BATTERY])) };
        scenario(json!({
            "p1": { "hand": [FILLER], "field": [{ "def": ID, "radiant": radiant }], "backrow": own },
            "p2": { "hand": [FILLER], "backrow": enemy },
        }))
    }

    /// The AI reads a redacted state, a hidden card's id the placeholder `ai:hidden` with no definition: the
    /// aura counts it as no Crystal-Item rather than panicking.
    #[test]
    fn r5865752_a_hidden_card_with_no_definition_is_no_crystal_item() {
        let mut s = koshka_beside(false, true);
        let battery = s.card(BATTERY).id.clone();
        s.state_mut()
            .players[P1]
            .backrow
            .iter_mut()
            .flatten()
            .filter(|card| card.id == battery)
            .for_each(|card| card.def_id = "ai:hidden".to_string());
        assert!(!poisonous(&s));
    }

    fn poisonous_with_a_battery(radiant: bool) {
        assert!(poisonous(&koshka_beside(radiant, true)), "radiant {radiant}: its own Crystal-Item");
        assert!(!poisonous(&koshka_beside(radiant, false)), "radiant {radiant}: the enemy's is not its controller's");
    }

    #[test]
    fn r5865752_a_stolen_crystal_item_is_its_controllers() {
        use jackioh_engine::effects::steal;
        for radiant in [false, true] {
            let mut s = koshka_beside(radiant, false);
            let battery = s.card(BATTERY).id.clone();
            run_as(&mut s, steal(json_as(json!({ "instanceId": battery }))), P1);
            assert_eq!(s.card(battery.as_str()).controller, P1, "stolen");
            assert_eq!(s.card(battery.as_str()).owner, P2);
            assert!(poisonous(&s), "radiant {radiant}: the stolen Crystal-Item is its controller's");
        }
    }

    #[test]
    fn r5865752_has_poisonous_only_while_its_controller_has_a_crystal_item() {
        poisonous_with_a_battery(false);
        poisonous_with_a_battery(true);
    }

    /// R5865752: a Crystal-Item counts for the side that controls it, not for its owner.
    #[test]
    fn r5865752_a_stolen_crystal_item_counts_for_its_thief() {
        let mut stolen = koshka_beside(false, true);
        let battery = must(stolen.backrow(P1, 1), "the battery").id;
        stolen.card_mut(&battery).owner = P2;
        assert!(poisonous(&stolen), "p1 controls p2's battery");
        let mut lent = koshka_beside(false, false);
        let battery = must(lent.backrow(P2, 1), "the battery").id;
        lent.card_mut(&battery).owner = P1;
        assert!(!poisonous(&lent), "p2 controls p1's battery");
    }

    mod base {
        use super::*;

        #[test]
        fn its_cry_adds_a_random_crystal_item() {
            adds_a_crystal_item(false);
        }

        #[test]
        fn no_crystal_item_no_poisonous() {
            let s = scenario(json!({ "p1": { "hand": [FILLER], "field": [ID] }, "p2": { "hand": [FILLER] } }));
            assert!(!poisonous(&s));
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn its_cry_adds_a_random_radiant_crystal_item() {
            adds_a_crystal_item(true);
        }
    }
}
