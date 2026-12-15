//! R186: the AI's shadow ban: the cards the AI never deals into its own decks, each with the reason the
//! sweep flagged. It governs AI deck-building (`build_ai_deck`'s default `banned`) only: a banned card
//! stays legal for every player and the AI still has to answer it. It is not §9.4 L6's ban (R164).
//!
//! `cargo jackioh sweep` (crates/tools/src/sweep.rs) forces each non-token card into AI decks at every
//! tier in AI_SWEEP.tiers against the greedy baseline, in two passes (R390); `--write` writes both tables
//! from the reports of record the header block names (`--check` fails on anything else). A flag at either
//! tier bans the card at every tier, the reason naming the tier ("neverPlayed: hard: …"); no card is
//! listed without a flag, and neither table is tuned by hand. Since #1678 (R1678000),
//! `.github/workflows/sweep.yml` sweeps after every push to `main` that moves the AI's generation or ships
//! a set; each report under training/history/ says what it ran and found. The table is `(defId, reason)`
//! pairs sorted by id (SURFACE §9).

use jackioh_engine::SetName;

// BEGIN `cargo jackioh sweep --write`: the reports of record (R186), oldest first. Never edit by hand.
// Report of record: training/history/sweep-2026-10-07.md
// Sweep of record: 2026-10-07 (UTC), `cargo jackioh sweep`, pass 1 over 268 card(s) at easy and hard, 8 seeds each (`sweep:<tier>:<id>:<n>`), pass 2 over 91 at-risk card(s), 24 seeds each (`sweep2:<tier>:<id>:<n>`, at-risk filler ×4), budget AI_GATE_BUDGET {"nodes":600,"lethalNodes":150,"determinizations":3,"beamWidth":4,"rootBranching":20,"branching":6,"maxDepth":8,"finalists":3}.
// Report of record: training/history/sweep-2026-10-12.md
// Sweep of record: 2026-10-12 (UTC), `cargo jackioh sweep`, pass 1 over 102 card(s) at easy and hard, 8 seeds each (`sweep:<tier>:<id>:<n>`), pass 2 over 22 at-risk card(s), 24 seeds each (`sweep2:<tier>:<id>:<n>`, at-risk filler ×4), budget AI_GATE_BUDGET {"nodes":600,"lethalNodes":150,"determinizations":3,"beamWidth":4,"rootBranching":20,"branching":6,"maxDepth":8,"finalists":3}.
// Report of record: training/history/sweep-2026-10-18.md
// Sweep of record: 2026-10-18 (UTC), `cargo jackioh sweep`, pass 1 over 26 card(s) at easy and hard, 8 seeds each (`sweep:<tier>:<id>:<n>`), pass 2 over 11 at-risk card(s), 24 seeds each (`sweep2:<tier>:<id>:<n>`, at-risk filler ×4), budget AI_GATE_BUDGET {"nodes":600,"lethalNodes":150,"determinizations":3,"beamWidth":4,"rootBranching":20,"branching":6,"maxDepth":8,"finalists":3}.
// Report of record: training/history/sweep-2026-10-22.md
// Sweep of record: 2026-10-22 (UTC), `cargo jackioh sweep`, pass 1 over 17 card(s) at easy and hard, 8 seeds each (`sweep:<tier>:<id>:<n>`), pass 2 over 17 at-risk card(s), 24 seeds each (`sweep2:<tier>:<id>:<n>`, at-risk filler ×4), budget AI_GATE_BUDGET {"nodes":600,"lethalNodes":150,"determinizations":3,"beamWidth":4,"rootBranching":20,"branching":6,"maxDepth":8,"finalists":3}.
// Report of record: training/history/sweep-2026-10-25.md
// Sweep of record: 2026-10-25 (UTC), `cargo jackioh sweep`, pass 1 over 1 card(s) at easy and hard, 8 seeds each (`sweep:<tier>:<id>:<n>`), pass 2 over 1 at-risk card(s), 24 seeds each (`sweep2:<tier>:<id>:<n>`, at-risk filler ×4), budget AI_GATE_BUDGET {"nodes":600,"lethalNodes":150,"determinizations":3,"beamWidth":4,"rootBranching":20,"branching":6,"maxDepth":8,"finalists":3}.
// Report of record: training/history/sweep-2026-10-25-2.md
// Sweep of record: 2026-10-25 (UTC), `cargo jackioh sweep`, pass 1 over 27 card(s) at easy and hard, 8 seeds each (`sweep:<tier>:<id>:<n>`), pass 2 over 27 at-risk card(s), 24 seeds each (`sweep2:<tier>:<id>:<n>`, at-risk filler ×4), budget AI_GATE_BUDGET {"nodes":600,"lethalNodes":150,"determinizations":3,"beamWidth":4,"rootBranching":20,"branching":6,"maxDepth":8,"finalists":3}.
// Report of record: training/history/sweep-2026-10-28.md
// Sweep of record: 2026-10-28 (UTC), `cargo jackioh sweep`, pass 1 over 175 card(s) at easy and hard, 8 seeds each (`sweep:<tier>:<id>:<n>`), pass 2 over 86 at-risk card(s), 24 seeds each (`sweep2:<tier>:<id>:<n>`, at-risk filler ×4), budget AI_GATE_BUDGET {"nodes":600,"lethalNodes":150,"determinizations":3,"beamWidth":4,"rootBranching":20,"branching":6,"maxDepth":8,"finalists":3}.
// Report of record: training/history/sweep-2026-10-29.md
// Sweep of record: 2026-10-29 (UTC), `cargo jackioh sweep`, pass 1 over 60 card(s) at easy and hard, 8 seeds each (`sweep:<tier>:<id>:<n>`), pass 2 over 23 at-risk card(s), 24 seeds each (`sweep2:<tier>:<id>:<n>`, at-risk filler ×4), budget AI_GATE_BUDGET {"nodes":600,"lethalNodes":150,"determinizations":3,"beamWidth":4,"rootBranching":20,"branching":6,"maxDepth":8,"finalists":3}.
// Report of record: training/history/sweep-2026-10-29-2.md
// Sweep of record: 2026-10-29 (UTC), `cargo jackioh sweep`, pass 1 over 10 card(s) at easy and hard, 8 seeds each (`sweep:<tier>:<id>:<n>`), pass 2 over 10 at-risk card(s), 24 seeds each (`sweep2:<tier>:<id>:<n>`, at-risk filler ×4), budget AI_GATE_BUDGET {"nodes":600,"lethalNodes":150,"determinizations":3,"beamWidth":4,"rootBranching":20,"branching":6,"maxDepth":8,"finalists":3}.
// Report of record: training/history/sweep-2026-10-29-3.md
// Sweep of record: 2026-10-29 (UTC), `cargo jackioh sweep`, pass 1 over 60 card(s) at easy and hard, 8 seeds each (`sweep:<tier>:<id>:<n>`), pass 2 over 33 at-risk card(s), 24 seeds each (`sweep2:<tier>:<id>:<n>`, at-risk filler ×4), budget AI_GATE_BUDGET {"nodes":600,"lethalNodes":150,"determinizations":3,"beamWidth":4,"rootBranching":20,"branching":6,"maxDepth":8,"finalists":3}.
// Report of record: training/history/sweep-2026-10-29-4.md
// Sweep of record: 2026-10-29 (UTC), `cargo jackioh sweep`, pass 1 over 60 card(s) at easy and hard, 8 seeds each (`sweep:<tier>:<id>:<n>`), pass 2 over 30 at-risk card(s), 24 seeds each (`sweep2:<tier>:<id>:<n>`, at-risk filler ×4), budget AI_GATE_BUDGET {"nodes":600,"lethalNodes":150,"determinizations":3,"beamWidth":4,"rootBranching":20,"branching":6,"maxDepth":8,"finalists":3}.
// Report of record: training/history/sweep-2026-11-13.md
// Sweep of record: 2026-11-13 (UTC), `cargo jackioh sweep`, pass 1 over 166 card(s) at easy and hard, 8 seeds each (`sweep:<tier>:<id>:<n>`), pass 2 over 70 at-risk card(s), 24 seeds each (`sweep2:<tier>:<id>:<n>`, at-risk filler ×4), budget AI_GATE_BUDGET {"nodes":1200,"lethalNodes":300,"determinizations":3,"beamWidth":4,"rootBranching":20,"branching":6,"maxDepth":8,"finalists":3}.
// Report of record: training/history/sweep-2026-11-13-2.md
// Sweep of record: 2026-11-13 (UTC), `cargo jackioh sweep`, pass 1 over 4 card(s) at easy and hard, 8 seeds each (`sweep:<tier>:<id>:<n>`), pass 2 over 4 at-risk card(s), 24 seeds each (`sweep2:<tier>:<id>:<n>`, at-risk filler ×4), budget AI_GATE_BUDGET {"nodes":1200,"lethalNodes":300,"determinizations":3,"beamWidth":4,"rootBranching":20,"branching":6,"maxDepth":8,"finalists":3}.
// Report of record: training/history/sweep-2026-11-29.md
// Sweep of record: 2026-11-29 (UTC), `cargo jackioh sweep`, pass 1 over 197 card(s) at easy and hard, 8 seeds each (`sweep:<tier>:<id>:<n>`), pass 2 over 93 at-risk card(s), 24 seeds each (`sweep2:<tier>:<id>:<n>`, at-risk filler ×4), each card also on its Radiant face (`sweep:<tier>:<id>:radiant:<n>`, `sweep2:<tier>:<id>:radiant:<n>`), budget AI_GATE_BUDGET {"nodes":1200,"lethalNodes":300,"determinizations":3,"beamWidth":4,"rootBranching":20,"branching":6,"maxDepth":8,"finalists":3}.
// Report of record: training/history/sweep-2026-11-29-2.md
// Sweep of record: 2026-11-29 (UTC), `cargo jackioh sweep`, pass 1 over 5 card(s) at easy and hard, 8 seeds each (`sweep:<tier>:<id>:<n>`), pass 2 over 5 at-risk card(s), 24 seeds each (`sweep2:<tier>:<id>:<n>`, at-risk filler ×4), each card also on its Radiant face (`sweep:<tier>:<id>:radiant:<n>`, `sweep2:<tier>:<id>:radiant:<n>`), budget AI_GATE_BUDGET {"nodes":1200,"lethalNodes":300,"determinizations":3,"beamWidth":4,"rootBranching":20,"branching":6,"maxDepth":8,"finalists":3}.
// Report of record: training/history/sweep-2026-12-08.md
// Sweep of record: 2026-12-08 (UTC), `cargo jackioh sweep`, pass 1 over 43 card(s) at easy and hard, 8 seeds each (`sweep:<tier>:<id>:<n>`), pass 2 over 28 at-risk card(s), 24 seeds each (`sweep2:<tier>:<id>:<n>`, at-risk filler ×4), each card also on its Radiant face (`sweep:<tier>:<id>:radiant:<n>`, `sweep2:<tier>:<id>:radiant:<n>`), budget AI_GATE_BUDGET {"nodes":1200,"lethalNodes":300,"determinizations":3,"beamWidth":4,"rootBranching":20,"branching":6,"maxDepth":8,"finalists":3}.
// Report of record: training/history/sweep-2026-12-08-2.md
// Sweep of record: 2026-12-08 (UTC), `cargo jackioh sweep`, pass 1 over 2 card(s) at easy and hard, 8 seeds each (`sweep:<tier>:<id>:<n>`), pass 2 over 2 at-risk card(s), 24 seeds each (`sweep2:<tier>:<id>:<n>`, at-risk filler ×4), each card also on its Radiant face (`sweep:<tier>:<id>:radiant:<n>`, `sweep2:<tier>:<id>:radiant:<n>`), budget AI_GATE_BUDGET {"nodes":1200,"lethalNodes":300,"determinizations":3,"beamWidth":4,"rootBranching":20,"branching":6,"maxDepth":8,"finalists":3}.
// Report of record: training/history/sweep-2026-12-15.md
// Sweep of record: 2026-12-15 (UTC), `cargo jackioh sweep`, pass 1 over 232 card(s) at easy and hard, 8 seeds each (`sweep:<tier>:<id>:<n>`), pass 2 over 223 at-risk card(s), 24 seeds each (`sweep2:<tier>:<id>:<n>`, at-risk filler ×4), each card also on its Radiant face (`sweep:<tier>:<id>:radiant:<n>`, `sweep2:<tier>:<id>:radiant:<n>`), budget AI_GATE_BUDGET {"nodes":1200,"lethalNodes":300,"determinizations":3,"beamWidth":4,"rootBranching":20,"branching":6,"maxDepth":8,"finalists":3}.
// END `cargo jackioh sweep --write`

/// R186: defId → why the AI never deals it to itself; each reason starts "<SweepFlag>: <tier>: ". Sorted
/// by id.
///
/// Earlier rows and lifts (#2521, R2521010; #3574, R3574000; #3575, R3575000; Stinkyscape++ wave 3, #5679,
/// R5679005; the 2026-12-15 sweep, R7563000) are in the reports under training/history/ and in git log.
pub const SHADOW_BAN: &[(&str, &str)] = &[
    (
        "felinorsvshumans-034",
        "timeout: easy: 1 decision(s) re-timed over 2500 ms, 0 game(s) past 600 actions",
    ),
    (
        "felinorsvshumans-114",
        "timeout: hard (Radiant): 1 decision(s) re-timed over 2500 ms, 0 game(s) past 600 actions",
    ),
    (
        "felinorsvshumans-115",
        "timeout: easy (Radiant): 1 decision(s) re-timed over 2500 ms, 0 game(s) past 600 actions",
    ),
    (
        "felinorsvshumans-173",
        "timeout, neverPlayed: hard: affordable in hand on 39 turns and playable on 39 over 24 pass-2 games, never played; hard (Radiant): 1 decision(s) re-timed over 2500 ms, 0 game(s) past 600 actions",
    ),
    (
        "felinorsvshumans-183",
        "timeout: hard (Radiant): 1 decision(s) re-timed over 2500 ms, 0 game(s) past 600 actions",
    ),
    (
        "meditative-026",
        "neverPlayed: hard (Radiant): affordable in hand on 23 turns and playable on 22 over 24 pass-2 games, never played",
    ),
    (
        "meditativeplus-022",
        "timeout: hard: 1 decision(s) re-timed over 2500 ms, 0 game(s) past 600 actions",
    ),
    (
        "stinkyscape-004",
        "neverPlayed: hard (Radiant): affordable in hand on 28 turns and playable on 28 over 24 pass-2 games, never played",
    ),
    (
        "stinkyscape-022",
        "timeout: easy: 2 decision(s) re-timed over 2500 ms, 0 game(s) past 600 actions",
    ),
    (
        "stinkyscape-150",
        "timeout: easy: 1 decision(s) re-timed over 2500 ms, 0 game(s) past 600 actions",
    ),
    (
        "stinkyscapeplus-052",
        "neverPlayed: hard (Radiant): affordable in hand on 42 turns and playable on 23 over 24 pass-2 games, never played",
    ),
    (
        "stinkyscapeplus-053",
        "neverPlayed: hard (Radiant): affordable in hand on 37 turns and playable on 8 over 24 pass-2 games, never played",
    ),
    (
        "stinkyscapeplus-069",
        "neverPlayed: hard (Radiant): affordable in hand on 45 turns and playable on 45 over 24 pass-2 games, never played",
    ),
    (
        "stinkyscapeplus-081",
        "neverPlayed: hard (Radiant): affordable in hand on 60 turns and playable on 48 over 24 pass-2 games, never played",
    ),
];

/// `Object.keys(SHADOW_BAN)`, sorted; `SHADOW_BAN` is sorted by id, so its ids in order are it.
pub const SHADOW_BAN_IDS: &[&str] = &{
    let mut ids = [""; SHADOW_BAN.len()];
    let mut at = 0;
    while at < SHADOW_BAN.len() {
        ids[at] = SHADOW_BAN[at].0;
        at += 1;
    }
    ids
};

/// R732000, R1186000, R2521010: the ids the unban lane removed from the reports of record's `SHADOW_BAN`
/// entries, sorted by id. `cargo jackioh sweep --write` leaves their rows out of `SHADOW_BAN` and refuses an
/// id no report of record bans. To unban a card, add its id here and run it; a new sweep of a set drops that
/// set's ids. An id may be any card of a set the ban takes: one whose set-table row gives it a shadow-ban
/// share (`shadow_ban_share`, `crates/engine/src/wire/catalog_types.rs`, R3114001).
///
/// Empty since R7563000: the 2026-12-15 sweep of record swept again every card #2521, #3575 (R3575000) and
/// #5679 (R5679005) lifted, cleared or watched 21 and banned Doomsayer again.
pub const SHADOW_UNBANNED: &[&str] = &[];

/// Issue #1113: frozen pool (R290's tier games, gate smokes) isolating seeded fixtures from table changes.
pub const FIXTURE_BANNED_IDS: &[&str] = &[
    "meditative-011",
    "meditative-012",
    "meditative-017",
    "meditative-025",
    "meditative-029",
    "meditative-030",
    "meditative-031",
    "meditative-049",
    "meditative-058",
    "meditative-069",
    "meditative-075",
    "meditative-078",
    "meditative-085",
    "meditative-087",
    "meditative-091",
    "meditative-096",
    "meditative-099",
];

/// R5678004: the sets the frozen fixture pool deals from, those the AI's decks were dealt from before
/// #5678 lifted Stinkyscape++'s gate (every set shipped by then but Stinkyscape++). It holds a seeded
/// fixture's deal still against the gate and later sets, as `FIXTURE_BANNED_IDS` does against the shadow ban.
pub const FIXTURE_SETS: &[SetName] = &[
    SetName::Core,
    SetName::Classic,
    SetName::ClassicPlus,
    SetName::Meditative,
    SetName::MeditativePlus,
    SetName::Stinkyscape,
    SetName::TrainingGrounds,
    SetName::StinkyscapePlus,
    SetName::FelinorsVsHumans,
];

/// R5678004: the frozen fixture pool's `gated_sets`: every set but `FIXTURE_SETS`.
pub fn fixture_gated_sets() -> Vec<SetName> {
    SetName::ALL
        .iter()
        .copied()
        .filter(|set| !FIXTURE_SETS.contains(set))
        .collect()
}

/// R390, R600: the cards the last sweep of record found at risk by their own numbers and did not ban, with
/// those numbers. The next sweep counts them at risk from the start (`at_risk_ids`). Changes no deck.
pub const SHADOW_WATCH: &[(&str, &str)] = &[
    (
        "classic-015",
        "at risk: easy: pass 1 affordable on 6 turns over 8 games, played 1 time(s), mean evaluate change 4.8",
    ),
    (
        "classic-018",
        "at risk: hard: pass 1 affordable on 10 turns over 8 games, played 1 time(s), mean evaluate change 11.0",
    ),
    (
        "classic-026",
        "at risk: hard: pass 1 affordable on 7 turns over 8 games, played 1 time(s), mean evaluate change -0.4",
    ),
    (
        "classic-037",
        "neverPlayed: hard (Radiant): affordable in hand on 14 turns and playable on 14 over 24 pass-2 games, never played",
    ),
    (
        "classic-038",
        "at risk: hard: pass 1 affordable on 6 turns and playable on 6 over 8 games, played 1 time(s), mean evaluate change 5.9; pass 2 cleared: 114 plays over 410 games",
    ),
    (
        "classic-043",
        "at risk: easy: pass 1 affordable on 12 turns over 8 games, never played; hard: pass 1 affordable on 9 turns over 8 games, played 1 time(s), mean evaluate change -3.1",
    ),
    (
        "classic-044",
        "at risk: easy (Radiant): pass 1 affordable on 6 turns and playable on 6 over 8 games, never played; pass 2 cleared: 3 plays over 24 games; hard (Radiant): pass 1 affordable on 6 turns and playable on 6 over 8 games, never played; pass 2 cleared: 4 plays over 24 games",
    ),
    (
        "classic-050",
        "at risk: hard: pass 1 affordable on 11 turns over 8 games, played 1 time(s), mean evaluate change 10.1",
    ),
    (
        "classic-055",
        "at risk: hard: pass 1 affordable on 3 turns over 8 games, played 1 time(s), mean evaluate change 4.9",
    ),
    (
        "classic-065",
        "at risk: hard: pass 1 affordable on 4 turns and playable on 4 over 8 games, never played; pass 2 cleared: 66 plays over 397 games; hard (Radiant): pass 1 affordable on 9 turns and playable on 9 over 8 games, played 1 time(s), mean evaluate change 44.7; pass 2 cleared: 7 plays over 24 games",
    ),
    (
        "classic-066",
        "at risk: easy: pass 1 affordable on 11 turns and playable on 10 over 8 games, never played; pass 2 cleared: 142 plays over 552 games; easy (Radiant): pass 1 affordable on 4 turns and playable on 4 over 8 games, played 1 time(s), mean evaluate change 18.1; pass 2 cleared: 9 plays over 24 games; hard: pass 1 affordable on 5 turns and playable on 4 over 8 games, never played; pass 2 cleared: 82 plays over 790 games",
    ),
    (
        "classic-070",
        "at risk: hard: pass 1 affordable on 4 turns over 8 games, played 1 time(s), mean evaluate change -1.3",
    ),
    (
        "classic-074",
        "at risk: hard (Radiant): pass 1 affordable on 7 turns and playable on 7 over 8 games, played 1 time(s), mean evaluate change 1.0; pass 2 cleared: 4 plays over 24 games",
    ),
    (
        "classic-089",
        "at risk: easy: pass 1 affordable on 4 turns over 8 games, played 1 time(s), mean evaluate change 14.9",
    ),
    (
        "classicplus-003",
        "at risk: hard: pass 1 affordable on 17 turns over 8 games, played 1 time(s), mean evaluate change 5.6",
    ),
    (
        "classicplus-009",
        "at risk: hard: pass 1 affordable on 4 turns and playable on 4 over 8 games, played 1 time(s), mean evaluate change 1.8; pass 2 cleared: 117 plays over 343 games",
    ),
    (
        "classicplus-014",
        "at risk: easy: pass 1 affordable on 10 turns and playable on 10 over 8 games, played 1 time(s), mean evaluate change -1.3; pass 2 affordable on 555 turns and playable on 555 over 286 games, played 45 time(s), mean evaluate change 0.1, lost the game on 1 play(s); hard: pass 1 affordable on 13 turns and playable on 13 over 8 games, played 1 time(s), mean evaluate change -1.3; pass 2 cleared: 34 plays over 282 games; hard (Radiant): pass 1 affordable on 19 turns and playable on 19 over 8 games, never played; pass 2 cleared: 3 plays over 24 games",
    ),
    (
        "classicplus-017",
        "at risk: hard: pass 1 affordable on 6 turns over 8 games, never played",
    ),
    (
        "classicplus-022",
        "timeout: easy: 1 decision(s) re-timed over 2500 ms, 0 game(s) past 600 actions",
    ),
    (
        "classicplus-029",
        "timeout: easy: 5 decision(s) re-timed over 2500 ms, 0 game(s) past 600 actions",
    ),
    (
        "classicplus-031",
        "at risk: hard: pass 1 affordable on 10 turns and playable on 10 over 8 games, never played; pass 2 cleared: 74 plays over 380 games; hard (Radiant): pass 1 affordable on 7 turns and playable on 7 over 8 games, played 1 time(s), mean evaluate change 1.0; pass 2 cleared: 3 plays over 24 games",
    ),
    (
        "classicplus-034",
        "at risk: easy (Radiant): pass 1 affordable on 22 turns and playable on 19 over 8 games, never played; pass 2 cleared: 8 plays over 24 games",
    ),
    (
        "classicplus-036",
        "at risk: hard: pass 1 affordable on 24 turns over 8 games, played 1 time(s), mean evaluate change -1.6",
    ),
    (
        "classicplus-041",
        "at risk: easy: pass 1 affordable on 11 turns and playable on 11 over 8 games, played 1 time(s), mean evaluate change -11.7; pass 2 cleared: 72 plays over 350 games; easy (Radiant): pass 1 affordable on 14 turns and playable on 14 over 8 games, never played; pass 2 cleared: 4 plays over 24 games; hard: pass 1 affordable on 8 turns and playable on 8 over 8 games, never played; pass 2 cleared: 71 plays over 374 games",
    ),
    (
        "classicplus-042",
        "at risk: hard: pass 1 affordable on 5 turns over 8 games, never played",
    ),
    (
        "classicplus-044",
        "at risk: hard: pass 1 affordable on 22 turns over 8 games, never played",
    ),
    (
        "classicplus-045",
        "at risk: easy: pass 1 affordable on 23 turns over 8 games, never played; hard: pass 1 affordable on 15 turns over 8 games, never played",
    ),
    (
        "classicplus-063",
        "at risk: easy (Radiant): pass 1 affordable on 9 turns and playable on 9 over 8 games, never played; pass 2 cleared: 6 plays over 24 games; hard: pass 1 affordable on 11 turns and playable on 11 over 8 games, never played; pass 2 cleared: 83 plays over 536 games",
    ),
    (
        "classicplus-065",
        "at risk: hard: pass 1 affordable on 9 turns and playable on 9 over 8 games, played 1 time(s), mean evaluate change 1.3; pass 2 cleared: 128 plays over 406 games",
    ),
    (
        "classicplus-066",
        "at risk: hard: pass 1 affordable on 4 turns and playable on 4 over 8 games, played 1 time(s), mean evaluate change 3.9; pass 2 cleared: 87 plays over 653 games",
    ),
    (
        "classicplus-078",
        "at risk: hard: pass 1 affordable on 7 turns and playable on 7 over 8 games, played 1 time(s), mean evaluate change -19.9; pass 2 cleared: 97 plays over 540 games",
    ),
    (
        "core-001",
        "at risk: easy: pass 1 affordable on 23 turns over 8 games, never played",
    ),
    (
        "core-005",
        "at risk: hard: pass 1 affordable on 11 turns over 8 games, played 1 time(s), mean evaluate change 2.0",
    ),
    (
        "core-006",
        "at risk: easy: pass 1 affordable on 8 turns and playable on 8 over 8 games, never played; pass 2 cleared: 75 plays over 295 games; hard: pass 1 affordable on 8 turns and playable on 8 over 8 games, played 1 time(s), mean evaluate change 1.5; pass 2 cleared: 73 plays over 399 games",
    ),
    (
        "core-007",
        "at risk: easy: pass 1 affordable on 6 turns and playable on 4 over 8 games, played 1 time(s), mean evaluate change 1.4; pass 2 cleared: 200 plays over 598 games; easy (Radiant): pass 1 affordable on 3 turns and playable on 3 over 8 games, played 1 time(s), mean evaluate change 1.5; pass 2 cleared: 7 plays over 24 games",
    ),
    (
        "core-016",
        "at risk: easy: pass 1 affordable on 4 turns over 8 games, played 1 time(s), mean evaluate change 999883.7",
    ),
    (
        "core-017",
        "at risk: hard: pass 1 affordable on 16 turns over 8 games, played 1 time(s), mean evaluate change 34.1",
    ),
    (
        "core-026",
        "at risk: hard: pass 1 affordable on 16 turns over 8 games, never played",
    ),
    (
        "core-034",
        "at risk: hard: pass 1 affordable on 5 turns over 8 games, played 1 time(s), mean evaluate change 19.3",
    ),
    (
        "core-048",
        "at risk: hard: pass 1 affordable on 7 turns and playable on 7 over 8 games, never played; pass 2 cleared: 60 plays over 297 games",
    ),
    (
        "core-057",
        "at risk: hard: pass 1 affordable on 5 turns and playable on 5 over 8 games, played 1 time(s), mean evaluate change 3.2; pass 2 cleared: 81 plays over 491 games",
    ),
    (
        "core-059",
        "at risk: easy: pass 1 affordable on 3 turns and playable on 3 over 8 games, played 1 time(s), mean evaluate change 1.5; pass 2 cleared: 92 plays over 292 games; hard (Radiant): pass 1 affordable on 10 turns and playable on 10 over 8 games, played 1 time(s), mean evaluate change 1.0; pass 2 cleared: 3 plays over 24 games",
    ),
    (
        "core-078",
        "at risk: hard (Radiant): pass 1 affordable on 6 turns and playable on 6 over 8 games, played 1 time(s), mean evaluate change -2.7; pass 2 cleared: 3 plays over 24 games",
    ),
    (
        "core-083",
        "at risk: hard: pass 1 affordable on 21 turns over 8 games, never played",
    ),
    (
        "core-086",
        "at risk: hard: pass 1 affordable on 8 turns over 8 games, never played",
    ),
    (
        "core-087",
        "at risk: easy: pass 1 affordable on 9 turns and playable on 9 over 8 games, played 1 time(s), mean evaluate change 85.6; pass 2 cleared: 82 plays over 208 games; hard: pass 1 affordable on 11 turns and playable on 11 over 8 games, never played; pass 2 cleared: 36 plays over 424 games; hard (Radiant): pass 1 affordable on 6 turns and playable on 6 over 8 games, played 1 time(s), mean evaluate change 41.3; pass 2 affordable on 37 turns and playable on 37 over 24 games, played 1 time(s), mean evaluate change 11.8",
    ),
    (
        "core-090",
        "at risk: hard: pass 1 affordable on 12 turns over 8 games, played 1 time(s), mean evaluate change -1.6",
    ),
    (
        "core-092",
        "at risk: hard: pass 1 affordable on 3 turns over 8 games, played 1 time(s), mean evaluate change 13.9",
    ),
    (
        "core-094",
        "at risk: hard: pass 1 affordable on 7 turns and playable on 7 over 8 games, never played; pass 2 cleared: 20 plays over 435 games; hard (Radiant): pass 1 affordable on 9 turns and playable on 9 over 8 games, never played; pass 2 affordable on 27 turns and playable on 27 over 24 games, played 1 time(s), mean evaluate change -2.0",
    ),
    (
        "core-099",
        "at risk: easy: pass 1 affordable on 4 turns and playable on 4 over 8 games, played 1 time(s), mean evaluate change -2.2; pass 2 cleared: 68 plays over 225 games; hard: pass 1 affordable on 15 turns and playable on 15 over 8 games, never played; pass 2 cleared: 61 plays over 434 games",
    ),
    (
        "felinorsvshumans-003",
        "at risk: easy: pass 1 affordable on 11 turns and playable on 11 over 8 games, never played; pass 2 affordable on 723 turns and playable on 723 over 416 games, played 60 time(s), mean evaluate change -0.0, lost the game on 1 play(s)",
    ),
    (
        "felinorsvshumans-004",
        "at risk: hard: pass 1 affordable on 9 turns and playable on 9 over 8 games, played 1 time(s), mean evaluate change 16.1",
    ),
    (
        "felinorsvshumans-006",
        "at risk: hard: pass 1 affordable on 5 turns and playable on 4 over 8 games, never played; pass 2 cleared: 100 plays over 778 games; hard (Radiant): pass 1 affordable on 14 turns and playable on 13 over 8 games, played 1 time(s), mean evaluate change 6.5; pass 2 cleared: 4 plays over 24 games",
    ),
    (
        "felinorsvshumans-008",
        "at risk: easy: pass 1 affordable on 8 turns and playable on 8 over 8 games, played 1 time(s), mean evaluate change -3.8",
    ),
    (
        "felinorsvshumans-009",
        "at risk: hard: pass 1 affordable on 7 turns and playable on 7 over 8 games, played 1 time(s), mean evaluate change 1.3; pass 2 cleared: 90 plays over 307 games",
    ),
    (
        "felinorsvshumans-016",
        "at risk: hard: pass 1 affordable on 3 turns and playable on 3 over 8 games, played 1 time(s), mean evaluate change 0.1; pass 2 cleared: 73 plays over 305 games; hard (Radiant): pass 1 affordable on 9 turns and playable on 9 over 8 games, played 1 time(s), mean evaluate change -0.2; pass 2 cleared: 10 plays over 24 games",
    ),
    (
        "felinorsvshumans-019",
        "at risk: hard: pass 1 affordable on 14 turns and playable on 12 over 8 games, played 1 time(s), mean evaluate change 0.5; pass 2 cleared: 95 plays over 378 games",
    ),
    (
        "felinorsvshumans-020",
        "at risk: hard (Radiant): pass 1 affordable on 9 turns and playable on 9 over 8 games, played 1 time(s), mean evaluate change 1.0; pass 2 cleared: 2 plays over 24 games",
    ),
    (
        "felinorsvshumans-024",
        "at risk: hard: pass 1 affordable on 4 turns and playable on 4 over 8 games, never played",
    ),
    (
        "felinorsvshumans-025",
        "at risk: hard (Radiant): pass 1 affordable on 8 turns and playable on 8 over 8 games, played 1 time(s), mean evaluate change -4.6; pass 2 cleared: 5 plays over 24 games",
    ),
    (
        "felinorsvshumans-027",
        "at risk: easy: pass 1 affordable on 12 turns and playable on 12 over 8 games, played 1 time(s), mean evaluate change 0.3; pass 2 cleared: 151 plays over 395 games",
    ),
    (
        "felinorsvshumans-030",
        "at risk: easy: pass 1 affordable on 3 turns and playable on 3 over 8 games, played 1 time(s), mean evaluate change 40.4",
    ),
    (
        "felinorsvshumans-032",
        "at risk: hard: pass 1 affordable on 8 turns and playable on 8 over 8 games, played 1 time(s), mean evaluate change 1.5; pass 2 cleared: 106 plays over 415 games",
    ),
    (
        "felinorsvshumans-036",
        "at risk: hard: pass 1 affordable on 22 turns and playable on 21 over 8 games, played 1 time(s), mean evaluate change 1.5; pass 2 cleared: 67 plays over 412 games",
    ),
    (
        "felinorsvshumans-038",
        "at risk: easy (Radiant): pass 1 affordable on 4 turns and playable on 4 over 8 games, played 1 time(s), mean evaluate change -2.3; hard (Radiant): pass 1 affordable on 4 turns and playable on 4 over 8 games, played 1 time(s), mean evaluate change -2.3",
    ),
    (
        "felinorsvshumans-039",
        "at risk: hard (Radiant): pass 1 affordable on 9 turns and playable on 6 over 8 games, played 1 time(s), mean evaluate change 23.3; pass 2 cleared: 10 plays over 24 games",
    ),
    (
        "felinorsvshumans-051",
        "at risk: easy (Radiant): pass 1 affordable on 22 turns and playable on 22 over 8 games, played 1 time(s), mean evaluate change 8.7",
    ),
    (
        "felinorsvshumans-052",
        "at risk: hard: pass 1 affordable on 9 turns and playable on 8 over 8 games, played 1 time(s), mean evaluate change 7.8; hard (Radiant): pass 1 affordable on 12 turns and playable on 8 over 8 games, played 1 time(s), mean evaluate change 11.1",
    ),
    (
        "felinorsvshumans-057",
        "at risk: hard (Radiant): pass 1 affordable on 4 turns and playable on 4 over 8 games, played 1 time(s), mean evaluate change 3.3",
    ),
    (
        "felinorsvshumans-059",
        "at risk: hard: pass 1 affordable on 6 turns and playable on 4 over 8 games, never played",
    ),
    (
        "felinorsvshumans-060",
        "at risk: hard: pass 1 affordable on 8 turns and playable on 7 over 8 games, played 1 time(s), mean evaluate change 8.9",
    ),
    (
        "felinorsvshumans-062",
        "at risk: easy: pass 1 affordable on 20 turns and playable on 19 over 8 games, played 1 time(s), mean evaluate change 1.7; hard: pass 1 affordable on 14 turns and playable on 14 over 8 games, played 1 time(s), mean evaluate change 35.5",
    ),
    (
        "felinorsvshumans-063",
        "at risk: hard: pass 1 affordable on 10 turns and playable on 5 over 8 games, played 1 time(s), mean evaluate change 40.1",
    ),
    (
        "felinorsvshumans-064",
        "at risk: easy: pass 1 affordable on 5 turns and playable on 3 over 8 games, played 1 time(s), mean evaluate change 7.5; pass 2 cleared: 207 plays over 552 games",
    ),
    (
        "felinorsvshumans-071",
        "at risk: easy: pass 1 affordable on 8 turns and playable on 8 over 8 games, played 1 time(s), mean evaluate change 4.5; hard: pass 1 affordable on 4 turns and playable on 3 over 8 games, never played; pass 2 affordable on 36 turns and playable on 32 over 24 games, played 1 time(s), mean evaluate change 9.5",
    ),
    (
        "felinorsvshumans-073",
        "at risk: easy: pass 1 affordable on 10 turns and playable on 7 over 8 games, never played",
    ),
    (
        "felinorsvshumans-075",
        "at risk: hard: pass 1 affordable on 3 turns and playable on 3 over 8 games, played 1 time(s), mean evaluate change 10.9; pass 2 cleared: 250 plays over 750 games",
    ),
    (
        "felinorsvshumans-076",
        "at risk: hard: pass 1 affordable on 6 turns and playable on 6 over 8 games, played 1 time(s), mean evaluate change 14.9",
    ),
    (
        "felinorsvshumans-079",
        "at risk: easy (Radiant): pass 1 affordable on 3 turns and playable on 3 over 8 games, played 1 time(s), mean evaluate change 9.3; hard: pass 1 affordable on 18 turns and playable on 15 over 8 games, never played",
    ),
    (
        "felinorsvshumans-087",
        "at risk: easy (Radiant): pass 1 affordable on 9 turns and playable on 9 over 8 games, played 1 time(s), mean evaluate change -0.3; pass 2 cleared: 5 plays over 24 games; hard: pass 1 affordable on 10 turns and playable on 10 over 8 games, played 1 time(s), mean evaluate change -1.6; pass 2 cleared: 54 plays over 525 games; hard (Radiant): pass 1 affordable on 4 turns and playable on 4 over 8 games, played 1 time(s), mean evaluate change 5.0; pass 2 cleared: 6 plays over 24 games",
    ),
    (
        "felinorsvshumans-090",
        "at risk: hard: pass 1 affordable on 4 turns and playable on 4 over 8 games, never played; hard (Radiant): pass 1 affordable on 8 turns and playable on 5 over 8 games, played 1 time(s), mean evaluate change 30.8",
    ),
    (
        "felinorsvshumans-092",
        "at risk: easy: pass 1 affordable on 18 turns and playable on 17 over 8 games, played 1 time(s), mean evaluate change 21.5; pass 2 cleared: 88 plays over 341 games; hard: pass 1 affordable on 16 turns and playable on 16 over 8 games, never played; pass 2 cleared: 47 plays over 496 games",
    ),
    (
        "felinorsvshumans-093",
        "at risk: hard (Radiant): pass 1 affordable on 4 turns and playable on 3 over 8 games, played 1 time(s), mean evaluate change 44.0",
    ),
    (
        "felinorsvshumans-094",
        "at risk: hard: pass 1 affordable on 3 turns and playable on 3 over 8 games, played 1 time(s), mean evaluate change 8.2; hard (Radiant): pass 1 affordable on 9 turns and playable on 5 over 8 games, never played",
    ),
    (
        "felinorsvshumans-098",
        "at risk: hard: pass 1 affordable on 6 turns and playable on 3 over 8 games, never played",
    ),
    (
        "felinorsvshumans-099",
        "at risk: easy: pass 1 affordable on 3 turns and playable on 3 over 8 games, played 1 time(s), mean evaluate change 2.4; pass 2 cleared: 133 plays over 629 games; easy (Radiant): pass 1 affordable on 15 turns and playable on 14 over 8 games, played 1 time(s), mean evaluate change 9.0; pass 2 cleared: 4 plays over 24 games; hard: pass 1 affordable on 6 turns and playable on 5 over 8 games, never played; pass 2 cleared: 52 plays over 780 games; hard (Radiant): pass 2 affordable on 33 turns and playable on 17 over 24 games, played 1 time(s), mean evaluate change 3.9",
    ),
    (
        "felinorsvshumans-100",
        "at risk: easy: pass 1 affordable on 4 turns and playable on 4 over 8 games, played 1 time(s), mean evaluate change 26.7; hard: pass 1 affordable on 8 turns and playable on 8 over 8 games, played 1 time(s), mean evaluate change -2.2; pass 2 affordable on 18 turns and playable on 18 over 24 games, played 5 time(s), mean evaluate change -24.6; hard (Radiant): pass 1 affordable on 8 turns and playable on 8 over 8 games, played 3 time(s), mean evaluate change -42.3",
    ),
    (
        "felinorsvshumans-102",
        "at risk: hard: pass 1 affordable on 13 turns and playable on 8 over 8 games, played 1 time(s), mean evaluate change 6.1",
    ),
    (
        "felinorsvshumans-104",
        "at risk: hard: pass 1 affordable on 12 turns and playable on 12 over 8 games, played 1 time(s), mean evaluate change 16.6; hard (Radiant): pass 1 affordable on 24 turns and playable on 24 over 8 games, never played",
    ),
    (
        "felinorsvshumans-121",
        "at risk: easy: pass 1 affordable on 5 turns and playable on 5 over 8 games, never played; pass 2 cleared: 210 plays over 576 games",
    ),
    (
        "felinorsvshumans-123",
        "at risk: hard: pass 1 affordable on 8 turns and playable on 8 over 8 games, played 1 time(s), mean evaluate change -1.3; pass 2 cleared: 70 plays over 322 games",
    ),
    (
        "felinorsvshumans-128",
        "at risk: hard: pass 1 affordable on 6 turns and playable on 6 over 8 games, played 1 time(s), mean evaluate change 1.7; pass 2 cleared: 82 plays over 334 games",
    ),
    (
        "felinorsvshumans-131",
        "at risk: easy: pass 1 affordable on 10 turns and playable on 10 over 8 games, played 1 time(s), mean evaluate change -1.3; pass 2 cleared: 92 plays over 299 games; hard: pass 1 affordable on 7 turns and playable on 7 over 8 games, played 1 time(s), mean evaluate change -1.3; pass 2 cleared: 81 plays over 343 games; hard (Radiant): pass 1 affordable on 10 turns and playable on 10 over 8 games, played 1 time(s), mean evaluate change -1.8; pass 2 cleared: 7 plays over 24 games",
    ),
    (
        "felinorsvshumans-138",
        "at risk: easy: pass 1 affordable on 12 turns and playable on 10 over 8 games, never played; pass 2 cleared: 48 plays over 284 games; easy (Radiant): pass 1 affordable on 4 turns and playable on 4 over 8 games, played 1 time(s), mean evaluate change 1.0; pass 2 cleared: 6 plays over 24 games; hard: pass 1 affordable on 18 turns and playable on 17 over 8 games, never played; pass 2 cleared: 41 plays over 415 games",
    ),
    (
        "felinorsvshumans-140",
        "at risk: hard: pass 1 affordable on 11 turns and playable on 8 over 8 games, played 1 time(s), mean evaluate change 10.0",
    ),
    (
        "felinorsvshumans-144",
        "at risk: hard (Radiant): pass 1 affordable on 3 turns and playable on 3 over 8 games, never played",
    ),
    (
        "felinorsvshumans-145",
        "at risk: hard: pass 1 affordable on 3 turns and playable on 3 over 8 games, played 1 time(s), mean evaluate change 4.8; hard (Radiant): pass 1 affordable on 9 turns and playable on 7 over 8 games, played 1 time(s), mean evaluate change 6.0",
    ),
    (
        "felinorsvshumans-147",
        "at risk: easy: pass 1 affordable on 13 turns and playable on 13 over 8 games, played 1 time(s), mean evaluate change 8.5; pass 2 cleared: 199 plays over 584 games; hard: pass 1 affordable on 5 turns and playable on 4 over 8 games, played 1 time(s), mean evaluate change 8.5; pass 2 cleared: 180 plays over 809 games",
    ),
    (
        "felinorsvshumans-148",
        "at risk: hard: pass 1 affordable on 20 turns and playable on 20 over 8 games, never played; pass 2 cleared: 86 plays over 411 games",
    ),
    (
        "felinorsvshumans-150",
        "at risk: easy: pass 1 affordable on 5 turns and playable on 3 over 8 games, played 1 time(s), mean evaluate change -1.6",
    ),
    (
        "felinorsvshumans-152",
        "at risk: easy: pass 1 affordable on 12 turns and playable on 9 over 8 games, played 1 time(s), mean evaluate change 5.5; pass 2 cleared: 98 plays over 587 games; easy (Radiant): pass 1 affordable on 19 turns and playable on 17 over 8 games, played 1 time(s), mean evaluate change 7.7; pass 2 cleared: 6 plays over 24 games; hard: pass 1 affordable on 11 turns and playable on 11 over 8 games, played 1 time(s), mean evaluate change 5.0; pass 2 cleared: 56 plays over 894 games; hard (Radiant): pass 1 affordable on 6 turns and playable on 6 over 8 games, never played; pass 2 cleared: 4 plays over 24 games",
    ),
    (
        "felinorsvshumans-154",
        "at risk: easy: pass 1 affordable on 5 turns and playable on 5 over 8 games, played 1 time(s), mean evaluate change -0.1",
    ),
    (
        "felinorsvshumans-157",
        "at risk: easy (Radiant): pass 1 affordable on 3 turns and playable on 3 over 8 games, played 1 time(s), mean evaluate change -0.6",
    ),
    (
        "felinorsvshumans-159",
        "at risk: hard: pass 1 affordable on 25 turns and playable on 25 over 8 games, played 1 time(s), mean evaluate change 1.5; pass 2 cleared: 95 plays over 426 games",
    ),
    (
        "felinorsvshumans-162",
        "at risk: hard: pass 1 affordable on 5 turns and playable on 4 over 8 games, played 1 time(s), mean evaluate change 9.2",
    ),
    (
        "felinorsvshumans-164",
        "at risk: easy: pass 1 affordable on 3 turns and playable on 3 over 8 games, never played; pass 2 cleared: 83 plays over 280 games; easy (Radiant): pass 1 affordable on 7 turns and playable on 7 over 8 games, played 1 time(s), mean evaluate change -0.6; pass 2 cleared: 7 plays over 24 games; hard (Radiant): pass 1 affordable on 12 turns and playable on 12 over 8 games, played 1 time(s), mean evaluate change 1.0; pass 2 cleared: 5 plays over 24 games",
    ),
    (
        "felinorsvshumans-167",
        "at risk: easy: pass 1 affordable on 5 turns and playable on 4 over 8 games, played 1 time(s), mean evaluate change 9.8; hard: pass 1 affordable on 8 turns and playable on 6 over 8 games, played 1 time(s), mean evaluate change 9.5; hard (Radiant): pass 1 affordable on 4 turns and playable on 4 over 8 games, played 1 time(s), mean evaluate change 45.6",
    ),
    (
        "felinorsvshumans-169",
        "at risk: easy: pass 1 affordable on 9 turns and playable on 9 over 8 games, played 1 time(s), mean evaluate change 7.8; hard: pass 1 affordable on 17 turns and playable on 17 over 8 games, played 1 time(s), mean evaluate change 27.6; pass 2 affordable on 42 turns and playable on 42 over 24 games, played 1 time(s), mean evaluate change 193.4",
    ),
    (
        "felinorsvshumans-170",
        "at risk: hard: pass 1 affordable on 5 turns and playable on 3 over 8 games, never played; hard (Radiant): pass 1 affordable on 5 turns and playable on 4 over 8 games, played 1 time(s), mean evaluate change 12.2",
    ),
    (
        "felinorsvshumans-172",
        "at risk: easy: pass 1 affordable on 10 turns and playable on 8 over 8 games, played 1 time(s), mean evaluate change 3.5; hard: pass 1 affordable on 14 turns and playable on 14 over 8 games, never played; hard (Radiant): pass 1 affordable on 4 turns and playable on 4 over 8 games, played 1 time(s), mean evaluate change 4.2",
    ),
    (
        "felinorsvshumans-174",
        "at risk: hard: pass 1 affordable on 7 turns and playable on 4 over 8 games, played 1 time(s), mean evaluate change 12.2",
    ),
    (
        "felinorsvshumans-178",
        "at risk: hard: pass 1 affordable on 14 turns and playable on 14 over 8 games, never played; hard (Radiant): pass 1 affordable on 15 turns and playable on 15 over 8 games, played 1 time(s), mean evaluate change 7.1",
    ),
    (
        "felinorsvshumans-179",
        "at risk: easy: pass 1 affordable on 3 turns and playable on 3 over 8 games, played 1 time(s), mean evaluate change 12.6; hard: pass 1 affordable on 10 turns and playable on 10 over 8 games, never played",
    ),
    (
        "felinorsvshumans-180",
        "at risk: easy (Radiant): pass 1 affordable on 5 turns and playable on 5 over 8 games, played 1 time(s), mean evaluate change 34.8; pass 2 cleared: 11 plays over 24 games; hard: pass 1 affordable on 9 turns and playable on 9 over 8 games, played 1 time(s), mean evaluate change 35.2; pass 2 cleared: 95 plays over 536 games",
    ),
    (
        "felinorsvshumans-186",
        "at risk: hard: pass 1 affordable on 10 turns and playable on 8 over 8 games, played 1 time(s), mean evaluate change 2.5; pass 2 cleared: 79 plays over 399 games",
    ),
    (
        "felinorsvshumans-187",
        "at risk: easy (Radiant): pass 1 affordable on 6 turns and playable on 6 over 8 games, never played; pass 2 cleared: 10 plays over 24 games",
    ),
    (
        "felinorsvshumans-188",
        "at risk: easy: pass 1 affordable on 14 turns and playable on 14 over 8 games, never played; pass 2 cleared: 37 plays over 201 games; easy (Radiant): pass 1 affordable on 10 turns and playable on 10 over 8 games, played 1 time(s), mean evaluate change 9.8; pass 2 cleared: 6 plays over 24 games; hard: pass 1 affordable on 5 turns and playable on 5 over 8 games, never played; pass 2 cleared: 39 plays over 392 games",
    ),
    (
        "felinorsvshumans-189",
        "at risk: easy (Radiant): pass 1 affordable on 4 turns and playable on 3 over 8 games, played 1 time(s), mean evaluate change 10.5; hard: pass 1 affordable on 10 turns and playable on 9 over 8 games, never played; hard (Radiant): pass 1 affordable on 4 turns and playable on 4 over 8 games, played 1 time(s), mean evaluate change 14.5",
    ),
    (
        "felinorsvshumans-190",
        "at risk: easy: pass 1 affordable on 16 turns and playable on 15 over 8 games, played 1 time(s), mean evaluate change 5.2; pass 2 affordable on 15 turns and playable on 12 over 24 games, played 1 time(s), mean evaluate change 30.5; hard: pass 1 affordable on 13 turns and playable on 10 over 8 games, never played; pass 2 affordable on 52 turns and playable on 37 over 24 games, played 1 time(s), mean evaluate change 4.0",
    ),
    (
        "felinorsvshumans-193",
        "at risk: easy: pass 1 affordable on 3 turns and playable on 3 over 8 games, played 1 time(s), mean evaluate change 33.8",
    ),
    (
        "felinorsvshumans-194",
        "at risk: hard: pass 1 affordable on 7 turns and playable on 6 over 8 games, played 1 time(s), mean evaluate change 13.2",
    ),
    (
        "felinorsvshumans-197",
        "at risk: easy (Radiant): pass 1 affordable on 10 turns and playable on 7 over 8 games, never played; pass 2 affordable on 19 turns and playable on 16 over 24 games, played 1 time(s), mean evaluate change -2.7; hard: pass 1 affordable on 15 turns and playable on 12 over 8 games, played 1 time(s), mean evaluate change 2.2; hard (Radiant): pass 1 affordable on 5 turns and playable on 5 over 8 games, never played",
    ),
    (
        "meditative-006",
        "at risk: easy (Radiant): pass 2 affordable on 41 turns and playable on 41 over 24 games, played 7 time(s), mean evaluate change -41.5; hard (Radiant): pass 1 affordable on 4 turns and playable on 4 over 8 games, played 4 time(s), mean evaluate change -28.6; pass 2 cleared: 5 plays over 24 games",
    ),
    (
        "meditative-011",
        "at risk: hard: pass 1 affordable on 11 turns and playable on 11 over 8 games, never played; pass 2 cleared: 27 plays over 415 games; hard (Radiant): pass 1 affordable on 3 turns and playable on 3 over 8 games, never played; pass 2 cleared: 5 plays over 24 games",
    ),
    (
        "meditative-016",
        "at risk: easy: pass 1 affordable on 8 turns and playable on 5 over 8 games, played 1 time(s), mean evaluate change 4.1; pass 2 cleared: 224 plays over 571 games; hard: pass 1 affordable on 10 turns and playable on 7 over 8 games, played 1 time(s), mean evaluate change 4.1; pass 2 cleared: 177 plays over 808 games",
    ),
    (
        "meditative-022",
        "at risk: easy: pass 1 affordable on 16 turns and playable on 16 over 8 games, never played; pass 2 cleared: 66 plays over 275 games; easy (Radiant): pass 1 affordable on 12 turns and playable on 12 over 8 games, played 1 time(s), mean evaluate change -3.7; pass 2 cleared: 4 plays over 24 games",
    ),
    (
        "meditative-045",
        "at risk: hard (Radiant): pass 1 affordable on 3 turns and playable on 3 over 8 games, played 1 time(s), mean evaluate change 4.6; pass 2 cleared: 10 plays over 24 games",
    ),
    (
        "meditative-051",
        "at risk: hard (Radiant): pass 1 affordable on 3 turns and playable on 3 over 8 games, played 1 time(s), mean evaluate change 33.8; pass 2 cleared: 6 plays over 24 games",
    ),
    (
        "meditative-055",
        "at risk: hard: pass 1 affordable on 14 turns over 8 games, never played",
    ),
    (
        "meditative-060",
        "at risk: easy: pass 1 affordable on 9 turns and playable on 5 over 8 games, played 1 time(s), mean evaluate change 2.0; pass 2 cleared: 130 plays over 337 games",
    ),
    (
        "meditative-067",
        "at risk: hard: pass 1 affordable on 4 turns and playable on 4 over 8 games, played 1 time(s), mean evaluate change 1.4; pass 2 cleared: 216 plays over 704 games",
    ),
    (
        "meditative-068",
        "at risk: hard: pass 1 affordable on 3 turns and playable on 3 over 8 games, never played; pass 2 cleared: 127 plays over 337 games",
    ),
    (
        "meditative-069",
        "at risk: easy: pass 1 affordable on 4 turns over 8 games, played 1 time(s), mean evaluate change 8.6; hard: pass 1 affordable on 6 turns over 8 games, played 1 time(s), mean evaluate change 6.6",
    ),
    (
        "meditative-075",
        "at risk: easy: pass 1 affordable on 4 turns and playable on 4 over 8 games, never played; pass 2 cleared: 50 plays over 216 games; hard: pass 1 affordable on 10 turns and playable on 9 over 8 games, played 1 time(s), mean evaluate change 1.0; pass 2 cleared: 88 plays over 421 games; hard (Radiant): pass 1 affordable on 11 turns and playable on 11 over 8 games, played 1 time(s), mean evaluate change 2.0; pass 2 cleared: 5 plays over 24 games",
    ),
    (
        "meditative-080",
        "at risk: hard: pass 1 affordable on 5 turns and playable on 5 over 8 games, played 1 time(s), mean evaluate change 1.5; pass 2 cleared: 110 plays over 410 games; hard (Radiant): pass 1 affordable on 3 turns and playable on 3 over 8 games, played 1 time(s), mean evaluate change 1.0; pass 2 cleared: 2 plays over 24 games",
    ),
    (
        "meditative-098",
        "at risk: hard: pass 1 affordable on 5 turns and playable on 4 over 8 games, never played; pass 2 cleared: 48 plays over 321 games",
    ),
    (
        "meditative-099",
        "at risk: hard: pass 1 affordable on 6 turns and playable on 6 over 8 games, never played; pass 2 cleared: 68 plays over 388 games",
    ),
    (
        "meditativeplus-004",
        "at risk: easy: pass 1 affordable on 10 turns and playable on 10 over 8 games, never played; pass 2 cleared: 111 plays over 368 games; hard (Radiant): pass 1 affordable on 15 turns and playable on 15 over 8 games, played 1 time(s), mean evaluate change -2.7; pass 2 cleared: 5 plays over 24 games",
    ),
    (
        "meditativeplus-005",
        "at risk: easy: pass 1 affordable on 7 turns over 8 games, played 1 time(s), mean evaluate change 2.0",
    ),
    (
        "meditativeplus-014",
        "at risk: hard: pass 1 affordable on 9 turns over 8 games, played 1 time(s), mean evaluate change 1.3",
    ),
    (
        "meditativeplus-020",
        "at risk: easy: pass 1 affordable on 33 turns over 8 games, never played; hard: pass 1 affordable on 15 turns over 8 games, never played",
    ),
    (
        "meditativeplus-023",
        "at risk: hard: pass 1 affordable on 8 turns over 8 games, never played",
    ),
    (
        "stinkyscape-002",
        "at risk: hard: pass 1 affordable on 7 turns over 8 games, played 1 time(s), mean evaluate change 148.4",
    ),
    (
        "stinkyscape-008",
        "at risk: easy (Radiant): pass 1 affordable on 12 turns and playable on 12 over 8 games, played 1 time(s), mean evaluate change -0.6; pass 2 cleared: 6 plays over 24 games; hard: pass 1 affordable on 6 turns and playable on 6 over 8 games, never played; pass 2 cleared: 83 plays over 388 games",
    ),
    (
        "stinkyscape-010",
        "at risk: hard: pass 1 affordable on 8 turns over 8 games, played 1 time(s), mean evaluate change 2.3",
    ),
    (
        "stinkyscape-011",
        "at risk: easy: pass 1 affordable on 3 turns over 8 games, played 2 time(s), mean evaluate change -71.6",
    ),
    (
        "stinkyscape-017",
        "at risk: easy: pass 1 affordable on 5 turns over 8 games, never played; hard: pass 1 affordable on 12 turns over 8 games, never played",
    ),
    (
        "stinkyscape-019",
        "at risk: easy: pass 1 affordable on 24 turns over 8 games, played 1 time(s), mean evaluate change -2.6; hard: pass 1 affordable on 7 turns over 8 games, never played; pass 2 affordable on 38 turns over 24 games, played 1 time(s), mean evaluate change 0.8",
    ),
    (
        "stinkyscape-024",
        "at risk: easy (Radiant): pass 2 affordable on 29 turns and playable on 29 over 24 games, played 11 time(s), mean evaluate change -39.9; hard (Radiant): pass 1 affordable on 11 turns and playable on 11 over 8 games, played 5 time(s), mean evaluate change -95.0; pass 2 cleared: 12 plays over 24 games",
    ),
    (
        "stinkyscape-032",
        "at risk: hard: pass 1 affordable on 9 turns over 8 games, played 1 time(s), mean evaluate change 100.3",
    ),
    (
        "stinkyscape-036",
        "at risk: hard: pass 1 affordable on 3 turns over 8 games, never played",
    ),
    (
        "stinkyscape-039",
        "at risk: hard: pass 1 affordable on 8 turns and playable on 8 over 8 games, played 1 time(s), mean evaluate change 1.5; pass 2 cleared: 54 plays over 539 games; hard (Radiant): pass 1 affordable on 14 turns and playable on 14 over 8 games, never played; pass 2 cleared: 2 plays over 24 games",
    ),
    (
        "stinkyscape-040",
        "at risk: hard: pass 1 affordable on 24 turns over 8 games, played 1 time(s), mean evaluate change 2.5; pass 2 affordable on 29 turns over 24 games, played 1 time(s), mean evaluate change 3.5",
    ),
    (
        "stinkyscape-049",
        "at risk: hard: pass 1 affordable on 6 turns over 8 games, played 1 time(s), mean evaluate change 17.8",
    ),
    (
        "stinkyscape-052",
        "at risk: hard: pass 1 affordable on 5 turns over 8 games, played 1 time(s), mean evaluate change 2.4",
    ),
    (
        "stinkyscape-055",
        "at risk: easy: pass 1 affordable on 5 turns over 8 games, played 1 time(s), mean evaluate change 4.1; hard: pass 1 affordable on 9 turns over 8 games, played 1 time(s), mean evaluate change 4.1",
    ),
    (
        "stinkyscape-058",
        "at risk: hard: pass 1 affordable on 6 turns over 8 games, played 1 time(s), mean evaluate change 7.4",
    ),
    (
        "stinkyscape-059",
        "at risk: hard: pass 1 affordable on 9 turns over 8 games, played 1 time(s), mean evaluate change 5.8",
    ),
    (
        "stinkyscape-061",
        "at risk: hard: pass 1 affordable on 3 turns over 8 games, played 1 time(s), mean evaluate change 5.8",
    ),
    (
        "stinkyscape-063",
        "at risk: hard: pass 1 affordable on 8 turns over 8 games, played 1 time(s), mean evaluate change 0.7",
    ),
    (
        "stinkyscape-064",
        "at risk: hard: pass 1 affordable on 7 turns over 8 games, played 1 time(s), mean evaluate change 2.4",
    ),
    (
        "stinkyscape-065",
        "at risk: easy: pass 1 affordable on 21 turns over 8 games, played 1 time(s), mean evaluate change 10.1; hard: pass 1 affordable on 4 turns over 8 games, played 1 time(s), mean evaluate change 4.1",
    ),
    (
        "stinkyscape-066",
        "at risk: easy: pass 1 affordable on 6 turns over 8 games, played 1 time(s), mean evaluate change 13.3; hard: pass 1 affordable on 4 turns over 8 games, played 1 time(s), mean evaluate change 5.8",
    ),
    (
        "stinkyscape-071",
        "at risk: hard: pass 1 affordable on 8 turns over 8 games, played 1 time(s), mean evaluate change 21.3",
    ),
    (
        "stinkyscape-074",
        "at risk: easy: pass 1 affordable on 17 turns and playable on 4 over 8 games, played 2 time(s), mean evaluate change -93.4; pass 2 cleared: 89 plays over 401 games; easy (Radiant): pass 1 affordable on 7 turns and playable on 4 over 8 games, played 4 time(s), mean evaluate change -42.6; pass 2 cleared: 4 plays over 24 games; hard: pass 1 affordable on 10 turns and playable on 4 over 8 games, never played; pass 2 cleared: 180 plays over 765 games",
    ),
    (
        "stinkyscape-076",
        "at risk: hard: pass 1 affordable on 6 turns over 8 games, played 1 time(s), mean evaluate change 11.5",
    ),
    (
        "stinkyscape-080",
        "at risk: easy: pass 1 affordable on 14 turns and playable on 5 over 8 games, never played; pass 2 cleared: 58 plays over 465 games; hard: pass 1 affordable on 10 turns and playable on 6 over 8 games, played 1 time(s), mean evaluate change 2.5; pass 2 cleared: 73 plays over 712 games",
    ),
    (
        "stinkyscape-082",
        "at risk: easy: pass 1 affordable on 7 turns and playable on 4 over 8 games, never played; pass 2 cleared: 79 plays over 434 games; hard: pass 1 affordable on 19 turns and playable on 14 over 8 games, never played; pass 2 cleared: 47 plays over 774 games",
    ),
    (
        "stinkyscape-083",
        "at risk: easy (Radiant): pass 1 affordable on 4 turns and playable on 4 over 8 games, played 1 time(s), mean evaluate change 3.7; pass 2 cleared: 9 plays over 24 games; hard: pass 1 affordable on 9 turns and playable on 6 over 8 games, never played; pass 2 cleared: 29 plays over 764 games; hard (Radiant): pass 1 affordable on 6 turns and playable on 5 over 8 games, played 1 time(s), mean evaluate change 6.7; pass 2 affordable on 18 turns and playable on 14 over 24 games, played 1 time(s), mean evaluate change 6.7",
    ),
    (
        "stinkyscape-084",
        "at risk: hard: pass 1 affordable on 7 turns over 8 games, never played",
    ),
    (
        "stinkyscape-085",
        "at risk: hard: pass 1 affordable on 8 turns and playable on 7 over 8 games, played 1 time(s), mean evaluate change 5.8; pass 2 cleared: 129 plays over 729 games",
    ),
    (
        "stinkyscape-086",
        "at risk: easy (Radiant): pass 2 affordable on 38 turns and playable on 3 over 24 games, played 2 time(s), mean evaluate change -74.5",
    ),
    (
        "stinkyscape-087",
        "at risk: hard: pass 1 affordable on 6 turns and playable on 6 over 8 games, played 1 time(s), mean evaluate change 9.2; pass 2 cleared: 106 plays over 890 games; hard (Radiant): pass 1 affordable on 7 turns and playable on 6 over 8 games, never played; pass 2 cleared: 7 plays over 24 games",
    ),
    (
        "stinkyscape-088",
        "at risk: easy: pass 1 affordable on 4 turns over 8 games, played 1 time(s), mean evaluate change 17.4",
    ),
    (
        "stinkyscape-089",
        "at risk: hard: pass 1 affordable on 10 turns and playable on 10 over 8 games, played 1 time(s), mean evaluate change -0.4; pass 2 cleared: 107 plays over 334 games",
    ),
    (
        "stinkyscape-093",
        "at risk: hard: pass 1 affordable on 12 turns over 8 games, played 1 time(s), mean evaluate change 19.9",
    ),
    (
        "stinkyscape-095",
        "at risk: hard: pass 1 affordable on 16 turns over 8 games, never played",
    ),
    (
        "stinkyscape-096",
        "at risk: easy: pass 1 affordable on 15 turns and playable on 13 over 8 games, played 1 time(s), mean evaluate change -21.6; pass 2 cleared: 101 plays over 410 games; hard: pass 1 affordable on 9 turns and playable on 8 over 8 games, played 1 time(s), mean evaluate change 0.3; pass 2 cleared: 129 plays over 759 games",
    ),
    (
        "stinkyscape-104",
        "at risk: hard: pass 1 affordable on 6 turns over 8 games, played 1 time(s), mean evaluate change 4.4",
    ),
    (
        "stinkyscape-109",
        "at risk: easy (Radiant): pass 1 affordable on 8 turns and playable on 4 over 8 games, played 3 time(s), mean evaluate change -23.2; pass 2 cleared: 10 plays over 24 games; hard: pass 1 affordable on 17 turns and playable on 11 over 8 games, played 1 time(s), mean evaluate change 45.1; pass 2 cleared: 178 plays over 962 games",
    ),
    (
        "stinkyscape-114",
        "at risk: hard: pass 1 affordable on 11 turns over 8 games, never played",
    ),
    (
        "stinkyscape-117",
        "at risk: easy: pass 1 affordable on 9 turns over 8 games, never played; hard: pass 1 affordable on 12 turns over 8 games, never played",
    ),
    (
        "stinkyscape-118",
        "at risk: easy: pass 1 affordable on 6 turns over 8 games, played 1 time(s), mean evaluate change 149.7; hard: pass 1 affordable on 8 turns over 8 games, never played",
    ),
    (
        "stinkyscape-119",
        "at risk: easy: pass 1 affordable on 21 turns over 8 games, played 3 time(s), mean evaluate change -33.1; hard: pass 1 affordable on 10 turns over 8 games, played 1 time(s), mean evaluate change 28.2",
    ),
    (
        "stinkyscape-120",
        "at risk: hard: pass 1 affordable on 3 turns over 8 games, never played; pass 2 affordable on 42 turns over 24 games, played 1 time(s), mean evaluate change 10.0",
    ),
    (
        "stinkyscape-121",
        "at risk: hard (Radiant): pass 1 affordable on 9 turns and playable on 9 over 8 games, played 1 time(s), mean evaluate change 1.5; pass 2 cleared: 8 plays over 24 games",
    ),
    (
        "stinkyscape-124",
        "at risk: easy: pass 1 affordable on 11 turns over 8 games, played 1 time(s), mean evaluate change 2.9",
    ),
    (
        "stinkyscape-125",
        "at risk: hard: pass 1 affordable on 10 turns and playable on 10 over 8 games, played 1 time(s), mean evaluate change 1.5; pass 2 cleared: 95 plays over 493 games; hard (Radiant): pass 1 affordable on 8 turns and playable on 8 over 8 games, played 1 time(s), mean evaluate change 1.0; pass 2 cleared: 9 plays over 24 games",
    ),
    (
        "stinkyscape-126",
        "at risk: easy: pass 1 affordable on 14 turns and playable on 14 over 8 games, never played; pass 2 cleared: 94 plays over 345 games",
    ),
    (
        "stinkyscape-127",
        "at risk: easy: pass 1 affordable on 4 turns over 8 games, played 1 time(s), mean evaluate change 16.7",
    ),
    (
        "stinkyscape-128",
        "at risk: hard: pass 1 affordable on 6 turns over 8 games, played 1 time(s), mean evaluate change 14.1",
    ),
    (
        "stinkyscape-130",
        "at risk: easy: pass 1 affordable on 4 turns and playable on 4 over 8 games, played 1 time(s), mean evaluate change -5.3; pass 2 cleared: 151 plays over 395 games",
    ),
    (
        "stinkyscape-132",
        "at risk: hard: pass 1 affordable on 9 turns over 8 games, never played",
    ),
    (
        "stinkyscape-133",
        "at risk: hard: pass 1 affordable on 15 turns over 8 games, never played",
    ),
    (
        "stinkyscape-134",
        "at risk: hard: pass 1 affordable on 10 turns over 8 games, played 1 time(s), mean evaluate change 3.1",
    ),
    (
        "stinkyscape-141",
        "at risk: easy: pass 1 affordable on 20 turns over 8 games, played 1 time(s), mean evaluate change 2.4",
    ),
    (
        "stinkyscape-144",
        "at risk: hard: pass 1 affordable on 7 turns and playable on 7 over 8 games, never played; pass 2 cleared: 99 plays over 336 games",
    ),
    (
        "stinkyscape-145",
        "at risk: easy: pass 1 affordable on 19 turns over 8 games, never played",
    ),
    (
        "stinkyscape-149",
        "at risk: easy: pass 1 affordable on 17 turns and playable on 17 over 8 games, played 1 time(s), mean evaluate change 1.1; pass 2 cleared: 41 plays over 344 games; hard: pass 1 affordable on 5 turns and playable on 5 over 8 games, never played; pass 2 cleared: 36 plays over 547 games; hard (Radiant): pass 1 affordable on 14 turns and playable on 14 over 8 games, played 1 time(s), mean evaluate change 2.1; pass 2 cleared: 7 plays over 24 games",
    ),
    (
        "stinkyscape-151",
        "at risk: hard: pass 1 affordable on 10 turns and playable on 10 over 8 games, never played; pass 2 cleared: 104 plays over 540 games",
    ),
    (
        "stinkyscape-155",
        "at risk: hard: pass 1 affordable on 19 turns and playable on 19 over 8 games, played 1 time(s), mean evaluate change -0.0; pass 2 cleared: 39 plays over 406 games",
    ),
    (
        "stinkyscape-156",
        "at risk: hard: pass 1 affordable on 6 turns and playable on 6 over 8 games, played 1 time(s), mean evaluate change 0.0; pass 2 cleared: 78 plays over 302 games",
    ),
    (
        "stinkyscape-157",
        "at risk: easy: pass 1 affordable on 7 turns and playable on 7 over 8 games, played 1 time(s), mean evaluate change 0.6; pass 2 cleared: 93 plays over 297 games; hard (Radiant): pass 1 affordable on 5 turns and playable on 5 over 8 games, played 1 time(s), mean evaluate change -1.5; pass 2 affordable on 29 turns and playable on 29 over 24 games, played 1 time(s), mean evaluate change 2.6",
    ),
    (
        "stinkyscape-158",
        "at risk: hard: pass 1 affordable on 3 turns over 8 games, played 1 time(s), mean evaluate change 23.4",
    ),
    (
        "stinkyscape-159",
        "at risk: easy: pass 1 affordable on 6 turns over 8 games, played 1 time(s), mean evaluate change 5.7; hard: pass 1 affordable on 4 turns over 8 games, never played",
    ),
    (
        "stinkyscape-161",
        "at risk: hard: pass 1 affordable on 9 turns over 8 games, never played",
    ),
    (
        "stinkyscape-162",
        "at risk: hard: pass 1 affordable on 10 turns over 8 games, never played",
    ),
    (
        "stinkyscape-171",
        "at risk: easy: pass 1 affordable on 13 turns and playable on 13 over 8 games, played 1 time(s), mean evaluate change 6.1; pass 2 cleared: 144 plays over 615 games; hard: pass 1 affordable on 20 turns and playable on 16 over 8 games, played 1 time(s), mean evaluate change 6.1; pass 2 cleared: 84 plays over 862 games",
    ),
    (
        "stinkyscape-172",
        "at risk: easy: pass 1 affordable on 11 turns and playable on 8 over 8 games, never played; pass 2 cleared: 78 plays over 413 games; hard: pass 1 affordable on 20 turns and playable on 15 over 8 games, never played; pass 2 cleared: 54 plays over 794 games; hard (Radiant): pass 1 affordable on 11 turns and playable on 6 over 8 games, never played; pass 2 cleared: 3 plays over 24 games",
    ),
    (
        "stinkyscape-173",
        "at risk: easy (Radiant): pass 1 affordable on 8 turns and playable on 6 over 8 games, played 1 time(s), mean evaluate change 9.9; pass 2 cleared: 5 plays over 24 games",
    ),
    (
        "stinkyscape-174",
        "at risk: easy: pass 1 affordable on 5 turns and playable on 5 over 8 games, played 1 time(s), mean evaluate change 2.5; pass 2 cleared: 55 plays over 207 games",
    ),
    (
        "stinkyscape-175",
        "at risk: hard: pass 1 affordable on 9 turns over 8 games, played 1 time(s), mean evaluate change 3.1",
    ),
    (
        "stinkyscapeplus-001",
        "at risk: hard: pass 1 affordable on 11 turns and playable on 11 over 8 games, played 1 time(s), mean evaluate change 5.8",
    ),
    (
        "stinkyscapeplus-005",
        "at risk: hard: pass 1 affordable on 12 turns and playable on 10 over 8 games, played 1 time(s), mean evaluate change 3.1; pass 2 cleared: 183 plays over 883 games",
    ),
    (
        "stinkyscapeplus-008",
        "at risk: hard: pass 1 affordable on 5 turns and playable on 5 over 8 games, played 1 time(s), mean evaluate change -0.1",
    ),
    (
        "stinkyscapeplus-009",
        "at risk: hard: pass 1 affordable on 7 turns and playable on 7 over 8 games, never played",
    ),
    (
        "stinkyscapeplus-013",
        "at risk: hard: pass 1 affordable on 3 turns and playable on 3 over 8 games, played 1 time(s), mean evaluate change 2.8",
    ),
    (
        "stinkyscapeplus-015",
        "at risk: hard: pass 1 affordable on 7 turns and playable on 7 over 8 games, never played",
    ),
    (
        "stinkyscapeplus-023",
        "at risk: hard: pass 1 affordable on 22 turns and playable on 22 over 8 games, played 1 time(s), mean evaluate change 0.1",
    ),
    (
        "stinkyscapeplus-026",
        "at risk: easy: pass 1 affordable on 8 turns and playable on 8 over 8 games, played 1 time(s), mean evaluate change 4.7",
    ),
    (
        "stinkyscapeplus-032",
        "at risk: hard (Radiant): pass 1 affordable on 3 turns and playable on 3 over 8 games, played 1 time(s), mean evaluate change 26.1; pass 2 cleared: 12 plays over 24 games",
    ),
    (
        "stinkyscapeplus-033",
        "at risk: easy: pass 1 affordable on 4 turns and playable on 4 over 8 games, played 1 time(s), mean evaluate change 12.9; hard: pass 1 affordable on 8 turns and playable on 5 over 8 games, never played",
    ),
    (
        "stinkyscapeplus-038",
        "at risk: easy: pass 1 affordable on 6 turns and playable on 5 over 8 games, played 1 time(s), mean evaluate change 3.4",
    ),
    (
        "stinkyscapeplus-041",
        "at risk: easy: pass 1 affordable on 6 turns and playable on 6 over 8 games, played 1 time(s), mean evaluate change 4.4; pass 2 cleared: 118 plays over 349 games",
    ),
    (
        "stinkyscapeplus-043",
        "at risk: easy (Radiant): pass 1 affordable on 11 turns and playable on 11 over 8 games, played 1 time(s), mean evaluate change 1.0; pass 2 cleared: 9 plays over 24 games; hard: pass 1 affordable on 3 turns and playable on 3 over 8 games, played 1 time(s), mean evaluate change 1.5; pass 2 cleared: 71 plays over 447 games",
    ),
    (
        "stinkyscapeplus-046",
        "at risk: hard: pass 1 affordable on 4 turns and playable on 4 over 8 games, played 1 time(s), mean evaluate change 0.0",
    ),
    (
        "stinkyscapeplus-049",
        "at risk: easy: pass 1 affordable on 24 turns and playable on 24 over 8 games, played 1 time(s), mean evaluate change 1.0",
    ),
    (
        "stinkyscapeplus-050",
        "at risk: hard: pass 1 affordable on 10 turns and playable on 10 over 8 games, played 1 time(s), mean evaluate change -0.8",
    ),
    (
        "stinkyscapeplus-054",
        "at risk: hard: pass 1 affordable on 10 turns and playable on 10 over 8 games, played 1 time(s), mean evaluate change 1.5; pass 2 cleared: 83 plays over 438 games",
    ),
    (
        "stinkyscapeplus-056",
        "at risk: easy: pass 1 affordable on 14 turns and playable on 7 over 8 games, played 1 time(s), mean evaluate change 4.7; pass 2 cleared: 58 plays over 392 games; easy (Radiant): pass 1 affordable on 4 turns and playable on 3 over 8 games, played 1 time(s), mean evaluate change 2.5; pass 2 cleared: 5 plays over 24 games; hard: pass 1 affordable on 25 turns and playable on 11 over 8 games, never played; pass 2 cleared: 114 plays over 581 games",
    ),
    (
        "stinkyscapeplus-057",
        "at risk: hard: pass 1 affordable on 5 turns and playable on 5 over 8 games, played 1 time(s), mean evaluate change 1.5; pass 2 cleared: 116 plays over 453 games; hard (Radiant): pass 1 affordable on 7 turns and playable on 6 over 8 games, never played; pass 2 cleared: 4 plays over 24 games",
    ),
    (
        "stinkyscapeplus-060",
        "at risk: hard: pass 1 affordable on 13 turns and playable on 11 over 8 games, never played; pass 2 cleared: 89 plays over 738 games; hard (Radiant): pass 1 affordable on 5 turns and playable on 3 over 8 games, played 1 time(s), mean evaluate change 3.7; pass 2 cleared: 8 plays over 24 games",
    ),
    (
        "stinkyscapeplus-063",
        "at risk: easy: pass 1 affordable on 15 turns and playable on 15 over 8 games, never played; pass 2 cleared: 27 plays over 221 games; easy (Radiant): pass 1 affordable on 5 turns and playable on 5 over 8 games, never played; pass 2 cleared: 2 plays over 24 games; hard: pass 1 affordable on 7 turns and playable on 7 over 8 games, never played; pass 2 cleared: 23 plays over 440 games; hard (Radiant): pass 1 affordable on 6 turns and playable on 6 over 8 games, never played; pass 2 cleared: 3 plays over 24 games",
    ),
    (
        "stinkyscapeplus-068",
        "at risk: hard (Radiant): pass 1 affordable on 7 turns and playable on 7 over 8 games, never played; pass 2 cleared: 5 plays over 24 games",
    ),
    (
        "stinkyscapeplus-072",
        "at risk: hard: pass 1 affordable on 7 turns and playable on 3 over 8 games, never played; pass 2 cleared: 64 plays over 776 games",
    ),
    (
        "stinkyscapeplus-073",
        "at risk: hard: pass 1 affordable on 15 turns and playable on 14 over 8 games, played 1 time(s), mean evaluate change 14.6",
    ),
    (
        "stinkyscapeplus-077",
        "at risk: easy: pass 1 affordable on 8 turns and playable on 8 over 8 games, never played; hard: pass 1 affordable on 10 turns and playable on 10 over 8 games, played 1 time(s), mean evaluate change 14.8",
    ),
    (
        "stinkyscapeplus-079",
        "at risk: easy: pass 1 affordable on 3 turns and playable on 3 over 8 games, played 1 time(s), mean evaluate change -3.2",
    ),
    (
        "stinkyscapeplus-085",
        "at risk: hard: pass 1 affordable on 7 turns and playable on 7 over 8 games, played 1 time(s), mean evaluate change 3.4",
    ),
    (
        "stinkyscapeplus-098",
        "at risk: hard (Radiant): pass 1 affordable on 5 turns and playable on 5 over 8 games, never played; pass 2 cleared: 2 plays over 24 games",
    ),
    (
        "stinkyscapeplus-106",
        "at risk: easy: pass 1 affordable on 6 turns and playable on 4 over 8 games, never played",
    ),
    (
        "stinkyscapeplus-111",
        "at risk: easy: pass 1 affordable on 7 turns and playable on 6 over 8 games, played 1 time(s), mean evaluate change 5.6",
    ),
    (
        "stinkyscapeplus-113",
        "at risk: easy: pass 1 affordable on 4 turns and playable on 4 over 8 games, played 3 time(s), mean evaluate change -24.6; pass 2 cleared: 223 plays over 601 games",
    ),
    (
        "stinkyscapeplus-119",
        "at risk: hard: pass 1 affordable on 8 turns and playable on 6 over 8 games, played 1 time(s), mean evaluate change 21.7; pass 2 cleared: 236 plays over 795 games",
    ),
    (
        "stinkyscapeplus-123",
        "at risk: easy (Radiant): pass 1 affordable on 5 turns and playable on 3 over 8 games, never played; pass 2 cleared: 7 plays over 24 games; hard: pass 1 affordable on 10 turns and playable on 9 over 8 games, played 1 time(s), mean evaluate change 8.2; pass 2 cleared: 135 plays over 758 games",
    ),
    (
        "stinkyscapeplus-126",
        "at risk: hard (Radiant): pass 1 affordable on 12 turns and playable on 11 over 8 games, played 1 time(s), mean evaluate change 12.1; pass 2 cleared: 6 plays over 24 games",
    ),
    (
        "stinkyscapeplus-129",
        "at risk: hard: pass 1 affordable on 7 turns and playable on 7 over 8 games, played 1 time(s), mean evaluate change 1.5; pass 2 cleared: 83 plays over 418 games",
    ),
    (
        "stinkyscapeplus-130",
        "at risk: hard: pass 1 affordable on 11 turns and playable on 11 over 8 games, never played; pass 2 cleared: 54 plays over 470 games",
    ),
    (
        "stinkyscapeplus-131",
        "at risk: easy: pass 1 affordable on 14 turns and playable on 8 over 8 games, never played; pass 2 cleared: 28 plays over 214 games; hard: pass 1 affordable on 5 turns and playable on 5 over 8 games, never played; pass 2 cleared: 34 plays over 429 games; hard (Radiant): pass 1 affordable on 4 turns and playable on 4 over 8 games, played 1 time(s), mean evaluate change 0.4; pass 2 cleared: 6 plays over 24 games",
    ),
    (
        "stinkyscapeplus-133",
        "at risk: easy: pass 1 affordable on 12 turns and playable on 12 over 8 games, played 1 time(s), mean evaluate change -6.2; pass 2 cleared: 30 plays over 219 games; hard (Radiant): pass 1 affordable on 3 turns and playable on 3 over 8 games, never played; pass 2 cleared: 6 plays over 24 games",
    ),
    (
        "stinkyscapeplus-136",
        "at risk: easy (Radiant): pass 1 affordable on 9 turns and playable on 9 over 8 games, played 1 time(s), mean evaluate change 1.5; pass 2 cleared: 6 plays over 24 games",
    ),
    (
        "stinkyscapeplus-138",
        "at risk: easy: pass 1 affordable on 3 turns and playable on 3 over 8 games, never played; pass 2 affordable on 490 turns and playable on 490 over 302 games, played 104 time(s), mean evaluate change 4.6, lost the game on 1 play(s); hard: pass 1 affordable on 12 turns and playable on 12 over 8 games, never played; pass 2 cleared: 85 plays over 436 games",
    ),
    (
        "stinkyscapeplus-140",
        "at risk: hard: pass 1 affordable on 11 turns and playable on 11 over 8 games, played 1 time(s), mean evaluate change -1.3; pass 2 cleared: 76 plays over 359 games",
    ),
    (
        "stinkyscapeplus-143",
        "at risk: hard: pass 1 affordable on 10 turns and playable on 10 over 8 games, played 1 time(s), mean evaluate change 0.4",
    ),
    (
        "stinkyscapeplus-144",
        "at risk: easy: pass 1 affordable on 15 turns and playable on 15 over 8 games, played 1 time(s), mean evaluate change 3.1; hard: pass 1 affordable on 11 turns and playable on 11 over 8 games, never played",
    ),
    (
        "stinkyscapeplus-145",
        "at risk: easy: pass 1 affordable on 10 turns and playable on 10 over 8 games, never played; hard: pass 1 affordable on 3 turns and playable on 3 over 8 games, never played",
    ),
    (
        "stinkyscapeplus-146",
        "at risk: easy: pass 1 affordable on 20 turns and playable on 20 over 8 games, played 1 time(s), mean evaluate change 0.4; pass 2 cleared: 53 plays over 181 games; hard: pass 1 affordable on 12 turns and playable on 12 over 8 games, never played; pass 2 cleared: 28 plays over 224 games",
    ),
    (
        "stinkyscapeplus-147",
        "at risk: easy: pass 1 affordable on 4 turns and playable on 4 over 8 games, played 1 time(s), mean evaluate change 5.9; hard: pass 1 affordable on 7 turns and playable on 7 over 8 games, played 1 time(s), mean evaluate change 1.1",
    ),
    (
        "stinkyscapeplus-148",
        "at risk: easy: pass 1 affordable on 4 turns and playable on 4 over 8 games, played 1 time(s), mean evaluate change 1.8; pass 2 cleared: 17 plays over 140 games; hard: pass 1 affordable on 5 turns and playable on 5 over 8 games, never played; pass 2 cleared: 18 plays over 232 games",
    ),
    (
        "stinkyscapeplus-150",
        "at risk: hard: pass 1 affordable on 12 turns and playable on 12 over 8 games, played 1 time(s), mean evaluate change 4.5",
    ),
    (
        "stinkyscapeplus-151",
        "at risk: hard: pass 1 affordable on 11 turns and playable on 11 over 8 games, never played",
    ),
    (
        "stinkyscapeplus-153",
        "at risk: easy: pass 1 affordable on 15 turns and playable on 15 over 8 games, played 1 time(s), mean evaluate change 5.4; hard: pass 1 affordable on 16 turns and playable on 16 over 8 games, never played",
    ),
    (
        "stinkyscapeplus-155",
        "at risk: hard: pass 1 affordable on 5 turns and playable on 5 over 8 games, played 1 time(s), mean evaluate change 9.3",
    ),
    (
        "stinkyscapeplus-156",
        "at risk: easy: pass 1 affordable on 3 turns and playable on 3 over 8 games, played 1 time(s), mean evaluate change 8.9",
    ),
    (
        "stinkyscapeplus-157",
        "at risk: easy: pass 1 affordable on 6 turns and playable on 5 over 8 games, played 1 time(s), mean evaluate change -2.2; pass 2 cleared: 77 plays over 454 games; hard: pass 1 affordable on 19 turns and playable on 9 over 8 games, never played; pass 2 cleared: 61 plays over 775 games; hard (Radiant): pass 1 affordable on 6 turns and playable on 6 over 8 games, never played; pass 2 cleared: 7 plays over 24 games",
    ),
    (
        "stinkyscapeplus-160",
        "at risk: hard: pass 1 affordable on 13 turns and playable on 9 over 8 games, never played; pass 2 cleared: 97 plays over 770 games",
    ),
    (
        "stinkyscapeplus-165",
        "at risk: hard: pass 1 affordable on 10 turns and playable on 9 over 8 games, played 1 time(s), mean evaluate change 23.4; pass 2 cleared: 88 plays over 764 games; hard (Radiant): pass 1 affordable on 6 turns and playable on 3 over 8 games, played 1 time(s), mean evaluate change 19.2; pass 2 cleared: 5 plays over 24 games",
    ),
    (
        "stinkyscapeplus-166",
        "at risk: hard: pass 1 affordable on 7 turns and playable on 7 over 8 games, played 1 time(s), mean evaluate change 14.2; pass 2 cleared: 83 plays over 392 games",
    ),
    (
        "stinkyscapeplusplus-001",
        "at risk: hard: pass 1 affordable on 14 turns and playable on 9 over 8 games, never played; hard (Radiant): pass 1 affordable on 12 turns and playable on 10 over 8 games, never played",
    ),
    (
        "stinkyscapeplusplus-002",
        "at risk: easy: pass 1 affordable on 13 turns and playable on 11 over 8 games, played 1 time(s), mean evaluate change 1.1; hard: pass 1 affordable on 16 turns and playable on 11 over 8 games, never played; hard (Radiant): pass 1 affordable on 5 turns and playable on 4 over 8 games, played 1 time(s), mean evaluate change 2.1",
    ),
    (
        "stinkyscapeplusplus-003",
        "at risk: easy: pass 1 affordable on 4 turns and playable on 4 over 8 games, played 1 time(s), mean evaluate change 1.8; hard: pass 1 affordable on 9 turns and playable on 8 over 8 games, played 1 time(s), mean evaluate change 1.8",
    ),
    (
        "stinkyscapeplusplus-005",
        "at risk: hard (Radiant): pass 1 affordable on 3 turns and playable on 3 over 8 games, played 1 time(s), mean evaluate change 0.9; pass 2 cleared: 9 plays over 24 games",
    ),
    (
        "stinkyscapeplusplus-006",
        "at risk: hard: pass 1 affordable on 4 turns and playable on 4 over 8 games, played 1 time(s), mean evaluate change 1.8; pass 2 affordable on 22 turns and playable on 16 over 24 games, played 1 time(s), mean evaluate change 1.8; hard (Radiant): pass 1 affordable on 7 turns and playable on 5 over 8 games, played 1 time(s), mean evaluate change 3.3",
    ),
    (
        "stinkyscapeplusplus-007",
        "at risk: hard (Radiant): pass 1 affordable on 7 turns and playable on 7 over 8 games, played 1 time(s), mean evaluate change 4.3; pass 2 cleared: 9 plays over 24 games",
    ),
    (
        "stinkyscapeplusplus-008",
        "at risk: hard: pass 1 affordable on 3 turns and playable on 3 over 8 games, never played",
    ),
    (
        "stinkyscapeplusplus-009",
        "at risk: hard: pass 1 affordable on 9 turns and playable on 9 over 8 games, never played",
    ),
    (
        "stinkyscapeplusplus-012",
        "at risk: hard: pass 1 affordable on 13 turns and playable on 13 over 8 games, never played; hard (Radiant): pass 1 affordable on 6 turns and playable on 6 over 8 games, never played",
    ),
    (
        "stinkyscapeplusplus-013",
        "at risk: hard: pass 1 affordable on 16 turns and playable on 11 over 8 games, never played; pass 2 cleared: 101 plays over 975 games",
    ),
    (
        "stinkyscapeplusplus-014",
        "at risk: easy: pass 1 affordable on 6 turns and playable on 6 over 8 games, played 1 time(s), mean evaluate change 2.6; pass 2 cleared: 90 plays over 495 games; hard: pass 1 affordable on 13 turns and playable on 9 over 8 games, never played; pass 2 cleared: 80 plays over 876 games",
    ),
    (
        "stinkyscapeplusplus-015",
        "at risk: easy: pass 1 affordable on 12 turns and playable on 11 over 8 games, never played; hard: pass 1 affordable on 6 turns and playable on 5 over 8 games, played 1 time(s), mean evaluate change 0.9; pass 2 affordable on 38 turns and playable on 31 over 24 games, played 1 time(s), mean evaluate change -5.1",
    ),
    (
        "stinkyscapeplusplus-016",
        "at risk: hard: pass 1 affordable on 6 turns and playable on 5 over 8 games, never played; pass 2 cleared: 51 plays over 846 games",
    ),
    (
        "stinkyscapeplusplus-017",
        "at risk: easy (Radiant): pass 1 affordable on 14 turns and playable on 13 over 8 games, played 1 time(s), mean evaluate change 2.1; hard: pass 1 affordable on 12 turns and playable on 8 over 8 games, never played; hard (Radiant): pass 1 affordable on 10 turns and playable on 5 over 8 games, played 1 time(s), mean evaluate change 2.1",
    ),
    (
        "stinkyscapeplusplus-018",
        "at risk: easy: pass 1 affordable on 11 turns and playable on 11 over 8 games, never played; pass 2 cleared: 100 plays over 503 games; hard: pass 1 affordable on 6 turns and playable on 5 over 8 games, played 1 time(s), mean evaluate change 2.0; pass 2 cleared: 89 plays over 886 games; hard (Radiant): pass 1 affordable on 13 turns and playable on 11 over 8 games, never played; pass 2 cleared: 8 plays over 24 games",
    ),
    (
        "stinkyscapeplusplus-023",
        "at risk: hard: pass 1 affordable on 11 turns and playable on 11 over 8 games, played 1 time(s), mean evaluate change -0.8",
    ),
    (
        "stinkyscapeplusplus-024",
        "at risk: easy: pass 1 affordable on 8 turns and playable on 8 over 8 games, played 1 time(s), mean evaluate change 1.5; pass 2 cleared: 84 plays over 299 games",
    ),
    (
        "stinkyscapeplusplus-029",
        "at risk: hard: pass 1 affordable on 5 turns and playable on 3 over 8 games, played 1 time(s), mean evaluate change 14.6",
    ),
    (
        "stinkyscapeplusplus-030",
        "at risk: hard (Radiant): pass 1 affordable on 5 turns and playable on 4 over 8 games, played 1 time(s), mean evaluate change 41.3",
    ),
    (
        "stinkyscapeplusplus-031",
        "at risk: hard (Radiant): pass 1 affordable on 5 turns and playable on 3 over 8 games, played 1 time(s), mean evaluate change 54.7",
    ),
    (
        "stinkyscapeplusplus-036",
        "at risk: hard: pass 1 affordable on 15 turns and playable on 8 over 8 games, never played; hard (Radiant): pass 1 affordable on 8 turns and playable on 6 over 8 games, played 1 time(s), mean evaluate change 9.4; pass 2 affordable on 21 turns and playable on 8 over 24 games, played 1 time(s), mean evaluate change 5.9",
    ),
    (
        "stinkyscapeplusplus-037",
        "at risk: hard: pass 1 affordable on 17 turns and playable on 12 over 8 games, never played; pass 2 cleared: 31 plays over 720 games; hard (Radiant): pass 1 affordable on 8 turns and playable on 6 over 8 games, played 1 time(s), mean evaluate change 5.1; pass 2 cleared: 4 plays over 24 games",
    ),
    (
        "stinkyscapeplusplus-038",
        "at risk: hard: pass 1 affordable on 6 turns and playable on 6 over 8 games, played 1 time(s), mean evaluate change -3.0",
    ),
    (
        "stinkyscapeplusplus-039",
        "at risk: easy: pass 1 affordable on 5 turns and playable on 5 over 8 games, played 1 time(s), mean evaluate change 35.5; pass 2 cleared: 196 plays over 694 games",
    ),
    (
        "stinkyscapeplusplus-040",
        "at risk: hard: pass 1 affordable on 13 turns and playable on 13 over 8 games, played 1 time(s), mean evaluate change 7.5; pass 2 cleared: 74 plays over 402 games",
    ),
    (
        "stinkyscapeplusplus-042",
        "at risk: easy: pass 1 affordable on 7 turns and playable on 7 over 8 games, played 1 time(s), mean evaluate change -2.9; pass 2 cleared: 95 plays over 358 games; easy (Radiant): pass 1 affordable on 8 turns and playable on 8 over 8 games, played 3 time(s), mean evaluate change -48.7; pass 2 cleared: 9 plays over 24 games; hard: pass 1 affordable on 19 turns and playable on 19 over 8 games, played 1 time(s), mean evaluate change -2.9; pass 2 cleared: 53 plays over 389 games; hard (Radiant): pass 1 affordable on 11 turns and playable on 11 over 8 games, played 1 time(s), mean evaluate change -5.0; pass 2 cleared: 11 plays over 24 games",
    ),
    (
        "traininggrounds-007",
        "at risk: hard: pass 1 affordable on 5 turns over 8 games, played 1 time(s), mean evaluate change 10.7",
    ),
    (
        "traininggrounds-012",
        "at risk: hard: pass 1 affordable on 14 turns over 8 games, played 1 time(s), mean evaluate change 4.0",
    ),
    (
        "traininggrounds-016",
        "at risk: hard: pass 1 affordable on 7 turns over 8 games, never played",
    ),
    (
        "traininggrounds-017",
        "at risk: hard: pass 1 affordable on 9 turns over 8 games, played 1 time(s), mean evaluate change 8.8",
    ),
    (
        "traininggrounds-019",
        "at risk: easy: pass 1 affordable on 13 turns and playable on 10 over 8 games, played 1 time(s), mean evaluate change 1.0; pass 2 cleared: 138 plays over 323 games",
    ),
    (
        "traininggrounds-025",
        "at risk: easy: pass 1 affordable on 18 turns and playable on 1 over 8 games, played 1 time(s), mean evaluate change -26.4; pass 2 cleared: 78 plays over 659 games; easy (Radiant): pass 1 affordable on 17 turns and playable on 10 over 8 games, played 1 time(s), mean evaluate change -3.3; pass 2 cleared: 6 plays over 24 games; hard: pass 1 affordable on 4 turns and playable on 2 over 8 games, played 1 time(s), mean evaluate change -26.0; pass 2 cleared: 103 plays over 943 games; hard (Radiant): pass 1 affordable on 6 turns and playable on 4 over 8 games, played 1 time(s), mean evaluate change 6.8; pass 2 cleared: 4 plays over 24 games",
    ),
    (
        "traininggrounds-031",
        "at risk: easy: pass 1 affordable on 13 turns and playable on 13 over 8 games, played 1 time(s), mean evaluate change 2.0; pass 2 cleared: 82 plays over 356 games; hard: pass 1 affordable on 16 turns and playable on 16 over 8 games, never played; pass 2 cleared: 54 plays over 527 games; hard (Radiant): pass 1 affordable on 13 turns and playable on 13 over 8 games, never played; pass 2 cleared: 8 plays over 24 games",
    ),
    (
        "traininggrounds-035",
        "at risk: hard: pass 1 affordable on 7 turns and playable on 7 over 8 games, never played; pass 2 cleared: 54 plays over 527 games; hard (Radiant): pass 1 affordable on 21 turns and playable on 21 over 8 games, never played; pass 2 cleared: 3 plays over 24 games",
    ),
    (
        "traininggrounds-036",
        "at risk: easy: pass 1 affordable on 9 turns over 8 games, never played; hard: pass 1 affordable on 7 turns over 8 games, never played",
    ),
    (
        "traininggrounds-037",
        "at risk: hard: pass 1 affordable on 3 turns and playable on 3 over 8 games, never played; pass 2 cleared: 109 plays over 338 games",
    ),
    (
        "traininggrounds-038",
        "at risk: easy: pass 1 affordable on 4 turns over 8 games, played 1 time(s), mean evaluate change 24.6",
    ),
    (
        "traininggrounds-046",
        "at risk: hard: pass 1 affordable on 7 turns over 8 games, played 1 time(s), mean evaluate change 40.8",
    ),
    (
        "traininggrounds-050",
        "at risk: easy: pass 1 affordable on 17 turns over 8 games, played 1 time(s), mean evaluate change 4.8; hard: pass 1 affordable on 10 turns over 8 games, never played",
    ),
    (
        "traininggrounds-053",
        "at risk: easy: pass 1 affordable on 6 turns and playable on 5 over 8 games, played 1 time(s), mean evaluate change 5.6; pass 2 cleared: 222 plays over 592 games; hard: pass 1 affordable on 6 turns and playable on 6 over 8 games, played 1 time(s), mean evaluate change 40.3; pass 2 cleared: 199 plays over 776 games",
    ),
];
