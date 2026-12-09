//! SPEC §8.15 S++ #23 Probe Swarm (R65, R802).
//! A Scanning Probe mk1, Echo X-1.

use jackioh_engine::prelude::*;

pub const ID: &str = "stinkyscapeplusplus-023";

const PROBE: &str = "stinkyscape-166";

const ECHO_LESS_THAN_X: i32 = 1;

fn swarm(radiant: bool) -> Script {
    Script {
        echo_x: Some(read_hook(|args| (x_of(args.self_) - ECHO_LESS_THAN_X).max(0))),
        cry: Some(hook(move |ctx| {
            if ctx.x <= 0 {
                return Vec::new();
            }
            vec![cast_new(json_as(json!({ "def": PROBE, "radiant": radiant })))]
        })),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: swarm(false),
        radiant: swarm(true),
    }
}

#[cfg(test)]
mod tests {
    use jackioh_engine::testkit::PlayerId::{P1, P2};
    use jackioh_engine::testkit::*;

    use super::ID;
    use crate::{filler, scenario};

    const PROBE: &str = "stinkyscape-166";
    const PROBE_MK2: &str = "stinkyscape-167";
    const ANOMALY: &str = "stinkyscape-t-anomaly-found";
    const SURE_FIND: i32 = 95;
    const MANA: i32 = 4;

    fn swarm(radiant: bool) -> Scenario {
        let mut s = scenario(json!({
            "p1": { "hand": [{ "def": ID, "radiant": radiant }], "library": filler(4), "mana": MANA },
            "p2": { "library": filler(4) },
        }));
        for player in [P1, P2] {
            s.state_mut().players[player].auto_end_turn = Some(false);
        }
        s.state_mut().players[P1].anomaly_misses = Some(SURE_FIND);
        s
    }

    fn cast(radiant: bool, x: i32) -> Scenario {
        let mut s = swarm(radiant);
        s.play(ID, json!({ "x": x }));
        s
    }

    fn scans(s: &Scenario) -> usize {
        s.hand(P1).iter().filter(|card| card.def_id == ANOMALY).count()
    }

    fn probes(s: &Scenario) -> Vec<CardInstance> {
        s.pile(P1, "graveyard")
            .into_iter()
            .filter(|card| card.def_id == PROBE)
            .collect()
    }

    mod base {
        use super::*;

        #[test]
        fn r802_x_3_casts_a_scanning_probe_mk1_three_times_in_all() {
            assert_eq!(scans(&cast(false, 3)), 3);
        }

        #[test]
        fn r802_x_2_casts_it_twice_in_all() {
            assert_eq!(scans(&cast(false, 2)), 2);
        }

        #[test]
        fn r802_x_1_casts_it_once_with_no_echo() {
            let s = cast(false, 1);
            assert_eq!(scans(&s), 1);
            assert!(s.state().pending.is_none());
        }

        #[test]
        fn r65_it_costs_x() {
            let mut s = cast(false, 3);
            s.expect_mana(P1, MANA - 3);
        }

        #[test]
        fn r65_x_0_is_refused() {
            let mut s = swarm(false);
            s.expect_refused(|s| s.play(ID, json!({ "x": 0 })));
            assert_eq!(scans(&s), 0);
            s.expect_in_zone(ID, "hand");
        }

        #[test]
        fn r65_x_above_the_casters_mana_is_refused() {
            let mut s = swarm(false);
            s.expect_refused(|s| s.play(ID, json!({ "x": MANA + 1 })));
            assert_eq!(scans(&s), 0);
            s.expect_mana(P1, MANA);
        }

        #[test]
        fn it_casts_no_other_probe() {
            let s = cast(false, 3);
            assert!(
                !probes(&s).is_empty(),
                "the Scanning Probe mk1 cast lands in the graveyard"
            );
            let mk2 = s
                .pile(P1, "graveyard")
                .iter()
                .filter(|card| card.def_id == PROBE_MK2)
                .count();
            assert_eq!(mk2, 0, "never a Scanning Probe mk2");
        }

        #[test]
        fn the_base_face_casts_no_radiant_probe() {
            let s = cast(false, 2);
            for probe in nonempty(probes(&s), "the cast probes") {
                assert!(!probe.radiant);
            }
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn it_casts_radiant_probes() {
            let s = cast(true, 2);
            for probe in nonempty(probes(&s), "the cast probes") {
                assert!(probe.radiant);
            }
        }

        #[test]
        fn r802_x_3_casts_three_in_all() {
            assert_eq!(scans(&cast(true, 3)), 3);
        }
    }
}
