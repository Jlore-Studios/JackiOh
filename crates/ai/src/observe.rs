//! What the AI's seat may know (R185, SPEC §9.9): `GameState` with hidden opponent information redacted
//! before determinization and search, public history kept. See
//! https://github.com/Jlore-Studios/JackiOh/blob/636d34b9a749d069264b438f761b82c9238e2bd7/docs/polish/3-ai.md

use std::cmp::Ordering;

use indexmap::{IndexMap, IndexSet};
use jackioh_engine::faces::card_type_of;
use jackioh_engine::query::tags_of;
use jackioh_engine::view_for::{
    HIDDEN_COST, HIDDEN_ID, HIDDEN_OPTION_LABEL, HIDDEN_POSITION, other_seats_option_count,
};
use jackioh_engine::{
    ANSWER_KEY, AttackHealth, CardInstance, CardType, Counters, GameEvent, GameState, PLAYER_IDS,
    PendingChoice, PlayerId, PromptOption, Resume, SETUP_WORK, Selection, Tag, Zone, active_units_of,
    announced_face_down_to, backrow_is_public, effective_cost, find_def, find_instance, find_instance_mut,
    handicap_of, mulligan_prompt_for, unclamped_attack, unit_view,
};
use jackioh_engine::{CostOptions, subsystems};
use serde_json::Value;

pub const HIDDEN_DEF_ID: &str = "ai:hidden";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Place {
    Hand(usize),
    Library(usize),
    Graveyard(usize),
    Exile(usize),
    Resolving(usize),
    Unit(usize, usize),
    Backrow(usize),
    /// B5 E21: a backrow pile's dormant card (lane, depth).
    BackrowPile(usize, usize),
    /// R446: a carrier's Unit (lane).
    Carried(usize),
}

fn every_place(state: &GameState) -> Vec<(PlayerId, Place)> {
    let mut out: Vec<(PlayerId, Place)> = Vec::new();
    for player in PLAYER_IDS {
        let side = &state.players[player];
        out.extend((0..side.hand.len()).map(|at| (player, Place::Hand(at))));
        out.extend((0..side.library.len()).map(|at| (player, Place::Library(at))));
        out.extend((0..side.graveyard.len()).map(|at| (player, Place::Graveyard(at))));
        out.extend((0..side.exile.len()).map(|at| (player, Place::Exile(at))));
        out.extend((0..side.resolving.len()).map(|at| (player, Place::Resolving(at))));
        for (lane, pile) in side.units.iter().enumerate() {
            if let Some(pile) = pile {
                out.extend((0..pile.len()).map(|depth| (player, Place::Unit(lane, depth))));
            }
        }
        for (lane, card) in side.backrow.iter().enumerate() {
            if card.is_some() {
                out.push((player, Place::Backrow(lane)));
            }
        }
        // B5 E21, R446: a backrow pile's dormant cards and a carrier's Unit count too.
        for (lane, pile) in side.backrow_piles.iter().flatten().enumerate() {
            out.extend((0..pile.len()).map(|depth| (player, Place::BackrowPile(lane, depth))));
        }
        for (lane, card) in side.carried.iter().flatten().enumerate() {
            if card.is_some() {
                out.push((player, Place::Carried(lane)));
            }
        }
    }
    out
}

fn card_at(state: &GameState, player: PlayerId, place: Place) -> Option<&CardInstance> {
    let side = &state.players[player];
    match place {
        Place::Hand(at) => side.hand.get(at),
        Place::Library(at) => side.library.get(at),
        Place::Graveyard(at) => side.graveyard.get(at),
        Place::Exile(at) => side.exile.get(at),
        Place::Resolving(at) => side.resolving.get(at),
        Place::Unit(lane, depth) => side
            .units
            .get(lane)
            .and_then(|pile| pile.as_ref())
            .and_then(|pile| pile.get(depth)),
        Place::Backrow(lane) => side.backrow.get(lane).and_then(|card| card.as_ref()),
        Place::BackrowPile(lane, depth) => side
            .backrow_piles
            .as_ref()
            .and_then(|piles| piles.get(lane))
            .and_then(|pile| pile.get(depth)),
        Place::Carried(lane) => side
            .carried
            .as_ref()
            .and_then(|row| row.get(lane))
            .and_then(|card| card.as_ref()),
    }
}

fn card_at_mut(state: &mut GameState, player: PlayerId, place: Place) -> Option<&mut CardInstance> {
    let side = &mut state.players[player];
    match place {
        Place::Hand(at) => side.hand.get_mut(at),
        Place::Library(at) => side.library.get_mut(at),
        Place::Graveyard(at) => side.graveyard.get_mut(at),
        Place::Exile(at) => side.exile.get_mut(at),
        Place::Resolving(at) => side.resolving.get_mut(at),
        Place::Unit(lane, depth) => side
            .units
            .get_mut(lane)
            .and_then(|pile| pile.as_mut())
            .and_then(|pile| pile.get_mut(depth)),
        Place::Backrow(lane) => side.backrow.get_mut(lane).and_then(|card| card.as_mut()),
        Place::BackrowPile(lane, depth) => side
            .backrow_piles
            .as_mut()
            .and_then(|piles| piles.get_mut(lane))
            .and_then(|pile| pile.get_mut(depth)),
        Place::Carried(lane) => side
            .carried
            .as_mut()
            .and_then(|row| row.get_mut(lane))
            .and_then(|card| card.as_mut()),
    }
}

/// `c17` → 17; a non-minted id sorts last.
fn instance_number(id: &str) -> f64 {
    match id.strip_prefix('c') {
        Some(digits) if !digits.is_empty() && digits.bytes().all(|b| b.is_ascii_digit()) => {
            digits.parse::<f64>().unwrap_or(f64::INFINITY)
        }
        _ => f64::INFINITY,
    }
}

/// R73: whether `card` was minted for `player`'s opening deck (R184): c1..c{n1} p1's, then p2's.
pub(crate) fn minted_for_deck_of(state: &GameState, player: PlayerId, card: &CardInstance) -> bool {
    let n1 = f64::from(handicap_of(&state.players.p1).deck_size);
    let n2 = f64::from(handicap_of(&state.players.p2).deck_size);
    let (low, high) = if player == PlayerId::P1 {
        (1.0, n1)
    } else {
        (n1 + 1.0, n1 + n2)
    };
    let n = instance_number(&card.id);
    n >= low && n <= high
}

fn by_instance_id(a: &CardInstance, b: &CardInstance) -> Ordering {
    let na = instance_number(&a.id);
    let nb = instance_number(&b.id);
    if na != nb {
        return if na < nb {
            Ordering::Less
        } else {
            Ordering::Greater
        };
    }
    if a.id == b.id {
        return Ordering::Equal;
    }
    if a.id < b.id {
        Ordering::Less
    } else {
        Ordering::Greater
    }
}

/// §10.8, R33, R686, by `view_for`'s `backrow_is_public`: a backrow Trap or Field Trap is its controller's
/// alone until flipped or revealed; a Field Spell is public. A placeholder is never readable.
fn backrow_hidden_from(state: &GameState, card: &CardInstance, seat: PlayerId) -> bool {
    find_def(Some(state), &card.def_id).is_none() || !backrow_is_public(state, card, seat)
}

/// R177, §10.8: a card `seat` sees only face-down (`view_for`'s `is_face_down_to`), offered by its id alone.
fn face_down_to(state: &GameState, card: &CardInstance, seat: PlayerId) -> bool {
    matches!(card.zone, Zone::Field { .. }) && backrow_hidden_from(state, card, seat)
}

fn own_prompt(state: &GameState, seat: PlayerId) -> Option<&PendingChoice> {
    state
        .pending
        .as_ref()
        .or_else(|| mulligan_prompt_for(state, seat))
        .filter(|pending| pending.player_id == seat)
}

/// Instance ids `redact` hides from `seat`: opponent hand (bar the cards revealed to it, R5865300)/library,
/// unrevealed backrow, opponent-minted cards in own library (#87, R73), unshown cards (R312, #83), unless a
/// prompt exposes them (§10.8, R177).
pub fn hidden_instance_ids(state: &GameState, seat: PlayerId) -> IndexSet<String> {
    let opp = seat.opponent();
    let mut hidden: IndexSet<String> = IndexSet::new();

    if !jackioh_engine::revealed_hand::hand_revealed_to(state, opp, seat) {
        for card in &state.players[opp].hand {
            // R5865300, R7599000: a card revealed to the seat one at a time keeps its face.
            if !jackioh_engine::revealed_hand::hand_card_revealed_to(state, card, seat) {
                hidden.insert(card.id.clone());
            }
        }
    }
    for card in &state.players[opp].library {
        hidden.insert(card.id.clone());
    }

    for player in PLAYER_IDS {
        // B5 E21: a face-down card under a backrow pile is as hidden as one on top (R33, R447).
        let side = &state.players[player];
        let tops = side.backrow.iter().flatten();
        let dormant = side.backrow_piles.iter().flatten().flatten();
        // R10742012: as is one lying on a unit zone.
        let units = side.units.iter().flatten().flatten();
        for card in tops.chain(dormant).chain(units) {
            if backrow_hidden_from(state, card, seat) {
                hidden.insert(card.id.clone());
            }
        }
        // R448: a card in the resolving zone awaiting its face-down set is its player's alone.
        for card in &state.players[player].resolving {
            if announced_face_down_to(state, card, seat) {
                hidden.insert(card.id.clone());
            }
        }
    }

    for card in &state.players[seat].library {
        // R5344009: a stolen card (R12) of the opponent's deck put in openly reads as the view lists it.
        let made_its_own = card.owner == seat && card.known_as.is_some();
        if minted_for_deck_of(state, opp, card) && !made_its_own {
            hidden.insert(card.id.clone());
        }
        // R312: a card of the seat's own library it was never shown is as hidden as the opponent's.
        if card.known_as.is_none() {
            hidden.insert(card.id.clone());
        }
    }

    if let Some(pending) = own_prompt(state, seat) {
        for option in &pending.options {
            if let Selection::Instance { instance_id } = &option.selection
                && !find_instance(state, instance_id).is_some_and(|card| face_down_to(state, card, seat))
            {
                hidden.shift_remove(instance_id);
            }
        }
    }

    hidden
}

/// Step 3: the card keeps only the fields the tests' `KEPT_KEYS` lists, each with its reason (identity,
/// zone and lane, public marks, its stay on the field); every other field is cleared, and `SCRUBBED_KEYS`
/// lists those. R351's shown cost and R471's Plague count are restored by `redact`.
fn to_placeholder(card: &mut CardInstance) {
    card.def_id = HIDDEN_DEF_ID.to_string();
    card.radiant = false;
    card.cost_mod = 0;
    card.memory = Default::default();
    card.counters = Counters::default();
    card.granted_keywords = Vec::new();
    // R6554000: nor what a given Lucky or Unlucky cancelled.
    card.given_luck_cancelled = None;
    // MD-B15, R923: no granted tag.
    card.granted_tags = None;
    // R1301, R1176000: Chinese goes with the face.
    card.chinese = None;
    // R10742016.
    card.element = None;
    // ME-ALTPLAY, R1046.
    card.set_as = None;
    // MD-B6, R943.
    card.created = None;
    // R3536002, CLAUDE.md rule 7: a hidden card carries neither Evolve mark.
    card.evolved = None;
    card.enters_evolved = None;
    card.buffs = AttackHealth { attack: 0, health: 0 };
    card.damage = 0;
    card.cost_override = None;
    // R1181003: the Embiggened version's own price.
    card.embiggen_cost_override = None;
    // R4350000: its no-premium mark.
    card.no_embiggen_premium = None;
    card.x = None;
    card.embiggened = None;
    card.return_to_hand_at_end_of_turn = None;
    // R311: what its owner was shown of it going into their library.
    card.known_as = None;
    // R385, R386, B5 E39: its Brittle count, tuning and enchantments go too.
    card.tuning = None;
    card.brittle = None;
    card.enchantments = None;
    card.started_in = None;
    // R1848003: the X it is set at; R2179001: its Temporary count; R429: its play count. Each rides hidden
    // zones, and none is anything a person across the table saw (R97).
    card.fixed_x = None;
    card.temporary = None;
    card.times_played = None;
    // §7: stats and Armor granted to it, and its Vanilla mark, ride a hand card too.
    card.stats_override = None;
    card.armor_override = None;
    // R5865401: a hand card's Mighty progress, and any options it kept.
    card.heroic = None;
    // R5865303: the numbers printed on a made card ride every zone.
    card.stamped = None;
    // R7771007: a hidden card's natural rank, drawn in its owner's hand.
    card.rank = None;
    card.vanilla = false;
}

fn to_placeholder_json(card: &mut Value) {
    let Some(object) = card.as_object_mut() else {
        return;
    };
    object.insert("defId".to_string(), Value::from(HIDDEN_DEF_ID));
    object.insert("radiant".to_string(), Value::Bool(false));
    // A plain `bool` the wire always writes, so it is set, not removed.
    object.insert("vanilla".to_string(), Value::Bool(false));
    object.insert("costMod".to_string(), Value::from(0));
    object.insert("memory".to_string(), Value::Object(serde_json::Map::new()));
    object.insert("counters".to_string(), Value::Object(serde_json::Map::new()));
    object.insert("grantedKeywords".to_string(), Value::Array(Vec::new()));
    object.insert(
        "buffs".to_string(),
        serde_json::json!({ "attack": 0, "health": 0 }),
    );
    object.insert("damage".to_string(), Value::from(0));
    for key in [
        "costOverride",
        "embiggenCostOverride",
        "noEmbiggenPremium",
        "x",
        "embiggened",
        "returnToHandAtEndOfTurn",
        "knownAs",
        "tuning",
        "brittle",
        "enchantments",
        "grantedTags",
        "chinese",
        "element",
        "setAs",
        "created",
        "evolved",
        "entersEvolved",
        // R4592002: deck of origin is hidden.
        "startedIn",
        // R1848003, R2179001, R429, §7: as `to_placeholder`.
        "fixedX",
        "temporary",
        "timesPlayed",
        "statsOverride",
        "armorOverride",
        "heroic",
        "stamped",
        // R6554000: what a given Lucky or Unlucky cancelled.
        "givenLuckCancelled",
        // R7771007: its natural rank.
        "rank",
    ] {
        object.remove(key);
    }
}

fn is_hidden_id(value: Option<&str>, hidden: &IndexSet<String>) -> bool {
    value.is_some_and(|id| hidden.contains(id))
}

fn is_hidden_value(value: Option<&Value>, hidden: &IndexSet<String>) -> bool {
    is_hidden_id(value.and_then(Value::as_str), hidden)
}

/// Step 5: hides a hidden card's `defId` and the redacted fields (R97, R177, R227, R448, R1046, R1180005).
fn scrub_event_value(state: &GameState, seat: PlayerId, event: &mut Value, hidden: &IndexSet<String>) {
    let Some(copy) = event.as_object_mut() else {
        return;
    };
    let instance_hidden = is_hidden_value(copy.get("instanceId"), hidden);
    if instance_hidden {
        if copy.contains_key("defId") {
            copy.insert("defId".to_string(), Value::from(HIDDEN_DEF_ID));
        }
        if copy.contains_key("fromDefId") {
            copy.insert("fromDefId".to_string(), Value::from(HIDDEN_DEF_ID));
        }
    }
    if is_hidden_value(copy.get("newInstanceId"), hidden) && copy.contains_key("toDefId") {
        copy.insert("toDefId".to_string(), Value::from(HIDDEN_DEF_ID));
    }
    if is_hidden_value(copy.get("resultInstanceId"), hidden) && copy.contains_key("defId") {
        copy.insert("defId".to_string(), Value::from(HIDDEN_DEF_ID));
    }
    let kind = copy
        .get("type")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_string();
    match kind.as_str() {
        // R1180005: the answering card is in a hand or a deck; the seat reads which only in its own hand
        // (§9.1).
        "cardResolved" => {
            let own_hand = copy
                .get("answer")
                .and_then(|answer| answer.get("by"))
                .and_then(Value::as_str)
                .and_then(|by| find_instance(state, by))
                .is_some_and(|card| matches!(card.zone, Zone::Hand { player } if player == seat));
            if !own_hand {
                copy.remove("answer");
            }
            if instance_hidden {
                copy.remove("radiant");
            }
        }
        // A hidden card's former face is its own too; R1853003: a Marketplace buy is an add to hand.
        "destroyed" | "libraryOverflow" | "marketBought" => {
            if instance_hidden {
                copy.remove("radiant");
            }
        }
        // R227: a card set face-down took a fresh id and its old one would name it; R1046: a Cloaked set
        // shows neither its X nor its Embiggened.
        "cardPlayed" | "summoned" => {
            if instance_hidden {
                copy.remove("formerId");
                let cloaked = copy
                    .get("instanceId")
                    .and_then(Value::as_str)
                    .and_then(|id| find_instance(state, id))
                    .is_some_and(|card| card.set_as.is_some());
                if cloaked {
                    copy.remove("x");
                    copy.remove("embiggened");
                }
            }
        }
        "controlChanged" => {
            if instance_hidden {
                copy.remove("formerId");
            }
        }
        // R448, R97: the other seat's face-down set, or a play of a now hidden card, shows its zone alone.
        "cardAnnounced" => {
            let face_down = copy.get("faceDown").and_then(Value::as_bool) == Some(true);
            let theirs = copy.get("player").and_then(Value::as_str) != Some(seat.as_str());
            if (face_down && theirs) || instance_hidden {
                if face_down {
                    copy.insert("cardType".to_string(), Value::from(CardType::Trap.as_str()));
                }
                copy.insert("defId".to_string(), Value::from(HIDDEN_DEF_ID));
                if let Some(Value::Array(targets)) = copy.get_mut("targets") {
                    for target in targets.iter_mut() {
                        *target = Value::from(HIDDEN_ID);
                    }
                }
            }
        }
        // §9.1, R97: the slot would give a library's order away.
        "shuffledIn" => {
            copy.insert("position".to_string(), Value::from(HIDDEN_POSITION));
        }
        // R177: a hidden card's cost, or one changed where the seat could not read it, is the card's.
        "costChanged" => {
            let seat_value = Value::from(seat.as_str());
            let hidden_from_seat = copy
                .get("hiddenFrom")
                .and_then(Value::as_array)
                .is_some_and(|players| players.contains(&seat_value));
            if instance_hidden || hidden_from_seat {
                copy.insert("cost".to_string(), Value::from(HIDDEN_COST));
            }
        }
        _ => {}
    }
}

fn scrub_event(state: &GameState, seat: PlayerId, event: &GameEvent, hidden: &IndexSet<String>) -> GameEvent {
    let Ok(mut value) = serde_json::to_value(event) else {
        return event.clone();
    };
    scrub_event_value(state, seat, &mut value, hidden);
    serde_json::from_value::<GameEvent>(value).unwrap_or_else(|_| event.clone())
}

fn belongs_to_hidden(instance_id: Option<&str>, resume: Option<&Resume>, hidden: &IndexSet<String>) -> bool {
    is_hidden_id(instance_id, hidden) || is_hidden_id(resume.and_then(|r| r.instance_id.as_deref()), hidden)
}

/// A kept continuation as `seat` may read it: its captured event (`resume.data.event`, or an interrupted
/// trap firing's `data.firing.event`) is scrubbed like a dispatch event; no answer key (R465); an in-flight
/// `secret_modes` play carries none of its modes (R865).
fn scrub_resume(state: &GameState, seat: PlayerId, resume: &mut Resume, hidden: &IndexSet<String>) {
    if let Some(event) = resume.data.get_mut("event")
        && event.is_object()
    {
        scrub_event_value(state, seat, event, hidden);
    }
    // R113, R185: a prompt-interrupted trap firing keeps its event for `traps::run_owed_firing`.
    if let Some(event) = resume
        .data
        .get_mut("firing")
        .and_then(|firing| firing.get_mut("event"))
        && event.is_object()
    {
        scrub_event_value(state, seat, event, hidden);
    }
    without_answer_key(resume);
    jackioh_engine::secrets::scrub_secret_modes(state, resume, seat);
}

/// R465: a multiple-choice problem's key (`ANSWER_KEY`, Classic+ #42) rides in its prompt's resume data and
/// the tail of its answered step. It never leaves the engine, its own prompt's included.
fn without_answer_key(resume: &mut Resume) {
    resume.data.shift_remove(ANSWER_KEY);
}

/// R2739000, R185: an opponent prompt option that names nothing: a picker's count shows, not its offer.
fn blank_option() -> PromptOption {
    PromptOption {
        key: String::new(),
        label: String::new(),
        selection: Selection::Mode {
            option: String::new(),
        },
        cost: None,
        radiant: None,
    }
}

/// R266, R185: redacts setup's owed mulligan (R224, R265) answers and returned cards (R151).
fn scrub_owed_mulligan(resume: &mut Resume, opp: PlayerId) {
    if resume.hook != SETUP_WORK {
        return;
    }
    let Some(owed) = resume.data.get_mut("owed") else {
        return;
    };
    let Some(copy) = owed.as_object_mut() else {
        return;
    };
    let opp_value = Value::from(opp.as_str());
    if let Some(Value::Array(rest)) = copy.get_mut("rest") {
        for entry in rest.iter_mut() {
            let Some(seat) = entry.as_object_mut() else {
                continue;
            };
            if seat.get("player") != Some(&opp_value) {
                continue;
            }
            let Some(Value::Array(offered)) = seat.get("offered") else {
                continue;
            };
            let keep = Value::Array(offered.clone());
            seat.insert("keep".to_string(), keep);
        }
    }
    let opps_own = copy.get("player") == Some(&opp_value);
    if opps_own && let Some(Value::Array(returned)) = copy.get_mut("returned") {
        for card in returned.iter_mut() {
            to_placeholder_json(card);
        }
    }
}

fn take_one<K: std::hash::Hash + Eq>(counts: &mut IndexMap<K, i32>, key: &K) {
    match counts.get_mut(key) {
        Some(count) if *count > 1 => *count -= 1,
        Some(_) => {
            counts.shift_remove(key);
        }
        None => {}
    }
}

/// R4804000, R451: the opponent's play counts as the seat saw them. A hidden card on their backrow (top or
/// pile, B5 E21) is a face-down play, seen only as a Trap being set (R33, R448): its tags and set come off
/// their per-game counts, and a play of it this turn (its R227 id in `playedIds`) counts as a Trap. A card in
/// the resolving zone is not counted (§10.5 step 4).
fn forget_face_down_plays(state: &GameState, next: &mut GameState, opp: PlayerId, hidden: &IndexSet<String>) {
    let side = &state.players[opp];
    let tops = side.backrow.iter().flatten();
    let dormant = side.backrow_piles.iter().flatten().flatten();
    let units = side.units.iter().flatten().flatten();
    for card in tops.chain(dormant).chain(units) {
        if card.owner != opp || !hidden.contains(&card.id) {
            continue;
        }
        let Some(def) = find_def(Some(state), &card.def_id) else {
            continue;
        };
        let tags: IndexSet<Tag> = tags_of(state, card).into_iter().collect();
        let type_ = card_type_of(state, card);
        let played_now = side.turn_log.played_ids.contains(&card.id);
        let counts = &mut next.players[opp];
        if let Some(log) = counts.game_log.as_mut() {
            for tag in &tags {
                take_one(&mut log.played_by_tag, tag);
            }
            if let Some(by_set) = log.played_by_set.as_mut() {
                take_one(by_set, &def.set);
                if by_set.is_empty() {
                    log.played_by_set = None;
                }
            }
        }
        if played_now
            && type_ != CardType::Trap
            && let Some(types) = counts.turn_log.played_by_type.as_mut()
            && types.get(&type_).is_some_and(|count| *count > 0)
        {
            take_one(types, &type_);
            *types.entry(CardType::Trap).or_insert(0) += 1;
        }
    }
}

/// R185 B10, R7599000: sort the hand's unseen cards by instance id into their own places, each seen card kept
/// where it sits.
fn sort_unseen(side: &mut jackioh_engine::state::PlayerState) {
    let seen = side.revealed_hand_cards.clone().unwrap_or_default();
    let places: Vec<usize> = (0..side.hand.len())
        .filter(|at| !seen.contains(&side.hand[*at].id))
        .collect();
    let mut unseen: Vec<CardInstance> = places.iter().map(|at| side.hand[*at].clone()).collect();
    unseen.sort_by(by_instance_id);
    for (at, card) in places.into_iter().zip(unseen) {
        side.hand[at] = card;
    }
}

/// R185: the state as `seat` may know it. Pure; the input is not mutated.
pub fn redact(state: &GameState, seat: PlayerId) -> GameState {
    let opp = seat.opponent();
    let hidden = hidden_instance_ids(state, seat);
    let mut next = state.clone();

    next.seed = "redacted".to_string();
    next.rng_cursor = 0;
    next.applied = Vec::new();
    // R417: a last board is its own seat's alone (§10.8).
    if let Some(last_boards) = next.last_boards.as_mut() {
        *last_boards.slot(opp) = None;
        if last_boards.get(seat).is_none() {
            next.last_boards = None;
        }
    }
    // R419: C+ #35 Rollback's history holds whole instances, so it goes whole, its previews on the seat's
    // own hand cards kept (R7203050).
    jackioh_engine::preview::keep_mode_previews(state, &mut next, seat);
    next.board_history = None;
    // R3560000: the opponent's once-a-game marks are theirs alone.
    next.players[opp].once_a_game = None;
    // R7599000: and which of the seat's own cards they saw.
    next.players[seat].revealed_hand_cards = None;
    // R3550007: a side snapshot on the opponent's cards is theirs alone (§10.8).
    for (player, place) in every_place(&next) {
        if player != opp {
            continue;
        }
        if let Some(card) = card_at_mut(&mut next, player, place) {
            card.memory
                .shift_remove(jackioh_engine::subsystems::board_history::SIDE_SNAPSHOT_KEY);
        }
    }
    // R676, R678: the opening decks and a Glitch's boards are no seat's to read.
    next.opening = None;
    next.glitch_boards = None;
    // R1956001: Created cards' generators dress a card for its owner's client only; the opponent's would
    // name what made a hidden card.
    next.generators.retain(|id, _| {
        !hidden.contains(id) && find_instance(state, id).is_some_and(|card| card.owner == seat)
    });
    // R4672001, R8748000: so do the makers, but for those the seat is told, whose other readers are not its to
    // know (R7599000).
    next.makers.retain(|id, maker| {
        !hidden.contains(id) && maker.readers.contains(&seat) && find_instance(state, id).is_some()
    });
    for maker in next.makers.values_mut() {
        maker.readers = vec![seat];
    }
    // R7053001: so are held wins' cards, which name the card behind an unrevealed alt-win.
    next.win_cards.clear();
    // R865: the opponent's unrevealed secret choices go; the seat's own and revealed ones stay.
    if let Some(secrets) = next.secrets.as_mut() {
        for secret in secrets.iter_mut() {
            if secret.owner == opp && secret.revealed != Some(true) {
                secret.choice = None;
            }
        }
    }
    // R3558001, R3558002: a waiting meet or lend tells its side's hand order; the opponent's go.
    if let Some(meets) = next.hand_meets.as_mut() {
        meets.retain(|meet| meet.player == seat);
        if meets.is_empty() {
            next.hand_meets = None;
        }
    }
    if let Some(lends) = next.radiance_lends.as_mut() {
        lends.retain(|lend| lend.player == seat);
        if lends.is_empty() {
            next.radiance_lends = None;
        }
    }

    // Jlore Jlards: a reward's id would name one of the opponent's hidden cards.
    if let Some(jlards) = next.jlards.as_mut() {
        jlards.sides[opp].free.retain(|id| !hidden.contains(id));
    }

    // R4804000: the opponent's play counts drop what only their face-down plays told.
    forget_face_down_plays(state, &mut next, opp, &hidden);

    // Step 3: every hidden card becomes a placeholder (R351 backrow cost, SURFACE §14.1 idempotence).
    for (player, place) in every_place(&next) {
        let Some(card) = card_at(&next, player, place) else {
            continue;
        };
        if !hidden.contains(&card.id) {
            continue;
        }
        // R447: only a zone's top card, and a face-down Trap acting on a unit zone (R10742012), shows its cost;
        // one buried in a pile (B5 E21) keeps no price.
        let back_shows = match place {
            Place::Backrow(_) => true,
            Place::Unit(..) => jackioh_engine::zones::acts_on_field(&next, card),
            _ => false,
        };
        let shown_cost = if !back_shows {
            None
        } else if card.def_id == HIDDEN_DEF_ID {
            card.cost_override
        } else {
            Some(effective_cost(&next, card, CostOptions::default()))
        };
        // R471: Plague Counters are public wherever they sit, so a placeholder keeps the count (#831).
        let plague = if back_shows { card.counters.plague } else { None };
        if let Some(card) = card_at_mut(&mut next, player, place) {
            to_placeholder(card);
            if let Some(shown) = shown_cost {
                card.cost_override = Some(shown);
            }
            card.counters.plague = plague;
        }
    }
    // R2691000 (R311, R386): every other card of the seat's library reads as its owner's list shows it
    // (R310): the `knownAs` definition and face, its Created mark (R943), nothing a change inside the library
    // wrote. One the seat's open prompt offers stays in full (§10.8). A second pass is a no-op.
    let offered: IndexSet<String> = own_prompt(state, seat)
        .map(|pending| {
            pending
                .options
                .iter()
                .filter_map(|option| match &option.selection {
                    Selection::Instance { instance_id } => Some(instance_id.clone()),
                    _ => None,
                })
                .collect()
        })
        .unwrap_or_default();
    for card in next.players[seat].library.iter_mut() {
        if hidden.contains(&card.id) || offered.contains(&card.id) {
            continue;
        }
        let Some(known) = card.known_as.clone() else {
            continue;
        };
        let created = card.created;
        to_placeholder(card);
        card.def_id = known.def_id.clone();
        card.radiant = known.radiant;
        card.known_as = Some(known);
        card.created = created;
    }
    // R1853003, R2250002: the opponent's lots and buys are theirs alone.
    if let Some(market) = next.marketplace.as_mut() {
        market.offers.retain(|offer| offer.owner != Some(opp));
        for offer in market.offers.iter_mut() {
            offer.bought[opp] = 0;
        }
    }
    // R1845000: no seat reads a hidden Nerf, its owner included.
    jackioh_engine::state::forget_hidden_nerfs(&mut next);
    // R5238001: and believes a secret grant's disguise on each card the seat does not control.
    jackioh_engine::effects::secret_grant::believe_secret_grants(&mut next, seat);

    // R185 B10: a hand revealed to the seat keeps the order its view shows; R7599000: a card revealed one at a
    // time keeps its place, the rest sorted into the places left.
    if !jackioh_engine::revealed_hand::hand_revealed_to(state, opp, seat) {
        sort_unseen(&mut next.players[opp]);
    }
    next.players[opp].library.sort_by(by_instance_id);
    next.players[seat].library.sort_by(by_instance_id);

    next.trigger_queue
        .retain(|entry| !belongs_to_hidden(Some(entry.instance_id.as_str()), Some(&entry.resume), &hidden));
    for entry in next.trigger_queue.iter_mut() {
        scrub_resume(state, seat, &mut entry.resume, &hidden);
    }

    let mut cursor = next.work_cursor as i64;
    let mut kept_work = Vec::with_capacity(next.work.len());
    for (index, mut item) in std::mem::take(&mut next.work).into_iter().enumerate() {
        if belongs_to_hidden(None, Some(&item.resume), &hidden) {
            if index < next.work_cursor {
                cursor -= 1;
            }
            continue;
        }
        scrub_resume(state, seat, &mut item.resume, &hidden);
        scrub_owed_mulligan(&mut item.resume, opp);
        kept_work.push(item);
    }
    next.work_cursor = cursor.min(kept_work.len() as i64).max(0) as usize;
    next.work = kept_work;

    next.echo_queue
        .retain(|entry| !belongs_to_hidden(Some(entry.instance_id.as_str()), None, &hidden));
    next.delayed
        .retain(|entry| !belongs_to_hidden(None, Some(&entry.resume), &hidden));
    for entry in next.delayed.iter_mut() {
        scrub_resume(state, seat, &mut entry.resume, &hidden);
    }
    for entry in next.dispatch.iter_mut() {
        entry.event = scrub_event(state, seat, &entry.event, &hidden);
    }
    if let Some(pending) = next.pending.as_mut() {
        scrub_resume(state, seat, &mut pending.resume, &hidden);
    }

    // R602: what a hidden card visibly does stays: a face-down trap's aura is live (R403) and a unit's stats
    // are public, so every unit keeps its shown stats, the difference going on its buffs. R4803000: taken on
    // the shown Attack, floored at 0 (§10.4): one they left alone keeps its raw Attack (R150), one they
    // changed takes the shown value (R185).
    for player in PLAYER_IDS {
        let ids: Vec<String> = active_units_of(&next, player)
            .iter()
            .map(|unit| unit.id.clone())
            .collect();
        for id in ids {
            let Some(shown) = find_instance(state, &id) else {
                continue;
            };
            let truth = unit_view(state, shown);
            let attack_delta = match find_instance(&next, &id) {
                Some(unit) => {
                    let raw = unclamped_attack(&next, unit);
                    if raw.max(0) == truth.attack {
                        0
                    } else {
                        truth.attack - raw
                    }
                }
                None => continue,
            };
            if let Some(unit) = find_instance_mut(&mut next, &id) {
                unit.buffs.attack += attack_delta;
            }
            let health_delta = match find_instance(&next, &id) {
                Some(unit) => truth.max_health - unit_view(&next, unit).max_health,
                None => continue,
            };
            if let Some(unit) = find_instance_mut(&mut next, &id) {
                unit.buffs.health += health_delta;
            }
        }
    }

    // Step 7: the opponent's prompt shows only that it is open and whose (R81), plus a card picker's count
    // (R2739000), in blank options; so does its mulligan while both are open (R265, R266).
    if let Some(pending) = next.pending.as_mut()
        && pending.player_id == opp
    {
        let shown = other_seats_option_count(state, seat).unwrap_or(0);
        pending.options = (0..shown).map(|_| blank_option()).collect();
    }
    if let Some(open) = next.mulligan.as_mut() {
        let theirs = &mut open[opp];
        theirs.prompt.options = Vec::new();
        theirs.prompt.max = 0;
        if theirs.keep.is_some() {
            theirs.keep = Some(Vec::new());
        }
    }

    // R177: the seat's own prompt's option of a card it may not read shows the view's face-down label, no
    // Radiant face; its key, selection and cost (R351) stay.
    if let Some(pending) = next.pending.as_mut()
        && pending.player_id == seat
    {
        for option in pending.options.iter_mut() {
            if let Selection::Instance { instance_id } = &option.selection
                && hidden.contains(instance_id)
            {
                option.label = HIDDEN_OPTION_LABEL.to_string();
                option.radiant = None;
            }
        }
    }

    // Step 6, R5666000: a transient definition (R77, R179) stays while a string the redaction leaves names
    // it, as a value or a key (R243). Steps 1 to 7 made every hidden card a placeholder, so a definition only
    // a hidden card uses is named by nothing and goes (R185). A hidden card's own open prompt is not the
    // seat's to read, so its continuation names nothing. Fusion definitions keep what they are made of.
    let hidden_prompt = next
        .pending
        .as_ref()
        .is_some_and(|pending| belongs_to_hidden(None, Some(&pending.resume), &hidden));
    let mut transient: IndexSet<String> = IndexSet::new();
    let mut keep: Vec<String> = named_transient_defs(&next, hidden_prompt).into_iter().collect();
    while let Some(def_id) = keep.pop() {
        if !transient.insert(def_id.clone()) {
            continue;
        }
        for id in subsystems::fused_ingredients(&next, &def_id).unwrap_or_default() {
            if next.transient_defs.contains_key(&id) {
                keep.push(id);
            }
        }
    }
    next.transient_defs.retain(|def_id, _| transient.contains(def_id));

    // Step 8, R4824000: the id counter, from what the redaction still names; set last,
    // so a second pass keeps it.
    next.next_id = first_unnamed_id(&next);

    next
}

/// `GameState.transient_defs`, `GameState.pending` and `PendingChoice.resume` as a state serializes.
const TRANSIENT_DEFS_FIELD: &str = "transientDefs";
const PENDING_FIELD: &str = "pending";
const RESUME_FIELD: &str = "resume";

/// R5666000, R243: the transient definitions a string anywhere in `state` names, as a value or a key, save
/// in `transient_defs` itself and, when `skip_prompt_resume`, the open prompt's continuation. A state that
/// does not serialize names them all (none does, §10.1).
fn named_transient_defs(state: &GameState, skip_prompt_resume: bool) -> IndexSet<String> {
    fn note(text: &str, state: &GameState, named: &mut IndexSet<String>) {
        if state.transient_defs.contains_key(text) {
            named.insert(text.to_string());
        }
    }
    fn walk(value: &Value, state: &GameState, named: &mut IndexSet<String>) {
        match value {
            Value::String(text) => note(text, state, named),
            Value::Array(items) => items.iter().for_each(|item| walk(item, state, named)),
            Value::Object(fields) => {
                for (key, item) in fields {
                    note(key, state, named);
                    walk(item, state, named);
                }
            }
            Value::Null | Value::Bool(_) | Value::Number(_) => {}
        }
    }
    if state.transient_defs.is_empty() {
        return IndexSet::new();
    }
    let Ok(mut value) = serde_json::to_value(state) else {
        return state.transient_defs.keys().cloned().collect();
    };
    if let Some(fields) = value.as_object_mut() {
        fields.remove(TRANSIENT_DEFS_FIELD);
        if skip_prompt_resume
            && let Some(pending) = fields.get_mut(PENDING_FIELD).and_then(Value::as_object_mut)
        {
            pending.remove(RESUME_FIELD);
        }
    }
    let mut named = IndexSet::new();
    walk(&value, state, &mut named);
    named
}

/// R4824000: prefixes of the ids `GameState.next_id` numbers that a state may name: instances (`c`), prompts
/// (`q`), secret choices (`secret-`); an Echo's waiting repeat too, as `e<n>`, on its queue alone.
pub(crate) const INSTANCE_ID_PREFIX: &str = "c";
const MINTED_ID_PREFIXES: [&str; 3] = [INSTANCE_ID_PREFIX, "q", "secret-"];
const ECHO_ID_PREFIX: &str = "e";

/// R4824000: the number after `prefix` in `text` when all digits follow it (`q17` → 17).
pub(crate) fn number_after(text: &str, prefix: &str) -> Option<u32> {
    let digits = text.strip_prefix(prefix)?;
    if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    digits.parse::<u32>().ok()
}

/// R4824000, R185: one past the highest id number `state` names (any string or key), so a simulation mints
/// only unnamed ids. A state that fails to serialize (§10.1) keeps its counter.
fn first_unnamed_id(state: &GameState) -> u32 {
    fn note(text: &str, high: &mut u32) {
        for prefix in MINTED_ID_PREFIXES {
            if let Some(number) = number_after(text, prefix) {
                *high = (*high).max(number);
            }
        }
    }
    fn walk(value: &Value, high: &mut u32) {
        match value {
            Value::String(text) => note(text, high),
            Value::Array(items) => items.iter().for_each(|item| walk(item, high)),
            Value::Object(fields) => {
                for (key, item) in fields {
                    note(key, high);
                    walk(item, high);
                }
            }
            _ => {}
        }
    }
    let Ok(value) = serde_json::to_value(state) else {
        return state.next_id;
    };
    let mut high = 0;
    walk(&value, &mut high);
    for item in &state.echo_queue {
        if let Some(number) = number_after(&item.id, ECHO_ID_PREFIX) {
            high = high.max(number);
        }
    }
    high + 1
}

/// R188: the opponent offered a draw this turn and it is unanswered.
pub fn unanswered_draw_offer(state: &GameState, seat: PlayerId) -> bool {
    let off = seat.opponent();
    let side = &state.players[off];
    let offer = &side.draw_offer;
    state.active == off
        && state.phase == jackioh_engine::Phase::Main
        && state.pending.is_none()
        && offer.offered_turn == Some(state.turn)
        && offer.blocked_until.unwrap_or(0) <= side.turns_started
}

/// Whether `seat` owes an action: a prompt, its own open mulligan (R265), its main phase, or a draw offer.
pub fn ai_to_act(state: &GameState, seat: PlayerId) -> bool {
    if state.result.is_some() {
        return false;
    }
    if let Some(pending) = &state.pending
        && pending.player_id == seat
    {
        return true;
    }
    if state.pending.is_none() && mulligan_prompt_for(state, seat).is_some() {
        return true;
    }
    if state.pending.is_none() && state.active == seat && state.phase == jackioh_engine::Phase::Main {
        return true;
    }
    unanswered_draw_offer(state, seat)
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use jackioh_engine::testkit::scenario;
    use serde_json::json;

    use super::*;

    /// Every key `to_placeholder` and `to_placeholder_json` clear or replace (R185, SPEC §9.9), as the wire
    /// writes it. The two functions are one promise kept twice: a `CardInstance` field added to one arm needs
    /// the other arm, an entry here and a non-default value in `fully_populated_card` below. Every other key
    /// is in `KEPT_KEYS`, with its reason.
    const SCRUBBED_KEYS: [&str; 36] = [
        "defId",
        "radiant",
        "vanilla",
        "costMod",
        "memory",
        "counters",
        "grantedKeywords",
        "buffs",
        "damage",
        "costOverride",
        "embiggenCostOverride",
        "noEmbiggenPremium",
        "x",
        "embiggened",
        "returnToHandAtEndOfTurn",
        "knownAs",
        "tuning",
        "brittle",
        "enchantments",
        "grantedTags",
        "chinese",
        "element",
        "setAs",
        "created",
        "evolved",
        "entersEvolved",
        "startedIn",
        "fixedX",
        "temporary",
        "timesPlayed",
        "statsOverride",
        "armorOverride",
        "heroic",
        "stamped",
        "givenLuckCancelled",
        "rank",
    ];

    const IDENTITY: &str = "identity and place: the seat sees that a card is there, whose it is and where";
    const PUBLIC: &str = "public by definition (R33, R638): a hidden card is never face-up or revealed";
    const FIELD_STAY: &str = "the card's stay on the field, which R78's reset clears as it leaves (`zones::reset_instance`): \
         no hand or library card holds it";
    const PUBLIC_HISTORY: &str = "public history, set only in open zones (R3039000 on the field, R783013 at a Flashback \
         cast from a graveyard): whoever watched it knows more than the mark tells";

    /// Every key the scrub leaves as it was, with the reason it may stay (R185, SPEC §9.9). The two lists
    /// together are every key a `CardInstance` writes, so a new field fails
    /// `r185_every_card_instance_key_is_scrubbed_or_kept_for_a_reason` until it joins one of them.
    const KEPT_KEYS: [(&str, &str); 45] = [
        ("id", IDENTITY),
        ("owner", IDENTITY),
        ("controller", IDENTITY),
        ("zone", IDENTITY),
        ("faceUp", PUBLIC),
        ("revealed", PUBLIC),
        (
            "summonedTurn",
            "the Cloaked set-turn stamp: the seat saw the card set, and determinize step 3 reads it",
        ),
        ("position", FIELD_STAY),
        ("exertion", FIELD_STAY),
        ("twoMan", FIELD_STAY),
        ("tauntSuppressedTurn", FIELD_STAY),
        ("turnBuff", FIELD_STAY),
        ("timedBuffs", FIELD_STAY),
        ("lastDamagedBy", FIELD_STAY),
        ("divineShieldSpent", FIELD_STAY),
        ("markedDestroyed", FIELD_STAY),
        ("markedExiled", FIELD_STAY),
        ("unpreventableDestroy", FIELD_STAY),
        ("rebornSpent", FIELD_STAY),
        ("durabilitySpent", FIELD_STAY),
        ("critSpent", FIELD_STAY),
        ("berserk", FIELD_STAY),
        ("frozen", FIELD_STAY),
        ("frozenTurns", FIELD_STAY),
        ("slumber", FIELD_STAY),
        ("starship", FIELD_STAY),
        ("grants", FIELD_STAY),
        ("giga", FIELD_STAY),
        ("tipsy", FIELD_STAY),
        ("half", FIELD_STAY),
        ("sharedChain", FIELD_STAY),
        ("splitChain", FIELD_STAY),
        ("attackThisTurn", FIELD_STAY),
        ("contained", FIELD_STAY),
        ("damagedOnTurn", FIELD_STAY),
        ("attackRamp", FIELD_STAY),
        ("attackRider", FIELD_STAY),
        ("became", FIELD_STAY),
        ("trackedPlays", FIELD_STAY),
        ("wide", FIELD_STAY),
        ("rankShift", FIELD_STAY),
        (
            "shownToOpponent",
            "R5238001's disguise, which the other seat sees on the target and each decoy alike; \
             `believe_secret_grants` reads it after the scrub",
        ),
        (
            "hiddenNerfs",
            "R1845000: `forget_hidden_nerfs` clears it on every card right after the scrub, the owner's included",
        ),
        ("awakened", PUBLIC_HISTORY),
        ("flashbackSpent", PUBLIC_HISTORY),
    ];

    /// Names every `CardInstance` field with no rest pattern, so a field the engine adds stops this module
    /// building until a test classifies it; yields how many fields there are.
    macro_rules! every_field_of {
        ($card:expr => $($field:ident),+ $(,)?) => {{
            let CardInstance { $($field: _),+ } = $card;
            [$(stringify!($field)),+].len()
        }};
    }

    /// A hand card with every field set to a value that is not its default, so that every key serializes.
    fn fully_populated_card() -> CardInstance {
        jackioh_cards::register_all();
        let state = scenario(json!({ "p1": { "hand": ["core-008"] }, "p2": {} }))
            .state()
            .clone();
        let mut value = serde_json::to_value(&state.players.p1.hand[0]).expect("a card serializes");
        let object = value.as_object_mut().expect("a card is an object");
        for (key, field) in [
            ("radiant", json!(true)),
            ("costMod", json!(2)),
            ("memory", json!({ "seen": 1 })),
            (
                "counters",
                json!({ "plague": 1, "grade": 2, "burn": 3, "toxic": 4 }),
            ),
            ("grantedKeywords", json!([{ "kind": "Taunt" }])),
            ("buffs", json!({ "attack": 3, "health": 4 })),
            ("damage", json!(2)),
            ("costOverride", json!(5)),
            ("embiggenCostOverride", json!(6)),
            ("noEmbiggenPremium", json!(true)),
            ("x", json!(7)),
            ("embiggened", json!(true)),
            ("returnToHandAtEndOfTurn", json!(true)),
            ("knownAs", json!({ "defId": "core-019", "radiant": true })),
            ("tuning", json!({ "attack": 1, "health": 1 })),
            ("brittle", json!({ "count": 2, "since": 1 })),
            ("enchantments", json!([{ "kind": "castOnDraw" }])),
            ("grantedTags", json!(["CN"])),
            ("chinese", json!(true)),
            ("element", json!("火")),
            ("setAs", json!({ "reveal": "cloaked", "setTurn": 1 })),
            ("created", json!(true)),
            ("evolved", json!(true)),
            ("entersEvolved", json!(true)),
            ("startedIn", json!("p2")),
            // R1848003, R2179001, R429, §7: the marks a hidden hand card carries.
            ("vanilla", json!(true)),
            ("fixedX", json!(3)),
            ("temporary", json!(2)),
            ("timesPlayed", json!(4)),
            ("statsOverride", json!({ "attack": 5, "health": 6 })),
            ("armorOverride", json!(5)),
            ("heroic", json!({ "unlucky": 2 })),
            ("stamped", json!({ "damage": 2 })),
            // The kept keys, so that each serializes and the coverage test sees it stay.
            ("faceUp", json!(true)),
            ("revealed", json!(true)),
            ("summonedTurn", json!(3)),
            ("position", json!("DEF")),
            (
                "exertion",
                json!({ "attacked": true, "switched": true, "attacks": 2 }),
            ),
            ("tauntSuppressedTurn", json!(2)),
            (
                "turnBuff",
                json!({ "turn": 2, "attack": 1, "keywords": [{ "kind": "Taunt" }] }),
            ),
            (
                "timedBuffs",
                json!([{ "player": "p1", "untilTurnsStarted": 2, "attack": 1 }]),
            ),
            ("lastDamagedBy", json!("i9")),
            ("divineShieldSpent", json!(true)),
            ("markedDestroyed", json!(true)),
            ("markedExiled", json!(true)),
            ("unpreventableDestroy", json!(true)),
            ("rebornSpent", json!(true)),
            ("durabilitySpent", json!(1)),
            ("critSpent", json!(1)),
            ("berserk", json!(true)),
            ("frozen", json!(3)),
            ("frozenTurns", json!(2)),
            ("slumber", json!({ "turns": 2 })),
            ("starship", json!({ "pieces": [] })),
            ("grants", json!([{ "grant": "core-001#death", "radiant": false }])),
            ("giga", json!(true)),
            ("tipsy", json!({ "player": "p1", "level": 1, "turn": 2 })),
            ("half", json!("left")),
            ("sharedChain", json!(1)),
            ("splitChain", json!(2)),
            ("attackThisTurn", json!({ "turn": 2, "attack": 3 })),
            ("contained", json!({ "untilTurn": 4 })),
            ("damagedOnTurn", json!(2)),
            ("attackRamp", json!({ "attacks": 1, "percent": 50 })),
            (
                "attackRider",
                json!({ "damage": 1, "crit": true, "keywords": [] }),
            ),
            ("became", json!("Unit")),
            (
                "trackedPlays",
                json!([{ "defId": "core-001", "radiant": false, "type": "Unit", "turn": 1 }]),
            ),
            ("wide", json!(true)),
            ("shownToOpponent", json!([{ "kind": "Taunt" }])),
            ("hiddenNerfs", json!(1)),
            ("awakened", json!(true)),
            ("flashbackSpent", json!(true)),
            ("givenLuckCancelled", json!({ "Lucky": 1 })),
            ("rank", json!(7)),
            ("rankShift", json!(1)),
            ("twoMan", json!(true)),
        ] {
            object.insert(key.to_string(), field);
        }
        serde_json::from_value(value).expect("the populated card is a CardInstance")
    }

    /// R185: every key a card writes is scrubbed or kept for a stated reason, and the scrub does what each
    /// list says, through both arms. The field list below has no rest pattern: a new `CardInstance` field
    /// breaks this test's build until it is named here, given a value in `fully_populated_card` and put in one
    /// of the two lists.
    #[test]
    fn r185_every_card_instance_key_is_scrubbed_or_kept_for_a_reason() {
        let card = fully_populated_card();
        let fields = every_field_of!(&card =>
            id, def_id, owner, controller, radiant, zone, position, summoned_turn, damage, buffs,
            granted_keywords, vanilla, cost_mod, cost_override, x, embiggened, embiggen_cost_override,
            no_embiggen_premium, counters, memory, exertion, stats_override, armor_override,
            return_to_hand_at_end_of_turn, taunt_suppressed_turn, turn_buff, timed_buffs, face_up, revealed,
            last_damaged_by, divine_shield_spent, marked_destroyed, marked_exiled, unpreventable_destroy,
            reborn_spent, known_as, tuning, brittle, durability_spent, crit_spent, temporary, enchantments,
            berserk, frozen, frozen_turns, slumber, awakened, starship, times_played, flashback_spent, chinese, element, created,
            set_as, granted_tags, grants, fixed_x, hidden_nerfs, shown_to_opponent, evolved, enters_evolved,
            giga, woozy, half, shared_chain, split_chain, started_in, attack_this_turn, contained,
            heroic, damaged_on_turn, attack_ramp, attack_rider, became, stamped, tracked_plays, wide, given_luck_cancelled,
            rank, rank_shift, two_man,
        );
        let populated = serde_json::to_value(&card).expect("a card serializes");
        let written: BTreeSet<&str> = populated
            .as_object()
            .expect("a card is an object")
            .keys()
            .map(String::as_str)
            .collect();
        // Only a `None` is left unwritten, so a field left unset in `fully_populated_card` shows here.
        assert_eq!(written.len(), fields, "the populated card leaves a field unset");

        let scrubbed: BTreeSet<&str> = SCRUBBED_KEYS.into_iter().collect();
        let kept: BTreeSet<&str> = KEPT_KEYS.iter().map(|(key, _)| *key).collect();
        assert_eq!(scrubbed.len(), SCRUBBED_KEYS.len(), "SCRUBBED_KEYS repeats a key");
        assert_eq!(kept.len(), KEPT_KEYS.len(), "KEPT_KEYS repeats a key");
        let both: Vec<&&str> = scrubbed.intersection(&kept).collect();
        assert!(both.is_empty(), "scrubbed and kept at once: {both:?}");
        let listed: BTreeSet<&str> = scrubbed.union(&kept).copied().collect();
        let unlisted: Vec<&&str> = written.difference(&listed).collect();
        assert!(unlisted.is_empty(), "neither scrubbed nor kept: {unlisted:?}");
        let stale: Vec<&&str> = listed.difference(&written).collect();
        assert!(stale.is_empty(), "listed but no card writes it: {stale:?}");
        for (key, reason) in KEPT_KEYS {
            assert!(!reason.is_empty(), "`{key}` is kept with no reason");
        }

        let mut by_struct = card.clone();
        to_placeholder(&mut by_struct);
        let by_struct = serde_json::to_value(&by_struct).expect("a card serializes");
        let mut by_json = populated.clone();
        to_placeholder_json(&mut by_json);
        for (arm, scrubbed_card) in [("to_placeholder", &by_struct), ("to_placeholder_json", &by_json)] {
            for key in SCRUBBED_KEYS {
                assert_ne!(
                    scrubbed_card.get(key),
                    populated.get(key),
                    "`{key}` survives {arm}"
                );
            }
            for (key, _) in KEPT_KEYS {
                assert_eq!(
                    scrubbed_card.get(key),
                    populated.get(key),
                    "{arm} changes kept `{key}`"
                );
            }
        }
    }

    /// R7771007: a card the seat cannot read loses its natural rank through both arms; a Unit's rank shift,
    /// its stay's, is kept.
    #[test]
    fn r7771007_a_hidden_cards_natural_rank_is_scrubbed_and_its_shift_kept() {
        let card = fully_populated_card();
        assert_eq!(
            (card.rank, card.rank_shift),
            (Some(7), Some(1)),
            "PREMISE: both are set"
        );
        let mut by_struct = card.clone();
        to_placeholder(&mut by_struct);
        assert_eq!((by_struct.rank, by_struct.rank_shift), (None, Some(1)));
        let mut by_json = serde_json::to_value(&card).expect("a card serializes");
        to_placeholder_json(&mut by_json);
        assert!(by_json.get("rank").is_none());
        assert_eq!(by_json.get("rankShift"), Some(&json!(1)));
    }

    #[test]
    fn r185_to_placeholder_and_to_placeholder_json_hide_the_same_fields() {
        let card = fully_populated_card();
        let populated = serde_json::to_value(&card).expect("a card serializes");
        // The test card really carries each scrubbed field, so a field it left at its default cannot pass
        // vacuously.
        for key in SCRUBBED_KEYS {
            assert!(
                populated.get(key).is_some(),
                "the populated card leaves `{key}` unset"
            );
        }
        for (key, default) in [
            ("radiant", json!(false)),
            ("vanilla", json!(false)),
            ("costMod", json!(0)),
            ("memory", json!({})),
            ("buffs", json!({ "attack": 0, "health": 0 })),
            ("damage", json!(0)),
            ("grantedKeywords", json!([])),
        ] {
            assert_ne!(
                populated[key], default,
                "the populated card leaves `{key}` at its default"
            );
        }
        assert_ne!(populated["counters"], json!({}));

        let mut by_struct = card.clone();
        to_placeholder(&mut by_struct);
        let by_struct = serde_json::to_value(&by_struct).expect("a card serializes");
        let mut by_json = populated.clone();
        to_placeholder_json(&mut by_json);

        assert_eq!(by_struct, by_json, "the two scrubbers hide different fields");
        assert_eq!(by_json["defId"], json!(HIDDEN_DEF_ID));
        assert_eq!(by_json["id"], populated["id"]);
        assert_eq!(by_json["owner"], populated["owner"]);
        assert_eq!(by_json["zone"], populated["zone"]);
        for key in SCRUBBED_KEYS {
            assert_ne!(by_json.get(key), populated.get(key), "`{key}` survives the scrub");
        }
    }
}
