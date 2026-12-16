//! SPEC §8.16 VG #191.2 Halcyon Missiles (R7776004, R59, R386, R5865100).
//! `damage_split` of 1 a hit, its `missiles` hits, each on an enemy (hero or Unit) still standing at that hit.

use jackioh_engine::prelude::*;

pub const ID: &str = "vainglorious-191-2";

/// The damage each missile deals.
const PER_MISSILE: i32 = 1;

fn missiles() -> Script {
    Script {
        cry: Some(hook(|ctx| {
            vec![damage_split(json_as(json!({
                "amount": param(&*ctx, "missiles") * PER_MISSILE,
                "perHit": PER_MISSILE,
                "among": "enemies",
            })))]
        })),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    // Same script: the Radiant face's `missiles` is its larger number (R386).
    CardScripts { base: missiles(), radiant: missiles() }
}

#[cfg(test)]
mod tests {
    use super::ID;
    use crate::testing::*;

    const BIG: &str = "stand-in (1) 9/9";

    /// Every point dealt to p2's side, its hero's and its Unit's, and p1's.
    fn dealt(radiant: bool, seed: &str) -> (i32, i32) {
        let mut s = scenario(json!({
            "seed": seed,
            "p1": { "hand": [{ "def": ID, "radiant": radiant }], "field": [BIG], "library": filler(4), "mana": 10 },
            "p2": { "field": [BIG], "hand": [FILLER], "library": filler(4) },
        }));
        s.play(ID, json!({}));
        let hurt = |player: PlayerId| {
            let unit = s.unit(player, 1).expect("a unit");
            let view = s.stats(&unit.id);
            view.max_health - view.health + starting_health_of(s.state(), player) - hero_of(s.state(), player).health
        };
        (hurt(P2), hurt(P1))
    }

    #[test]
    fn r7776004_base_deals_3_one_at_a_time_to_enemies_alone() {
        assert_eq!(dealt(false, "missiles-base"), (3, 0));
    }

    #[test]
    fn r7776004_radiant_deals_6() {
        assert_eq!(dealt(true, "missiles-radiant"), (6, 0));
    }
}
