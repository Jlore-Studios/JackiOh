//! SPEC §8.16 VS #A17.2 Purge, an Artifact (R6063412, R6063203, §2.3).
//! At the end of its seat's turn (`Script.end_of_turn`, answering from its zone, R6063203): `damage` (1, Radiant 2)
//! to every enemy Unit (`damage_all` on the enemy side). The designer printed one face twice; the Radiant face
//! deals double, as R276 asks of a Radiant face and R5263001 did for a face printed twice (R6063412).

use jackioh_engine::prelude::*;

pub const ID: &str = "vainglorioussovereigns-a17-2";

fn purge() -> Script {
    Script {
        end_of_turn: Some(hook(|ctx| {
            vec![damage_all(json_as(json!({
                "amount": param(&*ctx, "damage"),
                "side": "enemy",
            })))]
        })),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: purge(),
        radiant: purge(),
    }
}

#[cfg(test)]
mod tests {
    use jackioh_engine::testkit::PlayerId::{P1, P2};
    use jackioh_engine::testkit::*;

    use super::ID;
    use crate::scenario;

    const TOUGH: &str = "stand-in (1) 1/9";

    /// After p1's turn and p2's, the damage on p1's Unit and on each of p2's two.
    fn purged(radiant: bool) -> (Vec<i32>, Vec<i32>) {
        let mut s = scenario(json!({
            "seed": "purge",
            "p1": {
                "library": crate::filler(4),
                "field": [TOUGH],
                "artifacts": [{ "def": ID, "radiant": radiant }],
            },
            "p2": { "library": crate::filler(4), "field": [TOUGH, TOUGH] },
        }));
        let ids: Vec<String> =
            [(P1, 1), (P2, 1), (P2, 2)].iter().map(|(player, lane)| s.unit_at(*player, *lane).id).collect();
        let damage = |s: &Scenario| -> Vec<i32> { ids.iter().map(|id| s.card(id.as_str()).damage).collect() };
        s.end_turn();
        let after_mine = damage(&s);
        s.end_turn();
        (after_mine, damage(&s))
    }

    mod base {
        use super::*;

        #[test]
        fn r6063412_end_of_your_turn_deals_1_to_each_enemy_unit() {
            let (after_mine, after_theirs) = purged(false);
            assert_eq!(after_mine, vec![0, 1, 1]);
            assert_eq!(after_theirs, vec![0, 1, 1], "only at the end of its seat's turn");
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn r6063412_end_of_your_turn_deals_2_to_each_enemy_unit() {
            let (after_mine, _) = purged(true);
            assert_eq!(after_mine, vec![0, 2, 2]);
        }
    }
}
