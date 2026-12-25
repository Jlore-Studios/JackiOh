//! SPEC §8.17 PB #17 Powder Keg (R9269004).
//! One `damage_all` over its controller's Units, all hits landing before one state check (R59), so a second
//! keg it breaks answers in the next. Whoever's side it stands on pays for it; the Radiant face's side is the
//! other one.

use jackioh_engine::prelude::*;

pub const ID: &str = "puzzlebox-017";

fn keg(side: &'static str) -> Script {
    Script {
        death: Some(hook(move |ctx| {
            vec![damage_all(json_as(json!({ "amount": param(&*ctx, "damage"), "side": side })))]
        })),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts { base: keg("self"), radiant: keg("enemy") }
}

#[cfg(test)]
mod tests {
    use super::ID;
    use crate::testing::*;

    const WALL: &str = "stand-in (1) 5/9";

    /// Lane 1's keg attacks a wall and breaks on it.
    fn burst(row: Value) -> Scenario {
        let mut s = scenario(json!({
            "p1": { "field": row, "hand": [FILLER], "library": crate::filler(2) },
            "p2": { "field": [WALL, WALL], "library": crate::filler(2) },
        }));
        let first = s.unit_at(P1, 1);
        s.attack(&first, s.unit_at(P2, 1));
        s
    }

    fn health(s: &Scenario, player: PlayerId, lane: i32) -> i32 {
        let unit = s.unit_at(player, lane);
        unit_view(s.state(), &unit).health
    }

    #[test]
    fn r9269004_base_death_deals_5_to_its_own_side_alone() {
        let s = burst(json!([card_spec(ID, false), WALL]));
        assert_eq!(health(&s, P1, 2), 4);
        assert_eq!(health(&s, P2, 1), 7, "the attack's own 2");
        assert_eq!(health(&s, P2, 2), 9);
    }

    #[test]
    fn r9269004_one_keg_breaks_the_next() {
        let s = burst(json!([card_spec(ID, false), card_spec(ID, false), "stand-in (1) 1/11"]));
        assert!(s.unit(P1, 2).is_none());
        assert_eq!(health(&s, P1, 3), 1);
    }

    #[test]
    fn radiant_death_deals_5_to_the_other_side() {
        let s = burst(json!([card_spec(ID, true), WALL]));
        assert_eq!(health(&s, P1, 2), 9);
        assert!(s.unit(P2, 1).is_none(), "the attack's 4 and the blast's 5");
        assert_eq!(health(&s, P2, 2), 4);
    }
}
