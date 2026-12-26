//! SPEC §8.17 PB #18 Pressure Vessel (R9269004).
//! One `damage_all` with `heroes`, its source the dead Unit, before one state check (R59): both heroes at 0 in
//! it is a draw (§2.5), which solves no puzzle.

use jackioh_engine::prelude::*;

pub const ID: &str = "puzzlebox-018";

fn vessel(side: &'static str) -> Script {
    Script {
        death: Some(hook(move |ctx| {
            vec![damage_all(json_as(json!({
                "amount": param(&*ctx, "damage"),
                "heroes": true,
                "side": side,
            })))]
        })),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts { base: vessel("any"), radiant: vessel("enemy") }
}

#[cfg(test)]
mod tests {
    use super::ID;
    use crate::testing::*;

    const WALL: &str = "stand-in (1) 9/9";

    fn board(radiant: bool, health: i32) -> Scenario {
        scenario(json!({
            "p1": { "field": [card_spec(ID, radiant), WALL], "hand": [FILLER], "library": crate::filler(2), "health": health },
            "p2": { "field": [WALL, WALL], "library": crate::filler(2), "health": 12 },
        }))
    }

    /// Lane 1's vessel attacks a wall and dies to it.
    fn burst(s: &mut Scenario) {
        let first = s.unit_at(P1, 1);
        s.attack(&first, s.unit_at(P2, 1));
    }

    fn health(s: &Scenario, player: PlayerId, lane: i32) -> i32 {
        let unit = s.unit_at(player, lane);
        unit_view(s.state(), &unit).health
    }

    #[test]
    fn r9269004_base_death_deals_2_to_both_heroes_and_all_units() {
        let mut s = board(false, 10);
        burst(&mut s);
        s.expect_health(P1, 8);
        s.expect_health(P2, 10);
        assert_eq!(health(&s, P1, 2), 7);
        assert_eq!(health(&s, P2, 1), 6, "the attack's 1, then the blast");
        assert_eq!(health(&s, P2, 2), 7);
    }

    #[test]
    fn r9269004_its_own_hero_can_die_to_it() {
        let mut s = board(false, 2);
        burst(&mut s);
        assert_eq!(s.state().result.map(|result| result.winner), Some(Winner::from(P2)));
    }

    #[test]
    fn radiant_death_deals_4_to_all_enemies_alone() {
        let mut s = board(true, 10);
        burst(&mut s);
        s.expect_health(P1, 10);
        s.expect_health(P2, 8);
        assert_eq!(health(&s, P1, 2), 9);
        assert_eq!(health(&s, P2, 2), 5);
    }
}
