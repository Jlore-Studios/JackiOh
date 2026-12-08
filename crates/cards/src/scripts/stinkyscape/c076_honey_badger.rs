//! SPEC §8.10 Stinkyscape 76 Honey Badger (R2396000, R53, R2285000, R44, R1852000).
//! S #75 Badger's `whenAttacks` line (before any damage; declared or forced attacks, never a defense or
//! a call-off) with Rush (§6.1), so it may attack an enemy Unit, never the hero, the turn it lands and
//! gain then.

use jackioh_engine::effects::gain_resources;
use jackioh_engine::prelude::*;

pub const ID: &str = "stinkyscape-076";

/// One Resource.
const RESOURCES: i32 = 1;

fn face(radiant: bool) -> Script {
    Script {
        when_attacks: Some(hook(move |_ctx| {
            vec![gain_resources(json_as(
                json!({ "count": RESOURCES, "radiant": radiant }),
            ))]
        })),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: face(false),
        radiant: face(true),
    }
}

#[cfg(test)]
mod tests {
    use jackioh_engine::testkit::*;

    use super::ID;
    use crate::{filler, scenario};

    const P1: PlayerId = PlayerId::P1;
    const P2: PlayerId = PlayerId::P2;
    const FILLER: &str = "core-005";
    const VANILLA: &str = "core-008";
    const HIT_JOB: &str = "core-016"; // Hit Job
    const MOTHS: &str = "core-009"; // Moths to the Flame: every enemy unit attacks this.
    const PAWN: &str = "core-096"; // My Pawn

    fn landing(radiant: bool) -> Scenario {
        scenario(json!({
            "p1": { "hand": [{ "def": ID, "radiant": radiant }, FILLER], "library": filler(4) },
            "p2": { "hand": [FILLER], "library": filler(4), "field": [VANILLA] },
        }))
    }

    #[test]
    fn rush_attacks_a_unit_the_turn_it_lands_and_gains() {
        let mut s = landing(false);
        s.play(ID, json!({}));
        let target = s.unit_at(P2, 1);
        s.attack(ID, &target);
        let in_hand = crate::resources_in_hand(&s, P1);
        assert_eq!(in_hand.len(), 1);
        assert!(!in_hand[0].radiant);
    }

    #[test]
    fn not_the_hero_that_turn() {
        let mut s = landing(false);
        s.play(ID, json!({}));
        s.expect_refused(|s| s.attack(ID, "hero"));
        assert!(crate::resources_in_hand(&s, P1).is_empty());
    }

    #[test]
    fn r53_a_forced_attack_gains_one() {
        let mut s = scenario(json!({
            "p1": { "hand": [FILLER], "library": filler(4), "field": [ID] },
            "p2": { "hand": [FILLER], "library": filler(4), "field": [MOTHS] },
        }));
        s.end_turn();
        assert_eq!(crate::resources_in_hand(&s, P1).len(), 1, "forced to attack Moths");
    }

    #[test]
    fn r44_an_attack_my_pawn_calls_off_gains_nothing() {
        let mut s = scenario(json!({
            "p1": { "hand": [FILLER], "library": filler(4), "field": [ID] },
            "p2": {
                "hand": [FILLER],
                "library": filler(4),
                "health": 2,
                "backrow": [{ "def": PAWN, "faceUp": false }],
            },
        }));
        s.attack(ID, "hero");
        s.expect_health(P2, 2);
        assert!(crate::resources_in_hand(&s, P1).is_empty());
    }

    #[test]
    fn defending_gains_nothing() {
        let mut s = scenario(json!({
            "active": "p2",
            "p1": { "hand": [FILLER], "library": filler(4), "field": [ID] },
            "p2": { "hand": [FILLER], "library": filler(4), "field": [VANILLA] },
        }));
        let attacker = s.unit_at(P2, 1);
        let defender = s.unit_at(P1, 1);
        s.attack(&attacker, &defender);
        assert!(crate::resources_in_hand(&s, P1).is_empty());
    }

    #[test]
    fn its_death_fuses_nothing_it_is_no_starship_piece() {
        let mut s = scenario(json!({
            "p1": { "hand": [HIT_JOB, FILLER], "field": [ID], "library": filler(4) },
            "p2": { "hand": [FILLER], "library": filler(4) },
        }));
        let me = s.card(ID).clone();
        assert!(!has_keyword(&s.stats(&me).keywords, KeywordKind::StarshipPiece));
        s.play(HIT_JOB, json!({ "targets": pick::instance(&me) }));
        s.expect_in_zone(&me, "graveyard");
        assert!(dormant_starship_of(s.state(), P1).is_none(), "no Dormant Starship");
        assert!(!s.events().iter().any(|event| matches!(event, GameEvent::StarshipFused { .. })));
    }

    #[test]
    fn radiant_radiant_resources() {
        let mut s = landing(true);
        s.play(ID, json!({}));
        let target = s.unit_at(P2, 1);
        s.attack(ID, &target);
        let in_hand = crate::resources_in_hand(&s, P1);
        assert_eq!(in_hand.len(), 1);
        assert!(in_hand[0].radiant);
    }
}
