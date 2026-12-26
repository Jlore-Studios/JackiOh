//! SPEC §8.10 Stinkyscape 96 Ocean Tsunami (R1, R2250000, R2250001, R767000; §6.3, R1840004).
//! Tribute is paid with the play, before the Cry. Cry (R1): `discard_hand` (no rng draw), each Resource
//! paying its Credits as it goes (R2250001), then `gain_resources { fill }`: random Resources up to the
//! hand's cap (R2250000). Summoned, no Cry. Radiant: Radiant Resources. `script_v0_6_2c` (no Tribute),
//! `script_v0_6_6h` (Tribute 1), `script_before_9131` (Tribute 2) and `script_before_9280` (Tribute 3) are
//! kept for replays (R767000).

use jackioh_engine::effects::{discard_hand, gain_resources};
use jackioh_engine::prelude::*;

pub const ID: &str = "stinkyscape-096";

const TRIBUTE_COST: i32 = 2;
const TRIBUTE_BEFORE_9280: i32 = 3;
/// "Tribute 1", through v0.6.6h.
const TRIBUTE_V0_6_6H: i32 = 1;

fn face(radiant: bool, tribute: Option<i32>) -> Script {
    Script {
        static_flags: tribute.map(|n| StaticFlags {
            tribute: Some(n),
            ..StaticFlags::default()
        }),
        cry: Some(hook(move |_ctx| {
            vec![
                discard_hand(DiscardHandArgs::default()),
                gain_resources(json_as(json!({ "fill": true, "radiant": radiant }))),
            ]
        })),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: face(false, Some(TRIBUTE_COST)),
        radiant: face(true, Some(TRIBUTE_COST)),
    }
}

pub fn script_before_9280() -> CardScripts {
    CardScripts {
        base: face(false, Some(TRIBUTE_BEFORE_9280)),
        radiant: face(true, Some(TRIBUTE_BEFORE_9280)),
    }
}

/// R767000: Tribute 2 before #9131; kept for those replays.
pub fn script_before_9131() -> CardScripts {
    CardScripts {
        base: face(false, Some(TRIBUTE_COST)),
        radiant: face(true, Some(TRIBUTE_COST)),
    }
}

/// R767000: Tribute 1 through v0.6.6h; kept for those replays.
pub fn script_v0_6_6h() -> CardScripts {
    CardScripts {
        base: face(false, Some(TRIBUTE_V0_6_6H)),
        radiant: face(true, Some(TRIBUTE_V0_6_6H)),
    }
}

/// R767000: no Tribute through v0.6.2c; kept for those replays.
pub fn script_v0_6_2c() -> CardScripts {
    CardScripts {
        base: face(false, None),
        radiant: face(true, None),
    }
}

// S 96 Ocean Tsunami — SPEC §8.10 row 96, BUILD M12 row S 96 (R2250000, R2250001).
#[cfg(test)]
mod tests {
    use jackioh_engine::effects::summon;
    use crate::testing::*;

    use super::{ID, script_v0_6_2c, script_v0_6_6h};

    const REKNITE: &str = "stinkyscape-t-reknite";
    /// The two units its Tribute 2 takes (one through v0.6.6h), and a third that stays.
    const BODY: &str = "stand-in (1) 1/1";
    const SECOND: &str = "stand-in (1) 2/2";
    const THIRD: &str = "stand-in (1) 3/3";

    fn tsunami(radiant: bool) -> Scenario {
        scenario(json!({
            "p1": {
                "hand": [card_spec(ID, radiant), FILLER, FILLER, FILLER, REKNITE, REKNITE],
                "field": [BODY, SECOND, THIRD],
                "library": filler(4),
            },
            "p2": idle(),
        }))
    }

    #[test]
    fn issue_3837_with_no_unit_to_tribute_it_cant_be_played() {
        for radiant in [false, true] {
            let mut s = scenario(json!({
                "p1": { "hand": [card_spec(ID, radiant), FILLER], "library": filler(4) },
                "p2": idle(),
            }));
            s.expect_refused_with(|s| s.play(ID, json!({})), "Tribute");
            s.expect_in_zone(ID, "hand");
        }
    }

    #[test]
    fn issue_3837_the_tribute_dies_before_the_cry_discards() {
        for radiant in [false, true] {
            let mut s = tsunami(radiant);
            let body = s.unit(P1, 1).expect("the body").id.clone();
            s.play(ID, json!({ "tributes": [BODY, SECOND] }));
            s.expect_in_zone(&body, "graveyard").expect_in_zone(ID, "field");
            let kinds: Vec<GameEventType> = s.last_events().iter().map(|event| event.event_type()).collect();
            let died = kinds.iter().position(|kind| *kind == GameEventType::Destroyed);
            let discarded = kinds.iter().position(|kind| *kind == GameEventType::Discarded);
            assert!(died.is_some() && discarded.is_some(), "radiant {radiant}");
            assert!(died < discarded, "radiant {radiant}");
        }
    }

    #[test]
    fn issue_9280_both_faces_need_tribute_2() {
        for radiant in [false, true] {
            let mut s = tsunami(radiant);
            s.expect_refused_with(|s| s.play(ID, json!({ "tributes": [BODY] })), "Tribute");
            s.expect_refused_with(|s| s.play(ID, json!({ "tributes": [BODY, SECOND, THIRD] })), "tributes 2");
            s.play(ID, json!({ "tributes": [BODY, SECOND] }));
            s.expect_in_zone(ID, "field");
            assert!(s.unit(P1, 2).is_none_or(|unit| unit.def_id != SECOND), "radiant {radiant}");
            assert!(s.unit(P1, 3).is_some_and(|unit| unit.def_id == THIRD), "radiant {radiant}: the third stays");
        }
    }

    #[test]
    fn r767000_the_kept_v0_6_6h_script_needs_tribute_1() {
        crate::under_kept(ID, script_v0_6_6h(), || {
            let mut s = tsunami(false);
            s.play(ID, json!({ "tributes": [BODY] }));
            s.expect_in_zone(ID, "field");
            assert!(s.unit(P1, 2).is_some_and(|unit| unit.def_id == SECOND), "the second stays");
        });
    }

    #[test]
    fn r767000_the_kept_v0_6_2c_script_needs_no_tribute() {
        crate::under_kept(ID, script_v0_6_2c(), || {
            let mut s = tsunami(false);
            s.play(ID, json!({}));
            s.expect_in_zone(ID, "field");
            assert!(s.unit(P1, 1).is_some_and(|unit| unit.def_id == BODY), "the body stays");
            assert_eq!(s.hand(P1).len(), HAND_CAP as usize);
        });
    }

    #[test]
    fn it_costs_5_on_both_faces() {
        for radiant in [false, true] {
            let s = tsunami(radiant);
            assert_eq!(effective_cost(s.state(), s.card(ID), Default::default()), 5, "radiant {radiant}");
        }
    }

    #[test]
    fn r2250000_r2250001_discards_the_hand_its_resources_paying_then_fills_it_with_resources() {
        let mut s = tsunami(false);
        s.play(ID, json!({ "tributes": [BODY, SECOND] }));
        let graveyard = s.pile(P1, "graveyard");
        assert_eq!(graveyard.iter().filter(|card| card.def_id == FILLER).count(), 3);
        assert_eq!(graveyard.iter().filter(|card| card.def_id == REKNITE).count(), 2);
        assert!(
            s.state().players.p1.market_credits.unwrap_or(0) > 0,
            "the discarded Resources paid their Credits"
        );
        let hand = s.hand(P1);
        assert_eq!(hand.len(), HAND_CAP as usize, "filled to the cap");
        assert_eq!(crate::resources_in_hand(&s, P1).len(), HAND_CAP as usize);
        assert!(hand.iter().all(|card| !card.radiant));
    }

    #[test]
    fn summoned_nothing_runs() {
        let mut s = tsunami(false);
        run_as(&mut s, summon(json_as(json!({ "defId": ID }))), P1);
        assert_eq!(s.hand(P1).len(), 6, "the hand is kept");
        assert_eq!(crate::resources_in_hand(&s, P1).len(), 2, "nothing gained");
    }

    #[test]
    fn radiant_radiant_resources() {
        let mut s = tsunami(true);
        s.play(ID, json!({ "tributes": [BODY, SECOND] }));
        let hand = s.hand(P1);
        assert_eq!(hand.len(), HAND_CAP as usize);
        assert!(hand.iter().all(|card| card.radiant), "every Resource gained is Radiant");
    }
}
