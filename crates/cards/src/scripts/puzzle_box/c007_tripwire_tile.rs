//! SPEC §8.17 PB #7 Tripwire Tile (R8363000).
//! §4.2 step 4's trap window on `attackDeclared`: an enemy Unit's declared attack on any target, forced ones
//! excepted (R121), so a first attacker can be spent to spring it. The destroy stops the fight (R220).

use jackioh_engine::prelude::*;

pub const ID: &str = "puzzlebox-007";

fn attacker(ctx: &EffectContext<'_>, event: &GameEvent) -> Option<String> {
    let GameEvent::AttackDeclared { attacker_id, forced: false, .. } = event else {
        return None;
    };
    find_instance(&*ctx.state, attacker_id)
        .filter(|unit| unit.controller != ctx.controller)
        .map(|unit| unit.id.clone())
}

fn tripwire(adjacent: bool) -> Script {
    let reveal = TriggerDef::new("tripwire-tile", &[GameEventType::AttackDeclared], move |ctx, event| {
        let Some(id) = attacker(ctx, event) else {
            return vec![];
        };
        let target = json!({ "of": "instance", "instanceId": id });
        let mut effects = Vec::new();
        // Marked first: the neighbours are read from the attacker's zone, and all fall in one check (R59).
        if adjacent {
            effects.push(destroy_adjacent_to(json_as(json!({ "target": target, "side": "enemy" }))));
        }
        effects.push(destroy(json_as(json!({ "target": target }))));
        effects
    })
    .with_when(|ctx, event| attacker(ctx, event).is_some());
    Script { triggers: vec![reveal], ..Script::default() }
}

pub fn script() -> CardScripts {
    CardScripts { base: tripwire(false), radiant: tripwire(true) }
}

#[cfg(test)]
mod tests {
    use super::ID;
    use crate::testing::*;

    /// p1's three Units attack into p2's face-down tile.
    fn board(radiant: bool) -> Scenario {
        scenario(json!({
            "p1": { "field": [VANILLA, VANILLA, VANILLA], "hand": [FILLER], "library": crate::filler(2) },
            "p2": { "backrow": [card_spec(ID, radiant)], "library": crate::filler(2) },
        }))
    }

    fn standing(s: &Scenario) -> Vec<i32> {
        (1..=5).filter(|lane| s.unit(P1, *lane).is_some()).collect()
    }

    #[test]
    fn base_destroys_the_first_attacker_and_lets_the_second_through() {
        let mut s = board(false);
        let health = s.state().players[P2].hero.health;
        let (first, second) = (s.unit_at(P1, 2), s.unit_at(P1, 1));
        s.attack(&first, "hero");
        assert_eq!(standing(&s), vec![1, 3]);
        s.expect_health(P2, health);
        s.attack(&second, "hero");
        assert_eq!(standing(&s), vec![1, 3]);
        s.expect_health(P2, health - 4);
    }

    #[test]
    fn radiant_destroys_the_attacker_and_the_units_adjacent_to_it() {
        let mut s = board(true);
        let first = s.unit_at(P1, 2);
        s.attack(&first, "hero");
        assert!(standing(&s).is_empty());
    }
}
