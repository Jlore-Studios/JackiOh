//! SPEC §8.10 Stinkyscape 39 The Narcor Project (R1861001, R1861002, R1840001, R9131019, R767000).
//! Brittle 4 printed (§6.1, R385, R638). End of turn gain_resources (R62, S #T-narcor, R1840002, R2250000),
//! each a Red Narcor `redChance` percent of the time, rolled at the card's net Lucky and its controller's
//! Luck (R987, R9131019). Death if Brittle destroyed: forRestOfGame gains its controller two at the end of
//! each of their turns, the one it died on included (C+ #52, R1861002, R127), at the chance and Lucky it died
//! with. `script_before_9131` keeps the sure Narcor (Radiant: Red) and the Activate that discarded one to
//! lower Brittle (§6.2, R384, R2250000, R2250001).

use jackioh_engine::effects::{discard_resource, for_rest_of_game, gain_resources, lower_brittle};
use jackioh_engine::prelude::*;

pub const ID: &str = "stinkyscape-039";

const NARCOR: &str = "stinkyscape-t-narcor";
const RED_NARCOR: &str = "stinkyscape-t-red-narcor";
const END_OF_TURN_NARCORS: i32 = 1;
const REST_OF_GAME_NARCORS: i32 = 2;
const LOWERED_BY: i32 = 1;
const DISCARD_NARCOR: &str = "discard-narcor";
const NARCORS: &str = "narcors";
/// R9131019: the data keys of the rest-of-game gain.
const RED_CHANCE: &str = "redChance";
const LUCKY: &str = "lucky";
const TAKES: &[&str] = &[NARCOR];
const RADIANT_TAKES: &[&str] = &[NARCOR, RED_NARCOR];

/// Narcors, Red Narcors on Radiant.
fn gain(radiant: bool, count: i32) -> Effect {
    let kind = if radiant { RED_NARCOR } else { NARCOR };
    gain_resources(json_as(json!({ "count": count, "pool": [kind] })))
}

fn discard_narcor(radiant: bool) -> ActivationDecl {
    let takes = if radiant { RADIANT_TAKES } else { TAKES };
    ActivationDecl {
        id: DISCARD_NARCOR.to_string(),
        label: if radiant {
            "Discard a Narcor or a Red Narcor: lower Brittle by 1"
        } else {
            "Discard a Narcor: lower Brittle by 1"
        }
        .to_string(),
        uses: ActivationUses::Count(1),
        cost: None,
        targets: vec![],
        modes: vec![],
        can_activate: Some(condition_hook(move |c| hand_holds_any(c.state, c.controller, takes))),
        has: None,
        run: hook(move |_ctx| {
            vec![
                discard_resource(json_as(json!({ "defIds": takes }))),
                lower_brittle(json_as(json!({ "target": { "of": "self" }, "n": LOWERED_BY }))),
            ]
        }),
    }
}

/// R9131019: `count` Narcors, each a Red Narcor `red_chance` percent of the time.
fn mixed(ctx: &mut EffectContext<'_>, count: i32, red_chance: i32, lucky: i32) -> Vec<Effect> {
    let lucky = lucky + luck_of(&*ctx.state, ctx.controller);
    let odds = f64::from(red_chance) / f64::from(PERCENT);
    (0..count)
        .map(|_| gain(ctx.rng.lucky(lucky, |rng| rng.chance(odds), |a, b| a || b), 1))
        .collect()
}

/// The card's net Lucky, as it stands or as it died (R89).
fn own_lucky(ctx: &EffectContext<'_>) -> i32 {
    ctx.self_.as_ref().map_or(0, |card| lucky_on(&*ctx.state, card))
}

/// The badge (R169) is the Death line of the catalog the game runs under (R767000).
fn badge(ctx: &EffectContext<'_>, radiant: bool) -> String {
    let face = if radiant { FaceKind::Radiant } else { FaceKind::Base };
    let text = fill_params(def_of(Some(&*ctx.state), ID), face, None);
    text.lines().last().unwrap_or_default().to_string()
}

fn face(radiant: bool) -> Script {
    Script {
        end_of_turn: Some(hook(|ctx| {
            let (red_chance, lucky) = (param(&*ctx, RED_CHANCE), own_lucky(ctx));
            mixed(ctx, END_OF_TURN_NARCORS, red_chance, lucky)
        })),
        death: Some(hook(move |ctx| {
            if !ctx.self_.as_ref().is_some_and(brittle_spent) {
                return vec![];
            }
            vec![for_rest_of_game(json_as(json!({
                "step": NARCORS,
                "label": badge(ctx, radiant),
                "atEnd": true,
                "data": { RED_CHANCE: param(&*ctx, RED_CHANCE), LUCKY: own_lucky(ctx) },
            })))]
        })),
        delayed: Some(hook(|ctx| {
            let held = |key: &str| {
                ctx.data
                    .get(key)
                    .and_then(Value::as_i64)
                    .and_then(|n| i32::try_from(n).ok())
                    .unwrap_or(0)
            };
            let (red_chance, lucky) = (held(RED_CHANCE), held(LUCKY));
            mixed(ctx, REST_OF_GAME_NARCORS, red_chance, lucky)
        })),
        ..Script::default()
    }
}

fn face_before_9131(radiant: bool) -> Script {
    Script {
        end_of_turn: Some(hook(move |_ctx| vec![gain(radiant, END_OF_TURN_NARCORS)])),
        activations: vec![discard_narcor(radiant)],
        death: Some(hook(move |ctx| {
            if !ctx.self_.as_ref().is_some_and(brittle_spent) {
                return vec![];
            }
            vec![for_rest_of_game(json_as(json!({
                "step": NARCORS,
                "label": badge(ctx, radiant),
                "atEnd": true,
            })))]
        })),
        delayed: Some(hook(move |_ctx| vec![gain(radiant, REST_OF_GAME_NARCORS)])),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: face(false),
        radiant: face(true),
    }
}

/// R767000: before #9131.
pub fn script_before_9131() -> CardScripts {
    CardScripts {
        base: face_before_9131(false),
        radiant: face_before_9131(true),
    }
}

#[cfg(test)]
mod tests {
    use crate::testing::*;

    use super::{DISCARD_NARCOR, ID, NARCOR, RED_NARCOR};

    const REKNITE: &str = "stinkyscape-t-reknite";

    fn project(radiant: bool, held: Value) -> Scenario {
        let mut hand = vec![json!(NETHER), json!(FILLER)];
        hand.extend(held.as_array().cloned().unwrap_or_default());
        scenario(json!({
            "p1": {
                "hand": hand,
                "library": filler(6),
                "backrow": [card_spec(ID, radiant)],
            },
            "p2": { "hand": [FILLER], "library": filler(6) },
        }))
    }

    fn in_hand(s: &Scenario) -> Vec<String> {
        def_ids(&crate::resources_in_hand(s, P1))
    }

    fn brittle(s: &Scenario) -> Option<i32> {
        active_brittle_count(s.card(ID))
    }

    fn activate(s: &mut Scenario) -> &mut Scenario {
        s.activate(ID, json!({ "ability": DISCARD_NARCOR }))
    }

    fn at_one(s: &mut Scenario) {
        s.card_mut(ID)
            .brittle
            .as_mut()
            .expect("Brittle 4 is in force")
            .count = 1;
    }

    #[test]
    fn end_of_turn_gains_a_narcor_into_the_hand() {
        let mut s = project(false, json!([]));
        let hand = s.hand(P1).len();
        s.end_turn();
        assert_eq!(in_hand(&s), vec![NARCOR], "its controller's end of turn");
        assert_eq!(s.hand(P1).len(), hand + 1, "a hand card like any other (R2250000)");
        s.end_turn();
        assert_eq!(in_hand(&s), vec![NARCOR], "the opponent's end of turn gains nothing");
        assert!(crate::resources_in_hand(&s, P2).is_empty());
    }

    #[test]
    fn the_activate_needs_a_narcor_and_discards_the_oldest() {
        let mut s = project(false, json!([REKNITE]));
        assert_eq!(s.activations_of(ID).len(), 0, "no Narcor in the hand");
        s.expect_refused(activate);

        let mut s = project(false, json!([NARCOR, REKNITE, NARCOR]));
        let oldest = crate::resources_in_hand(&s, P1)[0].id.clone();
        assert_eq!(s.activations_of(ID).len(), 1);
        activate(&mut s);
        assert_eq!(in_hand(&s), vec![REKNITE, NARCOR], "the oldest Narcor is gone");
        assert!(
            s.pile(P1, "graveyard").iter().any(|card| card.id == oldest),
            "discarded from the hand (R2250000)"
        );
        assert_eq!(brittle(&s), Some(3), "Brittle 4 lowered by 1");
        s.expect_refused(activate);
    }

    #[test]
    fn r1861001_r1861002_lowered_to_0_it_crumbles_then_two_narcors_each_of_its_ends() {
        let mut s = project(false, json!([NARCOR]));
        at_one(&mut s);
        activate(&mut s);
        assert!(
            s.events()
                .iter()
                .any(|event| matches!(event, GameEvent::Crumbled { def_id, .. } if def_id == ID))
        );
        s.expect_in_zone(ID, "graveyard");
        assert!(in_hand(&s).is_empty());
        let label = "Death: If Brittle destroyed this, for the rest of the game, gain two Narcors at the end of each of your turns.";
        for (viewer, side) in [(P1, "you"), (P2, "opponent")] {
            let view = js(&s.view(viewer));
            let labels: Vec<&str> = view[side]["modifiers"]
                .as_array()
                .map(|mods| mods.iter().filter_map(|entry| entry["label"].as_str()).collect())
                .unwrap_or_default();
            assert!(labels.contains(&label), "a badge in {viewer}'s view: {labels:?}");
        }

        s.end_turn();
        assert_eq!(
            in_hand(&s),
            vec![NARCOR, NARCOR],
            "at the end of the turn it died on"
        );
        s.end_turn();
        assert_eq!(in_hand(&s).len(), 2, "none at the end of the opponent's turn");
        s.end_turn();
        assert_eq!(
            in_hand(&s),
            vec![NARCOR; 4],
            "two more at the end of each of its controller's turns"
        );
    }

    #[test]
    fn r1861001_ticked_to_0_it_crumbles_and_pays_too() {
        let mut s = project(false, json!([]));
        at_one(&mut s);
        s.card_mut(ID).brittle.as_mut().expect("in force").since = 0;
        s.start_turn();
        s.expect_in_zone(ID, "graveyard");
        s.end_turn();
        assert_eq!(in_hand(&s), vec![NARCOR, NARCOR]);
    }

    #[test]
    fn r1861001_twisting_nether_gives_nothing_more() {
        let mut s = project(false, json!([]));
        s.play(NETHER, json!({}));
        s.expect_in_zone(ID, "graveyard");
        s.end_turn();
        assert!(
            in_hand(&s).is_empty(),
            "destroyed otherwise, no Narcors at its controller's end of turn"
        );
        s.end_turn().end_turn();
        assert!(in_hand(&s).is_empty());
    }

    #[test]
    fn radiant_red_narcors_and_the_activate_takes_a_red_narcor() {
        let mut s = project(true, json!([]));
        s.end_turn();
        assert_eq!(in_hand(&s), vec![RED_NARCOR]);
        assert!(!crate::resources_in_hand(&s, P1)[0].radiant, "a Red Narcor, not a Radiant one");

        let mut s = project(true, json!([RED_NARCOR]));
        assert_eq!(s.activations_of(ID).len(), 1, "a Red Narcor pays the Radiant Activate");
        activate(&mut s);
        assert!(in_hand(&s).is_empty());
        assert_eq!(brittle(&s), Some(3));

        let mut s = project(true, json!([NARCOR]));
        at_one(&mut s);
        activate(&mut s);
        s.expect_in_zone(ID, "graveyard");
        s.end_turn();
        assert_eq!(
            in_hand(&s),
            vec![RED_NARCOR, RED_NARCOR],
            "two Red Narcors at each end of its turns"
        );
    }
}
