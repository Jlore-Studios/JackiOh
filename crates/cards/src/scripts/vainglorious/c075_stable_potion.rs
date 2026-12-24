//! SPEC §8.16 VG #75 Stable Potion (R59, R1320, R1848000, R5238008, R5865303, R5865304, R5865935).
//! Its extra effect is stamped once under `effect` (R5865304): as it enters a hand, else at resolution.
//! `damage` to the declared enemy, then, past the state check, the effect: Freeze, Nerf, Allure pass a hero
//! by and a Unit the hit destroyed takes nothing (R5865935, R59).
//! R8973000: a copy keeps the effect the original shows.

use jackioh_engine::effects::{after_state_check, degrade};
use jackioh_engine::prelude::*;

pub const ID: &str = "vainglorious-075";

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
            let pick = printed(ctx);
            let spec = TargetSpec::Chosen { index: None };
            let at_hero = matches!(
                jackioh_engine::effects::resolve_target(ctx, &spec),
                Some(jackioh_engine::damage::DamageTarget::Hero { .. })
            );
            let hit = damage(json_as(json!({ "to": chosen, "amount": param(&*ctx, "damage") })));
            vec![
                hit,
                after_state_check(move |after| {
                    let unit = instance_of(after, &TargetSpec::Chosen { index: None });
                    if !at_hero && unit.is_none() {
                        return vec![];
                    }
                    let chosen = json!({ "of": "chosen" });
                    match (pick, unit) {
                        (FREEZE, Some(_)) => {
                            let mut args = json!({ "target": chosen });
                            if radiant {
                                args["forever"] = json!(true);
                            }
                            vec![freeze(json_as(args))]
                        }
                        (BURN, _) => vec![burn(json_as(json!({ "to": chosen, "amount": param(&*after, "burn") })))],
                        (TOXIC, _) => vec![toxic(json_as(json!({ "to": chosen, "amount": param(&*after, "toxic") })))],
                        (LIFESTEAL, _) => vec![damage(json_as(json!({
                            "to": chosen,
                            "amount": param(&*after, "extra"),
                            "lifesteal": true,
                        })))],
                        (NERF, Some(_)) => vec![degrade(json_as(json!({ "target": chosen })))],
                        (ALLURE, Some(unit)) => vec![allure_unit(json_as(json!({ "instanceId": unit.id })))],
                        _ => vec![],
                    }
                }),
            ]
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
    fn r1848000_radiant_deals_4_then_freezes_forever() {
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
    fn either_face_one_more_damage_with_lifesteal_heals_the_caster() {
        for (radiant, damage) in [(false, 2), (true, 4)] {
            let mut s = potion(radiant, LIFESTEAL);
            s.state_mut().players[P1].hero.health -= 5;
            let before = s.state().players[P1].hero.health;
            let unit = at_unit(&mut s);
            assert_eq!(damage_taken(&s, &unit), damage + 1);
            assert_eq!(s.state().players[P1].hero.health, before + 1);
        }
    }

    #[test]
    fn r1320_either_face_nerf_degrades_the_unit() {
        for radiant in [false, true] {
            let mut s = potion(radiant, NERF);
            let unit = at_unit(&mut s);
            assert!(
                s.events().iter().any(|event| matches!(event, GameEvent::Degraded { .. })),
                "a Degrade landed on {unit}"
            );
        }
    }

    #[test]
    fn r5238008_either_face_allure_marks_the_unit() {
        for radiant in [false, true] {
            let mut s = potion(radiant, ALLURE);
            let unit = at_unit(&mut s);
            let marks = marks_on(s.state(), &unit);
            assert!(marks.iter().any(|mark| mark.mark == jackioh_engine::effects::ALLURE_MARK));
        }
    }

    #[test]
    fn r5865935_freeze_nerf_and_allure_pass_a_hero_by_after_the_damage() {
        let faces = [FREEZE, NERF, ALLURE].into_iter().flat_map(|effect| [(false, effect), (true, effect)]);
        for (radiant, effect) in faces {
            let mut s = potion(radiant, effect);
            let before = s.state().players[P2].hero.health;
            let delayed = s.state().delayed.len();
            at_hero(&mut s);
            assert_eq!(s.state().players[P2].hero.health, before - if radiant { 4 } else { 2 });
            let unit = s.unit(P2, 1).expect("the Unit beside it").id.clone();
            assert!(s.card(unit.as_str()).frozen.is_none(), "no Unit frozen in the hero's place");
            assert!(!s.events().iter().any(|event| matches!(event, GameEvent::Degraded { .. })), "no Nerf");
            assert!(marks_on(s.state(), &unit).is_empty(), "no Allure mark");
            assert_eq!(s.state().delayed.len(), delayed, "no Allure scheduled");
        }
    }

    #[test]
    fn r5865935_the_lifesteal_hit_reaches_a_hero() {
        for (radiant, damage) in [(false, 2), (true, 4)] {
            let mut s = potion(radiant, LIFESTEAL);
            let before = s.state().players[P2].hero.health;
            at_hero(&mut s);
            assert_eq!(s.state().players[P2].hero.health, before - damage - 1);
        }
    }

    fn effects_seen(s: &Scenario, unit: &str) -> Vec<&'static str> {
        let card = s.card(unit).clone();
        let mut seen = Vec::new();
        if card.frozen.is_some() {
            seen.push("freeze");
        }
        if jackioh_engine::afflictions::burn_on(&card) > 0 {
            seen.push("burn");
        }
        if jackioh_engine::afflictions::toxic_on(&card) > 0 {
            seen.push("toxic");
        }
        if damage_taken(s, unit) == 3 {
            seen.push("lifesteal");
        }
        if s.events().iter().any(|event| matches!(event, GameEvent::Degraded { .. })) {
            seen.push("nerf");
        }
        if marks_on(s.state(), unit).iter().any(|mark| mark.mark == jackioh_engine::effects::ALLURE_MARK) {
            seen.push("allure");
        }
        seen
    }

    #[test]
    fn r5865304_an_unstamped_potion_draws_one_effect_as_it_resolves() {
        for seed in ["unstamped-a", "unstamped-b", "unstamped-c", "unstamped-d", "unstamped-e"] {
            let mut s = scenario(json!({
                "seed": seed,
                "p1": { "hand": [ID, SPELL], "library": filler(6), "mana": 10 },
                "p2": { "hand": [SPELL], "field": [TARGET], "library": filler(6) },
            }));
            assert!(stamped_number(s.card(ID), EFFECT).is_none());
            let unit = at_unit(&mut s);
            assert!(damage_taken(&s, &unit) >= 2, "{seed}");
            let seen = effects_seen(&s, &unit);
            assert_eq!(seen.len(), 1, "{seed}: exactly one effect: {seen:?}");
        }
    }

    #[test]
    fn r5865935_a_unit_the_first_hit_destroyed_takes_nothing_more() {
        const FRAIL: &str = "stand-in (1) 2/2";
        for effect in [BURN, LIFESTEAL] {
            let mut s = scenario(json!({
                "p1": { "hand": [ID, SPELL], "library": filler(6), "mana": 10 },
                "p2": { "hand": [SPELL], "field": [FRAIL], "library": filler(6) },
            }));
            let id = s.card(ID).id.clone();
            s.card_mut(&id).stamped = Some(IndexMap::from([(EFFECT.to_string(), effect)]));
            s.state_mut().players[P1].hero.health -= 5;
            let healed_from = s.state().players[P1].hero.health;
            let unit = at_unit(&mut s);
            s.expect_in_zone(unit.as_str(), "graveyard");
            assert_eq!(jackioh_engine::afflictions::burn_on(s.card(unit.as_str())), 0, "no Burn on it");
            assert_eq!(s.state().players[P1].hero.health, healed_from, "no Lifesteal off it");
        }
    }

    #[test]
    fn r8973000_a_copy_has_the_effect_the_original_showed_and_draws_none() {
        for radiant in [false, true] {
            for shuffled in [false, true] {
                let mut s = potion(radiant, NERF);
                let original = s.card(ID).id.clone();
                let before = s.state().rng_cursor;
                let numbers = copied_numbers(s.state(), &original, ID);
                let copy = json!({ "defId": ID, "radiant": radiant, "copiedStamp": numbers });
                let made = if shuffled {
                    let args = json!({ "defId": ID, "count": 1, "position": "top", "copyOf": original });
                    crate::run_as(&mut s, shuffle_into(json_as(args)), P1);
                    s.pile(P1, "library").into_iter().find(|card| card.def_id == ID)
                } else {
                    crate::run_as(&mut s, jackioh_engine::effects::add_to_hand(json_as(copy)), P1);
                    s.hand(P1).into_iter().find(|card| card.def_id == ID && card.id != original)
                };
                assert_eq!(stamped_number(&made.expect("the copy"), EFFECT), Some(NERF));
                assert_eq!(s.state().rng_cursor, before, "no effect drawn");
            }
        }
    }
}
