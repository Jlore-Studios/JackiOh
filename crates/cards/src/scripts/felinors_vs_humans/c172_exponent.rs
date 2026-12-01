//! SPEC §8.14 FvH #172 Plagiarized: Exponent, a frozen copy of IA #202 (R2195003, R4577000, FV4; §8.13).
//! A copy, not a re-export, so later IA patches do not move it.
//! A `start_of_turn` hook (R68): a permanent `buff` of its own Attack (Radiant: Health too) read through the
//! layers as it resolves (§10.4), capped at `MULTIPLIED_STAT_CAP` (R4079000).

use jackioh_engine::effects::buff;
use jackioh_engine::prelude::*;

pub const ID: &str = "felinorsvshumans-172";

fn exponent(radiant_face: bool) -> Script {
    Script {
        start_of_turn: Some(hook(move |ctx| {
            let Some(me) = ctx.live_self() else {
                return vec![];
            };
            let view = unit_view(ctx.state, me);
            let attack = view.attack.max(0);
            let gain_attack = attack.min(MULTIPLIED_STAT_CAP - attack).max(0);
            let gain_health = if radiant_face {
                let health = view.health.max(0);
                health.min(MULTIPLIED_STAT_CAP - health).max(0)
            } else {
                0
            };
            if gain_attack == 0 && gain_health == 0 {
                return vec![];
            }
            vec![buff(json_as(json!({
                "target": { "of": "self" },
                "attack": gain_attack,
                "health": gain_health,
            })))]
        })),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: exponent(false),
        radiant: exponent(true),
    }
}

// IA #202's tests, on this card.
#[cfg(test)]
mod tests {
    use jackioh_engine::testkit::PlayerId::P1;
    use jackioh_engine::testkit::*;

    use super::ID;
    use crate::scenario;

    const FILLER: &str = "core-005"; // Stockpile: a play always open, so no turn ends by itself.

    fn doubled(radiant: bool, seed: &str) -> Scenario {
        let mut s = scenario(json!({
            "seed": seed,
            "p1": {
                "field": [{ "def": ID, "lane": 1, "radiant": radiant }],
                "hand": [FILLER],
                "library": crate::filler(4),
                "mana": 10,
            },
            "p2": { "hand": [FILLER], "library": crate::filler(4) },
        }));
        s.end_turn();
        s.end_turn();
        s
    }

    fn stats(s: &Scenario) -> (i32, i32) {
        let unit = s.unit_at(P1, 1);
        let view = unit_view(s.state(), &unit);
        (view.attack, view.health)
    }

    mod base {
        use super::*;

        #[test]
        fn doubles_attack_only() {
            let s = doubled(false, "exponent-base");
            assert_eq!(stats(&s), (4, 2));
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn doubles_attack_and_health() {
            let s = doubled(true, "exponent-radiant");
            assert_eq!(stats(&s), (8, 8));
        }
    }
}
