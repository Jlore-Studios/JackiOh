//! S #173 Abandoned Spice Tower (SPEC §8.10 row 173; §2.4, §4.1, §4.4, §6.2, §6.3; R1840006, R2657000, R384,
//! R386, R767000, R7203009). R1840006's mining node paying Spice: Can't Defend (R2657000) keeps it out of
//! Defense Position. Activate (once a turn): its controller's hero takes `selfDamage`, then a Sacrifice of
//! it, so its Death adds `spices` fresh S #89 Spices to the hand (never Resources), a full hand burning the
//! rest (§2.4); since #7203 each costs (0) in hand (R7203009), `script_before_7203` keeping their printed
//! cost.

use jackioh_engine::effects::{add_to_hand, damage, sacrifice};
use jackioh_engine::prelude::*;

pub const ID: &str = "stinkyscape-173";

const SPICE: &str = "stinkyscape-089";
const MINE: &str = "mine";
/// R7203009: "Spices added to your hand cost (0)".
const ADDED_COST: i32 = 0;

fn mine() -> ActivationDecl {
    ActivationDecl {
        id: MINE.to_string(),
        label: "Take damage, then Tribute this".to_string(),
        uses: ActivationUses::Count(1),
        cost: None,
        targets: vec![],
        modes: vec![],
        can_activate: None,
        has: None,
        run: hook(|ctx| {
            vec![
                damage(json_as(
                    json!({ "to": { "of": "selfHero" }, "amount": param(&*ctx, "selfDamage") }),
                )),
                sacrifice(json_as(json!({ "target": { "of": "self" } }))),
            ]
        }),
    }
}

fn face(radiant: bool, cost: Option<i32>) -> Script {
    Script {
        activations: vec![mine()],
        death: Some(hook(move |ctx| {
            (0..param(&*ctx, "spices"))
                .map(|_| {
                    add_to_hand(json_as(
                        json!({ "defId": SPICE, "radiant": radiant, "costOverride": cost }),
                    ))
                })
                .collect()
        })),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: face(false, Some(ADDED_COST)),
        radiant: face(true, Some(ADDED_COST)),
    }
}

/// R767000: before #7203 the Spices it added kept their printed cost.
pub fn script_before_7203() -> CardScripts {
    CardScripts {
        base: face(false, None),
        radiant: face(true, None),
    }
}

/// R767000: through v0.5.9f "Can't be in Defense Position" was the flag `never_defense`, before R2657000.
pub fn script_v0_5_9f() -> CardScripts {
    crate::never_defense_kept(script_before_7203(), true, true)
}

#[cfg(test)]
mod tests {
    use crate::testing::*;

    use super::{ADDED_COST, ID, MINE, SPICE, script_before_7203};

    /// R7203003: three Spices since #7203 (five before).
    const SPICES: usize = 3;

    const BODY: &str = "core-019";

    fn tower(radiant: bool, hand: usize) -> Scenario {
        scenario(json!({
            "p1": {
                "hand": filler(hand),
                "library": filler(4),
                "field": [{ "def": ID, "radiant": radiant }],
            },
            "p2": { "hand": [FILLER], "library": filler(4), "field": [BODY] },
        }))
    }

    fn spices(s: &Scenario) -> Vec<CardInstance> {
        s.hand(P1)
            .into_iter()
            .filter(|card| card.def_id == SPICE)
            .collect()
    }

    #[test]
    fn r7203009_activate_damages_and_death_adds_three_spices_at_0() {
        let mut s = tower(false, 1);
        s.activate(ID, json!({ "ability": MINE }));
        s.expect_health(P1, 28);
        s.expect_in_zone(ID, "graveyard");
        let added = spices(&s);
        assert_eq!(added.len(), SPICES);
        assert!(added.iter().all(|card| !card.radiant));
        assert!(added.iter().all(|card| card.cost_override == Some(ADDED_COST)), "R7203009: each costs (0)");
        assert!(crate::resources_in_hand(&s, P1).is_empty(), "hand cards, never Resources");
    }

    #[test]
    fn a_full_hand_burns_the_rest() {
        let mut s = tower(false, HAND_CAP as usize - 1);
        s.activate(ID, json!({ "ability": MINE }));
        assert_eq!(spices(&s).len(), 1);
        let burned = s
            .pile(P1, "graveyard")
            .iter()
            .filter(|card| card.def_id == SPICE)
            .count();
        assert_eq!(burned, SPICES - 1);
    }

    #[test]
    fn never_attacks_or_switches() {
        let mut s = tower(false, 1);
        s.expect_refused(|s| s.attack(ID, "hero"));
        s.expect_refused(|s| s.switch_position(ID));
        let target = s.unit_at(P2, 1);
        s.expect_refused(|s| s.attack(ID, &target));
    }

    #[test]
    fn spices_and_self_damage_read_through_param() {
        let mut s = tower(false, 1);
        set_param(s.card_mut(ID), "spices", 1);
        set_param(s.card_mut(ID), "selfDamage", 3);
        s.activate(ID, json!({ "ability": MINE }));
        s.expect_health(P1, 27);
        assert_eq!(spices(&s).len(), 1);
    }

    #[test]
    fn radiant_damage_kept_radiant_spices() {
        let mut s = tower(true, 1);
        s.activate(ID, json!({ "ability": MINE }));
        s.expect_health(P1, 28);
        let added = spices(&s);
        assert_eq!(added.len(), SPICES);
        assert!(added.iter().all(|card| card.radiant && card.cost_override == Some(ADDED_COST)));
    }

    #[test]
    fn r767000_the_kept_script_adds_spices_at_their_printed_cost() {
        crate::under_kept(ID, script_before_7203(), || {
            let mut s = tower(false, 1);
            s.activate(ID, json!({ "ability": MINE }));
            let added = spices(&s);
            assert_eq!(added.len(), SPICES);
            assert!(added.iter().all(|card| card.cost_override.is_none()));
        });
    }
}
