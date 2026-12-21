//! Meditative+ #1.5 Star Chart (SPEC §8.9 row 1.5, §7, R2521008, R1847000, R1847001, R1847002, R386, R8566017).
//! Each node is one `travel_starscape`, Alteran Reach's own travel (R1847001): the caster's map, charted
//! from the match rng on first travel (R1847000), the node's reward, and at the 20th node the edge, S #148.1
//! to the hand (a full hand burns it, §2.4). Nothing travels past the edge (R2521008). Travels are free
//! (no Alteran Reach needed) and spend a Radiant Alteran Reach's free first travel as any travel does
//! (R1847002). `nodes` is declared (R386). R5347010: a charted map holds no Mana node; `script_kept_5347`
//! keeps Mana for those replays (R767000).
//! R1178002: an AI generated token, with no printed rarity.

use jackioh_engine::config::{STARSCAPE_CHART, STARSCAPE_CHART_BEFORE_5347};
use jackioh_engine::effects::travel_starscape_with;
use jackioh_engine::prelude::*;
use jackioh_engine::subsystems::starscape::StarscapeChart;

pub const ID: &str = "meditativeplus-001-5";

/// S #148.1 Edge of the Universe, the map's edge (R1847001).
const EDGE_OF_THE_UNIVERSE: &str = "stinkyscape-148-1";

/// R2521008: `nodes` travels, each stopping at the edge, a map charted as `how` (R5347010, R8566017).
fn star_chart(how: StarscapeChart) -> Script {
    Script {
        cry: Some(hook(move |ctx| {
            (0..param(&*ctx, "nodes").max(0))
                .map(|_| travel_starscape_with(EDGE_OF_THE_UNIVERSE, how))
                .collect()
        })),
        ..Script::default()
    }
}

fn both(how: StarscapeChart) -> CardScripts {
    let base = star_chart(how);
    // Same script: the Radiant 4 is its declared `nodes`.
    let radiant = base.clone();
    CardScripts { base, radiant }
}

/// R767000, R5347010: before #5347 a charted map could hold Mana; `KEPT_SCRIPTS` folds those replays.
pub fn script_kept_5347() -> CardScripts {
    both(StarscapeChart::Uniform(STARSCAPE_CHART_BEFORE_5347))
}

/// R767000, R8566017: before #8566 a map was charted uniformly, not dealt; `KEPT_SCRIPTS`.
pub fn script_before_balance_vg_ii() -> CardScripts {
    both(StarscapeChart::Uniform(STARSCAPE_CHART))
}

/// R8566017: a map it charts is dealt, as Alteran Reach's is.
pub fn script() -> CardScripts {
    both(StarscapeChart::Dealt)
}

#[cfg(test)]
mod tests {
    use super::*;
    use jackioh_engine::subsystems::starscape::{starscape_amount, starscape_traveled_this_turn};
    use crate::testing::*;

    const HEALTH: i32 = 10;

    /// 19 Heals and the edge.
    fn heal_path() -> Vec<StarscapeReward> {
        let mut nodes = vec![StarscapeReward::Heal; (STARSCAPE_EDGE_TRAVELS - 1) as usize];
        nodes.push(StarscapeReward::Edge);
        nodes
    }

    /// p1 holds the Star Chart, hero at `HEALTH`; p1's map is `heal_path` standing on `at`, or none charted
    /// with no `at`. p2's hero at 100, so no reward ends the game.
    fn charting(seed: &str, radiant: bool, at: Option<i32>) -> Scenario {
        let mut s = crate::scenario(json!({
            "seed": seed,
            "p1": {
                "hand": [card_spec(ID, radiant), FILLER],
                "library": crate::filler(10),
                "health": HEALTH,
            },
            "p2": { "hand": [FILLER], "library": crate::filler(4), "health": 100 },
        }));
        if let Some(at) = at {
            s.state_mut().players.p1.starscape = Some(StarscapeMap {
                nodes: heal_path(),
                at,
                travelled_on: 0,
            });
        }
        s
    }

    fn at(s: &Scenario) -> i32 {
        s.state().players.p1.starscape.as_ref().map_or(0, |map| map.at)
    }

    fn traveled(s: &Scenario) -> Vec<i32> {
        collect_events!(s.last_events(), GameEvent::StarscapeTravelled { player: P1, node, .. } => *node)
    }

    fn edges_in_hand(s: &Scenario) -> usize {
        s.hand(P1)
            .iter()
            .filter(|card| card.def_id == EDGE_OF_THE_UNIVERSE)
            .count()
    }

    fn heal() -> i32 {
        starscape_amount(StarscapeReward::Heal).unwrap_or(0)
    }

    mod base {
        use super::*;

        #[test]
        fn r2521008_travels_2_nodes_gaining_each_reward() {
            let mut s = charting("star-chart", false, Some(0));
            let mana = s.state().players.p1.mana.current;
            s.play(ID, json!({}));
            assert_eq!(traveled(&s), vec![1, 2]);
            assert_eq!(at(&s), 2);
            assert_eq!(s.state().players.p1.hero.health, HEALTH + 2 * heal(), "two Heals");
            assert_eq!(s.state().players.p1.mana.current, mana, "no travel price is paid");
        }

        #[test]
        fn r2521008_with_no_map_it_charts_one_from_the_match_rng_and_travels_it() {
            let mut s = charting("star-chart-uncharted", false, None);
            let cursor = s.state().rng_cursor;
            s.play(ID, json!({}));
            let map = s.state().players.p1.starscape.clone().expect("the first travel charts a map");
            assert_eq!(map.nodes.len() as i32, STARSCAPE_EDGE_TRAVELS);
            assert_eq!(map.at, 2);
            assert!(s.state().rng_cursor > cursor, "the chart draws from the match rng");
            assert_eq!(traveled(&s), vec![1, 2]);
        }

        #[test]
        fn r5347010_a_map_it_charts_holds_no_mana_node() {
            for n in 0..20 {
                let mut s = charting(&format!("star-chart-no-mana-{n}"), false, None);
                s.play(ID, json!({}));
                let map = s.state().players.p1.starscape.clone().expect("the first travel charts a map");
                assert!(!map.nodes.contains(&StarscapeReward::Mana), "seed {n}: {:?}", map.nodes);
            }
        }

        #[test]
        fn r2521008_it_stops_at_the_edge_adding_edge_of_the_universe() {
            let mut s = charting("star-chart-edge", false, Some(STARSCAPE_EDGE_TRAVELS - 1));
            s.play(ID, json!({}));
            assert_eq!(traveled(&s), vec![STARSCAPE_EDGE_TRAVELS], "one travel, then the edge");
            assert_eq!(at(&s), STARSCAPE_EDGE_TRAVELS);
            assert_eq!(edges_in_hand(&s), 1);

            // Standing on the edge already, it travels nowhere and adds nothing.
            let mut s = charting("star-chart-past", false, Some(STARSCAPE_EDGE_TRAVELS));
            s.play(ID, json!({}));
            assert!(traveled(&s).is_empty());
            assert_eq!(at(&s), STARSCAPE_EDGE_TRAVELS);
            assert_eq!(edges_in_hand(&s), 0);
        }

        #[test]
        fn r2521008_its_travels_spend_a_radiant_alteran_reachs_free_travel_this_turn() {
            let mut s = charting("star-chart-free", false, Some(0));
            assert!(!starscape_traveled_this_turn(s.state(), P1));
            s.play(ID, json!({}));
            assert!(starscape_traveled_this_turn(s.state(), P1));
        }

        #[test]
        fn r386_nodes_reads_through_param() {
            let mut s = charting("star-chart-param", false, Some(0));
            assert_eq!(crate::upgrade_number(&mut s, ID, "nodes"), 3);
            s.play(ID, json!({}));
            assert_eq!(traveled(&s), vec![1, 2, 3]);
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn r2521008_travels_4_nodes_gaining_each_reward() {
            let mut s = charting("star-chart-radiant", true, Some(0));
            s.play(ID, json!({}));
            assert_eq!(traveled(&s), vec![1, 2, 3, 4]);
            assert_eq!(at(&s), 4);
            assert_eq!(s.state().players.p1.hero.health, HEALTH + 4 * heal(), "four Heals");
        }

        #[test]
        fn r2521008_it_stops_at_the_edge_the_travels_left_doing_nothing() {
            let mut s = charting("star-chart-radiant-edge", true, Some(STARSCAPE_EDGE_TRAVELS - 2));
            s.play(ID, json!({}));
            assert_eq!(
                traveled(&s),
                vec![STARSCAPE_EDGE_TRAVELS - 1, STARSCAPE_EDGE_TRAVELS],
                "two travels of four, the second to the edge"
            );
            assert_eq!(at(&s), STARSCAPE_EDGE_TRAVELS);
            assert_eq!(edges_in_hand(&s), 1, "one Edge of the Universe, no more");
        }
    }

    mod balance_vg_ii {
        use super::*;

        fn counts(nodes: &[StarscapeReward]) -> Vec<(StarscapeReward, usize)> {
            jackioh_engine::config::STARSCAPE_DEALT_NODES
                .iter()
                .map(|&(reward, _)| (reward, nodes.iter().filter(|node| **node == reward).count()))
                .collect()
        }

        #[test]
        fn r8566017_a_map_it_charts_is_dealt_as_alteran_reachs_is() {
            let mut s = charting("star-chart-dealt", false, None);
            s.play(ID, json!({}));
            let map = s.state().players.p1.starscape.clone().expect("the first travel charts a map");
            // Each dealt copy is there, unless it rolled the rare Ancient Fleet in its place.
            let fleets = map.nodes.iter().filter(|node| **node == StarscapeReward::AncientFleet).count();
            let mut missing = 0;
            for ((reward, held), &(_, copies)) in counts(&map.nodes).into_iter().zip(jackioh_engine::config::STARSCAPE_DEALT_NODES) {
                let copies = copies as usize;
                assert!(held <= copies, "{reward:?} in {:?}", map.nodes);
                missing += copies - held;
            }
            assert_eq!(missing, fleets, "{:?}", map.nodes);
            assert_eq!(map.nodes.last(), Some(&StarscapeReward::Edge));
        }

        #[test]
        fn r8566017_kept_replays_chart_uniformly() {
            let map = crate::under_kept(ID, script_before_balance_vg_ii(), || {
                let mut s = charting("star-chart-dealt", false, None);
                s.play(ID, json!({}));
                s.state().players.p1.starscape.clone().expect("the first travel charts a map")
            });
            assert!(
                map.nodes[..map.nodes.len() - 1]
                    .iter()
                    .all(|node| STARSCAPE_CHART.contains(node)),
                "{:?}",
                map.nodes
            );
        }
    }
}
