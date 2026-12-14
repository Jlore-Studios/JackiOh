//! SPEC §8.16 VG #75 Stable Potion (R5865303, R5865304, R5865935).
//! Its extra effect is fixed once, as the card is made, and printed on it under `effect` (R5865304): a card
//! entering a hand unstamped (a deck card drawn, a copy added) is stamped by its `enters_hand` hook, and one
//! that reaches its resolution unstamped draws the pick then, from the match rng as `stamp` would. A declared
//! enemy, Unit or hero (R81), takes `damage` of the declared `damage`, then the printed effect: 0 Freeze
//! (for a turn; Radiant forever, R1848000), 1 Burn `burn`, 2 Toxic `toxic`, 3 `extra` more damage with
//! Lifesteal, 4 Nerf (a Degrade, R1320), 5 Allure (R5238008). Freeze, Nerf and Allure pass a hero by
//! (R5865935), and a target the first hit destroyed takes nothing more.

use jackioh_engine::effects::degrade;
use jackioh_engine::prelude::*;

pub const ID: &str = "vainglorious-075";

/// R5865304: the key its extra effect is printed under, and how many there are.
const EFFECT: &str = "effect";
const EFFECTS: i32 = 6;

const FREEZE: i32 = 0;
const BURN: i32 = 1;
const TOXIC: i32 = 2;
const LIFESTEAL: i32 = 3;
const NERF: i32 = 4;
const ALLURE: i32 = 5;

fn stamp_effect() -> Effect {
    stamp(json_as(json!({ "random": { "key": EFFECT, "count": EFFECTS } })))
}

/// The printed pick, or one drawn now for a card that reached its resolution unstamped (R5865304).
fn printed(ctx: &mut EffectContext<'_>) -> i32 {
    if let Some(pick) = ctx.self_.as_ref().and_then(|card| stamped_number(card, EFFECT)) {
        return pick;
    }
    let options: Vec<i32> = (0..EFFECTS).collect();
    ctx.sink.rng.pick(&options).copied().unwrap_or(FREEZE)
}

fn face(radiant: bool) -> Script {
    Script {
        targets: vec![TargetDecl {
            aim: Some(TargetAim::Harm),
            ..TargetDecl::target(1, 1, json!({ "side": "enemy", "of": ["unit", "hero"] }))
        }],
        enters_hand: Some(hook(|_ctx| vec![stamp_effect()])),
        cry: Some(hook(move |ctx| {
            let chosen = json!({ "of": "chosen" });
            let mut effects = vec![damage(json_as(json!({ "to": chosen, "amount": param(&*ctx, "damage") })))];
            let pick = printed(ctx);
            // R5865935: Freeze, Nerf and Allure name a Unit; a hero is passed by.
            let unit = instance_of(ctx, &TargetSpec::Chosen { index: None });
            match pick {
                FREEZE => {
                    if unit.is_some() {
                        let mut args = json!({ "target": chosen });
                        if radiant {
                            args["forever"] = json!(true);
                        }
                        effects.push(freeze(json_as(args)));
                    }
                }
                BURN => effects.push(burn(json_as(json!({ "to": chosen, "amount": param(&*ctx, "burn") })))),
                TOXIC => effects.push(toxic(json_as(json!({ "to": chosen, "amount": param(&*ctx, "toxic") })))),
                LIFESTEAL => effects.push(damage(json_as(json!({
                    "to": chosen,
                    "amount": param(&*ctx, "extra"),
                    "lifesteal": true,
                })))),
                NERF => {
                    if unit.is_some() {
                        effects.push(degrade(json_as(json!({ "target": chosen }))));
                    }
                }
                ALLURE => {
                    if let Some(unit) = unit {
                        effects.push(allure_unit(json_as(json!({ "instanceId": unit.id }))));
                    }
                }
                _ => {}
            }
            effects
        })),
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
    const TARGET: &str = "stand-in (1) 20/20";

    fn potion(radiant: bool, effect: i32) -> Scenario {
        let mut s = scenario(json!({
            "p1": { "hand": [{ "def": ID, "radiant": radiant }, SPELL], "library": filler(6), "mana": 10 },
            "p2": { "hand": [SPELL], "field": [TARGET], "library": filler(6) },
        }));
        let id = s.card(ID).id.clone();
        s.card_mut(&id).stamped = Some(IndexMap::from([(EFFECT.to_string(), effect)]));
        s
    }

    fn at_unit(s: &mut Scenario) -> String {
        let unit = s.unit(P2, 1).expect("the target").id.clone();
        let targets = pick::targets(pick::id(&unit));
        s.play(ID, targets);
        unit
    }

    fn at_hero(s: &mut Scenario) {
        let targets = pick::targets(pick::hero(P2));
        s.play(ID, targets);
    }

    fn damage_taken(s: &Scenario, unit: &str) -> i32 {
        s.stats(unit).max_health - s.stats(unit).health
    }

    #[test]
    fn declares_its_numbers() {
        let def = crate::card_def(ID);
        let params = def.params.as_ref().expect("params");
        let value = |key: &str| {
            let p = params.iter().find(|p| p.key == key).expect(key);
            (p.base, p.radiant)
        };
        assert_eq!(value("damage"), (2, 4));
        assert_eq!(value("burn"), (3, 6));
        assert_eq!(value("toxic"), (2, 4));
        assert_eq!(value("extra"), (1, 1));
    }

    #[test]
    fn r5865304_a_drawn_potion_is_stamped_once_as_it_enters_the_hand() {
        let _open = preview_sets(&[SetName::Vainglorious]);
        let mut s = scenario(json!({
            "p1": { "hand": [SPELL], "library": filler(6) },
            "p2": { "hand": [SPELL], "library": [ID, ID, ID, ID] },
        }));
        s.end_turn();
        let drawn = s.hand(P2).into_iter().find(|card| card.def_id == ID).expect("the drawn potion");
        let pick = stamped_number(&drawn, EFFECT).expect("stamped as it was drawn");
        assert!((0..EFFECTS).contains(&pick));
        s.end_turn();
        let again = s.hand(P2).into_iter().find(|card| card.id == drawn.id).expect("still held");
        assert_eq!(stamped_number(&again, EFFECT), Some(pick), "never drawn again");
    }

    #[test]
    fn base_deals_2_then_freezes_for_a_turn() {
        let mut s = potion(false, FREEZE);
        let unit = at_unit(&mut s);
        assert_eq!(damage_taken(&s, &unit), 2);
        let card = s.card(unit.as_str()).clone();
        assert!(card.frozen.is_some(), "Frozen");
        assert!(!jackioh_engine::freeze::frozen_forever(&card));
    }

    #[test]
    fn radiant_deals_4_then_freezes_forever() {
        let mut s = potion(true, FREEZE);
        let unit = at_unit(&mut s);
        assert_eq!(damage_taken(&s, &unit), 4);
        assert!(jackioh_engine::freeze::frozen_forever(s.card(unit.as_str())));
    }

    #[test]
    fn base_burn_and_toxic_and_their_radiant_doubles() {
        for (radiant, effect, key) in [(false, BURN, "burn"), (true, BURN, "burn"), (false, TOXIC, "toxic"), (true, TOXIC, "toxic")] {
            let mut s = potion(radiant, effect);
            let unit = at_unit(&mut s);
            let card = s.card(unit.as_str()).clone();
            let held = if key == "burn" {
                jackioh_engine::afflictions::burn_on(&card)
            } else {
                jackioh_engine::afflictions::toxic_on(&card)
            };
            let expected = match (key, radiant) {
                ("burn", false) => 3,
                ("burn", true) => 6,
                ("toxic", false) => 2,
                _ => 4,
            };
            assert_eq!(held, expected, "{key} radiant={radiant}");
        }
    }

    #[test]
    fn base_one_more_damage_with_lifesteal_heals_the_caster() {
        let mut s = potion(false, LIFESTEAL);
        s.state_mut().players[P1].hero.health -= 5;
        let before = s.state().players[P1].hero.health;
        let unit = at_unit(&mut s);
        assert_eq!(damage_taken(&s, &unit), 3);
        assert_eq!(s.state().players[P1].hero.health, before + 1);
    }

    #[test]
    fn base_nerf_degrades_the_unit() {
        let mut s = potion(false, NERF);
        let unit = at_unit(&mut s);
        assert!(
            s.events().iter().any(|event| matches!(event, GameEvent::Degraded { .. })),
            "a Degrade landed on {unit}"
        );
    }

    #[test]
    fn base_allure_marks_the_unit() {
        let mut s = potion(false, ALLURE);
        let unit = at_unit(&mut s);
        assert!(marks_on(s.state(), &unit).iter().any(|mark| mark.mark == jackioh_engine::effects::ALLURE_MARK));
    }

    #[test]
    fn r5865935_freeze_nerf_and_allure_pass_a_hero_by_after_the_damage() {
        for effect in [FREEZE, NERF, ALLURE] {
            let mut s = potion(false, effect);
            let before = s.state().players[P2].hero.health;
            at_hero(&mut s);
            assert_eq!(s.state().players[P2].hero.health, before - 2);
        }
    }

    #[test]
    fn r5865935_the_lifesteal_hit_reaches_a_hero() {
        let mut s = potion(false, LIFESTEAL);
        let before = s.state().players[P2].hero.health;
        at_hero(&mut s);
        assert_eq!(s.state().players[P2].hero.health, before - 3);
    }
}
