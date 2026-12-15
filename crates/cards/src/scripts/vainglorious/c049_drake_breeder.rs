//! SPEC §8.16 VG #49 Drake Breeder (R5865100, R5865751, R77, R1183001, R5560000, R4).
//! Its controller's start of turn: `fuse_generated` (Classic+ #43's, R77) of two different Drakes of VG #45
//! to #48 (R5865751), named by id in the set, into its controller's hand at `costOverride` 3; a full hand
//! burns it (R4). The Radiant face's picks are Radiant.

use jackioh_engine::prelude::*;

pub const ID: &str = "vainglorious-049";

/// VG #45 to #48, the Drakes it fuses.
const DRAKES: [&str; 4] = ["vainglorious-045", "vainglorious-046", "vainglorious-047", "vainglorious-048"];
/// Two Drakes a fusion.
const PICKS: i32 = 2;
/// The fused card's cost in hand.
const FUSED_COST: i32 = 3;

fn breeder(radiant: bool) -> Script {
    Script {
        start_of_turn: Some(hook(move |_ctx| {
            vec![fuse_generated(json_as(json!({
                "count": PICKS,
                "query": { "defId": DRAKES, "set": "Vainglorious" },
                "distinct": true,
                // R5560000: the pool is the four Drakes the text names, so none is narrowed away.
                "simplest": false,
                "radiant": radiant,
                "costOverride": FUSED_COST,
            })))]
        })),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts { base: breeder(false), radiant: breeder(true) }
}

#[cfg(test)]
mod tests {
    use super::{DRAKES, FUSED_COST, ID};
    use crate::testing::*;

    /// The Breeder on p1's field as p1's turn ends; p2 passes, so p1's next turn starts.
    fn bred(seed: &str, radiant: bool) -> Scenario {
        let mut s = scenario(json!({
            "seed": seed,
            "p1": { "hand": [FILLER], "field": [{ "def": ID, "radiant": radiant }], "library": filler(4) },
            "p2": { "hand": [FILLER], "library": filler(4) },
        }));
        s.end_turn().end_turn();
        s
    }

    fn fused(s: &Scenario) -> CardInstance {
        let made: Vec<CardInstance> = s
            .hand(P1)
            .into_iter()
            .filter(|card| subsystems::fused_ingredient_specs(s.state(), &card.def_id).is_some())
            .collect();
        assert_eq!(made.len(), 1, "one fused card in hand");
        made[0].clone()
    }

    fn breeds(radiant: bool) {
        let mut seen: Vec<String> = Vec::new();
        for seed in 0..12 {
            let s = bred(&format!("breeder-{seed}"), radiant);
            let card = fused(&s);
            assert_eq!(card.cost_override, Some(FUSED_COST));
            let parts = must(subsystems::fused_ingredient_specs(s.state(), &card.def_id), "its parts");
            assert_eq!(parts.len(), 2);
            assert!(parts.iter().all(|part| DRAKES.contains(&part.def_id.as_str())), "Drakes only");
            assert!(parts.iter().all(|part| part.radiant == radiant.then_some(true)), "radiant {radiant}");
            for part in parts {
                if !seen.contains(&part.def_id) {
                    seen.push(part.def_id);
                }
            }
        }
        assert!(seen.len() > 2, "several Drakes over the seeds: {seen:?}");
    }

    #[test]
    fn r5865751_the_two_drakes_differ() {
        for seed in 0..12 {
            let s = bred(&format!("breeder-{seed}"), false);
            let parts = must(subsystems::fused_ingredient_specs(s.state(), &fused(&s).def_id), "its parts");
            assert_ne!(parts[0].def_id, parts[1].def_id, "seed {seed}");
        }
    }

    mod base {
        use super::*;

        #[test]
        fn its_start_of_turn_adds_two_drakes_fused_at_3() {
            breeds(false);
        }

        #[test]
        fn the_opponents_turn_breeds_nothing() {
            let mut s = bred("breeder-opp", false);
            s.end_turn();
            let fused_cards = s
                .hand(P1)
                .into_iter()
                .filter(|card| subsystems::fused_ingredient_specs(s.state(), &card.def_id).is_some())
                .count();
            assert_eq!(fused_cards, 1, "only p1's own turn start breeds");
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn its_start_of_turn_fuses_two_radiant_drakes() {
            breeds(true);
        }
    }
}
