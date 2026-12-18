//! SPEC §8.16 VG #208 Rolling Fireball (R5865100, R7772003).
//! `damage` to the declared Unit with `trampleOnto: right` (engine I's E30): the excess over its Health rolls
//! onto the Unit to its right on its side, that one's excess on again, never onto the hero.

use jackioh_engine::prelude::*;

pub const ID: &str = "vainglorious-208";

fn fireball() -> Script {
    Script {
        targets: vec![TargetDecl {
            aim: Some(TargetAim::Harm),
            ..TargetDecl::target(1, 1, json!({ "side": "any", "of": ["unit"] }))
        }],
        cry: Some(hook(|ctx| {
            vec![damage(json_as(json!({
                "to": { "of": "chosen" },
                "amount": param(&*ctx, "damage"),
                "trampleOnto": "right",
            })))]
        })),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: fireball(),
        radiant: fireball(),
    }
}

#[cfg(test)]
mod tests {
    use super::ID;
    use crate::testing::*;

    const SMALL: &str = "stand-in (1) 1/3";
    const BIG: &str = "stand-in (1) 1/40";

    /// p2's Units in lanes 1, 2 and 4 (3/3, 3/3 and a 40-Health wall beyond a gap).
    fn board(radiant: bool, theirs: Value) -> Scenario {
        crate::scenario(json!({
            "seed": "rolling-fireball",
            "p1": { "hand": [card_spec(ID, radiant), FILLER], "library": crate::filler(3), "mana": 10 },
            "p2": { "field": theirs, "hand": [FILLER], "library": crate::filler(3) },
        }))
    }

    fn rolls_its_excess_right_until_a_gap(radiant: bool, amount: i32) {
        let mut s = board(
            radiant,
            json!([
                { "def": SMALL, "lane": 1 },
                { "def": SMALL, "lane": 2 },
                { "def": BIG, "lane": 3 },
                { "def": BIG, "lane": 5 },
            ]),
        );
        let hero = s.state().players[P2].hero.health;
        let first = s.unit_at(P2, 1).id;
        let second = s.unit_at(P2, 2).id;
        let third = s.unit_at(P2, 3).id;
        let beyond = s.unit_at(P2, 5).id;
        s.play(ID, pick::targets(pick::id(&first)));
        s.expect_in_zone(first.as_str(), "graveyard");
        s.expect_in_zone(second.as_str(), "graveyard");
        assert_eq!(s.stats(&third).health, 40 - (amount - 6));
        assert_eq!(s.stats(&beyond).health, 40);
        assert_eq!(s.state().players[P2].hero.health, hero);
    }

    #[test]
    fn base_deals_8_and_the_excess_rolls_right() {
        rolls_its_excess_right_until_a_gap(false, 8);
    }

    #[test]
    fn radiant_deals_16_and_the_excess_rolls_right() {
        rolls_its_excess_right_until_a_gap(true, 16);
    }

    #[test]
    fn a_unit_with_nothing_to_its_right_takes_it_all_and_the_hero_none() {
        let mut s = board(false, json!([{ "def": SMALL, "lane": 5 }]));
        let hero = s.state().players[P2].hero.health;
        let only = s.unit_at(P2, 5).id;
        s.play(ID, pick::targets(pick::id(&only)));
        s.expect_in_zone(only.as_str(), "graveyard");
        assert_eq!(s.state().players[P2].hero.health, hero);
    }
}
