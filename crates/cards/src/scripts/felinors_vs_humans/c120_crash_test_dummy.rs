//! SPEC §8.14 FvH #120 Plagiarized: Crash Test Dummy (R2195003, R4577000, §4.4).
//! A copy of IA #64 Crash Test Dummy as of the set's founding (FV4), not a re-export (R2195003); no change.
//! Its Death deals the declared `damage` to the enemy hero (§4.4).

use jackioh_engine::prelude::*;

pub const ID: &str = "felinorsvshumans-120";

pub fn script() -> CardScripts {
    let base = Script {
        death: Some(hook(|ctx| {
            vec![damage(json_as(
                json!({ "to": { "of": "enemyHero" }, "amount": param(&*ctx, "damage") }),
            ))]
        })),
        ..Script::default()
    };
    // Same script: the Radiant face's 10 is its declared `damage`.
    let radiant = base.clone();
    CardScripts { base, radiant }
}

// FvH #120 — SPEC §8.14 row 120; IA #64's tests (§8.13 row 64), on this card.
#[cfg(test)]
mod tests {
    use super::ID;
    use jackioh_engine::testkit::PlayerId::{P1, P2};
    use jackioh_engine::testkit::*;

    use crate::scenario;

    const HIT_JOB: &str = "core-016"; // Hit Job: the kill

    fn board(radiant: bool) -> Scenario {
        scenario(json!({
            "p1": { "hand": [HIT_JOB, "core-005"], "field": [{ "def": ID, "radiant": radiant }], "mana": 10, "library": crate::filler(4) },
            "p2": { "field": ["stand-in (1) 1/1"], "hand": ["core-005"], "library": crate::filler(4) },
        }))
    }

    mod base {
        use super::*;

        #[test]
        fn its_death_deals_5_to_the_enemy_hero() {
            let mut s = board(false);
            let dummy = s.unit_at(P1, 1);
            assert!(has_keyword(&s.stats(&dummy).keywords, KeywordKind::Taunt));
            s.play(HIT_JOB, pick::targets(pick::instance(&dummy)));
            s.expect_in_zone(&dummy, "graveyard");
            s.expect_health(P2, HERO_HEALTH - 5);
            s.expect_health(P1, HERO_HEALTH);
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn its_death_deals_10_to_the_enemy_hero() {
            let mut s = board(true);
            let dummy = s.unit_at(P1, 1);
            s.play(HIT_JOB, pick::targets(pick::instance(&dummy)));
            s.expect_health(P2, HERO_HEALTH - 10);
        }
    }
}
