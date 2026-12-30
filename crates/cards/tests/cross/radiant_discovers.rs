//! R9722000: an option of a Discover that gives a Radiant card is drawn Radiant. `ROWS` opens each card's
//! Discovers and reads them from the chooser's own view; `every_face_that_says_…` holds the catalog to it,
//! so a new card that says "Discover a Radiant …" needs a row, and the row runs its prompts.

use jackioh_cards::{card_def, register_all};
use jackioh_engine::catalog::{past_card_of, registered_catalog};
use jackioh_engine::subsystems::POWER_KEY;
use jackioh_engine::testkit::*;
use jackioh_engine::view_for::view_for;

use super::scenario;

const P1: PlayerId = PlayerId::P1;
const P2: PlayerId = PlayerId::P2;
const FILLER: &str = "core-005";
const BODIES: [&str; 3] = ["stand-in (1) 1/1", "stand-in (1) 2/2", "stand-in (1) 4/4 R12/12"];
/// S #100 AP Rounds, a Piece whose death gives a Dormant Starship, and a wall that kills it.
const AP_ROUNDS: &str = "stinkyscape-100";
const GENN: &str = "classic-086";
/// M #20 Aestheticize the Game, the Wincon whose plan Bob's Plan Discovers.
const AESTHETICIZE: &str = "meditative-020";
const HEROIC_POWER: &str = "core-098";
const KYS_ARCHIVE: &str = "vainglorious-217";
/// Seeds tried for a row that needs a named option offered.
const SEEDS: usize = 40;
const MANA: i32 = 10;

/// How a row's card opens its Discovers.
enum Way {
    /// Played from hand, a Unit into lane 5.
    Play,
    /// Played with these options.
    With(fn() -> Value),
    /// Its Activate, from the zone it stands in.
    Activate(&'static str),
    /// Core #98's power of this name.
    Power(&'static str),
    /// Its controller's start of turn.
    Turn,
    /// Played with a Dormant Starship to launch.
    Launch,
}

/// One card on one face. `marks` is one entry per Discover it opens, in order: whether its options are drawn
/// Radiant.
struct Row {
    id: &'static str,
    radiant: bool,
    way: Way,
    marks: &'static [bool],
    /// Whether the last pick itself reaches p1's hand or field, rather than being fused or cast.
    lands: bool,
    /// The option to pick wherever it is offered.
    prefer: Option<&'static str>,
}

const fn row(id: &'static str, way: Way, marks: &'static [bool], lands: bool) -> Row {
    Row { id, radiant: true, way, marks, lands, prefer: None }
}

const fn at_base(id: &'static str, way: Way, marks: &'static [bool], lands: bool) -> Row {
    Row { radiant: false, ..row(id, way, marks, lands) }
}

const YES: &[bool] = &[true];
const YES_TWICE: &[bool] = &[true, true];
const NO: &[bool] = &[false];
const NO_TWICE: &[bool] = &[false, false];

/// The faces that give a Radiant card.
const ROWS: &[Row] = &[
    row("core-097", Way::Play, YES, true),
    row(HEROIC_POWER, Way::Power("discover"), YES, true),
    row(HEROIC_POWER, Way::Power("stitching"), YES_TWICE, false),
    row(HEROIC_POWER, Way::Power("tricks"), YES, true),
    row("classicplus-030", Way::Play, YES_TWICE, false),
    row("classicplus-065-5", Way::Play, YES, true),
    row("meditative-075", Way::Activate("grow"), YES, false),
    row("meditative-088", Way::Play, YES, true),
    row("meditative-097", Way::Play, YES, true),
    Row { prefer: Some(AESTHETICIZE), ..row("meditativeplus-001", Way::Play, YES_TWICE, true) },
    // Galaxy's base face gives Radiant Miners; its Radiant face asks nothing.
    at_base("stinkyscape-080", Way::With(three_tributes), YES_TWICE, false),
    // Orca's Miners are Radiant when it is Embiggened, on either face.
    at_base("stinkyscape-079", Way::With(embiggened), YES, false),
    row("stinkyscape-079", Way::With(embiggened), YES_TWICE, false),
    row("stinkyscape-089", Way::Play, YES, true),
    row("stinkyscape-095", Way::Play, YES_TWICE, true),
    row("stinkyscape-109", Way::With(two_tributes), YES, false),
    row("stinkyscape-137", Way::Launch, YES, false),
    row("stinkyscape-159", Way::Play, YES_TWICE, true),
    row("stinkyscape-160", Way::Play, YES_TWICE, true),
    row("stinkyscape-161", Way::Play, YES_TWICE, true),
    row("stinkyscape-162", Way::Play, YES_TWICE, true),
    row("stinkyscape-176", Way::Launch, YES, false),
    row("stinkyscape-t-ai-03", Way::Play, YES, true),
    row("stinkyscapeplus-039", Way::Play, YES, true),
    row("stinkyscapeplus-140", Way::Play, YES, true),
    row("felinorsvshumans-005", Way::Play, YES, true),
    row("felinorsvshumans-048", Way::Play, YES, true),
    row("felinorsvshumans-064", Way::Play, YES, true),
    row("felinorsvshumans-074-1", Way::Play, &[true, true, true, true], false),
    row("felinorsvshumans-101", Way::Turn, YES, true),
    row("felinorsvshumans-112", Way::With(paying_x), YES_TWICE, false),
    row("felinorsvshumans-113", Way::Play, YES, true),
    row("stinkyscapeplusplus-013", Way::Activate("discover"), YES, true),
    row("stinkyscapeplusplus-014", Way::Activate("discover"), YES, true),
    row("vainglorious-064", Way::Activate("discover"), YES, true),
    row("vainglorious-097-2", Way::Activate("buildACompanion"), YES_TWICE, false),
    row("vainglorious-116", Way::Activate("tinker"), YES, false),
    // The first Discover picks which card; its version alone is given.
    row(KYS_ARCHIVE, Way::Play, &[false, true], true),
    row("vaingloriousplus-002", Way::Play, YES, true),
    // The shops' contracts (R10343017).
    row("stinkyscape-t-cheap-contract", Way::Play, YES, true),
    row("stinkyscape-t-professional-contract", Way::Play, YES, true),
    row("stinkyscape-t-elite-contract", Way::Play, YES, true),
    row("stinkyscape-t-supreme-contract", Way::Play, YES, true),
    row("vainglorious-t-cheap-covenant", Way::Play, YES, true),
    row("vainglorious-t-professional-covenant", Way::Play, YES, true),
    row("vainglorious-t-elite-covenant", Way::Play, YES, true),
    row("vainglorious-t-supreme-covenant", Way::Play, YES, true),
];

/// The faces that give a normal card, and Bob, whose option is the normal card he then makes Radiant.
const PLAIN_ROWS: &[Row] = &[
    at_base("core-097", Way::Play, NO, true),
    at_base(HEROIC_POWER, Way::Power("discover"), NO, true),
    at_base(HEROIC_POWER, Way::Power("stitching"), NO_TWICE, false),
    at_base(HEROIC_POWER, Way::Power("tricks"), NO, true),
    // End Times gives a normal card on both faces.
    at_base(HEROIC_POWER, Way::Power("endTimes"), NO, true),
    row(HEROIC_POWER, Way::Power("endTimes"), NO, true),
    at_base("classicplus-030", Way::Play, NO_TWICE, false),
    at_base("classicplus-065-5", Way::Play, NO, true),
    at_base("meditative-075", Way::Activate("grow"), NO, false),
    at_base("meditative-088", Way::Play, NO, true),
    at_base("meditative-097", Way::Play, NO, true),
    Row { prefer: Some(AESTHETICIZE), ..at_base("meditativeplus-001", Way::Play, NO_TWICE, true) },
    at_base("meditativeplus-024", Way::With(bobs_discover), NO, false),
    at_base("stinkyscape-079", Way::Play, NO, false),
    row("stinkyscape-079", Way::Play, NO_TWICE, false),
    at_base("stinkyscape-089", Way::Play, NO, true),
    at_base("stinkyscape-095", Way::Play, NO_TWICE, true),
    at_base("stinkyscape-137", Way::Launch, NO, false),
    at_base("stinkyscape-159", Way::Play, NO_TWICE, true),
    at_base("stinkyscape-160", Way::Play, NO_TWICE, true),
    at_base("stinkyscape-161", Way::Play, NO_TWICE, true),
    at_base("stinkyscape-162", Way::Play, NO_TWICE, true),
    at_base("stinkyscape-176", Way::Launch, NO, false),
    at_base("stinkyscape-t-ai-03", Way::Play, NO, true),
    at_base("stinkyscapeplus-039", Way::Play, NO, true),
    at_base("stinkyscapeplus-140", Way::Play, NO, true),
    at_base("felinorsvshumans-048", Way::Play, NO, true),
    at_base("felinorsvshumans-064", Way::Play, NO, true),
    at_base("felinorsvshumans-074-1", Way::Play, &[false, false, false, false], false),
    at_base("felinorsvshumans-101", Way::Turn, NO, true),
    at_base("felinorsvshumans-112", Way::With(paying_x), NO_TWICE, false),
    at_base("felinorsvshumans-113", Way::Play, NO, true),
    at_base("stinkyscapeplusplus-013", Way::Activate("discover"), NO, true),
    at_base("stinkyscapeplusplus-014", Way::Activate("discover"), NO, true),
    at_base("vainglorious-064", Way::Activate("discover"), NO, true),
    at_base("vainglorious-097-2", Way::Activate("buildACompanion"), NO_TWICE, false),
    at_base("vainglorious-116", Way::Activate("tinker"), NO, false),
    at_base(KYS_ARCHIVE, Way::Play, NO_TWICE, true),
    at_base("vaingloriousplus-002", Way::Play, NO, true),
    at_base("stinkyscape-t-cheap-contract", Way::Play, NO, true),
    at_base("stinkyscape-t-professional-contract", Way::Play, NO, true),
    at_base("stinkyscape-t-elite-contract", Way::Play, NO, true),
    at_base("stinkyscape-t-supreme-contract", Way::Play, NO, true),
    at_base("vainglorious-t-cheap-covenant", Way::Play, NO, true),
    at_base("vainglorious-t-professional-covenant", Way::Play, NO, true),
    at_base("vainglorious-t-elite-covenant", Way::Play, NO, true),
    at_base("vainglorious-t-supreme-covenant", Way::Play, NO, true),
];

/// Faces whose text has "Discover" and then "Radiant" in one sentence but offers the normal card, with why.
const SAYS_IT_OTHERWISE: &[(&str, &str)] = &[
    ("meditativeplus-024", "it Discovers a Unit, then makes that Unit Radiant"),
    (
        "vainglorious-080-3",
        "it Discovers a real card in an exile, which carries its own mark, then makes it Radiant",
    ),
];

fn two_tributes() -> Value {
    json!({ "zone": 5, "tributes": BODIES[..2] })
}

fn three_tributes() -> Value {
    json!({ "zone": 5, "tributes": BODIES })
}

fn embiggened() -> Value {
    json!({ "zone": 5, "embiggen": true })
}

fn paying_x() -> Value {
    json!({ "zone": 5, "x": 6 })
}

fn bobs_discover() -> Value {
    json!({ "zone": 5, "modes": ["discover"] })
}

struct Asked {
    options: Vec<PendingOption>,
    picked: PendingOption,
}

fn named(row: &Row) -> String {
    let power = match row.way {
        Way::Power(name) => format!(" ({name})"),
        _ => String::new(),
    };
    format!("{}{power} {}", row.id, if row.radiant { "Radiant" } else { "base" })
}

fn board(row: &Row, seed: &str) -> Scenario {
    let me = json!({ "def": row.id, "radiant": row.radiant, "lane": 5, "faceUp": true });
    let bodies: Vec<Value> =
        BODIES.iter().enumerate().map(|(at, def)| json!({ "def": def, "lane": at + 1 })).collect();
    let (mut hand, mut field, mut backrow, mut walls) = (vec![json!(FILLER)], bodies, vec![], vec![]);
    match row.way {
        Way::Play | Way::With(_) => hand.push(json!({ "def": row.id, "radiant": row.radiant })),
        Way::Launch => {
            hand.push(json!({ "def": row.id, "radiant": row.radiant }));
            field.push(json!({ "def": AP_ROUNDS, "lane": 4 }));
            walls.push(json!(GENN));
        }
        _ if card_def(row.id).type_ == CardType::Unit => field.push(me),
        _ => backrow.push(me),
    }
    let library = vec![FILLER; 6];
    let mut s = scenario(json!({
        "seed": seed,
        "p1": { "hand": hand, "field": field, "backrow": backrow, "library": library, "mana": MANA },
        "p2": { "hand": [FILLER], "field": walls, "library": library },
    }));
    for player in [P1, P2] {
        s.state_mut().players[player].auto_end_turn = Some(false);
    }
    s
}

/// A Unit's lane; a Spell takes none.
fn at_lane_5(row: &Row) -> Value {
    if card_def(row.id).type_ == CardType::Unit { json!({ "zone": 5 }) } else { json!({}) }
}

fn open(row: &Row, s: &mut Scenario) {
    match row.way {
        Way::Play => {
            s.play(row.id, at_lane_5(row));
        }
        Way::With(options) => {
            s.play(row.id, options());
        }
        Way::Activate(ability) => {
            s.activate(row.id, json!({ "ability": ability }));
        }
        Way::Power(power) => {
            s.card_mut(row.id).memory.insert(POWER_KEY.to_string(), json!(power));
            s.activate(row.id, json!({}));
        }
        Way::Turn => {
            s.end_turn().end_turn();
        }
        Way::Launch => {
            let (piece, wall) = (s.unit_at(P1, 4), s.unit_at(P2, 1));
            s.attack(&piece, &wall);
            s.play(row.id, at_lane_5(row));
        }
    }
}

/// p1's open Discover, or a Choose one of cards (R10232004), as p1's own view has it.
fn discover_shown(s: &Scenario) -> Option<Vec<PendingOption>> {
    match view_for(s.state(), P1).pending {
        Some(PendingView::ForYou(asked))
            if asked.kind == PromptKind::Discover
                || (asked.kind == PromptKind::Mode
                    && asked.options.iter().all(|option| option.def_id.is_some())) =>
        {
            Some(asked.options)
        }
        _ => None,
    }
}

/// One Discover answered per mark; `None` if fewer opened.
fn asked_on(row: &Row, seed: &str) -> Option<(Vec<Asked>, Scenario)> {
    let mut s = board(row, seed);
    open(row, &mut s);
    let mut asked = Vec::new();
    for _ in row.marks {
        let options = discover_shown(&s)?;
        let preferred =
            options.iter().find(|option| row.prefer.is_some() && option.def_id.as_deref() == row.prefer);
        let picked = preferred.or(options.first())?.clone();
        let answer = picked.key.strip_prefix("mode:").unwrap_or(&picked.key).to_string();
        s.answer(pick::mode(&answer));
        asked.push(Asked { options, picked });
    }
    Some((asked, s))
}

fn asked(row: &Row) -> (Vec<Asked>, Scenario) {
    register_all();
    (0..SEEDS)
        .find_map(|seed| asked_on(row, &format!("r9722000-{seed}")))
        .unwrap_or_else(|| panic!("{}: opens {} Discovers on no seed tried", named(row), row.marks.len()))
}

/// Every option of `rows` names a card and is drawn as `marks` says.
fn drawn_as_marked(rows: &[Row]) {
    let mut wrong = Vec::new();
    for row in rows {
        let (asked, _) = asked(row);
        for (at, (discover, marked)) in asked.iter().zip(row.marks).enumerate() {
            assert!(!discover.options.is_empty(), "{}: Discover {at} offers a card", named(row));
            for option in &discover.options {
                assert!(
                    option.def_id.is_some(),
                    "{}: Discover {at}: {} names a card",
                    named(row),
                    option.key
                );
                if option.radiant != marked.then_some(true) {
                    wrong.push(format!(
                        "{}: Discover {at}: {} is {:?}",
                        named(row),
                        option.key,
                        option.radiant
                    ));
                }
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[test]
fn r9722000_every_discover_of_a_radiant_card_offers_it_radiant() {
    drawn_as_marked(ROWS);
}

#[test]
fn r9722000_a_face_that_gives_a_normal_card_offers_it_unmarked() {
    drawn_as_marked(PLAIN_ROWS);
}

/// The last pick reaches p1's hand or field as the card its option drew, on the face it was drawn on.
#[test]
fn r9722000_the_pick_arrives_as_the_option_was_drawn() {
    for row in ROWS.iter().chain(PLAIN_ROWS).filter(|row| row.lands) {
        let (asked, s) = asked(row);
        let picked = &asked.last().expect("a Discover").picked;
        let shown = picked.def_id.as_deref().expect("a card");
        let mine: Vec<CardInstance> = s
            .hand(P1)
            .into_iter()
            .chain((1..=5).filter_map(|lane| s.unit(P1, lane)))
            .chain((1..=5).filter_map(|lane| s.backrow(P1, lane)))
            .collect();
        assert!(
            mine.iter().any(|card| {
                past_card_of(&card.def_id) == past_card_of(shown)
                    && card.radiant == (picked.radiant == Some(true))
            }),
            "{}: {} drawn {:?}, but p1 holds {:?}",
            named(row),
            picked.key,
            picked.radiant,
            mine.iter().map(|card| (&card.def_id, card.radiant)).collect::<Vec<_>>()
        );
    }
}

/// Whether one sentence of `text` has "Discover" and then "Radiant".
fn says_discover_a_radiant(text: &str) -> bool {
    text.split(['.', '\n'])
        .filter_map(|sentence| sentence.split_once("Discover"))
        .any(|(_, after)| after.contains("Radiant"))
}

#[test]
fn r9722000_every_face_that_says_discover_a_radiant_is_in_the_table() {
    register_all();
    let mut said = Vec::new();
    for def in registered_catalog().values() {
        for (radiant, face) in [(false, &def.base), (true, &def.radiant)] {
            if says_discover_a_radiant(&face.text) {
                said.push((def.id.clone(), radiant));
            }
        }
    }
    let excused = |id: &str| SAYS_IT_OTHERWISE.iter().any(|(other, _)| *other == id);
    let missing: Vec<&(String, bool)> = said
        .iter()
        .filter(|(id, radiant)| {
            !excused(id) && !ROWS.iter().any(|row| row.id == id && row.radiant == *radiant)
        })
        .collect();
    assert!(
        missing.is_empty(),
        "these faces (id, Radiant) say \"Discover a Radiant …\": give each a row in ROWS, and pass `radiant` to \
         its Discover (R9722000): {missing:?}"
    );
    for (id, why) in SAYS_IT_OTHERWISE {
        assert!(
            said.iter().any(|(face, _)| face == id),
            "{id} no longer says so ({why}): drop its exception"
        );
    }
}
