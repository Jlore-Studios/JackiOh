//! Meditative+ #13 Living Health Potion (SPEC §8.9 row 13, R384, R1179002, §6.3).
//! Activate (§6.2, R384): main phase, the turn it lands included, once a turn. The base cost is its own
//! Tribute (`tribute_self`, C #84), paid first, so it leaves before the heal; Radiant stays and heals
//! itself too. `heal` on the hero (no cap, §6.3) and `for_each_card` over its Units (M #7's shape), up to
//! max health; enemies untouched (R1179002). Number read via the declared `heal` (R386).

use jackioh_engine::effects::{ForEachCardArgs, for_each_card, heal};
use jackioh_engine::prelude::*;

pub const ID: &str = "meditativeplus-013";

fn heal_allies() -> Hook {
    hook(|ctx| {
        let amount = param(&*ctx, "heal");
        vec![
            heal(json_as(json!({ "target": { "of": "selfHero" }, "amount": amount }))),
            for_each_card(ForEachCardArgs {
                cards: Arc::new(|each: &mut EffectContext<'_>| {
                    cards_in_scope(each, &json_as(json!({ "side": "self" })))
                        .into_iter()
                        .map(|card| card.id)
                        .collect()
                }),
                each: Arc::new(move |instance_id: &str| {
                    heal(json_as(json!({
                        "target": { "of": "instance", "instanceId": instance_id },
                        "amount": amount,
                    })))
                }),
            }),
        ]
    })
}

fn potion(radiant: bool) -> Script {
    Script {
        activations: vec![ActivationDecl {
            id: "heal".to_string(),
            label: "Heal your hero and Units".to_string(),
            uses: ActivationUses::Count(1),
            cost: (!radiant).then(|| ActivationCost {
                tribute_self: Some(true),
                ..ActivationCost::default()
            }),
            targets: Vec::new(),
            modes: Vec::new(),
            can_activate: None,
            has: None,
            run: heal_allies(),
        }],
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: potion(false),
        radiant: potion(true),
    }
}

#[cfg(test)]
mod tests {
    use super::ID;
    use crate::testing::*;

    /// (1) Spell: a spare that keeps the turn alive (§2.5).
    const FILLER: &str = "core-010";
    const BODY: &str = "core-019";
    const X: &str = "core-020";

    fn game(seed: &str, p1: Value, p2: Value) -> Scenario {
        crate::scenario(json!({
            "seed": seed,
            "p1": crate::merged(json!({ "library": [X, X, X] }), p1),
            "p2": crate::merged(json!({ "hand": [FILLER], "library": [X, X, X] }), p2),
        }))
    }

    fn activate(id: &str, s: &mut Scenario) {
        let potion = s.card(id).id.clone();
        s.activate(potion.as_str(), json!({}));
    }

    fn damage_of(s: &Scenario, def: &str) -> i32 {
        s.card(def).damage
    }

    mod base {
        use super::*;

    #[test]
    fn r1179002_tributed_first_then_heals_your_hero_and_each_of_your_units_5() {
        let mut s = game(
            "m+013-heals",
            json!({
                "health": 20,
                "field": [ID, { "def": BODY, "lane": 2, "damage": 6 }, { "def": BODY, "lane": 3, "damage": 2 }],
                "hand": [FILLER],
            }),
            json!({}),
        );
        activate(ID, &mut s);
        s.expect_in_zone(ID, "graveyard");
        s.expect_health(P1, 25);
        let first = s.unit(P1, 2).expect("the first body");
        let second = s.unit(P1, 3).expect("the second body");
        assert_eq!(9 - first.damage, 8);
        assert_eq!(9 - second.damage, 9);
    }

    #[test]
    fn s6_3_heals_your_hero_5_with_no_cap() {
        let mut s = game("m+013-no-cap", json!({ "health": 28, "field": [ID], "hand": [FILLER] }), json!({}));
        activate(ID, &mut s);
        s.expect_health(P1, 33);
    }

    #[test]
    fn enemy_characters_are_untouched() {
        let mut s = game(
            "m+013-theirs",
            json!({ "field": [ID], "hand": [FILLER] }),
            json!({ "health": 20, "field": [{ "def": BODY, "damage": 4 }] }),
        );
        activate(ID, &mut s);
        s.expect_health(P2, 20);
        let enemy = s.unit(P2, 1).expect("their body");
        assert_eq!(enemy.damage, 4);
    }

    #[test]
    fn r386_heal_reads_through_param() {
        let mut s = game("m+013-param", json!({ "health": 20, "field": [ID], "hand": [FILLER] }), json!({}));
        let potion = s.unit(P1, 1).expect("the potion").id.clone();
        set_param(s.card_mut(&potion), "heal", 3);
        s.activate(potion.as_str(), json!({}));
        s.expect_health(P1, 23);
    }
    }

    mod radiant {
        use super::*;

    #[test]
    fn s6_3_radiant_heals_your_hero_5_with_no_cap() {
        let mut s = game(
            "m+013-radiant-no-cap",
            json!({ "health": 30, "field": [{ "def": ID, "radiant": true }], "hand": [FILLER] }),
            json!({}),
        );
        activate(ID, &mut s);
        s.expect_health(P1, 35);
    }

    #[test]
    fn r1179002_radiant_heals_your_hero_and_each_of_your_units_5() {
        let mut s = game(
            "m+013-radiant-heals",
            json!({
                "health": 20,
                "field": [{ "def": ID, "radiant": true }, { "def": BODY, "lane": 2, "damage": 6 }, { "def": BODY, "lane": 3, "damage": 2 }],
                "hand": [FILLER],
            }),
            json!({}),
        );
        activate(ID, &mut s);
        s.expect_in_zone(ID, "field");
        s.expect_health(P1, 25);
        let first = s.unit(P1, 2).expect("the first body");
        let second = s.unit(P1, 3).expect("the second body");
        assert_eq!(9 - first.damage, 8);
        assert_eq!(9 - second.damage, 9);
    }

    #[test]
    fn r1179002_radiant_stays_heals_itself_and_is_once_a_turn() {
        let mut s = game(
            "m+013-radiant",
            json!({
                "health": 20,
                "field": [{ "def": ID, "radiant": true, "damage": 2 }],
                "hand": [FILLER],
            }),
            json!({}),
        );
        activate(ID, &mut s);
        s.expect_in_zone(ID, "field");
        assert_eq!(damage_of(&s, ID), 0);
        s.expect_health(P1, 25);
        s.expect_refused(|s| s.activate(ID, json!({})));
    }
    }
}
