//! The map as a graph (R3583000, R3583001), on both contents over a sweep of seeds: its shape (acts and
//! lone bosses), edges (none crossing, none wider than a column but a boss's), reach (no orphan, no dead
//! end) and every route's fights and tiles, by dynamic programming over the whole graph rather than by
//! sampling routes. Each check has a hand-built map that fails it.

use super::*;
use crate::config::{MAP_PIN_SEEDS, MAP_SEEDS, RUN_ELITE_TIERS, RUN_TIERS};
use crate::fight_tests::catalog_content;

fn deal(content: &RunContent, n: usize) -> RunState {
    let setup = RunSetup {
        seed: run_seed(&format!("map-3583-{n}")),
        starter: content.starter_access[..RUN_STARTER_SIZE].to_vec(),
        artifacts: Vec::new(),
        curses: Vec::new(),
    };
    run_create(&setup, &RunUnlocks::default(), content).unwrap_or_else(|e| panic!("seed {n}: no run: {e}"))
}

#[derive(Debug, PartialEq, Eq)]
struct Bounds {
    fights_min: i32,
    fights_max: i32,
    tiles_min: i32,
}

/// `Bounds` by dynamic programming, row by row: each node keeps the fewest and most fights and fewest
/// tiles of the routes to it; a node no route reaches is skipped.
fn route_bounds(map: &[Vec<RunNode>]) -> Bounds {
    let own = |node: &RunNode| {
        let fight = i32::from(node.kind.is_fight());
        (fight, fight, 1 - fight)
    };
    let mut reached: Vec<Option<(i32, i32, i32)>> = map[0].iter().map(|node| Some(own(node))).collect();
    for r in 1..map.len() {
        reached = map[r]
            .iter()
            .enumerate()
            .map(|(j, node)| {
                let from: Vec<(i32, i32, i32)> = map[r - 1]
                    .iter()
                    .zip(&reached)
                    .filter(|(below, _)| below.next.contains(&j))
                    .filter_map(|(_, sums)| *sums)
                    .collect();
                let (fights, _, tiles) = own(node);
                Some((
                    from.iter().map(|s| s.0).min()? + fights,
                    from.iter().map(|s| s.1).max()? + fights,
                    from.iter().map(|s| s.2).min()? + tiles,
                ))
            })
            .collect();
    }
    let ends: Vec<(i32, i32, i32)> = reached.into_iter().flatten().collect();
    Bounds {
        fights_min: ends.iter().map(|s| s.0).min().unwrap_or(0),
        fights_max: ends.iter().map(|s| s.1).max().unwrap_or(0),
        tiles_min: ends.iter().map(|s| s.2).min().unwrap_or(0),
    }
}

fn boss_row(r: usize) -> bool {
    (r + 1).is_multiple_of(RUN_ACT_ROWS + 1)
}

/// The acts and their lone bosses: `RUN_ACTS` acts of `RUN_ACT_ROWS` rows plus a boss's row, each boss alone
/// on the middle column, every other row 1 to `RUN_MAP_COLUMNS` nodes on rising columns, each act's first
/// row `RUN_MAP_PATHS` starts, the first row all fights, every `next` ascending and in range: the row before
/// a boss leads to it, a mini-boss to every node of the next act's first row, the final boss nowhere.
fn check_shape(map: &[Vec<RunNode>]) -> Result<(), String> {
    if map.len() != RUN_ACTS * (RUN_ACT_ROWS + 1) {
        return Err(format!("the map holds {} rows", map.len()));
    }
    for (r, row) in map.iter().enumerate() {
        let last = r + 1 == map.len();
        if boss_row(r) {
            let kind = if last {
                RunNodeKind::Boss
            } else {
                RunNodeKind::MiniBoss
            };
            if row.len() != 1 || row[0].kind != kind || row[0].column != RUN_MAP_COLUMNS / 2 {
                return Err(format!("row {r} is no lone {kind:?} on the middle column"));
            }
        } else {
            if row.is_empty() || row.len() > RUN_MAP_COLUMNS {
                return Err(format!("row {r} holds {} nodes", row.len()));
            }
            if row.iter().any(|node| node.kind.is_boss()) {
                return Err(format!("row {r} holds a boss"));
            }
            if row.windows(2).any(|pair| pair[0].column >= pair[1].column)
                || row.iter().any(|node| node.column >= RUN_MAP_COLUMNS)
            {
                return Err(format!("row {r}'s columns do not rise across the grid"));
            }
        }
        if r.is_multiple_of(RUN_ACT_ROWS + 1) && row.len() != RUN_MAP_PATHS {
            return Err(format!("act's first row {r} holds {} starts", row.len()));
        }
        let above = map.get(r + 1).map_or(0, Vec::len);
        for (c, node) in row.iter().enumerate() {
            if node.next.windows(2).any(|pair| pair[0] >= pair[1]) || node.next.iter().any(|j| *j >= above) {
                return Err(format!("({r}, {c}) leads to {:?} of {above}", node.next));
            }
            let fan: Vec<usize> = (0..above).collect();
            let wanted = if last {
                Some(&[][..])
            } else if boss_row(r + 1) {
                Some(&[0][..])
            } else if boss_row(r) {
                Some(&fan[..])
            } else {
                None
            };
            if wanted.is_some_and(|wanted| node.next != wanted) {
                return Err(format!("({r}, {c}) leads to {:?}, not {wanted:?}", node.next));
            }
        }
    }
    if let Some(c) = map[0].iter().position(|node| !node.kind.is_fight()) {
        return Err(format!("the first row's node {c} is a {:?}", map[0][c].kind));
    }
    Ok(())
}

/// No two edges between the same two rows cross, and none touching no boss spans more than a column (a
/// boss's are the fans to and from its lone node).
fn check_edges(map: &[Vec<RunNode>]) -> Result<(), String> {
    for r in 0..map.len().saturating_sub(1) {
        let edges: Vec<(i64, i64)> = map[r]
            .iter()
            .flat_map(|node| {
                node.next
                    .iter()
                    .map(|j| (node.column as i64, map[r + 1][*j].column as i64))
            })
            .collect();
        for (i, (a, b)) in edges.iter().enumerate() {
            if !boss_row(r) && !boss_row(r + 1) && (a - b).abs() > 1 {
                return Err(format!(
                    "rows {r}-{}: edge {a}->{b} spans more than a column",
                    r + 1
                ));
            }
            if let Some((c, d)) = edges[..i].iter().find(|(c, d)| (a - c) * (b - d) < 0) {
                return Err(format!("rows {r}-{}: edges {a}->{b} and {c}->{d} cross", r + 1));
            }
        }
    }
    Ok(())
}

/// Every node past the first row is led to from the row below and every node but the final boss leads on:
/// with `check_shape`'s ranges, every node is reached from a start and reaches the final boss.
fn check_reach(map: &[Vec<RunNode>]) -> Result<(), String> {
    for (r, row) in map.iter().enumerate() {
        for (c, node) in row.iter().enumerate() {
            if r > 0 && !map[r - 1].iter().any(|below| below.next.contains(&c)) {
                return Err(format!("({r}, {c}) is an orphan: nothing leads to it"));
            }
            if r + 1 < map.len() && node.next.is_empty() {
                return Err(format!("({r}, {c}) is a dead end: it leads nowhere"));
            }
        }
    }
    Ok(())
}

/// The three checks, then every route's bounds (`RUN_ROUTE_FIGHTS_MIN` to `RUN_ROUTE_FIGHTS_MAX` fights,
/// `RUN_ROUTE_TILES_MIN` tiles).
fn check_map(map: &[Vec<RunNode>]) -> Result<Bounds, String> {
    check_shape(map)?;
    check_edges(map)?;
    check_reach(map)?;
    let bounds = route_bounds(map);
    if bounds.fights_min < RUN_ROUTE_FIGHTS_MIN || bounds.fights_max > RUN_ROUTE_FIGHTS_MAX {
        return Err(format!(
            "a route holds {} to {} fights",
            bounds.fights_min, bounds.fights_max
        ));
    }
    if bounds.tiles_min < RUN_ROUTE_TILES_MIN {
        return Err(format!("a route holds only {} tiles", bounds.tiles_min));
    }
    Ok(bounds)
}

fn spot(kind: RunNodeKind, column: usize, next: &[usize]) -> RunNode {
    RunNode {
        kind,
        enemy: None,
        event: None,
        artifact: None,
        column,
        next: next.to_vec(),
    }
}

#[test]
fn r3583000_r3583001_every_seeds_map_meets_at_the_bosses_and_every_route_holds_its_bounds() {
    let mut spread = false;
    let mut mixed = false;
    for (tag, content) in [
        ("placeholder", run_placeholder_content()),
        ("catalog", catalog_content()),
    ] {
        for n in 0..MAP_SEEDS {
            let map = deal(&content, n).map;
            let bounds = check_map(&map).unwrap_or_else(|e| panic!("{tag} seed {n}: {e}"));
            spread |= bounds.fights_min < bounds.fights_max;
            mixed |= map.iter().enumerate().any(|(r, row)| {
                r > 0
                    && !boss_row(r)
                    && row.iter().any(|node| node.kind.is_fight())
                    && row.iter().any(|node| !node.kind.is_fight())
            });
        }
    }
    assert!(spread, "no map offers a fast way and a slow one");
    assert!(mixed, "no row mixes fights and tiles");
}

#[test]
fn r3586000_an_acts_rows_spread_evenly_over_its_tiers_and_its_boss_stands_one_higher() {
    // R3586000: an act's rows climb its `RUN_ACT_TIERS` tiers by 0 or 1 a step, lowest on its first row to
    // highest on its last, each tier on as many rows as another or one more (lower tiers take the extra);
    // its boss one higher.
    for act in 0..RUN_ACTS {
        let first_row = act * (RUN_ACT_ROWS + 1);
        let lowest = act * (RUN_ACT_TIERS + 1) + 1;
        let tiers: Vec<usize> = (first_row..first_row + RUN_ACT_ROWS).map(row_tier).collect();
        assert_eq!(tiers[0], lowest, "act {act}'s first row: {tiers:?}");
        assert_eq!(
            tiers[RUN_ACT_ROWS - 1],
            lowest + RUN_ACT_TIERS - 1,
            "act {act}'s last row before its boss: {tiers:?}"
        );
        assert!(
            tiers.windows(2).all(|w| w[1] == w[0] || w[1] == w[0] + 1),
            "act {act} climbs a tier at a time: {tiers:?}"
        );
        let counts: Vec<usize> = (lowest..lowest + RUN_ACT_TIERS)
            .map(|tier| tiers.iter().filter(|at| **at == tier).count())
            .collect();
        assert!(counts.iter().all(|count| *count > 0), "act {act}: {counts:?}");
        assert!(
            counts.windows(2).all(|w| w[0] == w[1] || w[0] == w[1] + 1),
            "act {act} spreads its rows evenly, the lower tiers first: {counts:?}"
        );
        assert_eq!(
            row_tier(first_row + RUN_ACT_ROWS),
            lowest + RUN_ACT_TIERS,
            "act {act}'s boss"
        );
    }
    let bosses: Vec<usize> = (0..RUN_ACTS * (RUN_ACT_ROWS + 1))
        .filter(|row| boss_row(*row))
        .map(row_tier)
        .collect();
    assert_eq!(bosses, [5, 10, 15]);
    assert_eq!(row_tier(RUN_ACTS * (RUN_ACT_ROWS + 1) - 1), RUN_TIERS.len());
}

#[test]
fn r3586000_each_fight_nodes_tier_follows_its_row_and_climbs_along_every_route() {
    // R3586000: every fight node holds its row's tier (an elite one its table holds) and every route meets
    // tiers in rising order: the highest tier on any route into a fight node is at most its own, and a
    // fight right after another is at most one above it. Bosses are tiers 5, 10, 15.
    let elite_tiers: Vec<usize> = RUN_ELITE_TIERS.iter().map(|(tier, _)| *tier).collect();
    for (tag, content) in [
        ("placeholder", run_placeholder_content()),
        ("catalog", catalog_content()),
    ] {
        for n in 0..MAP_SEEDS {
            let map = deal(&content, n).map;
            let mut met: Vec<Vec<usize>> = Vec::new();
            let mut bosses = Vec::new();
            for (r, row) in map.iter().enumerate() {
                let mut here = Vec::new();
                for (c, node) in row.iter().enumerate() {
                    let before = r
                        .checked_sub(1)
                        .map(|below| {
                            map[below]
                                .iter()
                                .zip(&met[below])
                                .filter(|(from, _)| from.next.contains(&c))
                                .map(|(_, tier)| *tier)
                                .max()
                                .unwrap_or(0)
                        })
                        .unwrap_or(0);
                    let tier = match &node.enemy {
                        Some(enemy) => enemy.tier,
                        None => {
                            assert!(
                                !node.kind.is_fight(),
                                "{tag} seed {n}: fight {r}/{c} has no enemy"
                            );
                            here.push(before);
                            continue;
                        }
                    };
                    assert_eq!(tier, row_tier(r), "{tag} seed {n}: node {r}/{c}");
                    assert!(
                        (1..=RUN_TIERS.len()).contains(&tier),
                        "{tag} seed {n}: node {r}/{c}"
                    );
                    assert!(
                        tier >= before,
                        "{tag} seed {n}: node {r}/{c} at tier {tier} after tier {before}"
                    );
                    for j in &node.next {
                        if let Some(next) = &map[r + 1][*j].enemy {
                            assert!(
                                next.tier == tier || next.tier == tier + 1,
                                "{tag} seed {n}: {r}/{c} at tier {tier} leads to tier {}",
                                next.tier
                            );
                        }
                    }
                    if node.kind == RunNodeKind::Elite {
                        assert!(
                            elite_tiers.contains(&tier),
                            "{tag} seed {n}: elite {r}/{c} at {tier}"
                        );
                    }
                    if node.kind.is_boss() {
                        bosses.push(tier);
                    }
                    here.push(tier);
                }
                met.push(here);
            }
            assert_eq!(bosses, [5, 10, 15], "{tag} seed {n}");
        }
    }
}

#[test]
fn map_one_seed_deals_one_map_edges_included() {
    let content = run_placeholder_content();
    let map = deal(&content, 0).map;
    assert_eq!(map, deal(&content, 0).map);
    assert_ne!(map, deal(&content, 1).map);
}

#[test]
fn map_route_bounds_take_the_fewest_and_most_over_every_route() {
    let map = vec![
        vec![spot(RunNodeKind::Fight, 3, &[0, 1])],
        vec![
            spot(RunNodeKind::Shop, 2, &[0]),
            spot(RunNodeKind::Elite, 3, &[0]),
        ],
        vec![spot(RunNodeKind::Boss, 3, &[])],
    ];
    assert_eq!(
        route_bounds(&map),
        Bounds {
            fights_min: 2,
            fights_max: 3,
            tiles_min: 0,
        }
    );
}

#[test]
fn map_a_crossing_edge_fails() {
    let map = vec![
        vec![
            spot(RunNodeKind::Fight, 2, &[1]),
            spot(RunNodeKind::Fight, 3, &[0]),
        ],
        vec![spot(RunNodeKind::Shop, 2, &[]), spot(RunNodeKind::Shop, 3, &[])],
    ];
    let err = check_edges(&map).unwrap_err();
    assert!(err.contains("cross"), "{err}");
}

#[test]
fn map_an_edge_two_columns_wide_fails() {
    let map = vec![
        vec![spot(RunNodeKind::Fight, 1, &[0])],
        vec![spot(RunNodeKind::Shop, 3, &[])],
    ];
    let err = check_edges(&map).unwrap_err();
    assert!(err.contains("column"), "{err}");
}

#[test]
fn map_a_dead_end_fails() {
    let map = vec![
        vec![spot(RunNodeKind::Fight, 2, &[0, 1])],
        vec![spot(RunNodeKind::Shop, 1, &[]), spot(RunNodeKind::Shop, 2, &[0])],
        vec![spot(RunNodeKind::Boss, 3, &[])],
    ];
    let err = check_reach(&map).unwrap_err();
    assert!(err.contains("dead end"), "{err}");
}

#[test]
fn map_an_orphan_fails() {
    let map = vec![
        vec![spot(RunNodeKind::Fight, 2, &[0])],
        vec![spot(RunNodeKind::Shop, 2, &[0]), spot(RunNodeKind::Shop, 3, &[0])],
        vec![spot(RunNodeKind::Boss, 3, &[])],
    ];
    let err = check_reach(&map).unwrap_err();
    assert!(err.contains("orphan"), "{err}");
}

#[test]
fn map_too_many_or_too_few_fights_fail() {
    let dealt = deal(&run_placeholder_content(), 0).map;
    assert!(check_map(&dealt).is_ok());
    let with = |kind: RunNodeKind, from: usize, of: fn(RunNodeKind) -> bool| {
        let mut map = dealt.clone();
        for node in map.iter_mut().skip(from).flatten() {
            if of(node.kind) {
                node.kind = kind;
            }
        }
        map
    };
    let err = check_map(&with(RunNodeKind::Fight, 0, |kind| !kind.is_fight())).unwrap_err();
    assert!(err.contains("fights"), "{err}");
    // Every node past the first row but the bosses a shop: a route holds just those fights.
    let err = check_map(&with(RunNodeKind::Shop, 1, |kind| !kind.is_boss())).unwrap_err();
    assert!(err.contains("fights"), "{err}");
}

/// FNV-1a over `text`, folded into `hash`: a fixed, hash-order-free checksum (CLAUDE.md rule 4).
fn fold(mut hash: u64, text: &str) -> u64 {
    for byte in text.bytes() {
        hash = (hash ^ u64::from(byte)).wrapping_mul(0x0000_0100_0000_01b3);
    }
    hash
}

/// The deal of every enemy's deck and of a fight's reward packs, pinned: the other sweeps compare a live run
/// with its own fold, so neither sees a change in what a seed deals, which saved runs and replays depend on.
#[test]
fn the_decks_and_packs_dealt_by_the_sweep_of_seeds_are_pinned() {
    let mut hash = 0xcbf2_9ce4_8422_2325_u64;
    let content = run_placeholder_content();
    for n in 0..MAP_SEEDS {
        let mut state = deal(&content, n);
        for enemy in state.map.iter().flatten().filter_map(|node| node.enemy.as_ref()) {
            hash = fold(hash, &format!("{:?};", enemy.deck));
        }
        hash = fold(hash, &format!("@{};", state.rng_cursor));

        state.row = Some(0);
        state.col = 0;
        let mut rng = Rng::new(&state.seed, 0);
        let packs = roll_packs(&content, &mut rng);
        hash = fold(hash, &format!("{packs:?};"));
        for kind in &packs {
            hash = fold(
                hash,
                &format!("{:?};", open_pack(&state, &content, kind, &mut rng)),
            );
        }
        hash = fold(hash, &format!("@{};", rng.cursor()));
    }
    assert_eq!(hash, 0x50d6_ac84_fd10_5050, "re-record: {hash:#x}");
}

/// R3583000, R3583001: the map's deal is a function of the seed alone, which saved runs and replays depend
/// on. Every choice of `act_spots` and `place_fights` moves some seed's map without breaking a bound, so
/// the bounds checks cannot see it; this checksum over the sweep can. A deliberate change to the deal
/// re-records it: run this test, paste the value it prints, and note the change in R3583000.
#[test]
fn the_maps_dealt_by_the_sweep_of_seeds_are_pinned() {
    let mut hash = 0xcbf2_9ce4_8422_2325_u64;
    let content = run_placeholder_content();
    for n in 0..MAP_PIN_SEEDS {
        for (r, row) in deal(&content, n).map.iter().enumerate() {
            for node in row {
                let fight = if node.kind.is_fight() { 'F' } else { 'T' };
                hash = fold(hash, &format!("{r}:{}{fight}>{:?};", node.column, node.next));
            }
        }
    }
    assert_eq!(hash, 0xdee3_52a2_5ea4_c224, "re-record: {hash:#x}");
}
