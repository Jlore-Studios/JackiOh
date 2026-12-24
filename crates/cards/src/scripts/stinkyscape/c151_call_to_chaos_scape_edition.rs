//! SPEC §8.10 Stinkyscape 151 Call to Chaos (Scape Edition) (R28, R87, R423, R436, R1882005–R1882009,
//! R3135001, R5700058, R5700059, R1023, R1855000, R1855001, R64, R3539002, R1842000, R60, R70, R1882006,
//! R1878000, R688, R1882007, R447, R1852000, R1852003, R1852006, R1882008, R1857000, R1853005, R458, R452,
//! R1748003, R9131006). Subsystem call_to_chaos (Core #95) with CHAOS_SCAPE_EFFECTS: announcement (R436), chain cap
//! across editions (R28) and resolution order (R423). First entry lays an Anomaly board (ALL_BOARDS, S20),
//! naming its code (R3337000); nine builders in subsystems/call_to_chaos_scape.rs (C+ #73). Its table before
//! #5700 is `history.rs`'s, and before #9131 `CHAOS_SCAPE_EFFECTS_BEFORE_9131` (R767000).

use jackioh_engine::prelude::*;

use super::t_anomaly_found::{ALL_BOARDS, replace_with_random};

pub const ID: &str = "stinkyscape-151";

/// 1. R1882005: its caster's side replaced by one of all ten Anomaly boards, rich ones included, drawn from
///    the match rng, every laid Cry firing with random choices, as Anomaly Found! does (R1855000, R1855001);
///    no Anomaly Found! card is made.
pub(crate) fn build_anomaly() -> Effect {
    subsystems::scape_entry("anomaly", |ctx| replace_with_random(&mut *ctx.rng, &ALL_BOARDS))
}

/// The ten entries in the order the card prints them; each `label` is the clause, which `chaosRolled`
/// names to both players (R436).
pub const CHAOS_SCAPE_EFFECTS: &[subsystems::ChaosEffectDef] = &SCAPE_ENTRIES;

/// R767000: before #9131 (R9131006): 2 Interceptors beside the Corvette, the Systems cast, and an Interceptor
/// for every zone.
pub const CHAOS_SCAPE_EFFECTS_BEFORE_9131: &[subsystems::ChaosEffectDef] = &{
    let mut entries = SCAPE_ENTRIES;
    entries[1].label = "Summon a Drone Corvette and 2 Drone Interceptors";
    entries[1].build = subsystems::scape_corvettes_before_9131;
    entries[3].label = "Cast 2 different Radiant cards of Core System, Secure System, Unsecure System and Wild System, picked at random";
    entries[3].build = subsystems::scape_systems_before_9131;
    entries[5].label = "Summon a Drone Interceptor into each of your zones, unit and backrow, on top of any card there";
    entries[5].build = subsystems::scape_interceptors_before_9131;
    entries
};

const SCAPE_ENTRIES: [subsystems::ChaosEffectDef; 10] = [
    subsystems::ChaosEffectDef {
        name: "anomaly",
        group: subsystems::ChaosGroup::Unique,
        label: "Replace your side of the field with a random Anomaly, any of the ten",
        build: build_anomaly,
    },
    subsystems::ChaosEffectDef {
        name: "corvettes",
        group: subsystems::ChaosGroup::Unique,
        label: "Summon a Drone Corvette and a Drone Interceptor",
        build: subsystems::scape_corvettes,
    },
    subsystems::ChaosEffectDef {
        name: "battleship",
        group: subsystems::ChaosGroup::Unique,
        label: "Exile your board, then summon the Drone Battleship",
        build: subsystems::scape_battleship,
    },
    subsystems::ChaosEffectDef {
        name: "systems",
        group: subsystems::ChaosGroup::Unique,
        label: "Add 2 different random Radiant cards of Core System, Secure System, Unsecure System and Wild System to your hand, which cost (0)",
        build: subsystems::scape_systems,
    },
    subsystems::ChaosEffectDef {
        name: "pieces",
        group: subsystems::ChaosGroup::Unique,
        label: "Add 3 random Starship Pieces to your hand, which cost (0)",
        build: subsystems::scape_pieces,
    },
    subsystems::ChaosEffectDef {
        name: "interceptors",
        group: subsystems::ChaosGroup::Unique,
        label: "Summon 8 Drone Interceptors across your zones, on top of any card there",
        build: subsystems::scape_interceptors,
    },
    subsystems::ChaosEffectDef {
        name: "launch",
        group: subsystems::ChaosGroup::Unique,
        label: "Fuse 2 random Starship Pieces into your Dormant Starship, then launch it",
        build: subsystems::scape_launch,
    },
    subsystems::ChaosEffectDef {
        name: "weapons",
        group: subsystems::ChaosGroup::Unique,
        label: "Add 3 random Weapons to your hand, which cost (0)",
        build: subsystems::scape_weapons,
    },
    subsystems::ChaosEffectDef {
        name: "market",
        group: subsystems::ChaosGroup::More,
        label: "For the rest of the game, the Marketplace offers you a Call to Chaos for 20 Credits each turn, and at the start of each of your turns you gain 20 Credits",
        build: subsystems::scape_market,
    },
    // 10. Core's recursion, the chain counting casts of every edition (R28, R87, R452).
    subsystems::ChaosEffectDef {
        name: "recast",
        group: subsystems::ChaosGroup::Other,
        label: "Cast a random Call to Chaos",
        build: subsystems::cast_random_call_to_chaos,
    },
];

/// R423: one of the ten; Radiant, three different ones in list order.
pub(crate) fn rolling(table: &'static [subsystems::ChaosEffectDef]) -> CardScripts {
    let face = |radiant: bool| Script {
        cry: Some(hook(move |_ctx| {
            vec![subsystems::call_to_chaos(subsystems::CallToChaosArgs {
                radiant: Some(radiant),
                table: Some(table),
            })]
        })),
        chaos_table: Some(table),
        ..Script::default()
    };
    CardScripts {
        base: face(false),
        radiant: face(true),
    }
}

pub fn script() -> CardScripts {
    rolling(CHAOS_SCAPE_EFFECTS)
}

/// R767000: before #9131.
pub fn script_before_9131() -> CardScripts {
    rolling(CHAOS_SCAPE_EFFECTS_BEFORE_9131)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::*;

    /// The shipped Call to Chaos pool (R380, R1420); the Training Grounds #39 joins it (R2200004), and so do
    /// Stinkyscape+ #142 and Felinors vs Humans #100 with their sets.
    // Vainglorious #192 and #193 since its release (R8144000).
    const SHIPPED_EDITIONS: [&str; 10] = [
        "core-095",
        "classicplus-073",
        "meditative-095",
        "stinkyscape-150",
        "stinkyscape-151",
        "traininggrounds-039",
        "stinkyscapeplus-142",
        "felinorsvshumans-100",
        "vainglorious-192",
        "vainglorious-193",
    ];
    const CORVETTE: &str = "stinkyscape-t-drone-corvette";
    const BATTLESHIP: [&str; 3] = [
        "stinkyscape-t-meltdown-layer",
        "stinkyscape-t-propagation-layer",
        "stinkyscape-t-shield-layer",
    ];
    const SYSTEMS: [&str; 4] = ["stinkyscape-117", "stinkyscape-118", "stinkyscape-119", "stinkyscape-120"];
    const DORMANT_STARSHIP: &str = "stinkyscape-t-dormant-starship";
    const SEED: &str = "chaos-scape";
    const SWEEP: u32 = 800;
    const ANOMALY_GAMES: u32 = 200;

    fn rolled_names(seed: &str, cursor: u32, radiant: bool) -> Vec<&'static str> {
        let mut rng = Rng::new(seed, cursor);
        subsystems::roll_chaos_effects(&mut rng, radiant, Some(CHAOS_SCAPE_EFFECTS))
            .iter()
            .map(|effect| effect.name)
            .collect()
    }

    fn cursor_in(seed: &str, name: &str) -> u32 {
        cursor_where(seed, |cursor| rolled_names(seed, cursor, false).first() == Some(&name))
    }

    fn label_of(name: &str) -> &'static str {
        CHAOS_SCAPE_EFFECTS
            .iter()
            .find(|entry| entry.name == name)
            .map(|entry| entry.label)
            .unwrap_or_else(|| panic!("no entry {name}"))
    }

    /// p1 holds this card, a spare Vanilla (keeps §2.5's auto-end away) and `extra`, with 10 mana.
    fn side(radiant: bool, extra: Value) -> Value {
        let mut hand = vec![json!(card_spec(ID, radiant)), json!(VANILLA)];
        if let Value::Array(more) = extra {
            hand.extend(more);
        }
        json!({ "hand": hand, "library": filler(6), "mana": 10 })
    }

    fn chaos_in(seed: &str, cursor: u32, p1: Value, p2: Value) -> Scenario {
        let mut p2 = p2;
        if p2.get("library").is_none() {
            p2["library"] = filler(6);
        }
        let mut s = scenario(json!({ "seed": seed, "p1": p1, "p2": p2 }));
        s.state_mut().rng_cursor = cursor;
        s.play(ID, json!({}));
        s
    }

    /// The list is the pool `market` and `recast` roll from (R380), so an edition a shipped set adds is never
    /// left out of it.
    #[test]
    fn shipped_editions_are_the_call_to_chaos_pool() {
        crate::register_all();
        let mut pool: Vec<String> = jackioh_engine::catalog::query(&json_as(json!({ "tags": ["Call to Chaos"] })))
            .iter()
            .map(|edition| edition.id.clone())
            .collect();
        let mut listed: Vec<String> = SHIPPED_EDITIONS.iter().map(|id| (*id).to_string()).collect();
        pool.sort();
        listed.sort();
        assert_eq!(pool, listed);
    }

    fn chaos(entry: &str, p1: Value, p2: Value) -> Scenario {
        chaos_in(SEED, cursor_in(SEED, entry), p1, p2)
    }

    // Unlike Scenario::events_of: the events as JSON, not typed.
    fn events_of(s: &Scenario, kind: &str) -> Vec<Value> {
        s.events()
            .iter()
            .filter(|event| event.event_type().as_str() == kind)
            .map(js)
            .collect()
    }

    fn added_to(s: &Scenario, player: PlayerId) -> Vec<CardInstance> {
        let ids: Vec<String> = events_of(s, "addedToHand")
            .iter()
            .filter_map(|event| event["instanceId"].as_str().map(str::to_string))
            .collect();
        s.hand(player)
            .into_iter()
            .filter(|card| ids.contains(&card.id))
            .collect()
    }

    fn cost_of(s: &Scenario, card: &CardInstance) -> i32 {
        jackioh_engine::mana::effective_cost(s.state(), card, Default::default())
    }

    fn pile_defs(s: &Scenario, player: PlayerId, lane: i32) -> Vec<String> {
        let mut defs: Vec<String> = s.state().players[player].units[(lane - 1) as usize]
            .iter()
            .flatten()
            .map(|card| card.def_id.clone())
            .collect();
        defs.reverse();
        defs
    }

    fn is_piece(def_id: &str) -> bool {
        let def = crate::card_def(def_id);
        !def.token
            && def.set == SetName::Stinkyscape
            && def
                .base
                .keywords
                .iter()
                .any(|keyword| keyword.kind() == KeywordKind::StarshipPiece)
    }

    #[test]
    fn r436_each_entry_s_label_is_a_clause_of_the_card_s_printed_list_in_the_printed_order() {
        crate::register_all();
        let def = crate::card_def(ID);
        for text in [def.base.text.to_lowercase(), def.radiant.text.to_lowercase()] {
            let mut from = 0;
            for entry in CHAOS_SCAPE_EFFECTS {
                let label = entry.label.to_lowercase();
                let at = text[from..].find(&label).map(|at| at + from);
                assert!(at.is_some(), "{}", entry.label);
                from = at.unwrap_or(from) + label.len();
            }
        }
        assert_eq!(CHAOS_SCAPE_EFFECTS.len(), 10);
    }

    #[test]
    fn r3135001_r5700058_r9131006_the_tuned_modes_name_their_new_numbers() {
        crate::register_all();
        let labels: Vec<&str> = CHAOS_SCAPE_EFFECTS.iter().map(|entry| entry.label).collect();
        assert_eq!(labels[1], "Summon a Drone Corvette and a Drone Interceptor");
        assert_eq!(labels[5], "Summon 8 Drone Interceptors across your zones, on top of any card there");
        assert_eq!(labels[6], "Fuse 2 random Starship Pieces into your Dormant Starship, then launch it");
        assert_eq!(labels[7], "Add 3 random Weapons to your hand, which cost (0)");
        assert_eq!(
            (CHAOS_SCAPE_CORVETTES, CHAOS_SCAPE_CORVETTE_INTERCEPTORS, CHAOS_SCAPE_HAND_PIECES, CHAOS_SCAPE_FUSED_PIECES),
            (1, 1, 3, 2)
        );
        assert_eq!(
            (CHAOS_SCAPE_SYSTEMS, CHAOS_SCAPE_WEAPONS, CHAOS_SCAPE_LOT_PRICE, CHAOS_SCAPE_CREDITS),
            (2, 3, 20, 20)
        );
    }

    #[test]
    fn r767000_r5700058_the_kept_script_rolls_the_modes_before_5700() {
        crate::under_kept(ID, crate::history::scape_before_5700(), || {
            let s = chaos("corvettes", side(false, json!([])), json!({ "hand": [VANILLA] }));
            assert_eq!(events_of(&s, "chaosRolled")[0]["effects"], json!(["Summon 2 Drone Corvettes"]));
            for lane in 1..=2 {
                assert_eq!(s.unit(P1, lane).map(|unit| unit.def_id), Some(CORVETTE.to_string()));
            }
            assert!(s.unit(P1, 3).is_none());
            let mut p1 = side(false, json!([]));
            p1["field"] = json!([{ "def": MENACE, "lane": 2 }]);
            let s = chaos("battleship", p1, json!({ "hand": [VANILLA] }));
            assert_eq!(s.unit(P1, 2).map(|unit| unit.def_id), Some(MENACE.to_string()));
            let s = chaos("interceptors", side(false, json!([])), json!({ "hand": [VANILLA] }));
            assert!((1..=BACKROW_ZONES).all(|lane| s.backrow(P1, lane).is_none()));
            let s = chaos("launch", side(false, json!([])), json!({ "hand": [VANILLA] }));
            assert_eq!(events_of(&s, "starshipFused").len(), 3);
            let s = chaos("weapons", side(false, json!([])), json!({ "hand": [VANILLA] }));
            assert_eq!(added_to(&s, P1).len(), 2);
            assert!(added_to(&s, P1).iter().all(|card| card.radiant));
            let mut s = chaos("market", side(false, json!([])), json!({ "hand": [VANILLA] }));
            let before = s.state().players.p1.market_credits;
            s.end_turn();
            s.end_turn();
            assert_eq!(s.state().players.p1.market_credits, before);
        });
    }

    #[test]
    fn r767000_r9131006_the_kept_script_rolls_the_three_results_of_then() {
        crate::under_kept(ID, script_before_9131(), || {
            let s = chaos("corvettes", side(false, json!([])), json!({ "hand": [VANILLA] }));
            assert_eq!(
                events_of(&s, "chaosRolled")[0]["effects"],
                json!(["Summon a Drone Corvette and 2 Drone Interceptors"])
            );
            for lane in 2..=3 {
                assert_eq!(s.unit(P1, lane).map(|unit| unit.def_id), Some(INTERCEPTOR.to_string()));
            }
            let s = chaos("interceptors", side(false, json!([])), json!({ "hand": [VANILLA] }));
            for lane in 1..=BACKROW_ZONES {
                assert_eq!(s.backrow(P1, lane).map(|unit| unit.def_id), Some(INTERCEPTOR.to_string()));
            }
            let s = chaos("systems", side(false, json!([])), json!({ "hand": [VANILLA] }));
            assert!(added_to(&s, P1).iter().all(|card| !SYSTEMS.contains(&card.def_id.as_str())), "none in hand");
            let cast = events_of(&s, "cardResolved").into_iter().filter(|event| event["defId"] != json!(ID));
            let cast: Vec<Value> = cast.collect();
            assert_eq!(cast.len() as i32, CHAOS_SCAPE_SYSTEMS, "{cast:?}");
            for event in cast {
                assert!(SYSTEMS.contains(&event["defId"].as_str().unwrap_or("")), "{event:?}");
                assert_eq!(event["radiant"], json!(true));
            }
        });
    }

    #[test]
    fn each_of_the_ten_entries_is_rolled_over_the_seeds() {
        let mut seen: Vec<&str> = Vec::new();
        for cursor in 0..SWEEP {
            seen.extend(rolled_names(SEED, cursor, false));
        }
        for entry in CHAOS_SCAPE_EFFECTS {
            assert!(seen.contains(&entry.name), "{} never rolled", entry.name);
        }
    }

    mod base {
        use super::*;

        #[test]
        fn r436_both_players_read_the_rolled_clause() {
            let mut s = chaos("corvettes", side(false, json!([])), json!({ "hand": [VANILLA] }));
            for viewer in [P1, P2] {
                let rolled: Vec<Value> = s
                    .view(viewer)
                    .events
                    .iter()
                    .filter(|event| event.event_type().as_str() == "chaosRolled")
                    .map(js)
                    .collect();
                assert_eq!(rolled.len(), 1);
                assert_eq!(rolled[0]["effects"], json!([label_of("corvettes")]));
            }
            s.expect_in_zone(ID, "graveyard");
        }

        fn laid(s: &Scenario) -> &'static str {
            let summons: Vec<(String, Row, i32)> = collect_events!(s.last_events(), GameEvent::Summoned { def_id, row, lane, .. } => (def_id.clone(), *row, *lane));
            let found: Vec<&'static str> = ALL_BOARDS
                .iter()
                .filter(|board| {
                    let cards: Vec<(String, Row, i32)> = board
                        .cards
                        .iter()
                        .map(|lay| (lay.def_id.to_string(), lay.row, lay.lane))
                        .collect();
                    summons.len() >= cards.len() && summons[..cards.len()] == cards[..]
                })
                .map(|board| board.code)
                .collect();
            assert_eq!(found.len(), 1, "one board was laid: {summons:?}");
            found[0]
        }

        #[test]
        fn r1882005_entry_anomaly_replaces_its_caster_s_side_and_no_other() {
            let mut p1 = side(false, json!([]));
            p1["field"] = json!([{ "def": MENACE, "lane": 1 }]);
            let mut s = chaos(
                "anomaly",
                p1,
                json!({ "hand": [VANILLA], "field": [{ "def": VANILLA, "lane": 1 }] }),
            );
            let replaced = events_of(&s, "boardReplaced");
            assert_eq!(replaced.len(), 1);
            assert_eq!(replaced[0]["player"], json!("p1"));
            s.expect_in_zone(MENACE, "exile");
            assert_eq!(s.unit(P2, 1).map(|unit| unit.def_id), Some(VANILLA.to_string()));
            assert!(
                !s.events()
                    .iter()
                    .any(|event| js(event)["defId"] == json!("stinkyscape-t-anomaly-found"))
            );
            laid(&s);
        }

        #[test]
        fn r3337000_the_anomaly_entry_names_the_board_it_lays() {
            let s = chaos("anomaly", side(false, json!([])), json!({ "hand": [VANILLA] }));
            let replaced = events_of(&s, "boardReplaced");
            assert_eq!(replaced.len(), 1);
            assert_eq!(replaced[0]["anomaly"], json!(laid(&s)), "it names the board it laid");
        }

        #[test]
        fn r1882005_every_one_of_the_ten_boards_is_laid_over_the_seeds() {
            let mut seen: Vec<&str> = Vec::new();
            for n in 0..ANOMALY_GAMES {
                if seen.len() == ALL_BOARDS.len() {
                    break;
                }
                let seed = format!("{SEED}-anomaly-{n}");
                let mut s = scenario(json!({
                    "seed": seed,
                    "p1": side(false, json!([])),
                    "p2": { "hand": [VANILLA], "library": filler(6) },
                }));
                s.state_mut().rng_cursor = cursor_in(&seed, "anomaly");
                s.play(ID, json!({}));
                let code = laid(&s);
                if !seen.contains(&code) {
                    seen.push(code);
                }
            }
            for board in ALL_BOARDS {
                assert!(seen.contains(&board.code), "{} never laid", board.code);
            }
        }

        #[test]
        fn r5700058_r9131006_entry_corvettes_summons_a_corvette_and_an_interceptor() {
            let s = chaos("corvettes", side(false, json!([])), json!({ "hand": [VANILLA] }));
            assert_eq!(s.unit(P1, 1).map(|unit| unit.def_id), Some(CORVETTE.to_string()));
            assert_eq!(s.unit(P1, 2).map(|unit| unit.def_id), Some(INTERCEPTOR.to_string()));
            assert!(s.unit(P1, 3).is_none());
        }

        #[test]
        fn r5700058_entry_battleship_exiles_its_caster_s_board_then_summons_the_three_layers_in_one_pile() {
            let mut p1 = side(false, json!([]));
            p1["field"] = json!([{ "def": MENACE, "lane": 2 }]);
            p1["backrow"] = json!([MANA_WELL]);
            let mut s = chaos(
                "battleship",
                p1,
                json!({ "hand": [VANILLA], "field": [{ "def": VANILLA, "lane": 1 }] }),
            );
            s.expect_in_zone(MENACE, "exile");
            s.expect_in_zone(MANA_WELL, "exile");
            assert_eq!(pile_defs(&s, P1, 1), BATTLESHIP.map(String::from).to_vec());
            assert!(s.unit(P1, 2).is_none());
            assert_eq!(s.unit(P2, 1).map(|unit| unit.def_id), Some(VANILLA.to_string()));
        }

        #[test]
        fn r1882006_r9131006_entry_systems_adds_two_different_radiant_systems_at_zero() {
            let mut pairs: Vec<Vec<String>> = Vec::new();
            for n in 0..12 {
                let seed = format!("{SEED}-systems-{n}");
                let s = chaos_in(
                    &seed,
                    cursor_in(&seed, "systems"),
                    side(false, json!([])),
                    json!({ "hand": [VANILLA], "field": [{ "def": VANILLA, "lane": 1 }] }),
                );
                assert_eq!(events_of(&s, "cardPlayed").len(), 1, "none is cast");
                let added = added_to(&s, P1);
                assert_eq!(added.len() as i32, CHAOS_SCAPE_SYSTEMS, "{added:?}");
                assert_ne!(added[0].def_id, added[1].def_id);
                for card in &added {
                    assert!(SYSTEMS.contains(&card.def_id.as_str()), "{}", card.def_id);
                    assert!(card.radiant, "{}", card.def_id);
                    assert_eq!(cost_of(&s, card), CHAOS_STINKYSCAPE_COST);
                }
                pairs.push(added.into_iter().map(|card| card.def_id).collect());
            }
            for system in SYSTEMS {
                assert!(pairs.iter().flatten().any(|id| id == system), "{system} never added");
            }
        }

        #[test]
        fn r3135001_entry_pieces_adds_three_starship_pieces_at_zero() {
            let s = chaos("pieces", side(false, json!([])), json!({ "hand": [VANILLA] }));
            let added = added_to(&s, P1);
            assert_eq!(added.len(), 3);
            for card in &added {
                assert!(is_piece(&card.def_id), "{}", card.def_id);
                assert_eq!(cost_of(&s, card), CHAOS_STINKYSCAPE_COST);
            }
        }

        #[test]
        fn r1882007_r5700059_r9131006_entry_interceptors_tops_eight_zones_a_card_beneath_inert_until_it_leaves() {
            let mut p1 = side(false, json!([HIT_JOB]));
            p1["field"] = json!([{ "def": MENACE, "lane": 2 }]);
            p1["backrow"] = json!([{ "def": SHEEPISH, "faceUp": false }, MANA_WELL]);
            let mut s = chaos("interceptors", p1, json!({ "hand": [VANILLA] }));
            for lane in 1..=UNIT_ZONES {
                assert_eq!(s.unit(P1, lane).map(|unit| unit.def_id), Some(INTERCEPTOR.to_string()));
            }
            // Eight in all: the five unit zones, then the three leftmost backrow ones.
            for lane in 1..=BACKROW_ZONES {
                let topped = (lane <= 3).then(|| INTERCEPTOR.to_string());
                assert_eq!(s.backrow(P1, lane).map(|unit| unit.def_id), topped, "backrow {lane}");
            }
            assert_eq!(pile_defs(&s, P1, 2), vec![MENACE.to_string(), INTERCEPTOR.to_string()]);
            assert!(s.unit(P2, 1).is_none());
            let sheepish = s.card(SHEEPISH).clone();
            let lane_1 = ZoneSlot { player: P1, row: Row::Backrow, lane: 1 };
            assert_eq!(crate::ids(beneath_at(s.state(), lane_1)), vec![sheepish.id.clone()]);
            assert!(!acts_on_field(s.state(), &sheepish));
            let over_well = s.backrow(P1, 2).expect("an Interceptor over the Mana Well").id;
            s.play(HIT_JOB, json!({ "targets": [{ "pick": "instance", "instanceId": over_well }] }));
            assert_eq!(s.backrow(P1, 2).map(|card| card.def_id), Some(MANA_WELL.to_string()));
            s.end_turn();
            s.play(VANILLA, json!({ "zone": 1 }));
            assert!(s.events_of("trapFired").is_empty(), "Sheepish lies beneath");
            s.end_turn();
            let mana = &s.state().players.p1.mana;
            assert_eq!(mana.current, mana.max + 1, "the uncovered Mana Well acts");
        }

        #[test]
        fn r1882008_r5700058_entry_launch_summons_a_starship_fuses_two_pieces_and_launches_it() {
            let s = chaos("launch", side(false, json!([])), json!({ "hand": [VANILLA] }));
            let fused = events_of(&s, "starshipFused");
            assert_eq!(fused.len(), 2);
            for event in &fused {
                assert_eq!(event["player"], json!("p1"));
                assert!(is_piece(event["defId"].as_str().unwrap_or("")));
            }
            let launched = events_of(&s, "starshipLaunched");
            assert_eq!(launched.len(), 1);
            assert_eq!(launched[0]["player"], json!("p1"));
            assert_eq!(launched[0]["pieces"].as_array().map(Vec::len), Some(2));
            assert_eq!(events_of(&s, "summoned")[0]["defId"], json!(DORMANT_STARSHIP));
            let ship = launched_starship_of(s.state(), PlayerId::P1)
                .cloned()
                .expect("a Starship");
            assert!(ship.starship.as_ref().is_some_and(|memory| memory.launched.is_some()));
        }

        #[test]
        fn r1882008_r5700058_an_existing_dormant_starship_takes_two_more_pieces() {
            let mut p1 = side(false, json!([]));
            p1["field"] = json!([{
                "def": DORMANT_STARSHIP,
                "lane": 3,
                "slumber": {},
                "statsOverride": { "attack": 0, "health": 1 }
            }]);
            let mut s = scenario(json!({
                "seed": SEED,
                "p1": p1,
                "p2": { "hand": [VANILLA], "library": filler(6) },
            }));
            let ship = s.card(DORMANT_STARSHIP).id.clone();
            s.card_mut(&ship).starship.get_or_insert_with(Default::default);
            s.state_mut().rng_cursor = cursor_in(SEED, "launch");
            s.play(ID, json!({}));
            assert!(events_of(&s, "summoned").is_empty(), "no second Starship");
            let fused = events_of(&s, "starshipFused");
            assert_eq!(fused.len() as i32, CHAOS_SCAPE_FUSED_PIECES);
            assert!(fused.iter().all(|event| event["instanceId"] == json!(ship)));
            assert_eq!(events_of(&s, "starshipLaunched").len(), 1);
        }

        #[test]
        fn r5700058_entry_weapons_adds_three_base_weapons_at_zero() {
            let s = chaos("weapons", side(false, json!([])), json!({ "hand": [VANILLA] }));
            let added = added_to(&s, P1);
            assert_eq!(added.len(), 3);
            for card in &added {
                assert!(crate::card_def(&card.def_id).tags.contains(&Tag::Weapon));
                assert!(!card.radiant);
                assert_eq!(cost_of(&s, card), CHAOS_STINKYSCAPE_COST);
            }
        }

        #[test]
        fn r1882009_entry_market_offers_its_caster_alone_a_call_to_chaos_at_twenty() {
            let s = chaos("market", side(false, json!([])), json!({ "hand": [VANILLA] }));
            let market = s.state().marketplace.as_ref().expect("the Marketplace opened");
            // R2250002: the rolled offers are each player's too; the lot it adds is the fixed one.
            let lots: Vec<_> = market
                .offers
                .iter()
                .filter(|offer| offer.fixed == Some(true))
                .collect();
            assert_eq!(lots.len(), 1);
            let lot = lots[0];
            assert_eq!(lot.owner, Some(P1));
            assert!(SHIPPED_EDITIONS.contains(&lot.def_id.as_str()), "{}", lot.def_id);
            assert_eq!((lot.base, lot.price), (CHAOS_SCAPE_LOT_PRICE, CHAOS_SCAPE_LOT_PRICE));
            assert_eq!(lot.radiant, None);
            let mine = js(&s.view(P1).marketplace);
            let theirs = js(&s.view(P2).marketplace);
            assert!(mine.to_string().contains(&lot.def_id));
            assert!(
                !theirs["offers"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .any(|offer| offer["fixed"] == json!(true))
            );
        }

        #[test]
        fn r5700058_entry_market_also_gains_its_caster_20_credits_at_each_of_its_turn_starts() {
            let mut s = chaos("market", side(false, json!([])), json!({ "hand": [VANILLA] }));
            let credits = |s: &Scenario, player: PlayerId| s.state().players[player].market_credits.unwrap_or(0);
            let before = credits(&s, P1);
            s.end_turn();
            assert_eq!(credits(&s, P2), 0);
            s.end_turn();
            assert_eq!(credits(&s, P1), before + CHAOS_SCAPE_CREDITS);
            s.end_turn();
            s.end_turn();
            assert_eq!(credits(&s, P1), before + 2 * CHAOS_SCAPE_CREDITS);
        }

        #[test]
        fn entry_recast_casts_a_shipped_edition() {
            let s = chaos("recast", side(false, json!([])), json!({ "hand": [VANILLA] }));
            let cast: Vec<Value> = events_of(&s, "cardPlayed").into_iter().skip(1).collect();
            assert!(!cast.is_empty());
            assert_eq!(cast[0]["costPaid"], json!(0));
            assert!(SHIPPED_EDITIONS.contains(&cast[0]["defId"].as_str().unwrap_or("")));
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn r423_three_different_entries_in_list_order() {
            let cursor =
                cursor_where(SEED, |at| rolled_names(SEED, at, true) == ["corvettes", "pieces", "weapons"]);
            let s = chaos_in(SEED, cursor, side(true, json!([])), json!({ "hand": [VANILLA] }));
            assert_eq!(
                events_of(&s, "chaosRolled")[0]["effects"],
                json!([label_of("corvettes"), label_of("pieces"), label_of("weapons")])
            );
            assert_eq!(s.unit(P1, 1).map(|unit| unit.def_id), Some(CORVETTE.to_string()));
            let added = added_to(&s, P1);
            // Three Pieces, then three Weapons; a Corvette and an Interceptor (R9131006).
            assert_eq!(added.len(), 3 + 3);
            assert_eq!(s.unit(P1, 2).map(|unit| unit.def_id), Some(INTERCEPTOR.to_string()));
            assert!(s.unit(P1, 3).is_none());
            let order: Vec<&str> = CHAOS_SCAPE_EFFECTS.iter().map(|entry| entry.name).collect();
            for at in 0..SWEEP {
                let names = rolled_names(SEED, at, true);
                assert_eq!(names.len(), 3);
                let places: Vec<usize> = names
                    .iter()
                    .map(|name| order.iter().position(|each| each == name).unwrap_or(usize::MAX))
                    .collect();
                assert!(places.windows(2).all(|pair| pair[0] < pair[1]), "{names:?}");
            }
        }
    }
}
