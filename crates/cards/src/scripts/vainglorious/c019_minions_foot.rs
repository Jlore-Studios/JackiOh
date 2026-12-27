//! SPEC §8.16 VG #19 Minion's Foot (R384, R5236000, R5236002, R5237008, R5865301, R5865933, R767000).
//! Activate once a turn on both faces since #9686 (♾️ before, R5865933, `script_before_9686`):
//! `give_next_card_lucky` of `lucky` (R5865301). Base: each use spends Durability (R5236000), spent out to
//! the graveyard (R5236002). Aura: `cards_have_aura` (R5237008).

use jackioh_engine::prelude::*;

pub const ID: &str = "vainglorious-019";

const CRIT: i32 = 5;
const USES: i32 = 1;

fn face(uses: ActivationUses) -> Script {
    let lucky = ActivationDecl {
        id: "lucky".to_string(),
        label: "Your next card has Lucky".to_string(),
        uses,
        cost: None,
        targets: Vec::new(),
        modes: Vec::new(),
        can_activate: None,
        has: None,
        run: hook(|ctx| vec![give_next_card_lucky(json_as(json!({ "amount": param(&*ctx, "lucky") })))]),
    };
    Script {
        activations: vec![lucky],
        aura: Some(Arc::new(|args| cards_have_aura(Keyword::Crit { n: param_or(&args, "cardCrit", CRIT) })(args))),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    both(ActivationUses::Count(USES))
}

/// R767000: Activate ♾️.
pub fn script_before_9686() -> CardScripts {
    both(ActivationUses::Unlimited)
}

fn both(uses: ActivationUses) -> CardScripts {
    let base = face(uses);
    CardScripts { radiant: base.clone(), base }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::*;

    const SPELL: &str = "stand-in (1) Spell";
    const BODY: &str = "stand-in (1) 1/1";
    const DURABILITY: i32 = 1;
    const LUCKY: i32 = 5;

    fn foot(radiant: bool) -> Scenario {
        scenario(json!({
            "p1": {
                "hand": [BODY, SPELL, SPELL],
                "backrow": [{ "def": ID, "radiant": radiant, "faceUp": true }],
                "library": filler(6),
                "mana": 10,
            },
            "p2": { "hand": [SPELL], "library": filler(6) },
        }))
    }

    fn lucky_of(s: &Scenario, card: &str) -> i32 {
        lucky_on(s.state(), s.card(card))
    }

    #[test]
    fn declares_lucky_5_on_both_faces() {
        let def = crate::card_def(ID);
        let lucky = def.params.as_ref().and_then(|params| params.iter().find(|p| p.key == "lucky")).expect("lucky");
        assert_eq!((lucky.base, lucky.radiant), (LUCKY, LUCKY));
    }

    #[test]
    fn r5865301_a_use_gives_the_next_card_alone_lucky_5() {
        for radiant in [false, true] {
            let mut s = foot(radiant);
            s.activate(ID, json!({}));
            s.play(BODY, json!({ "zone": 1 }));
            assert_eq!(lucky_of(&s, BODY), LUCKY);
            s.play(SPELL, json!({}));
            let next = s.hand(P1);
            assert!(next.iter().all(|card| lucky_on(s.state(), card) == 0), "the second card gets none");
        }
    }

    #[test]
    fn r5236002_base_durability_1_is_one_use_and_spent_it_goes_to_the_graveyard() {
        let mut s = foot(false);
        assert_eq!(durability_left(s.state(), s.card(ID)), Some(DURABILITY));
        s.activate(ID, json!({}));
        s.expect_in_zone(ID, "graveyard");
        s.play(BODY, json!({ "zone": 1 }));
        assert_eq!(lucky_of(&s, BODY), LUCKY, "its use still waits for the next card");
    }

    #[test]
    fn r384_radiant_is_used_once_a_turn_with_no_durability_to_spend() {
        let mut s = foot(true);
        assert_eq!(durability_left(s.state(), s.card(ID)), None);
        s.activate(ID, json!({}));
        s.expect_refused(|s| s.activate(ID, json!({})));
        crate::next_turn_of(&mut s, P1);
        s.activate(ID, json!({}));
        s.play(BODY, json!({ "zone": 1 }));
        assert_eq!(lucky_of(&s, BODY), 2 * LUCKY);
    }

    /// R767000: before #9686 the Radiant Activate was unlimited.
    #[test]
    fn r5865933_an_older_games_radiant_gives_its_lucky_any_number_of_times_a_turn() {
        const USES: i32 = 4;
        crate::under_kept(ID, script_before_9686(), || {
            let mut s = foot(true);
            for _ in 0..USES {
                s.activate(ID, json!({}));
            }
            s.play(BODY, json!({ "zone": 1 }));
            assert_eq!(lucky_of(&s, BODY), LUCKY * USES);
        });
    }

    #[test]
    fn r5237008_its_aura_gives_its_controllers_units_crit_5_and_the_enemys_none() {
        for radiant in [false, true] {
            let mut s = scenario(json!({
                "p1": { "hand": [SPELL], "field": [BODY], "backrow": [{ "def": ID, "radiant": radiant, "faceUp": true }], "library": filler(4) },
                "p2": { "hand": [SPELL], "field": [BODY], "library": filler(4) },
            }));
            let crit = |s: &Scenario, player: PlayerId| {
                let unit = s.unit(player, 1).expect("a unit");
                s.stats(&unit.id).keywords.iter().find_map(|keyword| match keyword {
                    Keyword::Crit { n } => Some(*n),
                    _ => None,
                })
            };
            assert_eq!(crit(&s, P1), Some(CRIT));
            assert_eq!(crit(&s, P2), None);
            s.end_turn();
            assert_eq!(crit(&s, P1), Some(CRIT), "on either turn");
        }
    }

    #[test]
    fn r5237008_a_card_its_controller_is_resolving_has_the_auras_crit() {
        const POTION: &str = "vainglorious-075";
        let crits = |seed: &str, with_foot: bool| {
            let backrow = if with_foot { json!([{ "def": ID, "faceUp": true }]) } else { json!([]) };
            let mut s = scenario(json!({
                "seed": seed,
                "p1": { "hand": [POTION, SPELL], "backrow": backrow, "library": filler(4), "mana": 10 },
                "p2": { "hand": [SPELL], "library": filler(4) },
            }));
            let potion = s.card(POTION).id.clone();
            s.card_mut(&potion).stamped = Some(IndexMap::from([("effect".to_string(), 0)]));
            s.play(POTION, pick::targets(pick::hero(P2)));
            s.events().iter().any(|event| {
                let event = serde_json::to_value(event).unwrap_or_default();
                event["type"] == "damage" && event["crit"] == true && event["sourceId"] == potion.as_str()
            })
        };
        let seed = seed_where("foot-resolving", |seed| crits(seed, true));
        assert!(!crits(&seed, false), "without the aura the Spell has no Crit");
    }
}
