//! SPEC §8.16 VG #70 Windmill (R384, R1221, R5236000, R5865932).
//! Two Activates, each once a turn (R384), each use spending one of its Durability (R5236000; at 0 both are
//! refused). "A random Tribute card" (R5865932) is R1221's pool: the non-token cards of the sets that ship
//! whose base face prints a Tribute cost (`tribute: true`), one draw of the match rng, `add_random_from_catalog`
//! into its controller's hand, Radiant on the Radiant face; a full hand burns it (§2.4). The other is a
//! `summon` of a Sheep Token (Core's) into the leftmost open unit zone (R64), Radiant on the Radiant face;
//! with none open nothing is summoned (R129) and the use is spent all the same.

use jackioh_engine::prelude::*;

pub const ID: &str = "vainglorious-070";

/// Core's Sheep Token.
const SHEEP: &str = "core-t-sheep";
const USES: i32 = 1;

fn activation(id: &str, label: String, run: Hook) -> ActivationDecl {
    ActivationDecl {
        id: id.to_string(),
        label,
        uses: ActivationUses::Count(USES),
        cost: None,
        targets: Vec::new(),
        modes: Vec::new(),
        can_activate: None,
        has: None,
        run,
    }
}

fn face(radiant: bool) -> Script {
    let tribute = activation(
        "tribute",
        if radiant {
            "Add a random Radiant Tribute card to your hand".to_string()
        } else {
            "Add a random Tribute card to your hand".to_string()
        },
        hook(move |_ctx| {
            vec![add_random_from_catalog(json_as(json!({
                "query": { "tribute": true },
                "count": 1,
                "radiant": radiant,
            })))]
        }),
    );
    let sheep = activation(
        "sheep",
        if radiant {
            "Summon a Radiant Sheep Token".to_string()
        } else {
            "Summon a Sheep Token".to_string()
        },
        hook(move |_ctx| vec![summon(json_as(json!({ "defId": SHEEP, "radiant": radiant })))]),
    );
    Script {
        activations: vec![tribute, sheep],
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: face(false),
        radiant: face(true),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::*;

    const SPELL: &str = "stand-in (1) Spell";
    const DURABILITY: i32 = 3;
    const RADIANT_DURABILITY: i32 = 4;

    fn windmill(radiant: bool) -> Scenario {
        scenario(json!({
            "p1": {
                "hand": [SPELL],
                "backrow": [{ "def": ID, "radiant": radiant, "faceUp": true }],
                "library": filler(8),
            },
            "p2": { "hand": [SPELL], "library": filler(8) },
        }))
    }

    fn use_it<'a>(s: &'a mut Scenario, which: &str) -> &'a mut Scenario {
        s.activate(ID, json!({ "ability": which }))
    }

    fn added(s: &Scenario) -> Vec<CardInstance> {
        s.hand(P1).into_iter().filter(|card| card.def_id != SPELL).collect()
    }

    fn sheep(s: &Scenario) -> Vec<CardInstance> {
        (1..=5).filter_map(|lane| s.unit(P1, lane)).filter(|unit| unit.def_id == SHEEP).collect()
    }

    #[test]
    fn declares_no_tuned_numbers() {
        assert!(crate::card_def(ID).params.is_none());
    }

    #[test]
    fn r5865932_base_adds_a_random_card_printing_a_tribute_cost() {
        let mut s = windmill(false);
        use_it(&mut s, "tribute");
        let cards = added(&s);
        assert_eq!(cards.len(), 1, "{cards:?}");
        let def = crate::card_def(&cards[0].def_id);
        assert!(!def.token);
        let pool = crate::query::query(&json_as(json!({ "tribute": true })));
        assert!(pool.iter().any(|card| card.id == def.id), "{} prints a Tribute cost", def.id);
        assert!(!cards[0].radiant);
    }

    #[test]
    fn r384_base_summons_a_sheep_and_each_activate_is_once_a_turn() {
        let mut s = windmill(false);
        use_it(&mut s, "sheep");
        let sheep = sheep(&s);
        assert_eq!(sheep.len(), 1);
        assert!(!sheep[0].radiant);
        s.expect_refused(|s| use_it(s, "sheep"));
        use_it(&mut s, "tribute");
        s.expect_refused(|s| use_it(s, "tribute"));
    }

    #[test]
    fn r5236000_both_activates_spend_one_durability_3_then_it_is_spent() {
        let mut s = windmill(false);
        assert_eq!(durability_left(s.state(), s.card(ID)), Some(DURABILITY));
        use_it(&mut s, "sheep");
        use_it(&mut s, "tribute");
        assert_eq!(durability_left(s.state(), s.card(ID)), Some(DURABILITY - 2));
        s.end_turn();
        s.end_turn();
        use_it(&mut s, "sheep");
        assert_eq!(durability_left(s.state(), s.card(ID)), Some(0));
        s.expect_refused(|s| use_it(s, "tribute"));
    }

    #[test]
    fn radiant_has_durability_4_and_makes_radiant_cards() {
        let mut s = windmill(true);
        assert_eq!(durability_left(s.state(), s.card(ID)), Some(RADIANT_DURABILITY));
        use_it(&mut s, "sheep");
        use_it(&mut s, "tribute");
        assert!(sheep(&s)[0].radiant);
        assert!(added(&s)[0].radiant);
    }
}
