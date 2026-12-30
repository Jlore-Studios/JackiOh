//! S #148 Alteran Reach (SPEC §8.10 row S 148; §6.1 Indestructible, §6.2 Quickdraw, §6.3, R46, R640,
//! Also R8566018, R8566009.
//! R1847000–R1847002, R4154203, R2521008, R4353021, R9280003).
//! Indestructible is a keyword (R46), Quickdraw the static flag `setup.rs` reads, dealing it in the opening
//! hand (R640). The travel is `subsystems::starscape_abilities`: an Activate for `STARSCAPE_TRAVEL_MANA`
//! (R1847002) that moves its controller one node along their map, the player's and not the card's, charted
//! from the match rng at their first travel (R1847000), and gives the node's reward (R1847001). Free
//! travels per turn are `starscape_abilities_free` (R4154203); `script_v0_6_6h` keeps the older counts
//! (R767000). R5347010: a map holds no Mana node (each node a heal, a draw or damage, `STARSCAPE_CHART`);
//! `script_kept_5347` charts as before, Mana among them.
//! R8566017: the map is dealt (`STARSCAPE_DEALT_NODES` shuffled, each node rarely the Ancient Fleet) and its
//! travels are "Activate 3" a turn, the free and paid travels sharing them (`starscape_abilities_dealt`);
//! `script_before_10232` keeps four and the Overload its Cry had (R9280003), `script_before_balance_vg_ii` the
//! uniform chart and ♾️ travels.

use jackioh_engine::prelude::*;

pub const ID: &str = "stinkyscape-148";

const EDGE_OF_THE_UNIVERSE: &str = "stinkyscape-148-1";

const FREE_TRAVELS: i32 = 1;
const RADIANT_FREE_TRAVELS: i32 = 2;

fn alteran_reach(activations: Vec<ActivationDecl>) -> Script {
    Script {
        static_flags: Some(StaticFlags {
            quickdraw: Some(true),
            ..StaticFlags::default()
        }),
        // R1847002, R4154203: the paid travel, and the free one that switches with it.
        activations,
        ..Script::default()
    }
}

const OVERLOAD: i32 = 1;

/// R9280003: Overload, its Cry's before #10232.
fn overloading(script: Script) -> Script {
    Script {
        cry: Some(hook(|ctx| vec![next_turn_mana(json_as(json!({ "amount": -param_or(&*ctx, "mana", OVERLOAD) })))])),
        ..script
    }
}

/// R8566017: "Activate 3": travels a turn, free and paid together.
const TRAVELS_A_TURN: i32 = 3;
const TRAVELS_A_TURN_BEFORE_10232: i32 = 4;

fn dealt(free: i32, travels: i32) -> Script {
    alteran_reach(subsystems::starscape_abilities_dealt(
        free,
        travels,
        EDGE_OF_THE_UNIVERSE,
    ))
}

pub fn script() -> CardScripts {
    CardScripts {
        base: dealt(FREE_TRAVELS, TRAVELS_A_TURN),
        radiant: dealt(RADIANT_FREE_TRAVELS, TRAVELS_A_TURN),
    }
}

/// R767000: before #10232, four travels a turn and a Cry that Overloaded.
pub fn script_before_10232() -> CardScripts {
    let CardScripts { base, radiant } = script_before_9280();
    CardScripts {
        base: overloading(base),
        radiant: overloading(radiant),
    }
}

pub fn script_before_9280() -> CardScripts {
    CardScripts {
        base: dealt(FREE_TRAVELS, TRAVELS_A_TURN_BEFORE_10232),
        radiant: dealt(RADIANT_FREE_TRAVELS, TRAVELS_A_TURN_BEFORE_10232),
    }
}

/// R767000, R8566017: before #8566 a uniform chart and ♾️ travels; `KEPT_SCRIPTS`.
pub fn script_before_balance_vg_ii() -> CardScripts {
    CardScripts {
        base: alteran_reach(subsystems::starscape_abilities_free(FREE_TRAVELS, EDGE_OF_THE_UNIVERSE)),
        radiant: alteran_reach(subsystems::starscape_abilities_free(RADIANT_FREE_TRAVELS, EDGE_OF_THE_UNIVERSE)),
    }
}

/// R767000, R5347010: replays before #5347, whose map could hold Mana; `KEPT_SCRIPTS`.
pub fn script_kept_5347() -> CardScripts {
    let charting = |free: i32| {
        alteran_reach(subsystems::starscape_abilities_charting(
            free,
            EDGE_OF_THE_UNIVERSE,
            jackioh_engine::config::STARSCAPE_CHART_BEFORE_5347,
        ))
    };
    CardScripts {
        base: charting(FREE_TRAVELS),
        radiant: charting(RADIANT_FREE_TRAVELS),
    }
}

/// R767000: through v0.6.6h the base face's travels all paid, the Radiant face's first free; `KEPT_SCRIPTS`.
pub fn script_v0_6_6h() -> CardScripts {
    CardScripts {
        base: alteran_reach(subsystems::starscape_abilities(false, EDGE_OF_THE_UNIVERSE)),
        radiant: alteran_reach(subsystems::starscape_abilities(true, EDGE_OF_THE_UNIVERSE)),
    }
}

#[cfg(test)]
mod tests {
    use super::{
        EDGE_OF_THE_UNIVERSE, ID, TRAVELS_A_TURN, script, script_before_9280, script_before_balance_vg_ii,
        script_v0_6_6h,
    };
    use jackioh_engine::effects::summon;
    use jackioh_engine::subsystems::starscape::{
        STARSCAPE_FREE_TRAVEL_ABILITY, STARSCAPE_TRAVEL_ABILITY, starscape_amount,
    };
    use crate::testing::*;

    const JAMMED: &str = "core-036";

    /// Neither side's turn ends by itself (R82).
    fn board_with(seed: &str, faces: &[bool]) -> Scenario {
        let reaches: Vec<Value> = faces
            .iter()
            .map(|radiant| card_spec(ID, *radiant))
            .collect();
        let mut s = crate::scenario(json!({
            "seed": seed,
            "p1": { "backrow": reaches, "library": crate::filler(20), "mana": 4 },
            "p2": { "library": crate::filler(4), "health": 100 },
        }));
        s.state_mut().players.p1.auto_end_turn = Some(false);
        s.state_mut().players.p2.auto_end_turn = Some(false);
        s
    }

    fn board(seed: &str, radiant: bool) -> Scenario {
        board_with(seed, &[radiant])
    }

    fn heal_path() -> Vec<StarscapeReward> {
        let mut nodes = vec![StarscapeReward::Heal; (STARSCAPE_EDGE_TRAVELS - 1) as usize];
        nodes.push(StarscapeReward::Edge);
        nodes
    }

    fn set_map(s: &mut Scenario, nodes: Vec<StarscapeReward>, at: i32) {
        s.state_mut().players.p1.starscape = Some(StarscapeMap {
            nodes,
            at,
            travelled_on: 0,
        });
    }

    fn travel(s: &mut Scenario) -> &mut Scenario {
        s.activate(ID, json!({}))
    }

    fn at(s: &Scenario, player: PlayerId) -> i32 {
        s.state().players[player]
            .starscape
            .as_ref()
            .map_or(0, |map| map.at)
    }

    fn mana(s: &Scenario) -> i32 {
        s.state().players.p1.mana.current
    }

    fn traveled(events: &[GameEvent]) -> Vec<(PlayerId, i32, StarscapeReward)> {
        collect_events!(events, GameEvent::StarscapeTravelled { player, node, reward } => (*player, *node, *reward))
    }

    fn activations(s: &Scenario) -> Vec<(String, bool)> {
        let view = crate::js(&s.view(P1));
        view["you"]["backrow"][0]["activations"]
            .as_array()
            .expect("the Reach lists its abilities")
            .iter()
            .map(|ability| {
                (
                    ability["ability"].as_str().unwrap_or_default().to_string(),
                    ability["usable"].as_bool().unwrap_or(false),
                )
            })
            .collect()
    }

    fn legal_abilities(s: &Scenario) -> Vec<String> {
        let reach = s.backrow(P1, 1).expect("the Reach is in lane 1").id;
        legal_actions(s.state(), P1)
            .into_iter()
            .filter_map(|action| match action {
                ActionBody::Activate {
                    instance_id, ability, ..
                } if instance_id == reach => Some(ability.unwrap_or_default()),
                _ => None,
            })
            .collect()
    }

    fn edge_in_hand(s: &Scenario) -> Option<CardInstance> {
        s.hand(P1)
            .into_iter()
            .find(|card| card.def_id == EDGE_OF_THE_UNIVERSE)
    }

    fn a_destroy_leaves_it(radiant: bool) {
        let mut s = crate::scenario(json!({
            "seed": "s148-indestructible",
            "p1": {
                "backrow": [card_spec(ID, radiant)],
                "hand": [JAMMED, FILLER],
                "library": crate::filler(4),
                "mana": 4,
            },
            "p2": { "library": crate::filler(4) },
        }));
        let reach = s.card(ID).clone();
        s.play(JAMMED, json!({ "targets": pick::instance(&reach) }));
        s.expect_in_zone(&reach, "field");
    }

    mod s148_alteran_reach {
        use super::*;

        mod base {
            use super::*;

            #[test]
            fn r640_quickdraw_deals_it_in_the_opening_hand() {
                crate::register_all();
                // R640: `setup` deals every `quickdraw` library card into the opening hand, both faces.
                let scripts = script();
                assert_eq!(scripts.base.flags().quickdraw, Some(true));
                assert_eq!(scripts.radiant.flags().quickdraw, Some(true));
                // Plain Core cards, then the Reach: one copy of each (§2.6 L3).
                let others = [
                    "core-002", "core-005", "core-006", "core-008", "core-011", "core-012", "core-013", "core-015",
                    "core-016", "core-019", "core-020", "core-025", "core-026", "core-032", "core-036", "core-043",
                    "core-044", "core-053", "core-055", "core-001", "core-003", "core-004", "core-009", "core-010",
                ];
                let mut deck: Vec<String> = others.iter().map(|id| id.to_string()).collect();
                deck.push(ID.to_string());
                let created = create_game(&CreateGameOptions {
                    seed: "s148-quickdraw".to_string(),
                    decks: (deck.clone(), deck),
                    ..CreateGameOptions::default()
                });
                let state = begin_game(&created).state;
                assert!(state.players.p1.hand.iter().any(|card| card.def_id == ID));
                assert!(state.players.p1.library.iter().all(|card| card.def_id != ID));
            }

            #[test]
            fn r9280003_r4353021_it_overloads_nothing_since_issue_10232_nor_does_its_summon() {
                for radiant in [false, true] {
                    let mut s = crate::scenario(json!({
                        "p1": { "hand": [card_spec(ID, radiant)], "library": crate::filler(4) },
                        "p2": { "library": crate::filler(4) },
                    }));
                    s.state_mut().players.p1.auto_end_turn = Some(false);
                    s.play(ID, json!({ "zone": 1 }));
                    assert_eq!(s.state().players.p1.mana.next_turn_mod, 0, "radiant {radiant}");
                    let mut summoned = board("s148-summoned", radiant);
                    crate::run_as(&mut summoned, summon(json_as(json!({ "defId": ID, "radiant": radiant }))), P1);
                    assert_eq!(summoned.state().players.p1.mana.next_turn_mod, 0);
                }
            }

            #[test]
            fn r767000_the_script_kept_before_9280_overloads_nothing() {
                assert!(script_before_9280().base.cry.is_none() && script_before_9280().radiant.cry.is_none());
            }

            #[test]
            fn r46_a_destroy_leaves_it_on_the_field() {
                a_destroy_leaves_it(false);
            }

            #[test]
            fn r8566017_r5347010_a_map_is_dealt_every_copy_once_in_a_seeded_order() {
                let mut orders: Vec<Vec<StarscapeReward>> = Vec::new();
                for n in 0..8 {
                    let mut s = board(&format!("s148-no-mana-{n}"), false);
                    travel(&mut s);
                    let map = s.state().players.p1.starscape.clone().expect("charted");
                    assert_eq!(map.nodes.last(), Some(&StarscapeReward::Edge));
                    let before_edge = &map.nodes[..map.nodes.len() - 1];
                    for &(reward, copies) in STARSCAPE_DEALT_NODES {
                        let held = before_edge.iter().filter(|node| **node == reward).count();
                        assert_eq!(held as i32, copies, "seed {n}: {reward:?} in {:?}", map.nodes);
                    }
                    assert!(!before_edge.contains(&StarscapeReward::Mana));
                    orders.push(map.nodes);
                }
                orders.dedup();
                assert!(orders.len() > 1, "seeds deal different orders");
            }

            #[test]
            fn r8566017_the_dealt_copies_fill_the_map_up_to_the_edge() {
                let dealt: i32 = STARSCAPE_DEALT_NODES.iter().map(|(_, copies)| copies).sum();
                assert_eq!(dealt + 1, STARSCAPE_EDGE_TRAVELS, "19 nodes, then the edge");
            }

            #[test]
            fn r8566017_each_node_rewards_as_its_kind() {
                let mut s = board("s148-dealt-rewards", false);
                s.state_mut().players.p1.mana.current = 10;
                let mut nodes = vec![
                    StarscapeReward::Empty,
                    StarscapeReward::Asteroid,
                    StarscapeReward::FriendlyDrone,
                    StarscapeReward::JadeComet,
                    StarscapeReward::SpiceCrate,
                    StarscapeReward::AncientFleet,
                ];
                nodes.extend(vec![StarscapeReward::Heal; (STARSCAPE_EDGE_TRAVELS - 7) as usize]);
                nodes.push(StarscapeReward::Edge);
                set_map(&mut s, nodes, 0);

                let hand = s.hand(P1).len();
                let health = s.state().players.p1.hero.health;
                travel(&mut s);
                assert_eq!(s.hand(P1).len(), hand, "Empty Space gives nothing");
                assert_eq!(s.state().players.p1.hero.health, health);

                travel(&mut s);
                let added = s.hand(P1).last().cloned().expect("an Asteroids adds a card");
                assert!(
                    crate::card_def(&added.def_id).tags.contains(&Tag::Resource),
                    "a Stinkyscape Resource: {}",
                    added.def_id
                );

                travel(&mut s);
                assert!(
                    jackioh_engine::zones::units_on_field_of(s.state(), P1)
                        .iter()
                        .any(|unit| unit.def_id == STARSCAPE_DRONE_DEF_ID),
                    "a Friendly Drone summons a Drone Interceptor"
                );

                s.end_turn().end_turn();
                travel(&mut s);
                assert_eq!(
                    s.hand(P1).last().map(|card| card.def_id.clone()),
                    Some(STARSCAPE_JADE_COMET_DEF_ID.to_string()),
                    "a Jade Comet adds an Auspicious Rock"
                );

                s.state_mut().players.p1.mana.current = 10;
                travel(&mut s);
                let spice = s.hand(P1).last().cloned().expect("a Spice Crate adds Spice");
                assert_eq!(spice.def_id, STARSCAPE_SPICE_DEF_ID);
                assert_eq!(jackioh_engine::mana::play_cost(s.state(), &spice), STARSCAPE_SPICE_COST, "it costs (0)");

                travel(&mut s);
                assert_eq!(
                    s.hand(P1).last().map(|card| card.def_id.clone()),
                    Some(ANCIENT_FLEET_MAP_DEF_ID.to_string()),
                    "the Ancient Fleet adds its Map"
                );
            }

            #[test]
            fn r8566017_a_dealt_node_is_rarely_the_ancient_fleet() {
                let odds = STARSCAPE_ANCIENT_FLEET_ODDS_DENOMINATOR;
                let seed = (0..20_000)
                    .map(|n| format!("s148-fleet-{n}"))
                    .find(|seed| {
                        let mut s = board(seed, false);
                        travel(&mut s);
                        let map = s.state().players.p1.starscape.clone().expect("charted");
                        map.nodes.contains(&StarscapeReward::AncientFleet)
                    })
                    .expect("one map in some thousands holds the Ancient Fleet");
                let mut s = board(&seed, false);
                travel(&mut s);
                let map = s.state().players.p1.starscape.clone().expect("charted");
                let fleets = map.nodes.iter().filter(|node| **node == StarscapeReward::AncientFleet).count();
                assert!(fleets >= 1 && odds > 1, "{:?}", map.nodes);
            }

            #[test]
            fn r8566017_the_kept_script_charts_uniformly_and_travels_without_a_limit() {
                crate::under_kept(ID, script_before_balance_vg_ii(), || {
                    let mut s = board("s148-kept-8566", false);
                    s.state_mut().players.p1.mana.current = 10;
                    for _ in 0..TRAVELS_A_TURN + 1 {
                        travel(&mut s);
                    }
                    let map = s.state().players.p1.starscape.clone().expect("charted");
                    assert_eq!(map.at, TRAVELS_A_TURN + 1, "no limit a turn");
                    assert!(
                        map.nodes[..map.nodes.len() - 1]
                            .iter()
                            .all(|node| jackioh_engine::config::STARSCAPE_CHART.contains(node)),
                        "{:?}",
                        map.nodes
                    );
                });
            }

            /// R767000, R5347010: the kept script for pre-#5347 replays charts Mana nodes too.
            #[test]
            fn r767000_the_kept_script_charts_mana_too() {
                crate::under_kept(ID, super::super::super::script_kept_5347(), || {
                    let mut mana_nodes = 0;
                    for n in 0..8 {
                        let mut s = board(&format!("s148-no-mana-{n}"), false);
                        travel(&mut s);
                        let map = s.state().players.p1.starscape.clone().expect("charted");
                        mana_nodes += map.nodes.iter().filter(|node| **node == StarscapeReward::Mana).count();
                    }
                    assert!(mana_nodes > 0, "a Mana node on some seed");
                });
            }

            #[test]
            fn r1847000_the_first_travel_charts_the_map_from_the_match_rng() {
                let mut s = board("s148-chart", false);
                assert_eq!(s.state().players.p1.starscape, None, "no map before the first travel");
                let cursor = s.state().rng_cursor;
                travel(&mut s);
                let map = s
                    .state()
                    .players
                    .p1
                    .starscape
                    .clone()
                    .expect("the travel charts a map");
                assert_eq!(map.nodes.len() as i32, STARSCAPE_EDGE_TRAVELS);
                assert_eq!(map.nodes.last(), Some(&StarscapeReward::Edge), "the edge is the last node");
                for node in &map.nodes[..map.nodes.len() - 1] {
                    assert!(
                        *node == StarscapeReward::AncientFleet
                            || STARSCAPE_DEALT_NODES.iter().any(|(reward, _)| reward == node),
                        "{node:?} is a dealt node"
                    );
                }
                assert_eq!(map.at, 1);
                assert!(s.state().rng_cursor > cursor, "the chart draws from the match rng");
                assert_eq!(traveled(s.last_events()), vec![(P1, 1, map.nodes[0])]);

                let mut again = board("s148-chart", false);
                travel(&mut again);
                assert_eq!(
                    again.state().players.p1.starscape.as_ref().map(|map| &map.nodes),
                    Some(&map.nodes),
                    "the same seed charts the same map"
                );
            }

            #[test]
            fn r1847001_each_travel_costs_1_and_gives_its_nodes_reward() {
                let mut s = board("s148-rewards", false);
                let mut nodes = vec![
                    StarscapeReward::Heal,
                    StarscapeReward::Draw,
                    StarscapeReward::Mana,
                    StarscapeReward::Damage,
                ];
                nodes.extend(vec![StarscapeReward::Heal; (STARSCAPE_EDGE_TRAVELS - 5) as usize]);
                nodes.push(StarscapeReward::Edge);
                set_map(&mut s, nodes, 0);

                let health = s.state().players.p1.hero.health;
                let before = mana(&s);
                travel(&mut s);
                assert_eq!(mana(&s), before, "the first travel this turn is free (R4154203)");
                assert_eq!(
                    s.state().players.p1.hero.health,
                    health + starscape_amount(StarscapeReward::Heal).unwrap_or(0),
                    "Heal heals p1's hero"
                );

                let hand = s.hand(P1).len();
                travel(&mut s);
                assert_eq!(
                    s.hand(P1).len() as i32,
                    hand as i32 + starscape_amount(StarscapeReward::Draw).unwrap_or(0),
                    "Draw draws"
                );

                let before = mana(&s);
                travel(&mut s);
                assert_eq!(
                    mana(&s),
                    before - STARSCAPE_TRAVEL_MANA + starscape_amount(StarscapeReward::Mana).unwrap_or(0),
                    "Mana gives back mana"
                );

                s.end_turn().end_turn();
                let enemy = s.state().players.p2.hero.health;
                travel(&mut s);
                assert_eq!(
                    s.state().players.p2.hero.health,
                    enemy - starscape_amount(StarscapeReward::Damage).unwrap_or(0),
                    "Damage hits the enemy hero"
                );
                assert_eq!(
                    traveled(s.events()),
                    vec![
                        (P1, 1, StarscapeReward::Heal),
                        (P1, 2, StarscapeReward::Draw),
                        (P1, 3, StarscapeReward::Mana),
                        (P1, 4, StarscapeReward::Damage),
                    ]
                );
            }

            #[test]
            fn r1847001_travels_a_turn_while_the_mana_lasts() {
                let mut s = board("s148-many", false);
                set_map(&mut s, heal_path(), 0);
                s.state_mut().players.p1.mana.current = STARSCAPE_TRAVEL_MANA;
                for _ in 0..2 {
                    travel(&mut s);
                }
                assert_eq!(at(&s, P1), 2, "one free, one paid");
                assert_eq!(mana(&s), 0);
                s.expect_refused_with(travel, "more than your mana");
            }

            #[test]
            fn r8566017_three_travels_a_turn_free_and_paid_together() {
                let mut s = board("s148-four", false);
                set_map(&mut s, heal_path(), 0);
                s.state_mut().players.p1.mana.current = 10;
                for _ in 0..TRAVELS_A_TURN {
                    travel(&mut s);
                }
                assert_eq!(at(&s, P1), TRAVELS_A_TURN);
                assert_eq!(mana(&s), 10 - (TRAVELS_A_TURN - 1) * STARSCAPE_TRAVEL_MANA, "the first was free");
                s.expect_refused_with(travel, "used 3 times this turn");
                let view = crate::js(&s.view(P1));
                assert_eq!(view["you"]["backrow"][0]["activations"][0]["usesLeft"], json!(0));

                s.end_turn().end_turn();
                s.state_mut().players.p1.mana.current = 10;
                travel(&mut s);
                let view = crate::js(&s.view(P1));
                assert_eq!(
                    view["you"]["backrow"][0]["activations"][0]["usesLeft"],
                    json!(TRAVELS_A_TURN - 1),
                    "a new turn, three again, one spent"
                );
            }

            #[test]
            fn r1847001_the_twentieth_travel_adds_edge_of_the_universe_and_no_travel_is_offered() {
                let mut s = board("s148-edge", false);
                set_map(&mut s, heal_path(), STARSCAPE_EDGE_TRAVELS - 1);
                travel(&mut s);
                assert_eq!(at(&s, P1), STARSCAPE_EDGE_TRAVELS);
                let edge = edge_in_hand(&s).expect("the edge adds an Edge of the Universe");
                assert!(!edge.radiant, "on its base face");
                assert_eq!(legal_abilities(&s), Vec::<String>::new(), "no travel is offered");
                assert_eq!(
                    activations(&s),
                    vec![(STARSCAPE_TRAVEL_ABILITY.to_string(), false)],
                    "the ability stays listed, unusable"
                );
                s.expect_refused_with(travel, "can't be activated now");
            }

            #[test]
            fn r1847001_a_full_hand_burns_the_edge() {
                let mut s = crate::scenario(json!({
                    "seed": "s148-edge-burn",
                    "p1": {
                        "backrow": [ID],
                        "hand": crate::filler(HAND_CAP as usize),
                        "library": crate::filler(4),
                    },
                    "p2": { "library": crate::filler(4) },
                }));
                s.state_mut().players.p1.auto_end_turn = Some(false);
                set_map(&mut s, heal_path(), STARSCAPE_EDGE_TRAVELS - 1);
                travel(&mut s);
                assert_eq!(edge_in_hand(&s), None, "a full hand has no room for it");
                assert!(
                    s.last_events().iter().any(
                        |event| matches!(event, GameEvent::Burned { def_id, .. } if def_id == EDGE_OF_THE_UNIVERSE)
                    ),
                    "it burns (§2.4)"
                );
                assert_eq!(at(&s, P1), STARSCAPE_EDGE_TRAVELS, "the edge is reached all the same");
            }

            #[test]
            fn r1847000_a_second_alteran_reach_travels_the_same_map() {
                let mut s = board_with("s148-second", &[false, false]);
                let first = s.backrow(P1, 1).expect("a Reach in lane 1");
                let second = s.backrow(P1, 2).expect("a Reach in lane 2");
                s.activate(&first, json!({}));
                s.activate(&second, json!({}));
                assert_eq!(at(&s, P1), 2, "both Reaches moved p1's one map");
                assert_eq!(s.state().players.p2.starscape, None, "p2 has no map");
            }

            #[test]
            fn r4154203_the_first_travel_each_turn_is_free_and_the_next_costs_1() {
                let mut s = board("s148-base-free", false);
                set_map(&mut s, heal_path(), 0);
                s.state_mut().players.p1.mana.current = STARSCAPE_TRAVEL_MANA;
                assert_eq!(activations(&s), vec![(STARSCAPE_FREE_TRAVEL_ABILITY.to_string(), true)]);
                travel(&mut s);
                assert_eq!(mana(&s), STARSCAPE_TRAVEL_MANA, "the first travel this turn is free");
                assert_eq!(activations(&s), vec![(STARSCAPE_TRAVEL_ABILITY.to_string(), true)]);
                travel(&mut s);
                assert_eq!(mana(&s), 0, "the second costs its mana");
                s.expect_refused_with(travel, "more than your mana");

                s.end_turn().end_turn();
                assert_eq!(s.state().active, P1);
                s.state_mut().players.p1.mana.current = 0;
                travel(&mut s);
                assert_eq!(at(&s, P1), 3, "a new turn's first travel is free again");
            }

            #[test]
            fn r767000_the_script_kept_for_v0_6_6h_charges_every_base_travel() {
                crate::under_kept(ID, script_v0_6_6h(), || {
                    let mut s = board("s148-kept-base", false);
                    set_map(&mut s, heal_path(), 0);
                    let before = mana(&s);
                    travel(&mut s);
                    assert_eq!(mana(&s), before - STARSCAPE_TRAVEL_MANA);
                    assert_eq!(activations(&s), vec![(STARSCAPE_TRAVEL_ABILITY.to_string(), true)]);
                });
            }

            #[test]
            fn its_card_declares_no_numbers() {
                assert!(crate::card_def(ID).params.is_none());
            }
        }

        mod radiant {
            use super::*;

            #[test]
            fn r46_a_destroy_leaves_it_on_the_field_too() {
                a_destroy_leaves_it(true);
            }

            #[test]
            fn r4154203_the_first_two_travels_each_turn_are_free_and_the_next_costs_1() {
                let mut s = board("s148-free", true);
                set_map(&mut s, heal_path(), 0);
                s.state_mut().players.p1.mana.current = STARSCAPE_TRAVEL_MANA;
                travel(&mut s);
                travel(&mut s);
                assert_eq!(mana(&s), STARSCAPE_TRAVEL_MANA, "the first two travels this turn are free");
                travel(&mut s);
                assert_eq!(mana(&s), 0, "the third costs its mana");
                s.expect_refused_with(travel, "used 3 times this turn");

                s.end_turn().end_turn();
                assert_eq!(s.state().active, P1);
                s.state_mut().players.p1.mana.current = 0;
                travel(&mut s);
                travel(&mut s);
                assert_eq!(at(&s, P1), 5, "a new turn's first two travels are free again");
            }

            #[test]
            fn r4154203_a_travel_no_ability_made_spends_the_free_travels_when_it_is_the_turns_first() {
                let mut s = board("s148-chart-first", true);
                let turn = s.state().turn;
                s.state_mut().players.p1.starscape = Some(StarscapeMap {
                    nodes: heal_path(),
                    at: 2,
                    travelled_on: turn,
                });
                assert_eq!(activations(&s), vec![(STARSCAPE_TRAVEL_ABILITY.to_string(), true)]);
            }

            #[test]
            fn r767000_the_script_kept_for_v0_6_6h_frees_one_radiant_travel() {
                crate::under_kept(ID, script_v0_6_6h(), || {
                    let mut s = board("s148-kept-radiant", true);
                    set_map(&mut s, heal_path(), 0);
                    s.state_mut().players.p1.mana.current = STARSCAPE_TRAVEL_MANA;
                    travel(&mut s);
                    assert_eq!(mana(&s), STARSCAPE_TRAVEL_MANA, "the first is free");
                    travel(&mut s);
                    assert_eq!(mana(&s), 0, "the second costs its mana");
                });
            }

            #[test]
            fn r8566017_three_travels_a_turn_two_of_them_free() {
                let mut s = board("s148-radiant-four", true);
                set_map(&mut s, heal_path(), 0);
                s.state_mut().players.p1.mana.current = 10;
                for _ in 0..TRAVELS_A_TURN {
                    travel(&mut s);
                }
                assert_eq!(mana(&s), 10 - (TRAVELS_A_TURN - 2) * STARSCAPE_TRAVEL_MANA, "two were free");
                s.expect_refused_with(travel, "used 3 times this turn");
            }

            #[test]
            fn r1847002_legal_actions_the_view_and_the_reducer_agree() {
                let mut s = board("s148-agree", true);
                set_map(&mut s, heal_path(), STARSCAPE_EDGE_TRAVELS - 2);

                assert_eq!(activations(&s), vec![(STARSCAPE_FREE_TRAVEL_ABILITY.to_string(), true)]);
                assert_eq!(legal_abilities(&s), vec![STARSCAPE_FREE_TRAVEL_ABILITY.to_string()]);

                travel(&mut s);
                assert_eq!(activations(&s), vec![(STARSCAPE_FREE_TRAVEL_ABILITY.to_string(), true)]);
                assert_eq!(legal_abilities(&s), vec![STARSCAPE_FREE_TRAVEL_ABILITY.to_string()]);

                travel(&mut s);
                assert_eq!(at(&s, P1), STARSCAPE_EDGE_TRAVELS);
                assert_eq!(activations(&s), vec![(STARSCAPE_TRAVEL_ABILITY.to_string(), false)]);
                assert_eq!(legal_abilities(&s), Vec::<String>::new());
                s.expect_refused_with(travel, "can't be activated now");
            }

            #[test]
            fn r1847001_the_radiant_face_adds_edge_of_the_universe_on_its_base_face() {
                let mut s = board("s148-radiant-edge", true);
                set_map(&mut s, heal_path(), STARSCAPE_EDGE_TRAVELS - 1);
                travel(&mut s);
                let edge = edge_in_hand(&s).expect("the edge adds an Edge of the Universe");
                assert!(!edge.radiant, "on its base face, whichever face traveled");
            }
        }
    }
}
