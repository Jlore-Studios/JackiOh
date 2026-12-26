//! Meditative+ #10 Medina Grifter (SPEC §8.9 row 10, R1179001, R12, R97, R129, R70, R386).
//! `give_from_hand { from: enemy, cards: random }` (M #21, C #9): distinct random cards (R60, R1179001)
//! become the stealer's (R12), hidden per zone (R97), overflow burning into the graveyard (§2.4); an empty
//! hand draws no random number (R129). Radiant `TakenRiders.cost_override` is 0. The Cry runs when played
//! or cast (R70). Count read via `param` (R386).
//! R1, R195: a Combo Cry since issue #9280, glowing in hand once it would steal. R5691005, R767000: its 2/1 (Radiant 4/2) since issue #5691 is catalog data.

use jackioh_engine::prelude::*;

pub const ID: &str = "meditativeplus-010";

const TAKEN_COST: i32 = 0;
/// The plays before this one its Combo asks (§6.3).
const COMBO: i32 = 1;

fn grifter(radiant: bool) -> Script {
    Script {
        cry: Some(hook(move |ctx| {
            let mut args = json!({
                "from": "enemy",
                "cards": "random",
                "count": param(&*ctx, "cards"),
            });
            if radiant {
                args["costOverride"] = json!(param_or(&*ctx, "setCost", TAKEN_COST));
            }
            vec![give_from_hand(json_as(args))]
        })),
        ..Script::default()
    }
}

/// `script`'s Cry behind "Combo:" (R195, R4189000: in hand it glows once a card was played earlier this turn).
fn combo(script: Script) -> Script {
    let steals = script.cry.clone();
    Script {
        condition_met: Some(condition_hook(|ctx: ConditionContext<'_>| {
            ctx.zone == ConditionZone::Hand && played_earlier(ctx.state, ctx.controller, ctx.self_) >= COMBO
        })),
        cry: Some(hook(move |ctx| {
            if played_earlier(ctx.state, ctx.controller, ctx.live_self()) < COMBO {
                return vec![];
            }
            steals.as_ref().map_or_else(Vec::new, |steal| steal(ctx))
        })),
        ..script
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: combo(grifter(false)),
        radiant: combo(grifter(true)),
    }
}

pub fn script_before_9280() -> CardScripts {
    CardScripts {
        base: grifter(false),
        radiant: grifter(true),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use jackioh_engine::effects::{CastNewArgs, cast_new};
    use crate::testing::*;

    const GRIFTER: &str = "meditativeplus-010";
    const VANILLA: &str = "core-008";

    mod base {
        use super::*;

    fn hand_glows(s: &Scenario) -> bool {
        let hand = js(&s.view(P1))["you"]["hand"].clone();
        let cards = hand.as_array().expect("your own hand").clone();
        cards.iter().any(|card| card["defId"] == GRIFTER && card["conditionActive"] == json!(true))
    }

    #[test]
    fn r1_r195_its_combo_1_steals_and_glows_only_after_another_play_this_turn() {
        for radiant in [false, true] {
            let board = || {
                scenario(json!({
                    "p1": { "hand": [card_spec(GRIFTER, radiant), SPELL, FILLER] },
                    "p2": { "hand": [MENACE], "library": [VANILLA, VANILLA] },
                }))
            };
            let mut first = board();
            assert!(!hand_glows(&first), "radiant {radiant}");
            first.play(GRIFTER, json!({ "zone": 1 }));
            assert_eq!(def_ids(&first.hand(P2)), [MENACE], "radiant {radiant}: the turn's first play");

            let mut second = board();
            second.play(SPELL, json!({}));
            assert!(hand_glows(&second), "radiant {radiant}");
            second.play(GRIFTER, json!({ "zone": 1 }));
            assert!(second.hand(P2).is_empty(), "radiant {radiant}: Combo 1");
        }
    }

    #[test]
    fn r767000_the_kept_script_steals_on_the_turn_s_first_play() {
        crate::under_kept(ID, super::super::script_before_9280(), || {
            let mut s = scenario(json!({
                "p1": { "hand": [GRIFTER, FILLER] },
                "p2": { "hand": [MENACE], "library": [VANILLA, VANILLA] },
            }));
            s.play(GRIFTER, json!({ "zone": 1 }));
            assert_eq!(def_ids(&s.hand(P1)), [FILLER, MENACE]);
        });
    }

    #[test]
    fn r1179001_steals_one_random_card_of_the_opponents_hand_as_yours() {
        let mut s = scenario(json!({
            "p1": { "hand": [GRIFTER, SPELL, FILLER] },
            "p2": { "hand": [MENACE], "library": [VANILLA, VANILLA] },
        }));
        s.play(SPELL, json!({}));
        s.play(GRIFTER, json!({ "zone": 1 }));
        s.expect_in_zone(GRIFTER, "field");
        assert_eq!(def_ids(&s.hand(P1)), [FILLER, MENACE]);
        let taken = s.hand(P1).into_iter().find(|card| card.def_id == MENACE).expect("the stolen card");
        assert_eq!(taken.owner, P1);
        assert_eq!(taken.controller, P1);
        assert_eq!(def_ids(&s.hand(P2)), Vec::<String>::new());
    }

    #[test]
    fn r1179001_an_empty_hand_steals_nothing_and_draws_no_random_number() {
        let mut s = scenario(json!({
            "p1": { "hand": [GRIFTER, SPELL, FILLER] },
            "p2": { "hand": [], "library": [VANILLA, VANILLA] },
        }));
        s.play(SPELL, json!({}));
        let cursor = s.state().rng_cursor;
        s.play(GRIFTER, json!({ "zone": 1 }));
        assert_eq!(s.state().rng_cursor, cursor);
        s.expect_in_zone(GRIFTER, "field");
        assert_eq!(def_ids(&s.hand(P1)), [FILLER]);
    }

    #[test]
    fn s2_4_a_full_hand_burns_it_into_your_graveyard() {
        crate::register_all();
        let mut hand = vec![json!(GRIFTER), json!(SPELL)];
        hand.extend((0..HAND_CAP).map(|_| json!(FILLER)));
        let mut s = scenario(json!({
            "p1": { "hand": hand },
            "p2": { "hand": [MENACE], "library": [VANILLA, VANILLA] },
        }));
        s.play(SPELL, json!({}));
        s.play(GRIFTER, json!({ "zone": 1 }));
        assert_eq!(s.hand(P1).len(), HAND_CAP as usize);
        let burned = s.pile(P1, "graveyard").into_iter().find(|card| card.def_id == MENACE).expect("the burned card");
        assert_eq!(burned.owner, P1);
        assert!(!s.pile(P2, "graveyard").iter().any(|card| card.def_id == MENACE));
    }

    #[test]
    fn r97_the_opponent_sees_only_that_a_card_left() {
        let mut s = scenario(json!({
            "p1": { "hand": [GRIFTER, SPELL, FILLER] },
            "p2": { "hand": [MENACE, VANILLA], "library": [FILLER, FILLER] },
        }));
        s.play(SPELL, json!({}));
        s.play(GRIFTER, json!({ "zone": 1 }));
        let theirs = js(&s.view(P2));
        assert_eq!(theirs["opponent"]["hand"], json!({ "count": 2 }));
        let mut not_steals = theirs.clone();
        not_steals["events"] = Value::Array(
            theirs["events"]
                .as_array()
                .cloned()
                .unwrap_or_default()
                .into_iter()
                .filter(|event| event["type"] != "stolen")
                .collect(),
        );
        let not_steals = not_steals.to_string();
        let taken = s.hand(P1).into_iter().find(|card| card.owner == P1 && card.def_id != FILLER).expect("the stolen card");
        assert!(!not_steals.contains(&format!("\"{}\"", taken.id)));
        assert!(!not_steals.contains(&taken.def_id));
    }

    #[test]
    fn r70_a_cast_grifter_steals_too() {
        let mut s = scenario(json!({
            "p1": { "hand": [VANILLA] },
            "p2": { "hand": [MENACE], "library": [VANILLA, VANILLA] },
        }));
        // A fixture Spell that casts a Grifter, as an effect's cast would (R70).
        let face = json!({ "keywords": [], "text": "fx-cast-grifter" });
        let caster: CardDef = json_as(json!({
            "id": "fx-cast-grifter", "index": "fx-cast-grifter", "name": "fx-cast-grifter", "set": "Core",
            "type": "Spell", "tags": [], "rarity": "Common", "token": false, "cost": 0,
            "base": face, "radiant": face,
        }));
        s.state_mut().transient_defs.insert(caster.id.clone(), caster);
        let script = Script {
            cry: Some(hook(|_ctx| {
                vec![cast_new(CastNewArgs {
                    def: ID.into(),
                    radiant: None,
                    how: Default::default(),
                })]
            })),
            ..Script::default()
        };
        let mut scripts = registered_scripts();
        scripts.insert(
            "fx-cast-grifter".to_string(),
            CardScripts {
                base: script.clone(),
                radiant: script,
            },
        );
        register_scripts(scripts);
        let spell = new_instance(s.state_mut(), "fx-cast-grifter", P1, Zone::Hand { player: P1 });
        s.state_mut().players.p1.hand.push(spell.clone());
        s.play(&spell, json!({}));
        s.expect_in_zone(GRIFTER, "field");
        assert_eq!(def_ids(&s.hand(P1)), [VANILLA, MENACE]);
        let taken = s.hand(P1).into_iter().find(|card| card.def_id == MENACE).expect("the stolen card");
        assert_eq!(taken.owner, P1);
    }

    #[test]
    fn r386_cards_reads_through_param() {
        let mut s = scenario(json!({
            "p1": { "hand": [GRIFTER, SPELL, FILLER] },
            "p2": { "hand": [MENACE, VANILLA], "library": [FILLER, FILLER] },
        }));
        step_param(s.card_mut(GRIFTER), "cards", 1);
        s.play(SPELL, json!({}));
        s.play(GRIFTER, json!({ "zone": 1 }));
        let mut hand = def_ids(&s.hand(P1));
        hand.sort_unstable();
        assert_eq!(hand, vec![FILLER, VANILLA, MENACE]);
    }
    }

    mod radiant {
        use super::*;

    #[test]
    fn radiant_the_stolen_card_costs_0() {
        let mut s = scenario(json!({
            "p1": { "hand": [card_spec(GRIFTER, true), SPELL, FILLER] },
            "p2": { "hand": [MENACE], "library": [VANILLA, VANILLA] },
        }));
        s.play(SPELL, json!({}));
        s.play(GRIFTER, json!({ "zone": 1 }));
        s.expect_in_zone(GRIFTER, "field");
        let taken = s.hand(P1).into_iter().find(|card| card.def_id == MENACE).expect("the stolen card");
        assert_eq!(taken.owner, P1);
        assert_eq!(taken.controller, P1);
        assert_eq!(taken.cost_override, Some(0));
        assert_eq!(effective_cost(s.state(), &taken, Default::default()), 0);
    }
    }
}
