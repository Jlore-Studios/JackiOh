//! SPEC §8.16 VG #191.1 Rupture Cascade (R7776004, R59, R386, R5865100).
//! `damage_all` of its `damage` to every enemy Unit, each hit before one state check (R59).

use jackioh_engine::prelude::*;

pub const ID: &str = "vainglorious-191-1";

fn cascade() -> Script {
    Script {
        cry: Some(hook(|ctx| {
            vec![damage_all(json_as(json!({
                "amount": param(&*ctx, "damage"),
                "side": "enemy",
            })))]
        })),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    // Same script: the Radiant face's `damage` is its larger number (R386).
    CardScripts { base: cascade(), radiant: cascade() }
}

#[cfg(test)]
mod tests {
    use super::ID;
    use crate::testing::*;

    const BIG: &str = "stand-in (1) 9/9";

    fn cascade(radiant: bool) -> Scenario {
        let mut s = scenario(json!({
            "p1": { "hand": [{ "def": ID, "radiant": radiant }], "field": [BIG], "library": filler(4), "mana": 10 },
            "p2": { "field": [BIG, BIG], "hand": [FILLER], "library": filler(4) },
        }));
        s.play(ID, json!({}));
        s
    }

    fn damage_of(s: &Scenario, player: PlayerId, lane: i32) -> i32 {
        let unit = s.unit(player, lane).expect("a unit");
        let view = s.stats(&unit.id);
        view.max_health - view.health
    }

    #[test]
    fn r7776004_base_deals_2_to_every_enemy_unit_and_none_to_its_own() {
        let s = cascade(false);
        assert_eq!((damage_of(&s, P2, 1), damage_of(&s, P2, 2)), (2, 2));
        assert_eq!(damage_of(&s, P1, 1), 0);
        assert_eq!(hero_of(s.state(), P2).health, starting_health_of(s.state(), P2), "no hero");
    }

    #[test]
    fn r7776004_radiant_deals_4() {
        let s = cascade(true);
        assert_eq!((damage_of(&s, P2, 1), damage_of(&s, P2, 2)), (4, 4));
        assert_eq!(damage_of(&s, P1, 1), 0);
    }
}
