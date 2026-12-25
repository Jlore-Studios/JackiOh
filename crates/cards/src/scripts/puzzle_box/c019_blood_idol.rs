//! SPEC §8.17 PB #19 Blood Idol (R9269004).
//! A Death that hits its own controller's hero, whichever side broke it; the Radiant face turns it round.

use jackioh_engine::prelude::*;

pub const ID: &str = "puzzlebox-019";

fn idol(hero: &'static str) -> Script {
    Script {
        death: Some(hook(move |ctx| {
            vec![damage(json_as(json!({ "to": { "of": hero }, "amount": param(&*ctx, "damage") })))]
        })),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts { base: idol("selfHero"), radiant: idol("enemyHero") }
}

#[cfg(test)]
mod tests {
    use super::ID;
    use crate::testing::*;

    /// `owner`'s idol stands in lane 1 and P1's turn breaks it.
    fn broken(owner: PlayerId, radiant: bool) -> Scenario {
        let idol = json!([card_spec(ID, radiant)]);
        let wall = json!(["stand-in (1) 9/9"]);
        let (mine, theirs) = if owner == P1 { (idol, wall) } else { (wall, idol) };
        let mut s = scenario(json!({
            "p1": { "field": mine, "hand": [FILLER], "library": crate::filler(2), "health": 10 },
            "p2": { "field": theirs, "library": crate::filler(2), "health": 10 },
        }));
        let first = s.unit_at(P1, 1);
        s.attack(&first, s.unit_at(P2, 1));
        assert!(s.unit(owner, 1).is_none());
        s
    }

    #[test]
    fn r9269004_base_death_deals_3_to_its_own_hero_whoever_breaks_it() {
        let mut s = broken(P1, false);
        s.expect_health(P1, 7);
        s.expect_health(P2, 10);
        let mut s = broken(P2, false);
        s.expect_health(P1, 10);
        s.expect_health(P2, 7);
    }

    #[test]
    fn radiant_death_deals_3_to_the_enemy_hero() {
        let mut s = broken(P1, true);
        s.expect_health(P1, 10);
        s.expect_health(P2, 7);
    }
}
