//! A finished game's record for the card statistics (SPEC §9.11, R376), read off a replay of `(seed, decks,
//! log)`. It reads unredacted events, so it runs only where the whole game is known.
//!
//! Only a `cardPlayed` naming a card in its seat's followed hand is a play; a cast emits one too (§2.4, R70).
//! A play countered in its announce window has none (§10.5, R448); a step-3 replacement (R449) is followed by
//! `transformed`. A countered card its player's effect casts from hand (C #4 Palantir, R831001; S #139
//! Wormhole) is a cast. Radiant placement (R1147000) counts step-3 Radiant (R0983, C+ #68).
//!
//! R2089000: a Created card (R943) is credited to its maker, not to `opening`, `drawn` or `played`
//! (`creator`, else R1088's `sourceId`, else The Coin's seat), and used once, the first time it is played,
//! cast, summoned, set or takes a card's place.
//!
//! R4279000: a dealt card an effect casts or summons from its seat's own deck or hand is `castOrSummoned`
//! (§2.4's `onDraw`, §6.3; M #87 Tatches the Totem, a Recruit).
//!
//! R4672000: each play keeps its variant: X, Embiggen, `modes`, and its own script's `mode` and `number`
//! prompts its player answers (off `step`'s `action`). R4672001: Created cards name their maker
//! (`GameState.makers`). R4672002: `discover` and `pick` prompts are picks, as catalog ids.
//!
//! R4707000: a play's variant keeps its public rolls (`chaosRolled` places, `rolled` coins, dice by checked
//! face or by face up to `ROLL_SPLIT_MAX_SIDES`) whenever they come; a Recursion's Call to Chaos joins its
//! chain's first play (R28). R8850001: an effect's summon keeps its rolls too; a copied or stolen
//! card's, or one's fused in play, join none.
//!
//! R9123000: a play's variant keeps the side it was played on, if its card may go on either (off the `play`
//! action), and each use of its Activates by the seat that played it (off the `activate` action), with the
//! options answered while the use resolves. R9809000: a card played fused or crafted has its composed
//! script's Activates.

use indexmap::{IndexMap, IndexSet};

use crate::config::ROLL_SPLIT_MAX_SIDES;
use crate::reduce::{begin_game, reduce};
use crate::replay::FoldArgs;
use crate::script::activation_decls;
use crate::scripts::face_ref;
use crate::state::{CardInstance, CreateGameOptions, GameState, create_recorded_game, find_instance};
use crate::wire::{
    AbilityUse, Action, ActionBody, CardPick, CounteredTo, CreatedUse, GameEvent, GameSummary, MadeBy,
    PLAYER_IDS, PerPlayer, PlayVariant, PlayerId, PromptKind, RollKind, RolledOutcome, SeatSummary,
    Selection, Tag, Zone,
};

/// Instance id → catalog id, in hand order.
type Hands = PerPlayer<IndexMap<String, String>>;

/// R4279000: each seat's library by instance id.
type Decks = PerPlayer<IndexSet<String>>;

/// R2089000: credited seat and catalog id; R4672001: maker card, `None` for a rule.
struct Made {
    creator: PlayerId,
    card: String,
    source: Option<MadeBy>,
}

/// R4672000: a play's list entry, which its resolving choices extend.
#[derive(Clone, Copy)]
enum Slot {
    Played(PlayerId, usize),
    Cast(PlayerId, usize),
    CreatedUsed(PlayerId, usize),
    CreatedPlayed(PlayerId, usize),
}

/// What a `Slot` names, whichever list holds it.
struct SlotParts<'a> {
    player: PlayerId,
    card: &'a str,
    radiant: bool,
    variant: &'a mut Option<PlayVariant>,
}

/// R4672000: a play until `cardResolved`, with its script's steps answered so an Echo repeat adds nothing.
struct OpenPlay {
    player: PlayerId,
    /// R4707000: what a Recursion's cast names as maker.
    def_id: String,
    slots: Vec<Slot>,
    answered: IndexSet<String>,
}

struct Reading {
    hands: Hands,
    /// R4279000: libraries as an action begins (`decks_of`).
    decks: Decks,
    radiant: IndexSet<String>,
    /// The first turn's seat and both hands then.
    first: Option<PlayerId>,
    opening: Option<PerPlayer<Vec<String>>>,
    drawn: PerPlayer<Vec<String>>,
    played: PerPlayer<Vec<String>>,
    played_turns: PerPlayer<Vec<i32>>,
    played_radiant: PerPlayer<Vec<bool>>,
    /// R5054000: dealt cards held Radiant in hand from the opening hand on, each once.
    held_radiant: PerPlayer<IndexSet<String>>,
    /// R4672000: beside `played`.
    played_variants: PerPlayer<Vec<Option<PlayVariant>>>,
    /// R4672000: plays still resolving, by instance id.
    open: IndexMap<String, OpenPlay>,
    /// R4707000: the entry each played card's rolls join: its play's last.
    rollers: IndexMap<String, Slot>,
    /// R4707000: a Recursion's Call to Chaos → its chain's first play.
    chains: IndexMap<String, String>,
    /// R9123000: cards a `play` named, by the id they had in hand, and whether onto the other side.
    sides: IndexMap<String, bool>,
    /// R9123000: the options of the `activate` being read.
    activating: Vec<String>,
    /// R9123000: a use still resolving, across its prompts: its card's id, its seat and its play's entry.
    using: Option<(String, PlayerId, Slot)>,
    /// R4672002: Discover-like picks.
    picks: PerPlayer<Vec<CardPick>>,
    /// R1256000: per-seat counts off public events.
    fatigue_draws: PerPlayer<i32>,
    fatigue_damage: PerPlayer<i32>,
    traps_set: PerPlayer<i32>,
    traps_fired: PerPlayer<i32>,
    position_switches: PerPlayer<i32>,
    radiant_upgrades: PerPlayer<i32>,
    /// R3335001: Starship Pieces fused, and Starships launched.
    starship_pieces_fused: PerPlayer<i32>,
    starships_launched: PerPlayer<i32>,
    /// R1256000: instances whose `radiantSet` already counted.
    radiant_seen: IndexSet<String>,
    current_turn: i32,
    /// R2089000: Created instances seen.
    made: IndexMap<String, Made>,
    /// R2089000: Created instances used, a face-down id (R227) beside its former one.
    used: IndexSet<String>,
    created_used: PerPlayer<Vec<CreatedUse>>,
    created_played: PerPlayer<Vec<CreatedUse>>,
    /// R4279000: per seat.
    cast_or_summoned: PerPlayer<Vec<CreatedUse>>,
    /// R831001: cards countered into a hand by a step that ended on a prompt, which its answer may cast.
    stolen: Vec<String>,
}

impl Reading {
    /// A reading of no step yet.
    fn new(hands: Hands, decks: Decks, radiant: IndexSet<String>, current_turn: i32) -> Reading {
        let zero = || PerPlayer::new(0, 0);
        Reading {
            hands,
            decks,
            radiant,
            first: None,
            opening: None,
            drawn: per_seat(),
            played: per_seat(),
            played_turns: per_seat(),
            played_radiant: per_seat(),
            held_radiant: PerPlayer::new(IndexSet::new(), IndexSet::new()),
            played_variants: per_seat(),
            open: IndexMap::new(),
            rollers: IndexMap::new(),
            chains: IndexMap::new(),
            sides: IndexMap::new(),
            activating: Vec::new(),
            using: None,
            picks: per_seat(),
            fatigue_draws: zero(),
            fatigue_damage: zero(),
            traps_set: zero(),
            traps_fired: zero(),
            position_switches: zero(),
            radiant_upgrades: zero(),
            starship_pieces_fused: zero(),
            starships_launched: zero(),
            radiant_seen: IndexSet::new(),
            current_turn,
            made: IndexMap::new(),
            used: IndexSet::new(),
            created_used: per_seat(),
            created_played: per_seat(),
            cast_or_summoned: per_seat(),
            stolen: Vec::new(),
        }
    }
}

/// Radiant cards in hand or resolving zone as an action begins.
fn radiant_of(state: &GameState, hands: &Hands) -> IndexSet<String> {
    let mut radiant = IndexSet::new();
    for player in PLAYER_IDS {
        for card in state.players[player]
            .hand
            .iter()
            .chain(state.players[player].resolving.iter())
        {
            if card.radiant && hands[player].contains_key(&card.id) {
                radiant.insert(card.id.clone());
            }
        }
    }
    radiant
}

fn mark_radiant(reading: &mut Reading, after: &GameState, id: &str) {
    if find_instance(after, id).is_some_and(|c| c.radiant) {
        reading.radiant.insert(id.to_string());
    } else {
        reading.radiant.shift_remove(id);
    }
}

/// R5054000: notes `id` as held Radiant if Radiant, dealt (R2089000) and the opening hand is dealt (a
/// mulliganed card was never seen).
fn hold_radiant(reading: &mut Reading, before: &GameState, after: &GameState, id: &str) {
    if reading.opening.is_none() || !reading.radiant.contains(id) || is_created(before, after, &[id]) {
        return;
    }
    for player in PLAYER_IDS {
        if let Some(def_id) = reading.hands[player].get(id) {
            let def_id = def_id.clone();
            reading.held_radiant[player].insert(def_id);
        }
    }
}

/// Each hand as an action begins, plus cards of `following` a prompt holds in the resolving zone past its
/// action (§10.5: R449's step-3 choices, C #4 Palantir's announce window).
fn hands_of(state: &GameState, following: Option<&Hands>) -> Hands {
    let hand = |player: PlayerId| -> IndexMap<String, String> {
        let mut cards: IndexMap<String, String> = state.players[player]
            .hand
            .iter()
            .map(|card| (card.id.clone(), card.def_id.clone()))
            .collect();
        for card in &state.players[player].resolving {
            if following.is_some_and(|following| following[player].contains_key(&card.id)) {
                cards.insert(card.id.clone(), card.def_id.clone());
            }
        }
        cards
    };
    PerPlayer::new(hand(PlayerId::P1), hand(PlayerId::P2))
}

/// R4279000: each library as an action begins, plus cards of `following` a cast took and has not announced,
/// since its choices precede `cardPlayed` (R453) and a prompt can hold them.
fn decks_of(state: &GameState, following: Option<&Decks>) -> Decks {
    let deck = |player: PlayerId| -> IndexSet<String> {
        let mut ids: IndexSet<String> = state.players[player]
            .library
            .iter()
            .map(|card| card.id.clone())
            .collect();
        for card in &state.players[player].resolving {
            if following.is_some_and(|following| following[player].contains(&card.id)) {
                ids.insert(card.id.clone());
            }
        }
        ids
    };
    PerPlayer::new(deck(PlayerId::P1), deck(PlayerId::P2))
}

/// R4279000: lists a dealt card an effect cast or summoned; R4672000: a cast keeps its variant.
fn cast_or_summon(
    reading: &mut Reading,
    player: PlayerId,
    card: &str,
    radiant: bool,
    variant: Option<PlayVariant>,
) -> usize {
    let cast = &mut reading.cast_or_summoned[player];
    cast.push(CreatedUse {
        card: card.to_string(),
        turn: reading.current_turn,
        radiant,
        variant,
        source: None,
    });
    cast.len() - 1
}

/// R4672000: what a `cardPlayed` says was chosen, if anything.
fn play_variant(modes: Option<&[String]>, x: Option<i32>, embiggened: Option<bool>) -> Option<PlayVariant> {
    let modes = modes.map(<[String]>::to_vec).unwrap_or_default();
    if modes.is_empty() && x.is_none() && embiggened.is_none() {
        return None;
    }
    Some(PlayVariant {
        modes,
        x,
        embiggened,
        ..PlayVariant::default()
    })
}

/// R4672000: an entry's seat, card, face and variant: the one place that knows which list a `Slot` indexes.
fn slot_parts(reading: &mut Reading, slot: Slot) -> Option<SlotParts<'_>> {
    let (player, entry) = match slot {
        Slot::Played(player, at) => {
            return Some(SlotParts {
                player,
                card: reading.played[player].get(at)?,
                radiant: *reading.played_radiant[player].get(at)?,
                variant: reading.played_variants[player].get_mut(at)?,
            });
        }
        Slot::Cast(player, at) => (player, reading.cast_or_summoned[player].get_mut(at)?),
        Slot::CreatedUsed(player, at) => (player, reading.created_used[player].get_mut(at)?),
        Slot::CreatedPlayed(player, at) => (player, reading.created_played[player].get_mut(at)?),
    };
    Some(SlotParts {
        player,
        card: &entry.card,
        radiant: entry.radiant,
        variant: &mut entry.variant,
    })
}

/// R4672000: opens a play that listed entries; R4707000: its card's rolls join its last entry while it keeps
/// its id.
/// R8850001: a copier's (Classic #57 Echo) choices and rolls are another card's, so extend none.
fn open(
    reading: &mut Reading,
    state: &GameState,
    instance_id: &str,
    player: PlayerId,
    def_id: &str,
    mut slots: Vec<Slot>,
) {
    if crate::subsystems::copies_text_by_id(def_id) {
        slots.clear();
    }
    match slots.last().copied() {
        Some(slot) => rolls_for(reading, state, instance_id, slot),
        None => {
            reading.rollers.shift_remove(instance_id);
        }
    }
    if slots.is_empty() {
        reading.open.shift_remove(instance_id);
    } else {
        reading.open.insert(
            instance_id.to_string(),
            OpenPlay {
                player,
                def_id: def_id.to_string(),
                slots,
                answered: IndexSet::new(),
            },
        );
    }
}

/// R4707000: §10.7's recursion pool.
fn is_call_to_chaos(state: &GameState, def_id: &str) -> bool {
    crate::catalog::find_def(Some(state), def_id).is_some_and(|def| def.tags.contains(&Tag::CallToChaos))
}

/// R4707000, R28: the chain a Call to Chaos cast by a Call to Chaos's Recursion joins: the maker's innermost
/// resolving play, or that play's chain's first; `None` for any other cast.
fn chain_root(reading: &Reading, state: &GameState, def_id: &str, maker: Option<&MadeBy>) -> Option<String> {
    let maker = maker?;
    if !is_call_to_chaos(state, def_id) || !is_call_to_chaos(state, &maker.card) {
        return None;
    }
    let (parent, _) = reading
        .open
        .iter()
        .rev()
        .find(|(_, play)| play.def_id == maker.card)?;
    Some(reading.chains.get(parent).unwrap_or(parent).clone())
}

/// R4707000: a card's roll joins its play's entry or its chain's first play's, if (R8850001) that entry is
/// `player`'s and, outside a chain, the card's own.
fn credit_roll(reading: &mut Reading, player: PlayerId, instance_id: &str, roll: RolledOutcome) {
    let chained = reading.chains.get(instance_id);
    let in_chain = chained.is_some();
    let roller = chained.map_or(instance_id, String::as_str);
    let Some(slot) = reading.rollers.get(roller).copied() else {
        return;
    };
    let Some(entry) = slot_parts(reading, slot) else {
        return;
    };
    if entry.player != player || !(in_chain || entry.card == roll.card()) {
        return;
    }
    let rolled = &mut entry.variant.get_or_insert_with(PlayVariant::default).rolled;
    // R8850000: a play's crit rolls are one entry.
    if let RolledOutcome::Crit {
        rolls,
        crits,
        expected,
        ..
    } = &roll
        && let Some(RolledOutcome::Crit {
            rolls: kept_rolls,
            crits: kept_crits,
            expected: kept_expected,
            ..
        }) = rolled
            .iter_mut()
            .find(|kept| matches!(kept, RolledOutcome::Crit { .. }))
    {
        *kept_rolls += rolls;
        *kept_crits += crits;
        *kept_expected += expected;
        return;
    }
    rolled.push(roll);
}

/// R8850001: a card an effect summoned or set rolls for its entry; R9123000: so do its Activates, none used
/// yet. `state` is the step's end: a card fused or crafted in the step has its definition there alone.
fn rolls_for(reading: &mut Reading, state: &GameState, instance_id: &str, slot: Slot) {
    reading.rollers.insert(instance_id.to_string(), slot);
    if let Some(entry) = slot_parts(reading, slot)
        && has_activates(state, entry.card, entry.radiant)
    {
        entry
            .variant
            .get_or_insert_with(PlayVariant::default)
            .activated
            .get_or_insert_default();
    }
}

/// R9123000: whether the card's own script on that face has an Activate ability; R9809000: a fused or crafted
/// card's is the one `state` composes.
fn has_activates(state: &GameState, def_id: &str, radiant: bool) -> bool {
    !face_ref(state, def_id, radiant).activations.is_empty()
}

/// R9123000: whether `ability` is one the card's own script has (R9809000: as `has_activates`), on either
/// face: not the engine's (a Cloaked Reveal, a Starship's launch, a pile's rotor).
fn is_own_ability(state: &GameState, def_id: &str, ability: &str) -> bool {
    [false, true].into_iter().any(|radiant| {
        activation_decls(&face_ref(state, def_id, radiant))
            .iter()
            .any(|decl| decl.id == ability)
    })
}

/// R9123000: an Activate use joins its card's play when the seat that played it used an ability of the card's
/// own, not a copied text's (R1850000).
fn credit_use(
    reading: &mut Reading,
    before: &GameState,
    player: PlayerId,
    instance_id: &str,
    def_id: &str,
    ability: &str,
) {
    let Some(slot) = reading.rollers.get(instance_id).copied() else {
        return;
    };
    let copied = find_instance(before, instance_id)
        .is_some_and(|card| crate::subsystems::unit_text::text_def_of(card).0 != def_id);
    if copied
        || slot_parts(reading, slot).is_none_or(|entry| (entry.player, entry.card) != (player, def_id))
        || !is_own_ability(before, def_id, ability)
    {
        return;
    }
    let modes = std::mem::take(&mut reading.activating);
    if let Some(entry) = slot_parts(reading, slot) {
        entry
            .variant
            .get_or_insert_with(PlayVariant::default)
            .activated
            .get_or_insert_default()
            .push(AbilityUse {
                ability: ability.to_string(),
                modes,
            });
        reading.using = Some((instance_id.to_string(), player, slot));
    }
}

/// R4707000: a `rolled` batch's outcome: coins' heads, dice by checked face, else by face up to
/// `ROLL_SPLIT_MAX_SIDES`; otherwise none.
fn rolled_outcome(
    def_id: &str,
    kind: RollKind,
    sides: i32,
    rolls: &[crate::wire::RollResult],
    hit: Option<crate::wire::RollHit>,
    worst_kept: bool,
) -> Option<RolledOutcome> {
    let count = |n: usize| crate::capped_i32(n);
    // One Lucky per batch, 1 + X draws each (R1440).
    let extra = rolls
        .first()
        .map_or(0, |roll| count(roll.faces.len()).saturating_sub(1));
    // R8850002: below 0 the worst is kept (R5236020).
    let lucky = if worst_kept { -extra } else { extra };
    match kind {
        RollKind::Coin => Some(RolledOutcome::Coin {
            card: def_id.to_string(),
            coins: count(rolls.len()),
            heads: count(rolls.iter().filter(|roll| roll.heads()).count()),
            lucky,
        }),
        RollKind::Die if hit.is_some() || sides <= ROLL_SPLIT_MAX_SIDES => Some(RolledOutcome::Die {
            card: def_id.to_string(),
            sides,
            lucky,
            hit,
            kept: rolls.iter().map(crate::wire::RollResult::kept_face).collect(),
        }),
        RollKind::Die => None,
    }
}

fn modes_of(chosen: &[&Selection]) -> Vec<String> {
    chosen
        .iter()
        .filter_map(|option| match option {
            Selection::Mode { option } => Some(option.clone()),
            _ => None,
        })
        .collect()
}

/// R9123000: an option its seat answers while an Activate use resolves is that use's.
fn answer_use(reading: &mut Reading, asker: Option<&str>, player: PlayerId, chosen: &[&Selection]) {
    let Some((instance_id, seat, slot)) = reading.using.clone() else {
        return;
    };
    if asker != Some(instance_id.as_str()) || seat != player {
        return;
    }
    if let Some(SlotParts {
        variant: Some(variant),
        ..
    }) = slot_parts(reading, slot)
        && let Some(used) = variant.activated.as_mut().and_then(|uses| uses.last_mut())
    {
        used.modes.extend(modes_of(chosen));
    }
}

/// R9123000: what the step's action chose, read before its events: the side a card that goes on either was
/// played on, and an Activate's options.
fn choose(reading: &mut Reading, before: &GameState, action: &Action) {
    match &action.body {
        ActionBody::Play {
            instance_id, zone, ..
        } => {
            if let Some(card) = find_instance(before, instance_id)
                && crate::play_choices::plays_on_either_side(before, card)
                && let Some(zone) = zone
            {
                let other = zone.player.is_some_and(|side| side != action.player_id);
                reading.sides.insert(instance_id.clone(), other);
            }
        }
        ActionBody::Activate { modes, .. } => {
            reading.activating = modes.clone().unwrap_or_default();
        }
        _ => {}
    }
}

/// R4672000, R4672002: an answer to a card script's own prompt (`prompts::RESUME_HOOK`), read before the
/// step's events: its player's `mode` or `number` joins the resolving play's variant once per step; an
/// all-card `discover` or `pick` is the step seat's pick.
fn answer(reading: &mut Reading, before: &GameState, action: &Action) {
    let ActionBody::Answer { selection, .. } = &action.body else {
        return;
    };
    let Some(pending) = before.pending.as_ref() else {
        return;
    };
    let resume = &pending.resume;
    if resume.hook != crate::prompts::RESUME_HOOK {
        return;
    }
    // In the prompt's (the card's) order.
    let chosen: Vec<&Selection> = pending
        .options
        .iter()
        .map(|option| &option.selection)
        .filter(|option| selection.contains(option))
        .collect();
    match pending.kind {
        PromptKind::Mode | PromptKind::Number => {
            let Some(play) = resume
                .instance_id
                .as_ref()
                .and_then(|id| reading.open.get_mut(id))
            else {
                answer_use(reading, resume.instance_id.as_deref(), pending.player_id, &chosen);
                return;
            };
            // Classic #8 Pickle's question is another seat's, not the play's.
            if pending.player_id != play.player {
                return;
            }
            if !play.answered.insert(resume.step.clone()) {
                return;
            }
            let modes = modes_of(&chosen);
            if modes.is_empty() {
                return;
            }
            for slot in play.slots.clone() {
                if let Some(entry) = slot_parts(reading, slot) {
                    entry
                        .variant
                        .get_or_insert_with(PlayVariant::default)
                        .modes
                        .extend(modes.iter().cloned());
                }
            }
        }
        PromptKind::Discover | PromptKind::Pick => {
            if resume.def_id.is_empty() {
                return;
            }
            // An index or code offer (R247, R1183005) names no card.
            let card = |option: &Selection| -> Option<String> {
                match option {
                    Selection::Mode { option } => {
                        crate::catalog::find_def(Some(before), option).map(|def| def.id.clone())
                    }
                    Selection::Instance { instance_id } => {
                        find_instance(before, instance_id).map(|card| card.def_id.clone())
                    }
                    _ => None,
                }
            };
            let Some(offered) = pending
                .options
                .iter()
                .map(|option| card(&option.selection))
                .collect::<Option<Vec<String>>>()
            else {
                return;
            };
            let picked: Vec<String> = chosen.iter().filter_map(|option| card(option)).collect();
            reading.picks[crate::prompts::prompt_owner_of(pending)].push(CardPick {
                source: MadeBy {
                    card: resume.def_id.clone(),
                    radiant: resume.radiant,
                },
                offered,
                picked,
            });
        }
        _ => {}
    }
}

fn per_seat<T>() -> PerPlayer<Vec<T>> {
    PerPlayer::new(Vec::new(), Vec::new())
}

/// A card leaves whichever hand holds it.
fn leave(hands: &mut Hands, instance_id: &str) {
    for player in PLAYER_IDS {
        hands[player].shift_remove(instance_id);
    }
}

/// As the step left it, else as it found it.
fn card_of<'a>(before: &'a GameState, after: &'a GameState, ids: &[&str]) -> Option<&'a CardInstance> {
    ids.iter()
        .find_map(|id| find_instance(after, id))
        .or_else(|| ids.iter().find_map(|id| find_instance(before, id)))
}

/// R943: one neither state holds was made and gone within the step: every dealt card was in the state before
/// the first action.
fn is_created(before: &GameState, after: &GameState, ids: &[&str]) -> bool {
    card_of(before, after, ids).is_none_or(|card| card.created == Some(true))
}

fn is_radiant(before: &GameState, after: &GameState, ids: &[&str]) -> bool {
    card_of(before, after, ids).is_some_and(|card| card.radiant)
}

/// R4672001: as the step left the engine's record, else as it found it.
fn maker_of(before: &GameState, after: &GameState, ids: &[&str]) -> Option<MadeBy> {
    ids.iter()
        .find_map(|id| after.makers.get(*id))
        .or_else(|| ids.iter().find_map(|id| before.makers.get(*id)))
        .map(|maker| MadeBy {
            card: maker.card.clone(),
            radiant: maker.radiant,
        })
}

/// R2089000: kept the first time an event names it.
fn make(reading: &mut Reading, id: &str, creator: PlayerId, card: &str, source: Option<MadeBy>) {
    reading.made.entry(id.to_string()).or_insert_with(|| Made {
        creator,
        card: card.to_string(),
        source,
    });
}

/// R2089000: counted once for its maker (`maker` if new); `ids` add a face-down card's former id (R227).
/// R4672001: names its maker card; R4672000: keeps `variant` when `maker` played it. Hands back the entry.
fn use_created(
    reading: &mut Reading,
    ids: &[&str],
    maker: PlayerId,
    card: &str,
    radiant: bool,
    source: Option<MadeBy>,
    variant: Option<PlayVariant>,
) -> Option<(PlayerId, usize)> {
    let (creator, source) = match ids.iter().find_map(|id| reading.made.get(*id)) {
        Some(made) => (made.creator, made.source.clone().or(source)),
        None => (maker, source),
    };
    let first = !ids.iter().any(|id| reading.used.contains(*id));
    for id in ids {
        make(reading, id, creator, card, source.clone());
        reading.used.insert((*id).to_string());
    }
    if !first {
        return None;
    }
    let used = &mut reading.created_used[creator];
    used.push(CreatedUse {
        card: card.to_string(),
        turn: reading.current_turn,
        radiant,
        variant: variant.filter(|_| creator == maker),
        source,
    });
    Some((creator, used.len() - 1))
}

fn read(reading: &mut Reading, events: &[GameEvent], before: &GameState, after: &GameState) {
    // A `cardPlayed` naming a card countered into a hand is the counterer's cast (R831001), even across a
    // prompt.
    let mut stolen: Vec<String> = std::mem::take(&mut reading.stolen);
    // R4279000: by both ids; their `summoned` is that play's.
    let mut announced: IndexSet<String> = IndexSet::new();
    for (at, event) in events.iter().enumerate() {
        match event {
            GameEvent::Countered {
                instance_id,
                to: CounteredTo::Hand,
                ..
            } => {
                stolen.push(instance_id.clone());
            }
            GameEvent::TurnStarted { player, turn, .. } => {
                reading.current_turn = *turn;
                // §2.1: mulligans done, The Coin dealt.
                if reading.opening.is_none() {
                    reading.first = Some(*player);
                    // R2089000: The Coin is Created.
                    let dealt = |hand: &IndexMap<String, String>| -> Vec<String> {
                        hand.iter()
                            .filter(|(id, _)| !is_created(before, after, &[id.as_str()]))
                            .map(|(_, def_id)| def_id.clone())
                            .collect()
                    };
                    reading.opening =
                        Some(PerPlayer::new(dealt(&reading.hands.p1), dealt(&reading.hands.p2)));
                    // R5054000: Radiant in the opening hand counts from the first turn.
                    let held: Vec<String> = PLAYER_IDS
                        .iter()
                        .flat_map(|&player| reading.hands[player].keys().cloned().collect::<Vec<_>>())
                        .collect();
                    for id in held {
                        hold_radiant(reading, before, after, &id);
                    }
                }
            }
            GameEvent::Drawn {
                player,
                instance_id,
                def_id,
                ..
            } => {
                // §2.4: a draw is followed at once by `addedToHand` (or `burned`, a cast's `cardPlayed`); the
                // opening hand's are no draws.
                let reached_hand = matches!(
                    events.get(at + 1),
                    Some(GameEvent::AddedToHand { instance_id: next_id, .. }) if next_id == instance_id
                );
                if reading.opening.is_some() && reached_hand && !is_created(before, after, &[instance_id]) {
                    reading.drawn[*player].push(def_id.clone());
                }
            }
            GameEvent::AddedToHand {
                player,
                instance_id,
                def_id,
                creator,
            } => {
                reading.hands[*player].insert(instance_id.clone(), def_id.clone());
                mark_radiant(reading, after, instance_id);
                hold_radiant(reading, before, after, instance_id);
                if is_created(before, after, &[instance_id]) {
                    let source = maker_of(before, after, &[instance_id]);
                    make(reading, instance_id, creator.unwrap_or(*player), def_id, source);
                }
            }
            GameEvent::ShuffledIn {
                player,
                instance_id,
                def_id,
                creator,
                ..
            } => {
                leave(&mut reading.hands, instance_id);
                reading.decks[*player].insert(instance_id.clone());
                if is_created(before, after, &[instance_id]) {
                    let source = maker_of(before, after, &[instance_id]);
                    make(reading, instance_id, creator.unwrap_or(*player), def_id, source);
                }
            }
            GameEvent::MarketBought {
                player,
                instance_id,
                def_id,
                ..
            } => {
                if is_created(before, after, &[instance_id]) {
                    let source = maker_of(before, after, &[instance_id]);
                    make(reading, instance_id, *player, def_id, source);
                }
            }
            GameEvent::Summoned {
                player,
                instance_id,
                def_id,
                former_id,
                source_id,
                creator,
                ..
            } => {
                let ids: Vec<&str> = std::iter::once(instance_id.as_str())
                    .chain(former_id.as_deref())
                    .collect();
                if is_created(before, after, &ids) {
                    // The creator, else the summoning card's controller (R1088) as the step began.
                    let maker = creator.unwrap_or_else(|| {
                        source_id
                            .as_deref()
                            .and_then(|source| {
                                find_instance(before, source).or_else(|| find_instance(after, source))
                            })
                            .map_or(*player, |source| source.controller)
                    });
                    let radiant = is_radiant(before, after, &ids);
                    let source = maker_of(before, after, &ids);
                    if let Some((creator, at)) =
                        use_created(reading, &ids, maker, def_id, radiant, source, None)
                        && creator == *player
                    {
                        rolls_for(reading, after, instance_id, Slot::CreatedUsed(creator, at));
                    }
                } else if !ids.iter().any(|id| announced.contains(*id)) {
                    // R4279000: from its deck or hand by its own trigger (M #87) or another's effect (a
                    // Recruit); a play's step-4 summon is that play.
                    let id = former_id.as_deref().unwrap_or(instance_id.as_str());
                    if reading.decks[*player].contains(id) || reading.hands[*player].contains_key(id) {
                        let radiant = is_radiant(before, after, &ids);
                        let at = cast_or_summon(reading, *player, def_id, radiant, None);
                        rolls_for(reading, after, instance_id, Slot::Cast(*player, at));
                    }
                }
            }
            GameEvent::Fatigue { player, amount, .. } => {
                // R1256000: the nominal pre-Armor hit.
                reading.fatigue_draws[*player] += 1;
                reading.fatigue_damage[*player] += *amount;
            }
            GameEvent::TrapFired { controller, .. } => {
                // R1256000: whoever's effect fired it.
                reading.traps_fired[*controller] += 1;
            }
            GameEvent::PositionSwitched { instance_id, .. } => {
                // R1256000: a ceased unit is skipped.
                if let Some(card) = find_instance(after, instance_id) {
                    reading.position_switches[card.controller] += 1;
                }
            }
            GameEvent::RadiantSet { instance_id, .. } => {
                reading.radiant.insert(instance_id.clone());
                hold_radiant(reading, before, after, instance_id);
                // R1256000: counts once, when the step made it Radiant; the engine also cues cards already
                // Radiant (R177).
                if reading.radiant_seen.insert(instance_id.clone())
                    && find_instance(before, instance_id).is_none_or(|card| !card.radiant)
                    && let Some(card) = find_instance(after, instance_id)
                    && card.radiant
                {
                    reading.radiant_upgrades[card.controller] += 1;
                }
            }
            GameEvent::Deradianted { instance_id, .. } => {
                reading.radiant.shift_remove(instance_id);
            }
            GameEvent::CardPlayed {
                player,
                instance_id,
                def_id,
                former_id,
                on_draw,
                x,
                embiggened,
                modes,
                ..
            } => {
                // R227: a set Trap took a fresh id.
                let id = former_id.as_ref().unwrap_or(instance_id);
                let from_hand = reading.hands[*player].contains_key(id);
                let ids = [instance_id.as_str(), id.as_str()];
                let created = is_created(before, after, &ids);
                // R2179002: a cast on draw (or from the deck, R3558007) is no play, even of a card R748's
                // setup left in hand.
                let on_draw = *on_draw == Some(true);
                announced.insert(instance_id.clone());
                announced.insert(id.clone());
                // R8850001: as in `open`.
                let copier = crate::subsystems::copies_text_by_id(def_id);
                // R4672000: its own prompts extend it.
                // R8856002: a Heroic card's flag is its Mighty play, which its option already names.
                let embiggened = embiggened.filter(|_| {
                    crate::catalog::find_def(Some(after), def_id).is_none_or(crate::catalog::is_embiggen_card)
                });
                let mut variant = play_variant(modes.as_deref(), *x, embiggened).filter(|_| !copier);
                // R9123000: the side its `play` named.
                if let Some(other) = reading.sides.shift_remove(id) {
                    variant.get_or_insert_with(PlayVariant::default).other_side = Some(other);
                }
                let mut slots: Vec<Slot> = Vec::new();
                if created {
                    // R2089000: any play or cast uses it; one no event named was made this step.
                    let radiant = if from_hand {
                        reading.radiant.contains(id)
                    } else {
                        is_radiant(before, after, &ids)
                    };
                    let source = maker_of(before, after, &ids);
                    if let Some((creator, at)) =
                        use_created(reading, &ids, *player, def_id, radiant, source, variant.clone())
                        && creator == *player
                    {
                        slots.push(Slot::CreatedUsed(creator, at));
                    }
                }
                if !from_hand || on_draw {
                    // R4279000: cast on draw from any deck (as `drawn` credits the drawer), or from its own
                    // deck.
                    if !created && (on_draw || reading.decks[*player].contains(id)) {
                        let radiant = is_radiant(before, after, &ids);
                        let at = cast_or_summon(reading, *player, def_id, radiant, variant);
                        slots.push(Slot::Cast(*player, at));
                    }
                    if from_hand {
                        reading.hands[*player].shift_remove(id);
                    }
                    // R4707000, R28: rolls for its chain's first play.
                    if created
                        && !from_hand
                        && let Some(root) =
                            chain_root(reading, after, def_id, maker_of(before, after, &ids).as_ref())
                    {
                        reading.chains.insert(instance_id.clone(), root);
                    }
                    open(reading, after, instance_id, *player, def_id, slots);
                    continue;
                }
                if stolen.iter().any(|countered| countered == id) {
                    leave(&mut reading.hands, id);
                    open(reading, after, instance_id, *player, def_id, slots);
                    continue;
                }
                let turn = reading.current_turn;
                if created {
                    let played = &mut reading.created_played[*player];
                    played.push(CreatedUse {
                        card: def_id.clone(),
                        turn,
                        radiant: reading.radiant.contains(id),
                        variant,
                        source: None,
                    });
                    slots.push(Slot::CreatedPlayed(*player, played.len() - 1));
                } else {
                    reading.played[*player].push(def_id.clone());
                    reading.played_turns[*player].push(turn);
                    reading.played_radiant[*player].push(reading.radiant.contains(id));
                    let variants = &mut reading.played_variants[*player];
                    variants.push(variant);
                    slots.push(Slot::Played(*player, variants.len() - 1));
                }
                // R1256000, R227: set face-down is a Trap set.
                if former_id.is_some() {
                    reading.traps_set[*player] += 1;
                }
                reading.hands[*player].shift_remove(id);
                open(reading, after, instance_id, *player, def_id, slots);
            }
            // R9123000: a countered use (R3550005) is one too: it was chosen and paid.
            GameEvent::Activated {
                player,
                instance_id,
                def_id,
                ability,
            } => {
                credit_use(reading, before, *player, instance_id, def_id, ability);
            }
            // R4672000: later prompts are not the play's.
            GameEvent::CardResolved { instance_id, .. } => {
                reading.open.shift_remove(instance_id);
            }
            // R4707000: by table place; a list done whole drew none.
            GameEvent::ChaosRolled {
                instance_id,
                def_id,
                effects,
                indices: Some(picked),
                table_size: Some(of),
                player,
            } => {
                let roll = RolledOutcome::Effect {
                    card: def_id.clone(),
                    picked: picked.clone(),
                    labels: effects.clone(),
                    of: *of,
                };
                credit_roll(reading, *player, instance_id, roll);
            }
            GameEvent::CritRolled {
                player,
                instance_id,
                def_id,
                crit,
                odds: Some(odds),
            } => {
                let roll = RolledOutcome::Crit {
                    card: def_id.clone(),
                    rolls: 1,
                    crits: i32::from(*crit),
                    expected: i64::from(*odds),
                };
                credit_roll(reading, *player, instance_id, roll);
            }
            GameEvent::OutcomeRolled {
                player,
                instance_id,
                def_id,
                roll,
                landed,
                outcomes,
            } => {
                let roll = RolledOutcome::Chance {
                    card: def_id.clone(),
                    roll: roll.clone(),
                    landed: landed.clone(),
                    outcomes: outcomes.clone(),
                };
                credit_roll(reading, *player, instance_id, roll);
            }
            GameEvent::Rolled {
                player,
                instance_id,
                def_id,
                kind,
                sides,
                rolls,
                hit,
                worst_kept,
                ..
            } => {
                let worst_kept = *worst_kept == Some(true);
                if let Some(roll) = rolled_outcome(def_id, *kind, *sides, rolls, *hit, worst_kept) {
                    credit_roll(reading, *player, instance_id, roll);
                }
            }
            GameEvent::Transformed {
                instance_id,
                to_def_id,
                new_instance_id,
                creator,
                ..
            } => {
                for player in PLAYER_IDS {
                    let hand = &mut reading.hands[player];
                    if !hand.contains_key(instance_id) {
                        continue;
                    }
                    hand.shift_remove(instance_id);
                    hand.insert(new_instance_id.clone(), to_def_id.clone());
                    mark_radiant(reading, after, new_instance_id);
                    hold_radiant(reading, before, after, new_instance_id);
                }
                // R2089000: a Transform's new card is Created (a Vanilla keeps the card) and used.
                let new = [new_instance_id.as_str()];
                if new_instance_id != instance_id
                    && is_created(before, after, &new)
                    && let Some(card) = card_of(before, after, &new)
                {
                    let maker = creator.unwrap_or(card.controller);
                    let source = maker_of(before, after, &new);
                    if matches!(card.zone, Zone::Field { .. }) {
                        let radiant = card.radiant;
                        let controller = card.controller;
                        if let Some((creator, at)) =
                            use_created(reading, &new, maker, to_def_id, radiant, source, None)
                            && creator == controller
                        {
                            rolls_for(reading, after, new_instance_id, Slot::CreatedUsed(creator, at));
                        }
                    } else {
                        make(reading, new_instance_id, maker, to_def_id, source);
                    }
                }
            }
            GameEvent::Fused { instance_ids, .. } => {
                for id in instance_ids {
                    leave(&mut reading.hands, id);
                }
            }
            GameEvent::Discarded { instance_id, .. }
            | GameEvent::Disenchanted { instance_id, .. }
            | GameEvent::Exiled { instance_id, .. }
            | GameEvent::Bounced { instance_id, .. }
            | GameEvent::EnteredGraveyard { instance_id, .. } => {
                leave(&mut reading.hands, instance_id);
            }
            // R3335001: each fusion (§6.1) and launch (§6.3), once.
            GameEvent::StarshipFused { player, .. } => {
                reading.starship_pieces_fused[*player] += 1;
            }
            GameEvent::StarshipLaunched { player, .. } => {
                reading.starships_launched[*player] += 1;
            }
            _ => {}
        }
    }
    // R831001: finishes in the answering step.
    if after.pending.is_some() {
        reading.stolen = stolen;
    } else {
        reading.using = None;
        reading.sides.clear();
    }
}

fn seat_summary(reading: &Reading, deck: Vec<String>, player: PlayerId) -> SeatSummary {
    fn listed<T: Clone>(list: &[T]) -> Option<Vec<T>> {
        if list.is_empty() {
            None
        } else {
            Some(list.to_vec())
        }
    }
    // R2089000: one per instance (`used` holds both ids of a face-down card).
    let unused: Vec<&Made> = reading
        .made
        .iter()
        .filter(|(id, made)| made.creator == player && !reading.used.contains(*id))
        .map(|(_, made)| made)
        .collect();
    // R4672001: absent when no card made any; R4672000: likewise.
    let unused_sources: Vec<Option<MadeBy>> = unused.iter().map(|made| made.source.clone()).collect();
    let unused: Vec<String> = unused.iter().map(|made| made.card.clone()).collect();
    let variants = &reading.played_variants[player];
    SeatSummary {
        deck,
        opening: reading
            .opening
            .as_ref()
            .map(|opening| opening[player].clone())
            .unwrap_or_default(),
        drawn: reading.drawn[player].clone(),
        played: reading.played[player].clone(),
        played_turns: listed(&reading.played_turns[player]),
        played_radiant: listed(&reading.played_radiant[player]),
        // R5054000: always present, to tell it from an older record's.
        held_radiant: Some(reading.held_radiant[player].iter().cloned().collect()),
        played_variants: Some(variants.clone()).filter(|variants| variants.iter().any(Option::is_some)),
        // R1256000: `None` is for older records.
        fatigue_draws: Some(reading.fatigue_draws[player]),
        fatigue_damage: Some(reading.fatigue_damage[player]),
        traps_set: Some(reading.traps_set[player]),
        traps_fired: Some(reading.traps_fired[player]),
        position_switches: Some(reading.position_switches[player]),
        radiant_upgrades: Some(reading.radiant_upgrades[player]),
        created_used: listed(&reading.created_used[player]),
        created_unused: listed(&unused),
        created_unused_sources: Some(unused_sources).filter(|sources| sources.iter().any(Option::is_some)),
        created_played: listed(&reading.created_played[player]),
        cast_or_summoned: listed(&reading.cast_or_summoned[player]),
        // R3335001: absent when none, so the record's shape holds.
        starship_pieces_fused: Some(reading.starship_pieces_fused[player]).filter(|n| *n > 0),
        starships_launched: Some(reading.starships_launched[player]).filter(|n| *n > 0),
        picks: listed(&reading.picks[player]),
        // R4552000: written by `jackioh_ai::attach_swing_turns`.
        swing_turns: None,
        // R7769024: set from the final state by `summarize_game_with`.
        opened_packs: None,
    }
}

/// R376: reads a game's record one `(before, events, after)` step at a time, as `summarize_game` does; tests
/// read a `scenario()` through it.
pub struct SummaryReader {
    reading: Reading,
}

impl SummaryReader {
    /// A reader starting at `start`.
    pub fn new(start: &GameState) -> SummaryReader {
        let hands = hands_of(start, None);
        let decks = decks_of(start, None);
        let radiant = radiant_of(start, &hands);
        SummaryReader {
            reading: Reading::new(hands, decks, radiant, start.turn.max(1)),
        }
    }

    /// One step; `action` is `None` for the game's beginning.
    pub fn step(
        &mut self,
        before: &GameState,
        action: Option<&Action>,
        events: &[GameEvent],
        after: &GameState,
    ) {
        // The state's own hands, so nothing unsaid (a control change) carries over, except a play in flight.
        self.reading.hands = hands_of(before, Some(&self.reading.hands));
        self.reading.decks = decks_of(before, Some(&self.reading.decks));
        self.reading.radiant = radiant_of(before, &self.reading.hands);
        if let Some(action) = action {
            choose(&mut self.reading, before, action);
            answer(&mut self.reading, before, action);
        }
        read(&mut self.reading, events, before, after);
    }

    /// The seat's summary so far.
    pub fn seat(&self, player: PlayerId, deck: Vec<String>) -> SeatSummary {
        seat_summary(&self.reading, deck, player)
    }
}

/// R376, R4552000: a recorded game's start, set up as played (`summarize_game` and `jackioh_ai::swing_turns`
/// start here).
pub fn recorded_start(input: &FoldArgs) -> GameState {
    create_recorded_game(&CreateGameOptions {
        seed: input.seed.clone(),
        decks: input.decks.clone(),
        catalog: input.catalog.clone(),
        handicaps: input.handicaps.clone(),
        // R9988001: or a cost read off what a seat was shown (FvH #82) asks for more, and a play is refused.
        dealt: input.dealt.clone(),
        // R417, R678: setup inputs, so the fold is the game played.
        last_boards: input.last_boards.clone(),
        glitch_boards: input.glitch_boards.clone(),
        // R2702000: or the fold deals other cards.
        deck_marks: input.deck_marks.clone(),
        // R3049000: or CN Tech and NA Tech pick other cards.
        win_rates: input.win_rates.clone(),
        // R4595000: the state keeps them.
        deck_sets: input.deck_sets.clone(),
        // R6369000: or its pools prefer no format.
        format: input.format,
        // R10376000: or the fold asks Jlore Jlards' seats for the decks they never bring.
        jlards: input.jlards,
        ..Default::default()
    })
}

/// R376, R4552000: replays `log` from `start` (`recorded_start`), handing each step to `step`; returns the
/// end state. `replay::fold` skips actions the engine refuses.
pub fn read_steps(
    start: &GameState,
    log: &[Action],
    mut step: impl FnMut(&GameState, &[GameEvent], &GameState),
) -> GameState {
    read_acted_steps(start, log, |before, _, events, after| step(before, events, after))
}

/// R4672000: `read_steps`, plus each step's action for `SummaryReader::step`.
fn read_acted_steps(
    start: &GameState,
    log: &[Action],
    mut step: impl FnMut(&GameState, Option<&Action>, &[GameEvent], &GameState),
) -> GameState {
    let begun = begin_game(start);
    step(start, None, &begun.events, &begun.state);
    let mut state = begun.state;
    for action in log {
        let result = reduce(&state, action);
        if result.error.is_some() {
            continue;
        }
        step(&state, Some(action), &result.events, &result.state);
        state = result.state;
    }
    state
}

/// R376: each seat's card record and the ending; `None` with no result. `replay::fold` skips refused actions.
pub fn summarize_game(input: &FoldArgs) -> Option<GameSummary> {
    summarize_game_with(input, |_, _, _| {})
}

/// R4552000: `summarize_game`, also handing its fold's steps to `step`, so another reading
/// (`jackioh_ai::summarize_with_swing_turns`) shares it: a log is folded once.
pub fn summarize_game_with(
    input: &FoldArgs,
    mut step: impl FnMut(&GameState, &[GameEvent], &GameState),
) -> Option<GameSummary> {
    let start = recorded_start(input);
    let mut reader = SummaryReader::new(&start);
    let state = read_acted_steps(&start, &input.log, |before, action, events, after| {
        reader.step(before, action, events, after);
        step(before, events, after);
    });

    let outcome = state.result?;
    // R7769024: each seat's packs as the final state holds them.
    let seat = |player: PlayerId, deck: Vec<String>| SeatSummary {
        opened_packs: state.players[player].opened_packs.clone(),
        ..reader.seat(player, deck)
    };
    Some(GameSummary {
        // §2.1: Player 1 first, even if no turn began.
        first: reader.reading.first.unwrap_or(PLAYER_IDS[0]),
        winner: outcome.winner,
        reason: outcome.reason,
        turns: state.turn,
        seats: PerPlayer::new(
            seat(PlayerId::P1, input.decks.0.clone()),
            seat(PlayerId::P2, input.decks.1.clone()),
        ),
    })
}

#[cfg(all(test, feature = "testkit"))]
mod tests {
    use super::*;
    use crate::testkit::{register_catalog, scenario};
    use serde_json::json;

    fn reading() -> Reading {
        Reading::new(
            PerPlayer::new(IndexMap::new(), IndexMap::new()),
            PerPlayer::new(IndexSet::new(), IndexSet::new()),
            IndexSet::new(),
            1,
        )
    }

    /// Every list holds an entry of its own at the same index, so a reader that crosses two of them fails.
    #[test]
    fn each_slot_reads_its_own_list_entry() {
        let named = |mode: &str| {
            Some(PlayVariant {
                modes: vec![mode.to_string()],
                ..PlayVariant::default()
            })
        };
        let entry = |card: &str, radiant: bool| CreatedUse {
            card: card.to_string(),
            turn: 1,
            radiant,
            variant: named(card),
            source: None,
        };
        let mut reading = reading();
        for (seat, name) in [(PlayerId::P1, "p1"), (PlayerId::P2, "p2")] {
            // Index 0 is a decoy; each list's faces differ between its two entries and the seats.
            for at in 0..2 {
                let radiant = (at == 1) == (seat == PlayerId::P1);
                reading.played[seat].push(format!("{name}-played-{at}"));
                reading.played_radiant[seat].push(radiant);
                reading.played_variants[seat].push(named(&format!("{name}-played-{at}")));
                reading.cast_or_summoned[seat].push(entry(&format!("{name}-cast-{at}"), !radiant));
                reading.created_used[seat].push(entry(&format!("{name}-used-{at}"), radiant));
                reading.created_played[seat].push(entry(&format!("{name}-created-{at}"), !radiant));
            }
        }
        type Build = fn(PlayerId, usize) -> Slot;
        let slots: [(Build, &str, bool); 4] = [
            (Slot::Played, "played", true),
            (Slot::Cast, "cast", false),
            (Slot::CreatedUsed, "used", true),
            (Slot::CreatedPlayed, "created", false),
        ];
        for (seat, name) in [(PlayerId::P1, "p1"), (PlayerId::P2, "p2")] {
            for (slot, list, p1_radiant) in slots {
                let card = format!("{name}-{list}-1");
                let parts = slot_parts(&mut reading, slot(seat, 1)).expect("the entry");
                assert_eq!((parts.player, parts.card), (seat, card.as_str()));
                assert_eq!(parts.radiant, p1_radiant == (seat == PlayerId::P1), "{card}");
                // Still its first value: no earlier slot's write reached it.
                assert_eq!(*parts.variant, named(&card));
                *parts.variant = None;
                assert!(slot_parts(&mut reading, slot(seat, 2)).is_none(), "{card}");
            }
        }
        // Each write landed in its own list.
        for seat in PLAYER_IDS {
            assert_eq!(reading.played_variants[seat][1], None);
            for list in [
                &reading.cast_or_summoned,
                &reading.created_used,
                &reading.created_played,
            ] {
                assert_eq!(list[seat][1].variant, None);
                assert!(list[seat][0].variant.is_some());
            }
        }
    }

    /// core-008 "Vanilla" in hand, under the engine's test catalog.
    fn hand_card(radiant: bool) -> GameState {
        if crate::testkit::catalog_override().is_none() {
            let defs = serde_json::from_str(include_str!("../../cards/catalog.json"))
                .expect("crates/cards/catalog.json parses as CardDefs");
            register_catalog(defs);
        }
        scenario(json!({ "p1": { "hand": [{ "def": "core-008", "radiant": radiant }] } }))
            .state()
            .clone()
    }

    fn cue(state: &GameState) -> Vec<GameEvent> {
        let card = &state.players[PlayerId::P1].hand[0];
        vec![GameEvent::RadiantSet {
            instance_id: card.id.clone(),
            def_id: card.def_id.clone(),
            zone: card.zone.clone(),
        }]
    }

    #[test]
    fn r1256000_a_cue_for_a_card_radiant_before_the_step_is_no_upgrade() {
        let already = hand_card(true);
        let mut reading = reading();
        read(&mut reading, &cue(&already), &already, &already);
        assert_eq!(reading.radiant_upgrades.p1, 0);
    }

    #[test]
    fn r1256000_a_cue_for_a_card_the_step_made_radiant_is_one_upgrade() {
        let before = hand_card(false);
        let after = hand_card(true);
        let mut reading = reading();
        // Cued twice, as a hidden card is.
        let events = cue(&after);
        assert_eq!(
            before.players[PlayerId::P1].hand[0].id,
            after.players[PlayerId::P1].hand[0].id
        );
        read(&mut reading, &events, &before, &after);
        read(&mut reading, &events, &before, &after);
        assert_eq!(reading.radiant_upgrades.p1, 1);
    }

    /// R5054000: `hand_card`'s card in hand, the opening hand dealt or not.
    fn holding(state: &GameState, dealt: bool) -> Reading {
        let card = &state.players[PlayerId::P1].hand[0];
        let mut reading = reading();
        reading.hands.p1.insert(card.id.clone(), card.def_id.clone());
        if dealt {
            reading.opening = Some(PerPlayer::new(vec![card.def_id.clone()], Vec::new()));
        }
        reading
    }

    #[test]
    fn r5054000_a_card_turned_radiant_in_hand_is_held_radiant_played_or_not() {
        let before = hand_card(false);
        let after = hand_card(true);
        let mut reading = holding(&before, true);
        read(&mut reading, &cue(&after), &before, &after);
        let reader = SummaryReader { reading };
        let seat = reader.seat(PlayerId::P1, vec!["core-008".to_string()]);
        assert_eq!(seat.held_radiant, Some(vec!["core-008".to_string()]));
        assert!(seat.played.is_empty(), "held, never played");
        assert_eq!(
            reader.seat(PlayerId::P2, Vec::new()).held_radiant,
            Some(Vec::new())
        );
    }

    #[test]
    fn r5054000_a_normal_card_or_one_upgraded_before_the_opening_hand_is_not_held_radiant() {
        let before = hand_card(false);
        let after = hand_card(true);
        // Present and empty: seen normal.
        let mut normal = holding(&before, true);
        read(&mut normal, &[], &before, &before);
        assert_eq!(
            SummaryReader { reading: normal }
                .seat(PlayerId::P1, Vec::new())
                .held_radiant,
            Some(Vec::new())
        );
        // Before the deal a card may be mulliganed: not held.
        let mut early = holding(&before, false);
        read(&mut early, &cue(&after), &before, &after);
        assert!(early.held_radiant.p1.is_empty());
    }

    #[test]
    fn r3335001_the_summary_counts_each_starship_fused_and_launched_event() {
        let state = hand_card(false);
        let fused = |player: PlayerId, pieces: u32| GameEvent::StarshipFused {
            player,
            instance_id: "ship".to_owned(),
            piece_id: format!("piece-{pieces}"),
            def_id: "stinkyscape-001".to_owned(),
            pieces,
            fresh: None,
        };
        let launched = |player: PlayerId| GameEvent::StarshipLaunched {
            player,
            instance_id: "ship".to_owned(),
            def_id: "stinkyscape-t-dormant-starship".to_owned(),
            name: "The Ninth Life".to_owned(),
            pieces: Vec::new(),
        };
        let mut reading = reading();
        read(
            &mut reading,
            &[
                fused(PlayerId::P1, 1),
                fused(PlayerId::P1, 2),
                fused(PlayerId::P2, 1),
            ],
            &state,
            &state,
        );
        read(&mut reading, &[launched(PlayerId::P1)], &state, &state);
        assert_eq!(
            (reading.starship_pieces_fused.p1, reading.starship_pieces_fused.p2),
            (2, 1)
        );
        assert_eq!(
            (reading.starships_launched.p1, reading.starships_launched.p2),
            (1, 0)
        );
        let p1 = seat_summary(&reading, Vec::new(), PlayerId::P1);
        let p2 = seat_summary(&reading, Vec::new(), PlayerId::P2);
        assert_eq!(
            (p1.starship_pieces_fused, p1.starships_launched),
            (Some(2), Some(1))
        );
        // None launched is absent, as in an older record.
        assert_eq!((p2.starship_pieces_fused, p2.starships_launched), (Some(1), None));
        let json = serde_json::to_value(&p2).unwrap_or_default();
        assert!(json.get("starshipsLaunched").is_none(), "{json}");
        assert_eq!(json.get("starshipPiecesFused"), Some(&json!(1)));
    }
}
