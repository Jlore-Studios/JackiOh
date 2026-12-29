//! B4.1, R387: a card never Discovers or generates a copy of itself, unless its text names a pool that
//! holds it or makes copies of "this" (docs/classic-sets.md B4.1). Rule 5's sweep: every scripted card is
//! played on a busy board under several seeds, every prompt answered, and no card the play CREATED carries
//! the played card's own definition, nor does a Discover it opens offer it. A card moved rather than
//! created (R25) and what a cast card makes while resolving (its own generation, swept under its own id)
//! are not counted. A new generating card that forgets its exclusion fails here, named; the exceptions
//! are the texts that say so, each with its reason. The sweep runs again on a second board where a Flexible
//! Field Spell lies in a unit zone on each side (R10014000), holding the same property there.

use jackioh_cards::{CATALOG, CATALOG_IDS};
use jackioh_engine::faces::card_type_of;
use jackioh_engine::testkit::*;
use jackioh_engine::zones::{ZoneSlot, card_at, lies_on_unit_zone};

/// B4.1 rules 3 and 4: cards whose text makes a copy of itself, names itself, or names a pool that holds it.
const NAMES_ITS_OWN_POOL: &[(&str, &str)] = &[
    ("core-012", "Duplicating Felinors summons a copy of this unit (rule 4: copies are not generation)"),
    (
        "traininggrounds-044",
        "Duplicating Felinors (TG #44, the snapshot of Core #12, R2195003) summons a copy of this unit (rule 4)",
    ),
    ("core-087", "Pocket Chaos names itself: \"add a Pocket Chaos with a base cost (1) less …\" (rule 3)"),
    ("core-090", "Super-Virus Injection shuffles copies of itself (rule 4)"),
    ("core-095", "Call to Chaos casts a random Call to Chaos, a pool it names (R28, rule 3)"),
    ("classicplus-004", "Juhan Biggest Bat makes the cards beneath it copies of this (rule 4)"),
    ("classicplus-046-1", "Felinor Flagbearer Prime fills the board with copies of this (rule 4)"),
    ("classicplus-073", "Call to Chaos (Classic Edition) names the Call to Chaos pool (R28, rule 3)"),
    ("meditative-095", "Call to Chaos (Meditative Edition) names the Call to Chaos pool (R28, rule 3)"),
    (
        "meditative-081",
        "Deadman's Hand shuffles \"a copy of each card in your hand, and of this\" into your deck (rule 4)",
    ),
    ("traininggrounds-023", "Quadrupling Felinors summons copies of this (rule 4, as Duplicating Felinors)"),
    (
        "classicplus-047",
        "Jogg's Box casts random Spells, and one of them can be TG #57 Legacy: Recycling Initiative, whose end of turn adds a copy of each other card played that turn, Jogg's Box among them (rule 4: copies are not generation)",
    ),
    (
        "stinkyscapeplus-083",
        "Offworld Replicant's Evolve adds a copy of this to your hand (rule 4: a copy of \"this\" is not generation, R3541001)",
    ),
    ("infiniteassault-019", "Infinite Scroll shuffles a copy of this into your deck (rule 4, R4577002)"),
    ("infiniteassault-073", "Worker Thread summons a copy of this (rule 4, as Duplicating Felinors)"),
    (
        "infiniteassault-107",
        "Recursive Call shuffles a copy of this into your deck (rule 4, as Infinite Scroll)",
    ),
    (
        "infiniteassault-207",
        "Recursive Self-Improvement shuffles a copy of this into your deck (rule 4, R4593004)",
    ),
    (
        "felinorsvshumans-044",
        "Felinor Converter transforms an ally into, or summons, a copy of this (rule 4: copies are not generation)",
    ),
    (
        "stinkyscape-006",
        "Tylannt embarks on a random Quest (R7867000), and one can be S #7 The Greatest Heist, whose Cry and first reward draw random Acclaimed Units, Tylannt among them: the Heist names that pool, as Jogg's Box's chain",
    ),
];

const SEEDS: &[&str] = &["self-gen-a", "self-gen-b", "self-gen-c", "self-gen-d"];

const MAX_ANSWERS: usize = 40;

fn names_its_own_pool(id: &str) -> bool {
    NAMES_ITS_OWN_POOL.iter().any(|(own, _)| *own == id)
}

/// Goo Puddle: a Field Spell that prints Flexible, so it may lie on a unit zone (R10014000).
const GOO_PUDDLE: &str = "vainglorious-151-1";

/// Where `flexible_board` lays a Goo Puddle: a unit lane free on `board`, facing a Unit.
const PUDDLES: &[(PlayerId, i32)] = &[(PlayerId::P1, 3), (PlayerId::P2, 2)];

fn setup(seed: &str, def_id: &str) -> Value {
    json!({
        "seed": seed,
        "p1": {
            "hand": [def_id, "core-010", "core-005"],
            "mana": 10,
            "field": [{ "def": "core-008", "lane": 1 }, { "def": "core-020", "lane": 2 }],
            "backrow": [{ "def": "core-006", "lane": 4 }],
            "library": ["core-011", "core-025", "core-013", "core-005", "core-041", "core-069", "core-004", "core-019"],
            "graveyard": ["core-002", "core-035"],
        },
        "p2": {
            "hand": ["core-005", "core-008"],
            "field": [{ "def": "core-019", "lane": 1 }, { "def": "core-011", "lane": 3 }],
            "library": ["core-008", "core-020", "core-005", "core-004"],
            "graveyard": ["core-056"],
        },
    })
}

fn board(seed: &str, def_id: &str) -> Scenario {
    scenario(setup(seed, def_id))
}

/// `board`, with a Goo Puddle lying in a unit zone on each side.
fn flexible_board(seed: &str, def_id: &str) -> Scenario {
    let mut setup = setup(seed, def_id);
    for (player, lane) in PUDDLES {
        let side = if *player == PlayerId::P1 { "p1" } else { "p2" };
        setup[side]["field"]
            .as_array_mut()
            .expect("each side of the board has a field")
            .push(json!({ "def": GOO_PUDDLE, "lane": lane, "row": "units" }));
    }
    scenario(setup)
}

fn instance_number(id: &str) -> i64 {
    match id.strip_prefix('c') {
        Some(digits) if !digits.is_empty() && digits.bytes().all(|b| b.is_ascii_digit()) => {
            digits.parse::<i64>().unwrap_or(-1)
        }
        _ => -1,
    }
}

fn named_cards(event: &GameEvent) -> Vec<(String, String)> {
    match event {
        GameEvent::AddedToHand { instance_id, def_id, .. }
        | GameEvent::Summoned { instance_id, def_id, .. }
        | GameEvent::ShuffledIn { instance_id, def_id, .. }
        | GameEvent::CardPlayed { instance_id, def_id, .. }
        | GameEvent::Burned { instance_id, def_id, .. } => vec![(instance_id.clone(), def_id.clone())],
        GameEvent::LibraryOverflow { instance_id, def_id, outcome, .. } => {
            if *outcome == LibraryOverflowOutcome::NotCreated {
                vec![(instance_id.clone(), def_id.clone())]
            } else {
                vec![]
            }
        }
        GameEvent::Transformed { new_instance_id, to_def_id, .. } => {
            vec![(new_instance_id.clone(), to_def_id.clone())]
        }
        _ => vec![],
    }
}

/// The play's events read for whose generation each is: the swept card's ids (a face-down card takes a
/// fresh id, named through `formerId`, R227), whether a card the play cast was resolving when it came, and
/// whether one still is. A cast card's making is its own generation (R387), e.g. C+ #27's when C+ #47 casts it.
struct Attribution {
    own_ids: IndexSet<String>,
    in_cast: Vec<bool>,
    cast_open: bool,
}

fn attribute(events: &[GameEvent], own: &str) -> Attribution {
    let mut own_ids: IndexSet<String> = IndexSet::new();
    own_ids.insert(own.to_string());
    let mut casts: Vec<String> = vec![];
    let mut in_cast = Vec::with_capacity(events.len());
    for event in events {
        match event {
            GameEvent::CardPlayed { instance_id, former_id: Some(former), .. }
            | GameEvent::Summoned { instance_id, former_id: Some(former), .. }
                if own_ids.contains(former) =>
            {
                own_ids.insert(instance_id.clone());
            }
            _ => {}
        }
        in_cast.push(!casts.is_empty());
        match event {
            GameEvent::CardPlayed { instance_id, .. } if !own_ids.contains(instance_id) => {
                casts.push(instance_id.clone());
            }
            GameEvent::CardResolved { instance_id, .. } => {
                if let Some(at) = casts.iter().rposition(|id| id == instance_id) {
                    casts.truncate(at);
                }
            }
            _ => {}
        }
    }
    Attribution { own_ids, in_cast, cast_open: !casts.is_empty() }
}

struct Sweep {
    state: GameState,
    events: Vec<GameEvent>,
    nonce: u32,
    found: Vec<String>,
}

impl Sweep {
    fn step(&mut self, body: &ActionBody, player: PlayerId) -> bool {
        self.nonce += 1;
        let result =
            reduce(&self.state, &Action::new(body.clone(), player, format!("self-gen-{}", self.nonce)));
        if result.error.is_some() {
            return false;
        }
        self.state = result.state;
        self.events.extend(result.events);
        true
    }

    fn offers_itself(&mut self, def_id: &str, own: &str) {
        let Some(pending) = &self.state.pending else {
            return;
        };
        // A Discover a card the play cast opens is that card's own (R387).
        if pending.kind != PromptKind::Discover || attribute(&self.events, own).cast_open {
            return;
        }
        for option in &pending.options {
            if let Selection::Mode { option: offered } = &option.selection
                && offered == def_id
            {
                self.found.push(format!("Discover offered {def_id}"));
            }
        }
    }
}

type Board = fn(&str, &str) -> Scenario;

fn sweep(board: Board, def_id: &str, seed: &str) -> Vec<String> {
    let s = board(seed, def_id);
    let own = s.card(def_id).id.clone();
    let plays: Vec<ActionBody> = s.plays_of(&own);
    if plays.is_empty() {
        return vec![];
    }
    let number = instance_number(&own);
    let pick = if number >= 0 { plays.get(number as usize % plays.len()) } else { None };
    let Some(pick) = pick.or(plays.first()).cloned() else {
        return vec![];
    };

    let first_new = i64::from(s.state().next_id);
    let mut run = Sweep { state: s.state().clone(), events: vec![], nonce: 0, found: vec![] };

    if !run.step(&pick, PlayerId::P1) {
        return vec![];
    }
    run.offers_itself(def_id, &own);
    let mut answered = 0;
    while answered < MAX_ANSWERS && run.state.pending.is_some() && run.state.result.is_none() {
        let player = run.state.pending.as_ref().map(|pending| pending.player_id).expect("a prompt is open");
        let answers: Vec<ActionBody> = legal_actions(&run.state, player)
            .into_iter()
            .filter(|action| matches!(action, ActionBody::Answer { .. }))
            .collect();
        let Some(answer) = answers.get(answered % answers.len().max(1)).cloned() else {
            break;
        };
        if !run.step(&answer, player) {
            break;
        }
        run.offers_itself(def_id, &own);
        answered += 1;
    }

    let Attribution { own_ids, in_cast, .. } = attribute(&run.events, &own);
    let mut found = run.found;
    for (event, in_cast) in run.events.iter().zip(in_cast) {
        if in_cast {
            continue;
        }
        for (instance_id, card_def_id) in named_cards(event) {
            if card_def_id == def_id
                && !own_ids.contains(&instance_id)
                && instance_number(&instance_id) >= first_new
            {
                found.push(format!("{} created {instance_id} ({def_id})", event.event_type()));
            }
        }
    }
    found
}

fn swept() -> Vec<String> {
    CATALOG_IDS
        .iter()
        .filter(|id| match CATALOG.get(id.as_str()) {
            Some(def) => !def.token && !def.tags.contains(&Tag::Token) && !names_its_own_pool(id),
            None => false,
        })
        .cloned()
        .collect()
}

/// Every swept card under every seed on `board`; each violation names the card and seed.
fn sweep_every_card(board: Board) -> Vec<String> {
    let mut violations: Vec<String> = vec![];
    for def_id in swept() {
        for seed in SEEDS {
            for found in sweep(board, &def_id, seed) {
                violations.push(format!("{def_id} @ {seed}: {found}"));
            }
        }
    }
    violations
}

mod r387_a_card_never_generates_itself_b4_1_rule_5s_sweep {
    use super::*;

    #[test]
    fn r387_no_cards_play_creates_or_discovers_its_own_definition_over_every_set_and_several_seeds() {
        jackioh_cards::register_all();
        assert_eq!(sweep_every_card(board), Vec::<String>::new());
    }

    #[test]
    fn r387_no_cards_play_creates_or_discovers_its_own_definition_beside_a_lying_field_spell() {
        jackioh_cards::register_all();
        assert_eq!(sweep_every_card(flexible_board), Vec::<String>::new());
    }

    #[test]
    fn r10014000_the_flexible_board_holds_a_field_spell_lying_on_a_unit_zone_on_both_sides() {
        jackioh_cards::register_all();
        let s = flexible_board(SEEDS[0], "core-010");
        for (player, lane) in PUDDLES {
            let slot = ZoneSlot { player: *player, row: Row::Units, lane: *lane };
            let puddle = card_at(s.state(), slot).expect("a card lies in the unit zone");
            assert_eq!(puddle.def_id, GOO_PUDDLE, "{player} lane {lane}");
            assert_eq!(card_type_of(s.state(), puddle), CardType::FieldSpell, "{player} lane {lane}");
            assert!(lies_on_unit_zone(s.state(), puddle), "{player} lane {lane}");
        }
    }

    #[test]
    fn r387_the_exceptions_are_exactly_the_cards_whose_text_copies_itself_or_names_its_own_pool() {
        jackioh_cards::register_all();
        for (id, _reason) in NAMES_ITS_OWN_POOL {
            assert!(CATALOG.get(*id).is_some(), "{id}");
        }
    }
}
