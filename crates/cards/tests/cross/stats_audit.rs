//! R8856001 (§9.11): what simulated games record of a card is what Extended stats declares for it, both ways:
//! no recorded X, Embiggen, choice or roll on a card that declares none, and no declared one that no game fills.

use indexmap::IndexSet;
use jackioh_cards::{CATALOG, register_all, scripts_of};
use jackioh_engine::CardDef;
use jackioh_engine::catalog::{
    is_choose_one_card, is_embiggen_card, is_x_cost_card, prints_crit, rolls_outcomes,
};
use jackioh_engine::testkit::*;

const PARTS: usize = 4;
const GAMES: usize = 60;
const STEPS: usize = 90;
/// The steps of a card that declares no row.
const PLAIN_STEPS: usize = 40;
/// Every card is played on both faces, declared rows or none.
const FACES: usize = 2;
/// How often a step plays, activates or attacks with the card the game is about, when it can.
const FOCUS_CHANCE: f64 = 0.7;
const P1: PlayerId = PlayerId::P1;
const P2: PlayerId = PlayerId::P2;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Row {
    X,
    Embiggen,
    Choice,
    Outcome,
}

/// What a text says that asks its player for a named option as it resolves.
const CHOICE_WORDS: [&str; 5] = ["choose", "discover", "craft", "code a", "swear allegiance"];

/// Rows a card declares that these games cannot fill, and why.
const UNFILLED: [(&str, Row, &str); 9] = [
    ("core-065", Row::Choice, "chosen at each start of turn, not as it is played or activated"),
    ("felinorsvshumans-046", Row::Choice, "a secret pick between two Units, no named option"),
    ("stinkyscape-079", Row::Choice, "its two Miners are a random offer, read as its Outputs"),
    ("stinkyscapeplusplus-038", Row::Outcome, "rolls when its Starship launches; its own tests launch one"),
    ("vainglorious-155", Row::X, "a Trace is never played as itself"),
    ("vainglorious-156", Row::X, "a Trace is never played as itself"),
    ("vainglorious-157", Row::X, "a Trace is never played as itself"),
    ("vainglorious-158", Row::X, "a Trace is never played as itself"),
    ("vainglorious-159", Row::X, "a Trace is never played as itself"),
];

/// Rows a game fills that nothing on the card declares, and why they belong to it.
const UNDECLARED: [(&str, Row, &str); 8] = [
    ("classicplus-042", Row::Choice, "the problem taken of the three offered"),
    ("stinkyscape-086", Row::X, "the X of its Tribute X"),
    ("stinkyscapeplus-078", Row::Choice, "Radiant: the lane the slash runs through"),
    ("vainglorious-124", Row::Choice, "the Note it adds and Viola starts with"),
    ("vaingloriousplus-007", Row::Choice, "how each Smoke enters a Unit's zone (R10742011)"),
    ("vaingloriousplus-008", Row::Choice, "how each Smoke enters a Unit's zone (R10742011)"),
    ("vaingloriousplus-012", Row::Choice, "the mana its Cry spends"),
    ("vaingloriousplus-021", Row::Choice, "cashing out or flipping again"),
];

const ROWS: [Row; 4] = [Row::X, Row::Embiggen, Row::Choice, Row::Outcome];

fn declares(def: &CardDef, row: Row) -> bool {
    match row {
        Row::X => is_x_cost_card(def),
        Row::Embiggen => is_embiggen_card(def),
        Row::Choice => is_choose_one_card(def),
        Row::Outcome => rolls_outcomes(def),
    }
}

fn holds(card: &str, variant: &PlayVariant, row: Row) -> bool {
    match row {
        Row::X => variant.x.is_some(),
        Row::Embiggen => variant.embiggened.is_some(),
        Row::Choice => {
            let used = variant.activated.iter().flatten();
            !variant.modes.is_empty() || used.into_iter().any(|used| !used.modes.is_empty())
        }
        // R8850003: a Crit another card granted shows once rolled, declared by neither.
        Row::Outcome => variant.rolled.iter().any(|roll| {
            roll.card() == card
                && (roll.kind() != RolledKind::Crit || CATALOG.get(card).is_some_and(prints_crit))
        }),
    }
}

type Emitted = IndexSet<(String, Row)>;

fn read(reader: &SummaryReader, emitted: &mut Emitted) {
    for player in [P1, P2] {
        let seat = reader.seat(player, Vec::new());
        let played = seat.played.iter().zip(seat.played_variants.into_iter().flatten());
        let made = [seat.created_used, seat.created_played, seat.cast_or_summoned];
        let made: Vec<CreatedUse> = made.into_iter().flatten().flatten().collect();
        let used = made.iter().map(|used| (&used.card, used.variant.clone()));
        for (card, variant) in played.chain(used) {
            let Some(variant) = variant else {
                continue;
            };
            for row in ROWS {
                if holds(card, &variant, row) {
                    emitted.insert((card.clone(), row));
                }
            }
        }
    }
}

fn about(state: &GameState, action: &ActionBody, id: &str) -> bool {
    let instance = match action {
        ActionBody::Play { instance_id, .. } | ActionBody::Activate { instance_id, .. } => instance_id,
        ActionBody::Attack { attacker_id, .. } => attacker_id,
        _ => return false,
    };
    find_instance(state, instance).is_some_and(|card| card.def_id == id)
}

/// Whether a recorded `row` is the card's own to show: declared by its definition, or by a script's modes.
fn told(id: &str, def: &CardDef, row: Row) -> bool {
    let scripts = &scripts_of()[id];
    let offers = [&scripts.base, &scripts.radiant].into_iter().any(|script| {
        !script.modes.is_empty() || script.activations.iter().any(|activation| !activation.modes.is_empty())
    });
    let texts = [&def.base.text, &def.radiant.text].map(|text| text.to_lowercase());
    let asks = || texts.iter().any(|text| CHOICE_WORDS.iter().any(|word| text.contains(word)));
    declares(def, row) || (row == Row::Choice && (offers || asks()))
}

/// The card a token `<card>-<n>` is numbered after, which makes it; any other card itself.
fn maker(id: &str) -> &str {
    let card = id.rsplit_once('-').map_or(id, |(card, _)| card);
    if CATALOG.contains_key(card) { card } else { id }
}

/// One game about `id`, held by both seats with its maker among what its line of play needs.
fn play(id: &str, at: usize, steps: usize, emitted: &mut Emitted) {
    let radiant = at % 2 == 1;
    let copy = json!({ "defId": id, "radiant": radiant });
    let maker = maker(id);
    let made = json!({ "defId": maker, "radiant": radiant });
    let seed = format!("stats-audit-{id}-{at}");
    let side = json!({
        "mana": 10,
        "hand": [copy, made, "core-008", "core-005"],
        "library": [copy, "traininggrounds-008", "core-005", made, "core-010", "core-008", "core-005", "core-008"],
        "field": ["core-008", "core-008"],
        "graveyard": ["core-008", "core-005"],
    });
    let mut state = scenario(json!({ "seed": seed, "p1": side, "p2": side })).state().clone();
    let mut rng = create_rng(&seed, 0);
    let mut reader = SummaryReader::new(&state);
    for n in 0..steps {
        let Some(player) = seat_to_act(&state).filter(|_| state.result.is_none()) else {
            break;
        };
        let focused: Vec<ActionBody> = subsystems::policy_actions(&state, player, Default::default())
            .into_iter()
            .filter(|action| about(&state, action, id) || about(&state, action, maker))
            .collect();
        let body = if !focused.is_empty() && rng.chance(FOCUS_CHANCE) {
            rng.pick(&focused).cloned()
        } else {
            subsystems::choose_action(&state, player, &mut rng)
        };
        let action = Action::new(body.expect("an action"), player, format!("a{n}"));
        let result = reduce(&state, &action);
        assert!(result.error.is_none(), "{seed}: {:?}", result.error);
        reader.step(&state, Some(&action), &result.events, &result.state);
        state = result.state;
    }
    read(&reader, emitted);
}

/// One of `PARTS` even shares of the catalog, so the test runner spreads the games over its threads.
fn audit(part: usize) {
    register_all();
    let mut emitted = Emitted::new();
    let mut wrong: Vec<String> = Vec::new();
    for (id, def) in CATALOG.iter().skip(part).step_by(PARTS) {
        let wanted: Vec<Row> = ROWS
            .into_iter()
            .filter(|row| {
                declares(def, *row) && !UNFILLED.iter().any(|(card, kept, _)| card == id && kept == row)
            })
            .collect();
        for at in 0..GAMES {
            if at >= FACES && wanted.iter().all(|row| emitted.contains(&(id.clone(), *row))) {
                break;
            }
            play(id, at, if wanted.is_empty() { PLAIN_STEPS } else { STEPS }, &mut emitted);
        }
        for row in wanted {
            if !emitted.contains(&(id.clone(), row)) {
                wrong.push(format!("{id} {} declares {row:?}, which no game fills", def.name));
            }
        }
    }
    for (id, row) in &emitted {
        // A card made in play (fused, crafted) is in no catalog row.
        let Some(def) = CATALOG.get(id.as_str()) else {
            continue;
        };
        let excused = UNDECLARED.iter().any(|(card, kept, _)| card == id && kept == row);
        if told(id, def, *row) == excused {
            wrong.push(format!("{id} {} records {row:?}: declare it, or excuse it once", def.name));
        }
    }
    let stale = UNFILLED.iter().filter(|(id, row, _)| !declares(&CATALOG[*id], *row));
    wrong.extend(stale.map(|(id, row, why)| format!("{id} {row:?} needs no excuse: {why}")));
    assert!(wrong.is_empty(), "{wrong:#?}");
}

#[test]
fn r8856001_each_card_records_what_it_declares_and_nothing_else() {
    audit(0);
}

#[test]
fn r8856001_the_second_share_records_what_it_declares() {
    audit(1);
}

#[test]
fn r8856001_the_third_share_records_what_it_declares() {
    audit(2);
}

#[test]
fn r8856001_the_last_share_records_what_it_declares() {
    audit(3);
}
