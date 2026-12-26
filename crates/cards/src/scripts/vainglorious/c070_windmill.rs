//! SPEC §8.16 VG #70 Windmill (R384, R1221, R5236000, R5236002, R5865932, R767000, R1220, R9280004).
//! Two Activates, each once a turn (R384), each spending Durability (R5236000), spent out to the graveyard
//! (R5236002): a random card of R1221's Tribute pool (R5865932), or a Sheep Token (R64, R129).

use jackioh_engine::prelude::*;

pub const ID: &str = "vainglorious-070";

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
        static_flags: Some(StaticFlags {
            // R9280004: "Can be Tributed like a Unit".
            tributed_like_a_unit: Some(true),
            ..StaticFlags::default()
        }),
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

pub fn script_before_9280() -> CardScripts {
    let before = |radiant: bool| Script {
        static_flags: None,
        ..face(radiant)
    };
    CardScripts {
        base: before(false),
        radiant: before(true),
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
    fn r5236002_both_activates_spend_one_durability_3_then_it_goes_to_the_graveyard() {
        let mut s = windmill(false);
        assert_eq!(durability_left(s.state(), s.card(ID)), Some(DURABILITY));
        use_it(&mut s, "sheep");
        use_it(&mut s, "tribute");
        assert_eq!(durability_left(s.state(), s.card(ID)), Some(DURABILITY - 2));
        s.end_turn();
        s.end_turn();
        use_it(&mut s, "sheep");
        s.expect_in_zone(ID, "graveyard");
    }

    /// (4), Tribute 1.
    const TRIBUTED: &str = "traininggrounds-054";
    /// Its Tribute may take the opponent's Units.
    const LAVA_GOLEM: &str = "core-055";
    const VANILLA: &str = "core-008";

    fn to_tribute(radiant: bool, owner: &str) -> Scenario {
        let mut s = scenario(json!({
            "p1": { "hand": [TRIBUTED, LAVA_GOLEM], "field": [VANILLA], "mana": 20, "library": filler(4) },
            "p2": { "hand": [SPELL], "library": filler(4) },
        }));
        let player = if owner == "p1" { P1 } else { P2 };
        crate::run_as(&mut s, summon(json_as(json!({ "defId": ID, "radiant": radiant }))), player);
        s
    }

    fn offered(s: &Scenario) -> bool {
        let mill = s.card(ID).id.clone();
        let card = s.card(TRIBUTED).id.clone();
        s.plays_of(&card).iter().any(
            |play| matches!(play, ActionBody::Play { tributes: Some(paid), .. } if *paid == [mill.clone()]),
        )
    }

    #[test]
    fn r9280004_it_pays_a_tribute_as_a_unit_does_and_goes_to_the_graveyard() {
        for radiant in [false, true] {
            let mut s = to_tribute(radiant, "p1");
            assert!(offered(&s), "radiant {radiant}");
            let mill = s.card(ID).id.clone();
            s.play(TRIBUTED, json!({ "zone": 2, "tributes": [mill.as_str()] }));
            s.expect_in_zone(TRIBUTED, "field");
            s.expect_in_zone(mill.as_str(), "graveyard");
            s.expect_in_zone(VANILLA, "field");
        }
    }

    #[test]
    fn r9280004_a_tribute_that_takes_enemy_units_takes_an_enemy_windmill_and_no_other_does() {
        let mut s = to_tribute(false, "p2");
        // Lava Golem's Tribute 3: p1's two Units and the opponent's Windmill.
        crate::run_as(&mut s, summon(json_as(json!({ "defId": VANILLA }))), P1);
        assert!(!offered(&s), "the opponent's pays only for a card that says so");
        let mill = s.card(ID).id.clone();
        let golem = s.card(LAVA_GOLEM).id.clone();
        assert!(s.plays_of(&golem).iter().any(
            |play| matches!(play, ActionBody::Play { tributes: Some(paid), .. } if paid.contains(&mill)),
        ));
    }

    #[test]
    fn r9280004_r1220_a_dormant_or_untributable_windmill_pays_nothing_and_it_is_no_unit() {
        let mut s = to_tribute(false, "p1");
        assert!(jackioh_engine::zones::active_units_of(s.state(), P1).iter().all(|unit| unit.def_id != ID));
        s.card_mut(ID).granted_keywords.push(json_as(json!({ "kind": "Untributable" })));
        assert!(!offered(&s));
        s.card_mut(ID).granted_keywords.clear();
        assert!(offered(&s));
        s.card_mut(ID).slumber = Some(jackioh_engine::state::Slumber { turns: Some(2) });
        assert!(!offered(&s), "R1839000");
    }

    /// Turtinator, whose Activate Tributes a Unit of yours for its Attack.
    const TURTINATOR: &str = "classic-021";

    #[test]
    fn r9280004_it_pays_an_activates_tribute_cost() {
        for (scripts, pays) in [(script(), true), (script_before_9280(), false)] {
            crate::under_kept(ID, scripts, || {
                let mut s = scenario(json!({
                    "p1": {
                        "field": [TURTINATOR],
                        "backrow": [{ "def": ID, "faceUp": true }],
                        "library": filler(4),
                    },
                    "p2": { "hand": [SPELL], "library": filler(4) },
                }));
                let mill = s.card(ID).id.clone();
                let paid = json!({ "tributes": [mill.as_str()], "targets": pick::hero("p2") });
                let listed = legal_actions(s.state(), P1).iter().any(
                    |action| matches!(action, ActionBody::Activate { tributes: Some(paid), .. } if *paid == [mill.clone()]),
                );
                assert_eq!(listed, pays);
                if pays {
                    s.activate(TURTINATOR, paid);
                    s.expect_in_zone(mill.as_str(), "graveyard");
                } else {
                    s.expect_refused(|s| s.activate(TURTINATOR, paid));
                }
            });
        }
    }

    #[test]
    fn r9280004_a_fusion_holding_it_still_pays() {
        const OTHER: &str = "classic-081"; // The Power to Thrive: a Field Spell that pays no Tribute
        let mut s = to_tribute(false, "p1");
        crate::run_as(&mut s, summon(json_as(json!({ "defId": OTHER }))), P1);
        let other = s.card(OTHER).id.clone();
        let mill = s.card(ID).id.clone();
        let fuse = json!({ "targetInstanceId": other, "instanceIds": [mill] });
        crate::run_as(&mut s, jackioh_engine::effects::fuse_cards(json_as(fuse)), P1);
        s.expect_in_zone(other.as_str(), "field");
        let card = s.card(TRIBUTED).id.clone();
        assert!(s.plays_of(&card).iter().any(
            |play| matches!(play, ActionBody::Play { tributes: Some(paid), .. } if *paid == [other.clone()]),
        ));
    }

    #[test]
    fn r767000_the_script_kept_before_9280_pays_no_tribute() {
        crate::under_kept(ID, script_before_9280(), || assert!(!offered(&to_tribute(false, "p1"))));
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
