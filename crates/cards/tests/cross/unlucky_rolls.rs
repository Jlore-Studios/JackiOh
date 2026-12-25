//! R8907000: each card whose chance roll fails counts one Unlucky outcome for Miho (VG #38). Success is read off
//! the board, never off the count.

use jackioh_engine::testkit::PlayerId::{P1, P2};
use jackioh_engine::testkit::*;

use super::scenario;

const MIHO: &str = "vainglorious-038";
const FILLER: &str = "core-005";
const UNIT: &str = "stand-in (1) 4/4 R12/12";
const DREAM: &str = "core-023";
const LEGACY_DREAM: &str = "traininggrounds-049";
const FISHING: &str = "meditative-021";
const PAYCHECK: &str = "stinkyscape-112-1";
const REACTOR: &str = "stinkyscapeplus-055";
const THORIUM: &str = "stinkyscapeplus-048";
const PROBE: &str = "stinkyscape-166";
const ANOMALY: &str = "stinkyscape-t-anomaly-found";
const ROCK: &str = "meditative-039-1";
const CAPTAIN: &str = "vainglorious-180-4";
/// Enough that the rarest roll here, Wishing Well's 10%, comes both ways at net luck 0 and at Lucky 1.
const SEEDS: usize = 80;

/// How a row's card comes to roll.
#[derive(Clone, Copy)]
enum Rolls {
    Played(&'static [&'static str]),
    Activated,
    /// On the field as its controller's turn ends.
    AtEnd,
    /// On the field as the opponent plays a Unit.
    OnTheirUnit,
}

struct Row {
    id: &'static str,
    rolls: Rolls,
    won: fn(&Scenario) -> bool,
}

fn held(s: &Scenario, id: &str) -> usize {
    s.hand(P1).iter().filter(|card| card.def_id == id).count()
}

fn immune(s: &Scenario) -> bool {
    s.state().players[P1].mods.iter().any(|modifier| matches!(modifier.kind, ModifierKind::HeroImmune))
}

/// The hand is Miho and two fillers once the card has left it.
fn hand_grew(s: &Scenario) -> bool {
    s.hand(P1).len() > 3
}

fn made_radiant(s: &Scenario) -> bool {
    s.hand(P1).iter().any(|card| card.radiant)
}

fn on_field(s: &Scenario, player: PlayerId, id: &str) -> bool {
    s.state().players[player].units.iter().flatten().flatten().any(|card| card.def_id == id)
}

const ROWS: [Row; 12] = [
    Row { id: "vainglorious-082", rolls: Rolls::Played(&[]), won: immune },
    Row { id: FISHING, rolls: Rolls::Played(&[]), won: |s| s.hand(P2).is_empty() },
    Row { id: DREAM, rolls: Rolls::Played(&[]), won: made_radiant },
    Row { id: LEGACY_DREAM, rolls: Rolls::Played(&[]), won: made_radiant },
    Row { id: "meditative-097-2", rolls: Rolls::Activated, won: hand_grew },
    Row { id: "meditative-097-8", rolls: Rolls::OnTheirUnit, won: |s| s.unit(P2, 1).is_none() },
    Row { id: PAYCHECK, rolls: Rolls::Played(&["All in on red"]), won: hand_grew },
    Row { id: "felinorsvshumans-025", rolls: Rolls::Played(&[]), won: |s| held(s, ROCK) == 2 },
    Row {
        id: REACTOR,
        rolls: Rolls::AtEnd,
        won: |s| !s.pile(P1, "graveyard").iter().any(|card| card.def_id == REACTOR),
    },
    Row { id: "vainglorious-182", rolls: Rolls::Played(&[]), won: |s| on_field(s, P1, CAPTAIN) },
    Row { id: PROBE, rolls: Rolls::Played(&[]), won: |s| held(s, ANOMALY) == 1 },
    Row { id: "stinkyscape-167", rolls: Rolls::Played(&[]), won: |s| held(s, ANOMALY) == 1 },
];

/// `row`'s one roll, `lucky` given to its card, with `watcher` in its controller's hand.
fn rolled(row: &Row, seed: usize, lucky: i32, watcher: &str) -> Scenario {
    let standing = !matches!(row.rolls, Rolls::Played(_));
    let mut hand = vec![watcher, FILLER, FILLER];
    if !standing {
        hand.push(row.id);
    }
    let field = if standing { json!([{ "def": row.id, "lane": 1 }]) } else { json!([]) };
    let mut s = scenario(json!({
        "seed": format!("r8907000-{seed}"),
        "p1": { "hand": hand, "field": field, "mana": 10, "library": [FILLER, FILLER, FILLER, FILLER] },
        "p2": { "hand": [FILLER, UNIT], "mana": 10, "library": [FILLER, FILLER, FILLER, FILLER] },
    }));
    if lucky > 0 {
        s.card_mut(row.id).granted_keywords.push(Keyword::Lucky { n: lucky });
    }
    match row.rolls {
        Rolls::Played(modes) => {
            s.play(row.id, json!({ "modes": modes }));
        }
        Rolls::Activated => {
            s.activate(row.id, json!({}));
        }
        Rolls::AtEnd => {
            s.end_turn();
        }
        Rolls::OnTheirUnit => {
            s.end_turn();
            s.play(UNIT, json!({ "zone": 1 }));
        }
    }
    s
}

/// Miho's own count, the player's and the cues.
fn counts(s: &Scenario) -> (i32, i32, usize) {
    let miho = s.card(MIHO).heroic.as_ref().and_then(|memory| memory.unlucky);
    (miho.unwrap_or(0), unlucky_of(s), s.count("unlucky"))
}

fn unlucky_of(s: &Scenario) -> i32 {
    s.state().players[P1].unlucky.unwrap_or(0)
}

#[test]
fn r8907000_each_listed_cards_failed_roll_adds_one_and_a_success_none() {
    for row in &ROWS {
        for lucky in [0, 1] {
            let (mut won, mut lost) = (0, 0);
            for seed in 0..SEEDS {
                let s = rolled(row, seed, lucky, MIHO);
                if (row.won)(&s) {
                    won += 1;
                    assert_eq!(counts(&s), (0, 0, 0), "{} Lucky {lucky} seed {seed}: won", row.id);
                } else {
                    lost += 1;
                    assert_eq!(counts(&s), (1, 1, 1), "{} Lucky {lucky} seed {seed}: lost", row.id);
                }
            }
            assert!(won > 0 && lost > 0, "{} Lucky {lucky}: {won} won, {lost} lost", row.id);
        }
    }
}

/// A plain Anomaly is no Unlucky outcome, though a Radiant one is better: the cue would show the other seat
/// which was added.
#[test]
fn r8907000_a_plain_anomaly_counts_none() {
    let probe = ROWS.iter().find(|row| row.id == PROBE).expect("the Probe's row");
    let (mut plain, mut radiant) = (0, 0);
    for seed in 0..SEEDS {
        let s = rolled(probe, seed, 1, MIHO);
        let Some(found) = s.hand(P1).into_iter().find(|card| card.def_id == ANOMALY) else {
            continue;
        };
        assert_eq!(counts(&s), (0, 0, 0), "seed {seed}");
        if found.radiant {
            radiant += 1;
        } else {
            plain += 1;
        }
    }
    assert!(plain > 0 && radiant > 0, "{plain} plain, {radiant} Radiant");
}

#[test]
fn r8907000_a_roll_that_never_happens_adds_none() {
    for seed in 0..20 {
        let seed = format!("r8907000-none-{seed}");
        let mut s = scenario(json!({
            "seed": seed,
            "p1": { "hand": [MIHO, FISHING, FILLER], "mana": 10, "library": [FILLER, FILLER] },
            "p2": { "hand": [], "library": [FILLER, FILLER] },
        }));
        s.play(FISHING, json!({}));
        assert_eq!(counts(&s), (0, 0, 0), "no hand to steal");

        for dream in [DREAM, LEGACY_DREAM] {
            let mut s = scenario(json!({
                "seed": seed,
                "p1": { "hand": [dream], "field": [MIHO], "mana": 10, "library": [FILLER, FILLER] },
                "p2": { "hand": [FILLER], "library": [FILLER, FILLER] },
            }));
            s.play(dream, json!({}));
            assert_eq!(unlucky_of(&s), 0, "{dream}: no card to make Radiant");
        }

        let mut s = scenario(json!({
            "seed": seed,
            "p1": { "hand": [MIHO, PAYCHECK, FILLER], "mana": 10, "library": [FILLER, FILLER] },
            "p2": { "hand": [FILLER], "library": [FILLER, FILLER] },
        }));
        s.play(PAYCHECK, json!({ "modes": ["Payday"] }));
        assert_eq!(counts(&s), (0, 0, 0), "Payday rolls nothing");

        let mut s = scenario(json!({
            "seed": seed,
            "p1": {
                "hand": [MIHO, THORIUM, FILLER],
                "field": [{ "def": REACTOR, "lane": 1 }],
                "mana": 10,
                "library": [FILLER, FILLER],
            },
            "p2": { "hand": [FILLER], "library": [FILLER, FILLER] },
        }));
        let thorium = s.card(THORIUM).id.clone();
        s.activate(REACTOR, json!({ "ability": "thorium" }));
        s.answer(json!(thorium));
        s.end_turn();
        assert_eq!(counts(&s), (0, 0, 0), "a skipped Reactor rolls nothing");
    }
}

/// The count draws nothing: a game with Miho in hand and one with a filler there end at the same cursor, and
/// the second counts and cues nothing.
#[test]
fn r8907000_counting_draws_no_more_random_numbers() {
    for row in &ROWS {
        for seed in 0..10 {
            let (with, without) = (rolled(row, seed, 0, MIHO), rolled(row, seed, 0, FILLER));
            assert_eq!(with.state().rng_cursor, without.state().rng_cursor, "{} seed {seed}", row.id);
            assert_eq!(without.state().players[P1].unlucky, None, "{} seed {seed}", row.id);
            assert_eq!(without.count("unlucky"), 0, "{} seed {seed}", row.id);
        }
    }
}

/// R9180000: a Radiant chance is no Unlucky outcome (R5865402): the cue would tell which hidden copy stayed
/// plain.
#[test]
fn r9180000_a_deadmans_hand_copy_that_stays_plain_counts_none() {
    let (mut plain, mut radiant) = (0, 0);
    for seed in 0..SEEDS {
        let mut s = scenario(json!({
            "seed": format!("r9180000-deadman-{seed}"),
            "p1": { "hand": [MIHO, "meditative-081", FILLER], "mana": 10, "library": [FILLER, FILLER] },
            "p2": { "hand": [FILLER], "library": [FILLER, FILLER] },
        }));
        s.play("meditative-081", json!({ "embiggen": true }));
        assert_eq!(counts(&s), (0, 0, 0), "seed {seed}");
        for event in s.events() {
            let GameEvent::ShuffledIn { instance_id, .. } = event else {
                continue;
            };
            if s.card(instance_id.as_str()).radiant {
                radiant += 1;
            } else {
                plain += 1;
            }
        }
    }
    assert!(plain > 0 && radiant > 0, "{plain} plain, {radiant} Radiant");
}
