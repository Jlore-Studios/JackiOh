//! SPEC §8.17 PB #5 Lever (R8363000).
//! A Death that hits the enemy hero, whichever side destroyed it.

use jackioh_engine::prelude::*;

pub const ID: &str = "puzzlebox-005";

pub fn script() -> CardScripts {
    let base = Script {
        death: Some(hook(|ctx| {
            vec![damage(json_as(json!({ "to": { "of": "enemyHero" }, "amount": param(&*ctx, "damage") })))]
        })),
        ..Script::default()
    };
    // The same script: the Radiant face's 4 is its declared `damage`.
    let radiant = base.clone();
    CardScripts { base, radiant }
}

#[cfg(test)]
mod tests {
    use super::ID;
    use crate::testing::*;

    /// The Lever attacks a wall and dies to it.
    fn pulled(radiant: bool, hit: i32) {
        let mut s = scenario(json!({
            "p1": { "field": [card_spec(ID, radiant)], "hand": [FILLER], "library": crate::filler(2) },
            "p2": { "field": ["stand-in (1) 5/9"], "library": crate::filler(2) },
        }));
        let (mine, theirs) = (s.state().players[P1].hero.health, s.state().players[P2].hero.health);
        let lever = s.unit_at(P1, 1);
        s.attack(&lever, s.unit_at(P2, 1));
        s.expect_in_zone(&lever, "graveyard");
        s.expect_health(P2, theirs - hit);
        s.expect_health(P1, mine);
    }

    #[test]
    fn base_death_deals_2_to_the_enemy_hero() {
        pulled(false, 2);
    }

    #[test]
    fn radiant_death_deals_4_to_the_enemy_hero() {
        pulled(true, 4);
    }
}
