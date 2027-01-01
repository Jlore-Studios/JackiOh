//! What one player may see (SPEC §10.8), which the client renders (CLAUDE.md rule 7, §9.1). It copies what
//! the viewer may see, never deleting from a clone, so a new `GameState` field stays hidden until named here.
//!   - §9.1: library order, the opponent's library and hand (counts) and face-down traps are hidden.
//!     R310–R312: the viewer's own library travels unordered and id-less, so R97 reads no library card.
//!   - R33: a face-down trap reads to its controller. R13, §3.2: a Stack pile acts by its top alone.
//!     R10178000: each card beneath is judged by itself: readable, or a bare back.
//!   - R81: the other player's prompt shows only that it is open and whose.
//!   - R97: an unreadable card in an event is `HIDDEN_ID`, animation fields kept. R227: an old id
//!     (`formerId`) follows its card. R764 (R676, R678), R1074000 (B20, R11): cards gone unseen.
//!   - R2652000, R2783000: `withheld_rolls` drops hidden rolls and hook markers, which take no room in R168's
//!     floor; R2783001's `via` goes with a hidden identity.
//!   - R177: an option names a face-down card by id (and zone, R821000); cost, buffs and Replace go with its
//!     identity. R3777001: `hiddenTargets` names one a listed action targets the same way.
//!   - R169: modifiers (§10.1 `mods`) travel on both seats. R434: the opponent's hand shows in full after the
//!     game. R437: a mark (#50) rides every view of its card, a back included.
//!   - R195, R280, R667, #492, #992, R1844001, R2268000, R849000, R979000, R1571000, R3821000: hints ride
//!     the viewer's own cards only, save `preview` and `sick` (every unit).
//!
//! Stats are recomputed on read (`layers.unitView`, §10.4). Boundary: SURFACE §4.1, §6.1, §6.4, §6.6.

use indexmap::{IndexMap, IndexSet};
use serde_json::{Map, Value};

use crate::animated::is_animated;
use crate::announce::announced_face_down_to;
use crate::catalog::{find_def, registered_catalog};
use crate::combat::{
    ExertionKind, has_exertion_in, is_asleep, position_after_switch, why_cannot_declare_in,
    why_cannot_switch_in,
};
use crate::condition::condition_active;
use crate::config::{DRAW_OFFER_BLOCK_TURNS, PROMPT_CARD_OPTION_LIMIT, VIEW_EVENT_LIMIT};
use crate::cost_rules::{cost_rule_text, enchant_next_spell_label};
use crate::counter_warning::{allured_hand_cards, countered_hand_cards};
use crate::damage::hero_armor_of;
use crate::echo::echo_grant_of;
use crate::faces::card_type_of;
use crate::instance_view::{hand_keywords_view, instance_data_view};
use crate::layers::{AuraTable, stats_with_buffs};
use crate::mana::{NEXT_REFRESH_MODIFIER_ID, effective_cost, modifier_is_live};
use crate::marks::marks_on;
use crate::own_library::own_library_view;
use crate::params::params_view;
use crate::plague::plague_on;
use crate::play_choices::{embiggen_play_cost, hand_play_choices_truncated, tribute_cost_of};
use crate::preview::{backrow_is_public, is_face_down, mode_preview_of, preview_of, spell_damage_shown};
use crate::script::ConditionZone;
use crate::setup::{mulligan_prompt_for, returned_awaiting_shuffle};
use crate::state::{
    CardInstance, GameState, ModifierExpiry, ModifierKind, PendingChoice, PlayerModifier, PlayerState,
    PromptOption, find_instance,
};
use crate::subsystems::activate::activation_views_for;
use crate::subsystems::combo_index::grade_name;
use crate::subsystems::copied_text::{copied_text_of, text_face_of};
use crate::subsystems::feng_shui::Judging;
use crate::subsystems::hero_power::{power_of, power_price, power_title_of, used_this_turn};
use crate::subsystems::pareto::pareto_hint_ids;
use crate::subsystems::perfect_target::perfect_target_of;
use crate::subsystems::quests::quest_view_of;
use crate::turn::standing_draw_offer;
use crate::wire::{
    ActionBody, AnimatedView, BackrowCounters, BackrowView, BlackHoleView, CardDef, CardMark, CardType,
    CardView, CopiedTextView, CreditView, DrawOfferView, EventCause, FaceDownBackrowView, GameEvent,
    GameEventType, GameResult, GlitchOutcome, HandView, HeroPowerView, HeroView, HiddenTargetView, Keyword,
    KeywordKind, LibraryOverflowOutcome, ManaView, ModePreview, ModifierView, MulliganView, PLAYER_IDS,
    PendingElsewhereView, PendingOption, PendingPromptView, PendingView, PlayerId, PlayerView, PreviewValue,
    PromptKind, PublicBackrowView, RevealedHandCard, Row, RowFlags, Selection, SetInUnitsView, SideView,
    TuningChange, UnitView, Zone, ZoneName, ZoneRef, opponent_of,
};
use crate::zones::{
    beneath_at, carried_at, carried_units_of, home_of, is_reserved, is_standing_unit, slot_of, slots_of,
};

/// R97: an unreadable card, unlike any instance or catalog id.
pub const HIDDEN_ID: &str = "hidden";

/// R97, §9.1: a shuffled-in slot would tell library order.
pub const HIDDEN_POSITION: i32 = -1;

/// R177: an unreadable card's `costChanged`; over a library it would tell the order (§9.1).
pub const HIDDEN_COST: i32 = -1;

/// R385: an unreadable card's `counterChanged` count.
const HIDDEN_COUNT: i32 = -1;

/// R177: an option for a card its chooser may not read (§10.8, R33).
pub const HIDDEN_OPTION_LABEL: &str = "Face-down card";

// Visibility

/// R8352003: a puzzle game hides nothing from either seat (§17.1), and shows both libraries in order. Only
/// the views read it; the rules and the AI read their own gates (`backrow_is_public`, `hand_revealed_to`), so
/// a puzzle plays as any game does.
fn sees_all(state: &GameState) -> bool {
    crate::puzzle::is_puzzle(state)
}

/// §10.8, R33: a field card seen only face-down, in either row (R10742012).
fn is_face_down_to(state: &GameState, card: &CardInstance, viewer: PlayerId) -> bool {
    !sees_all(state) && matches!(card.zone, Zone::Field { .. }) && !backrow_is_public(state, card, viewer)
}

/// R177: vanished cards' replacements (`transformed`, §6.3, R35; `fused`, R77), judged by zone.
#[derive(Clone, Debug, Default)]
struct Replacements {
    replaced_by: IndexMap<String, String>,
    /// Who could not read each where it ceased.
    hidden_from: IndexMap<String, Vec<PlayerId>>,
    /// R224: mulliganed cards awaiting the shuffle, unread.
    to_library: Option<IndexSet<String>>,
    /// R764: in a Glitch's reset or boards (R676, R678), a lost card reads to nobody.
    voided: bool,
    /// R1074000: `Some` in a duel, where a pass (B20) is unseen.
    duel: Option<DuelGone>,
    /// R1020: cards last put into a library; one a Fuse ate unseen reads to nobody.
    in_library: IndexSet<String>,
}

/// R1074000: a duel's cards in no pile with no successor.
#[derive(Clone, Debug, Default)]
struct DuelGone {
    /// Public as in 1v1: tokens not passed (R11), cards a full library refused (R316).
    public: IndexSet<String>,
    /// Passed cards, tokens included, by the hand each left.
    passed: IndexMap<String, PlayerId>,
}

fn replacements_of(events: &[&GameEvent], state: Option<&GameState>) -> Replacements {
    let to_library: Option<IndexSet<String>> = state.map(|state| {
        returned_awaiting_shuffle(state)
            .into_iter()
            .map(|id| id.to_string())
            .collect()
    });
    let mut replaced_by: IndexMap<String, String> = IndexMap::new();
    let mut hidden_from: IndexMap<String, Vec<PlayerId>> = IndexMap::new();
    for event in events {
        match event {
            GameEvent::Transformed {
                instance_id,
                new_instance_id,
                hidden_from: hidden,
                ..
            } if new_instance_id != instance_id => {
                replaced_by.insert(instance_id.clone(), new_instance_id.clone());
                if let Some(hidden) = hidden {
                    hidden_from.insert(instance_id.clone(), hidden.clone());
                }
            }
            GameEvent::Fused {
                instance_ids,
                result_instance_id,
                ..
            } => {
                for id in instance_ids {
                    if id != result_instance_id {
                        replaced_by.insert(id.clone(), result_instance_id.clone());
                    }
                }
            }
            // R227: a set card's old id is the same card, judged where it is now (R97).
            GameEvent::CardPlayed {
                instance_id,
                former_id: Some(former),
                ..
            }
            | GameEvent::Summoned {
                instance_id,
                former_id: Some(former),
                ..
            }
            | GameEvent::ControlChanged {
                instance_id,
                former_id: Some(former),
                ..
            } => {
                replaced_by.insert(former.clone(), instance_id.clone());
            }
            _ => {}
        }
    }
    Replacements {
        replaced_by,
        hidden_from,
        to_library: to_library.filter(|set| !set.is_empty()),
        voided: false,
        duel: state.and_then(|state| duel_gone(events, state)),
        in_library: in_library_of(events),
    }
}

/// R1020: cards put into a library (`shuffledIn`, or a replacement hidden from all, R177), not out since.
fn in_library_of(events: &[&GameEvent]) -> IndexSet<String> {
    let mut in_library: IndexSet<String> = IndexSet::new();
    for event in events {
        match event {
            GameEvent::ShuffledIn { instance_id, .. } => {
                in_library.insert(instance_id.clone());
            }
            GameEvent::Transformed {
                instance_id,
                new_instance_id,
                hidden_from: Some(hidden),
                ..
            } if PLAYER_IDS.iter().all(|player| hidden.contains(player)) => {
                in_library.shift_remove(instance_id);
                in_library.insert(new_instance_id.clone());
            }
            GameEvent::Stolen { instance_id, .. } | GameEvent::CardAnnounced { instance_id, .. } => {
                in_library.shift_remove(instance_id);
            }
            _ => {
                for id in crate::stays::moved_by(event) {
                    in_library.shift_remove(&id);
                }
            }
        }
    }
    in_library
}

/// R1074000: a pass (B20) leaves no event: a duel's card in no pile, no successor, is a gone token (R11),
/// refused by a full library (R316) or passed from the hand last showing it (old ids count, R227).
fn duel_gone(events: &[&GameEvent], state: &GameState) -> Option<DuelGone> {
    if PLAYER_IDS
        .into_iter()
        .all(|player| state.players[player].duos.is_none())
    {
        return None;
    }
    // `ceased`: unit tokens gone on the way to a hand; `addedToHand` may follow (a counter's steal).
    let mut in_hand: IndexMap<String, PlayerId> = IndexMap::new();
    let mut last_def: IndexMap<String, String> = IndexMap::new();
    let mut never_made: IndexSet<String> = IndexSet::new();
    let mut ceased: IndexSet<String> = IndexSet::new();
    let unit_token = |def_id: &str| {
        find_def(Some(state), def_id).is_some_and(|def| def.token && def.type_ == CardType::Unit)
    };
    for event in events {
        match event {
            GameEvent::Bounced {
                instance_id, def_id, ..
            }
            | GameEvent::Stolen {
                instance_id,
                def_id,
                zone: ZoneName::Field | ZoneName::Resolving,
                ..
            } if unit_token(def_id) => {
                last_def.insert(instance_id.clone(), def_id.clone());
                in_hand.shift_remove(instance_id);
                ceased.insert(instance_id.clone());
            }
            GameEvent::Drawn {
                player,
                instance_id,
                def_id,
                ..
            }
            | GameEvent::AddedToHand {
                player,
                instance_id,
                def_id,
                ..
            }
            | GameEvent::Bounced {
                owner: player,
                instance_id,
                def_id,
            }
            | GameEvent::Stolen {
                to: player,
                instance_id,
                def_id,
                ..
            } => {
                last_def.insert(instance_id.clone(), def_id.clone());
                if !ceased.contains(instance_id) {
                    in_hand.insert(instance_id.clone(), *player);
                }
            }
            GameEvent::Transformed {
                instance_id,
                new_instance_id,
                from_def_id,
                to_def_id,
                ..
            } => {
                last_def.insert(instance_id.clone(), from_def_id.clone());
                last_def.insert(new_instance_id.clone(), to_def_id.clone());
                if let Some(holder) = in_hand.shift_remove(instance_id) {
                    in_hand.insert(new_instance_id.clone(), holder);
                }
            }
            GameEvent::Fused {
                instance_ids,
                result_instance_id,
                def_id,
            } => {
                last_def.insert(result_instance_id.clone(), def_id.clone());
                let held: Vec<PlayerId> = instance_ids
                    .iter()
                    .filter_map(|id| in_hand.shift_remove(id))
                    .collect();
                if let Some(holder) = held.first() {
                    in_hand.insert(result_instance_id.clone(), *holder);
                }
            }
            GameEvent::CardPlayed {
                instance_id,
                def_id,
                former_id,
                ..
            }
            | GameEvent::Summoned {
                instance_id,
                def_id,
                former_id,
                ..
            } => {
                last_def.insert(instance_id.clone(), def_id.clone());
                in_hand.shift_remove(instance_id);
                if let Some(former) = former_id {
                    in_hand.shift_remove(former);
                }
            }
            GameEvent::ControlChanged {
                instance_id,
                former_id,
                ..
            } => {
                in_hand.shift_remove(instance_id);
                if let Some(former) = former_id {
                    in_hand.shift_remove(former);
                }
            }
            GameEvent::CardAnnounced {
                instance_id, def_id, ..
            }
            | GameEvent::Discarded {
                instance_id, def_id, ..
            }
            | GameEvent::Disenchanted {
                instance_id, def_id, ..
            }
            | GameEvent::Burned {
                instance_id, def_id, ..
            }
            | GameEvent::ShuffledIn {
                instance_id, def_id, ..
            }
            | GameEvent::Exiled {
                instance_id, def_id, ..
            }
            | GameEvent::EnteredGraveyard {
                instance_id, def_id, ..
            } => {
                last_def.insert(instance_id.clone(), def_id.clone());
                in_hand.shift_remove(instance_id);
            }
            GameEvent::Destroyed {
                instance_id, def_id, ..
            }
            | GameEvent::CardResolved {
                instance_id, def_id, ..
            } => {
                last_def.insert(instance_id.clone(), def_id.clone());
            }
            GameEvent::LibraryOverflow {
                instance_id,
                def_id,
                outcome,
                ..
            } => {
                last_def.insert(instance_id.clone(), def_id.clone());
                if *outcome == LibraryOverflowOutcome::NotCreated {
                    never_made.insert(instance_id.clone());
                }
            }
            _ => {}
        }
    }
    let token = |id: &str| {
        last_def
            .get(id)
            .and_then(|def_id| find_def(Some(state), def_id))
            .is_some_and(|def| def.token)
    };
    let gone = |id: &str| find_instance(state, id).is_none();
    let passed: IndexMap<String, PlayerId> = in_hand.into_iter().filter(|(id, _)| gone(id)).collect();
    let public: IndexSet<String> = last_def
        .keys()
        .filter(|id| gone(id) && token(id) && !passed.contains_key(*id))
        .chain(never_made.iter())
        .cloned()
        .collect();
    Some(DuelGone { public, passed })
}

/// R97: may the viewer read an event's card where it is now (§9.1; resolving is public, R98)? A ceased card
/// goes by its replacement (R177); with none it went publicly (token, R11; exiled, R86), save in a duel
/// (R1074000).
fn may_read(state: &GameState, viewer: PlayerId, instance_id: &str, replaced: &Replacements) -> bool {
    // R8352003: a puzzle game's every card reads.
    if sees_all(state) {
        return true;
    }
    let mut id = instance_id.to_string();
    let mut card = find_instance(state, &id);
    let mut hops = 0;
    while card.is_none() && hops < replaced.replaced_by.len() {
        // R177: unread where it ceased, unread wherever its replacement goes.
        if replaced
            .hidden_from
            .get(&id)
            .is_some_and(|players| players.contains(&viewer))
        {
            return false;
        }
        let Some(next) = replaced.replaced_by.get(&id) else {
            break;
        };
        id = next.clone();
        card = find_instance(state, &id);
        hops += 1;
    }
    // R224: a mulliganed card in no pile is a library card; R764: so is one a Glitch took.
    let Some(card) = card else {
        let to_library = replaced.to_library.as_ref().is_some_and(|ids| ids.contains(&id));
        // R1020: so is one a Fuse ate out of a library.
        if to_library || replaced.voided || replaced.in_library.contains(&id) {
            return false;
        }
        // R1074000: a duel's passed card reads as in its hand; one naming no hand, to nobody.
        let Some(duel) = &replaced.duel else {
            return true;
        };
        return duel.public.contains(&id) || duel.passed.get(&id) == Some(&viewer);
    };
    lies_open_to(state, card, viewer)
}

/// R97, §10.8: may `viewer` read `card` where it lies? One buried in a pile (R13) counts as its top does;
/// `is_buried` tells them apart.
pub(crate) fn lies_open_to(state: &GameState, card: &CardInstance, viewer: PlayerId) -> bool {
    // R8352003: a puzzle game's every card reads.
    if sees_all(state) {
        return true;
    }
    match &card.zone {
        Zone::Library { .. } => false,
        // R5909000: a revealed hand (R4592003) reads as the hand view lists it. R5865300: so does a card
        // revealed one at a time.
        Zone::Hand { .. } => crate::revealed_hand::hand_card_revealed_to(state, card, viewer),
        // R10742012: a Trap on a unit zone as one in the backrow.
        Zone::Field { .. } => backrow_is_public(state, card, viewer),
        // R448: one resolving to be set face-down is its player's (R33, R227); else public (R98, R11, R86).
        _ => !announced_face_down_to(state, card, viewer),
    }
}

// Cards, units and the backrow

fn bare_card_view(instance_id: String, def_id: String, radiant: bool, cost: i32) -> CardView {
    CardView {
        instance_id,
        def_id,
        radiant,
        chinese: None,
        created: None,
        created_by: None,
        maker: None,
        evolved: None,
        cost,
        tags: None,
        embiggen_cost: None,
        tribute: None,
        wide: None,
        attack: None,
        health: None,
        power: None,
        label: None,
        condition_active: None,
        countered_on_play: None,
        allured_on_play: None,
        pareto_optimal: None,
        perfect_target: None,
        play_reason: None,
        trade_reason: None,
        tradable: None,
        attacks_from_hand: None,
        disenchant_reason: None,
        disenchantable: None,
        once_per_game_spent: None,
        choices_truncated: None,
        preview: None,
        mode_preview: None,
        mode_cards: None,
        spell_damage: None,
        type_: None,
        brittle: None,
        element: None,
        params: None,
        tuning: None,
        enchantments: None,
        keywords: None,
        marks: None,
        activations: None,
        quest: None,
        copies: None,
        fixed_x: None,
        stamped: None,
        // R3548001: no blur.
        woozy_blur: None,
        heroic: None,
        rank: None,
    }
}

/// R65: the cost now (X is 0 outside a play), for a readable card.
fn card_view(state: &GameState, judging: Judging, card: &CardInstance, viewer: PlayerId) -> CardView {
    // B5 E33, R404: a quest line, public as the card is.
    let quest = quest_view_of(state, card);
    let data = instance_data_view(state, card);
    let mut view = bare_card_view(
        card.id.clone(),
        card.def_id.clone(),
        card.radiant,
        effective_cost(state, card, Default::default()),
    );
    view.type_ = data.type_;
    // MD-B15, R923: a granted tag is part of the card.
    view.tags = data.tags;
    view.brittle = data.brittle;
    // R980: while a Feng Shui acts.
    view.element = crate::subsystems::feng_shui::shown_element(state, judging, card);
    view.params = data.params;
    view.tuning = data.tuning;
    view.enchantments = data.enchantments;
    view.marks = with_marks(state, &card.id);
    view.quest = quest;
    // ME-CN, R1301: public as the card is.
    view.chinese = card.chinese;
    // MD-B6, R943: so is Created.
    view.created = card.created;
    // R3536005: so is Evolved, or marked to enter evolved.
    view.evolved = (card.evolved == Some(true) || card.enters_evolved == Some(true)).then_some(true);
    // R1956001: its generator, to its owner alone.
    view.created_by = crate::generators::generator_shown_to(state, card, viewer);
    // R8748000: its maker, to each seat that could read it at the making.
    view.maker = crate::generators::maker_shown_to(state, card, viewer);
    // R1848003: a set X is the price. R3548001: a Woozy stamp blurs for its owner alone.
    view.fixed_x = card.fixed_x.filter(|_| crate::mana::is_x_cost(state, card));
    // R5865303: its printed numbers.
    view.stamped = card.stamped.clone();
    view.woozy_blur = crate::woozy::blur_for(state, card, viewer);
    view.heroic = crate::heroic::heroic_view(state, card, viewer);
    // R7771000: its rank, public as the card is.
    view.rank = crate::ranks::shown_rank(state, card);
    view
}

/// R437: marks (#50's pending steal), on both seats.
fn with_marks(state: &GameState, instance_id: &str) -> Option<Vec<CardMark>> {
    let marks: Vec<CardMark> = marks_on(state, instance_id).into_iter().collect();
    if marks.is_empty() { None } else { Some(marks) }
}

/// R9131001: a backrow card's marks, Frozen among them, public even face-down. A standing Unit's is
/// `UnitView.frozen`.
fn with_backrow_marks(state: &GameState, card: &CardInstance) -> Option<Vec<CardMark>> {
    let mut marks: Vec<CardMark> = marks_on(state, &card.id).into_iter().collect();
    if card.frozen.is_some() && !is_standing_unit(state, card) {
        marks.push(CardMark {
            mark: crate::config::FROZEN_MARK.mark.to_string(),
            color: crate::config::FROZEN_MARK.color.to_string(),
        });
    }
    (!marks.is_empty()).then_some(marks)
}

/// R243, §10.8: an own hand card in full; a Unit is face plus hand buffs (§10.4 layers 1, 3, 4), attack at
/// least 0; a #98 names its power (R43, R151), a card its label (R2247000).
fn hand_card_view(state: &GameState, judging: Judging, card: &CardInstance, viewer: PlayerId) -> CardView {
    let mut view = with_copies(card_view(state, judging, card, viewer), state, card);
    let stats = if card_type_of(state, card) == CardType::Unit {
        Some(stats_with_buffs(state, card))
    } else {
        None
    };
    let power = power_of(card);
    // B5 E38: keywords gained off the field.
    let keywords = hand_keywords_view(state, card);
    if let Some(stats) = stats {
        view.attack = Some(stats.attack.max(0));
        view.health = Some(stats.max_health);
    }
    if let Some(power) = power {
        view.power = Some(power.name.to_string());
    }
    // R2247000: the word shown for its text.
    view.label = card
        .memory
        .get(crate::effects::CARD_LABEL_KEY)
        .and_then(Value::as_str)
        .map(str::to_string);
    if let Some(keywords) = keywords {
        view.keywords = Some(folded_keywords(keywords));
    }
    // R3558002: the meet mark, in its holder's view alone: a hand the opponent reads (R4592003, a finished
    // game) lists the pair unmarked. Not in `marks_on`, so R1141's count leaks nothing.
    if crate::hand_order::meets_partner(state, &card.id).is_some()
        && crate::query::hand_index(state, &card.id).is_some_and(|(holder, _)| holder == viewer)
    {
        view.marks.get_or_insert_with(Vec::new).push(CardMark {
            mark: crate::hand_order::MEET_MARK.to_string(),
            color: crate::hand_order::MEET_MARK_COLOR.to_string(),
        });
    }
    view
}

/// R7580003: a Buffed Marketplace lot's card, off the state, as its buy would add it to `viewer`'s hand.
pub(crate) fn offered_card_view(state: &GameState, card: &CardInstance, viewer: PlayerId) -> CardView {
    hand_card_view(state, crate::subsystems::feng_shui::judging(state), card, viewer)
}

/// B5 E14, R399, R243: a copier's Spell text as it reads, where R399 shows it (owner's hand, resolving).
fn with_copies(mut view: CardView, state: &GameState, card: &CardInstance) -> CardView {
    let Some(copy) = copied_text_of(state, card) else {
        // R4440006: fused text gained off the field (a Smoothie's Fruits) shows as a copy: in a hand its
        // owner's, once played both seats' (R7600000).
        if card.zone.z() != ZoneName::Field
            && let Some(gained) = crate::subsystems::unit_text::unit_text_of(card)
        {
            view.copies = Some(CopiedTextView {
                params: params_view(state, card),
                def_id: gained.def_id,
                radiant: gained.radiant,
            });
        }
        return view;
    };
    let face: CardInstance = text_face_of(state, card).clone();
    let params = params_view(state, &face);
    view.copies = Some(CopiedTextView {
        def_id: copy.def_id.clone(),
        radiant: copy.radiant,
        params,
    });
    view
}

/// R195, §10.8: the yellow glow, `true` or no key.
fn with_condition(mut view: CardView, active: bool) -> CardView {
    if active {
        view.condition_active = Some(true);
    }
    view
}

/// #492, R81: an embiggen play's cost now, as step 1 prices it; own hand only.
fn with_embiggen_cost(mut view: CardView, state: &GameState, card: &CardInstance) -> CardView {
    view.embiggen_cost = embiggen_play_cost(state, card);
    view
}

/// R2268000, R9762003: a play's Tributes and whether it fills its whole side, so no client works them out
/// (CLAUDE.md rule 7); own hand.
fn with_tribute(mut view: CardView, state: &GameState, card: &CardInstance) -> CardView {
    let tribute = tribute_cost_of(state, card);
    view.tribute = (tribute > 0).then_some(tribute);
    let whole_side = crate::giga::enters_wide(state, card) && crate::giga::enters_giga(state, card);
    view.wide = whole_side.then_some(true);
    view
}

/// R667: the Plague Chalice warning, `true` or absent.
fn with_counter_warning(mut view: CardView, countered: bool) -> CardView {
    if countered {
        view.countered_on_play = Some(true);
    }
    view
}

/// R10176000: the Kwzka warning, likewise.
fn with_allure_warning(mut view: CardView, allured: bool) -> CardView {
    if allured {
        view.allured_on_play = Some(true);
    }
    view
}

/// R1844001: the Pareto hint, likewise.
fn with_pareto_hint(mut view: CardView, hinted: bool) -> CardView {
    if hinted {
        view.pareto_optimal = Some(true);
    }
    view
}

/// #992, R90: the bound's mark, likewise.
fn with_choices_truncated(mut view: CardView, truncated: bool) -> CardView {
    if truncated {
        view.choices_truncated = Some(true);
    }
    view
}

/// R979000: why an own hand card cannot be played, while they may act and no play lists it; R1571000: a
/// permitted graveyard card too.
fn with_play_reason(
    mut view: CardView,
    state: &GameState,
    card: &CardInstance,
    viewer: PlayerId,
) -> CardView {
    if state.result.is_some() || state.phase != crate::wire::Phase::Main {
        return view;
    }
    if state.pending.is_some() {
        return view;
    }
    if state.active != viewer {
        return view;
    }
    let from_graveyard = matches!(card.zone, Zone::Graveyard { .. });
    let listed = if from_graveyard {
        crate::play_choices::graveyard_play_actions_for(state, viewer, card)
    } else {
        crate::play_choices::play_actions_for(state, viewer, card)
    };
    if !listed.is_empty() {
        return view;
    }
    let reason = if from_graveyard {
        crate::play_choices::why_graveyard_card_unplayable(state, viewer, card)
    } else {
        crate::play_choices::why_hand_card_unplayable(state, viewer, card)
    };
    if let Some(reason) = reason
        && !reason.is_empty()
    {
        view.play_reason = Some(reason);
    }
    view
}

/// R1838000: why an own Tradable card cannot Trade, while they may act.
fn with_trade_reason(
    mut view: CardView,
    state: &GameState,
    card: &CardInstance,
    viewer: PlayerId,
) -> CardView {
    if state.result.is_some() || state.phase != crate::wire::Phase::Main {
        return view;
    }
    if state.pending.is_some() || state.active != viewer {
        return view;
    }
    if !crate::trade::is_tradable(state, card) {
        return view;
    }
    if let Err(refusal) = crate::trade::why_trade_refused(state, viewer, &card.id)
        && !refusal.message.is_empty()
    {
        view.trade_reason = Some(refusal.message);
    }
    view
}

/// R3777001: face-down cards a listed play, activation or Heroic Power targets, by bare id (R177, R227) and
/// zone (R821000); skipped when none is face-down to the viewer. R10370006: and those `premoves` target.
fn hidden_targets_of(
    state: &GameState,
    viewer: PlayerId,
    premoves: &[ActionBody],
) -> Option<Vec<HiddenTargetView>> {
    let any_face_down = PLAYER_IDS.iter().any(|&side| {
        crate::zones::acting_on(state, side, crate::zones::StandingAt::ItsLane)
            .into_iter()
            .any(|card| is_face_down_to(state, card, viewer))
    });
    if !any_face_down {
        return None;
    }
    let mut out: Vec<HiddenTargetView> = Vec::new();
    for action in crate::reduce::legal_actions(state, viewer).iter().chain(premoves) {
        let (ActionBody::Play { targets, .. }
        | ActionBody::Activate { targets, .. }
        | ActionBody::ActivatePower { targets, .. }) = action
        else {
            continue;
        };
        for selection in targets.as_deref().unwrap_or(&[]) {
            let Selection::Instance { instance_id } = selection else {
                continue;
            };
            if out.iter().any(|entry| entry.instance_id == *instance_id) {
                continue;
            }
            let Some(card) = find_instance(state, instance_id) else {
                continue;
            };
            if let Zone::Field { player, row, lane } = card.zone
                && is_face_down_to(state, card, viewer)
            {
                out.push(HiddenTargetView {
                    instance_id: instance_id.clone(),
                    zone: ZoneRef { player, row, lane },
                });
            }
        }
    }
    (!out.is_empty()).then_some(out)
}

/// R2574000: an own hand card is Tradable, in a live game.
fn with_tradable(mut view: CardView, state: &GameState, card: &CardInstance) -> CardView {
    if state.result.is_none() && crate::trade::is_tradable(state, card) {
        view.tradable = Some(true);
    }
    view
}

/// R9663030: an own hand card may attack from the hand now.
fn with_hand_attack(
    mut view: CardView,
    state: &GameState,
    card: &CardInstance,
    viewer: PlayerId,
) -> CardView {
    let may_act = state.result.is_none()
        && state.phase == crate::wire::Phase::Main
        && state.pending.is_none()
        && state.active == viewer;
    if may_act
        && crate::hand_attack::holds_hand_attack(state, card)
        && !crate::combat::attack_targets(state, card).is_empty()
    {
        view.attacks_from_hand = Some(true);
    }
    view
}

/// R7760020: an own hand card has Disenchant, in a live game, and why it cannot be Disenchanted now while
/// they may act; R7760000: whether its Once Per Game is spent.
fn with_disenchant(mut view: CardView, state: &GameState, card: &CardInstance, viewer: PlayerId) -> CardView {
    view.once_per_game_spent = crate::once_per_game::once_per_game_spent_in_hand(state, card, viewer);
    if state.result.is_some() || !crate::disenchant::is_disenchantable(state, card) {
        return view;
    }
    view.disenchantable = Some(true);
    let may_act =
        state.phase == crate::wire::Phase::Main && state.pending.is_none() && state.active == viewer;
    if may_act
        && let Err(refusal) = crate::disenchant::why_disenchant_refused(state, viewer, &card.id)
        && !refusal.message.is_empty()
    {
        view.disenchant_reason = Some(refusal.message);
    }
    view
}

/// R1838000: the viewer's Trades while they hold a Tradable card, in a live game.
fn trades_view(state: &GameState, viewer: PlayerId) -> Option<crate::wire::TradesView> {
    let holds = state.result.is_none()
        && state.players[viewer]
            .hand
            .iter()
            .any(|card| crate::trade::is_tradable(state, card));
    holds.then(|| crate::wire::TradesView {
        cost: crate::config::TRADE_COST,
        left: crate::trade::trades_left(state, viewer),
    })
}

/// R280, §10.8: a card's formula now, or no key, never `[]`.
fn with_preview(mut view: CardView, values: Option<Vec<PreviewValue>>) -> CardView {
    if let Some(values) = values {
        view.preview = Some(values);
    }
    view
}

/// R7203050: the boards an own hand card's choices would leave.
fn with_mode_preview(mut view: CardView, boards: Option<Vec<ModePreview>>) -> CardView {
    view.mode_preview = boards;
    view
}

/// B3.2, R384: a field card's Activates, in its controller's view only; never `[]`.
fn with_activations(
    mut view: CardView,
    state: &GameState,
    card: &CardInstance,
    viewer: PlayerId,
) -> CardView {
    if let Some(activations) = activation_views_for(state, viewer, card) {
        view.activations = Some(activations);
    }
    view
}

/// R8688001: the cards its declared modes stand for, on the viewer's own card only.
fn with_mode_cards(mut view: CardView, state: &GameState, card: &CardInstance, viewer: PlayerId) -> CardView {
    if card.controller != viewer {
        return view;
    }
    // R399: a copier draws the copied face's cards.
    let face = crate::subsystems::copied_text::text_face_of(state, card);
    let script = crate::scripts::script_of(state, &face);
    if !script.mode_cards.is_empty() {
        view.mode_cards = Some(
            script
                .mode_cards
                .iter()
                .map(|declared| {
                    let shown = crate::wire::ModeCardView {
                        def_id: declared.card.to_string(),
                        radiant: (face.radiant && !declared.plain).then_some(true),
                    };
                    (declared.mode.to_string(), shown)
                })
                .collect(),
        );
    }
    view
}

/// `card_view` plus the field's glow, preview, abilities and mode cards.
fn field_card_view(state: &GameState, judging: Judging, card: &CardInstance, viewer: PlayerId) -> CardView {
    let view = with_activations(
        with_preview(
            with_condition(
                card_view(state, judging, card, viewer),
                condition_active(state, card, viewer, ConditionZone::Field),
            ),
            preview_of(state, card, viewer, ConditionZone::Field),
        ),
        state,
        card,
        viewer,
    );
    with_mode_cards(view, state, card, viewer)
}

/// R8396000: a keyword that sums across sources (`tuning::sums_across_sources`, and Spell Damage) is viewed
/// once, at its first entry's place; the layers keep the entries apart for `numbered_sum`. A sum of 0 or less
/// shows nothing, bar Durability, whose 0 is a spent-out count left (R5236031).
fn folded_keywords(keywords: Vec<Keyword>) -> Vec<Keyword> {
    let mut out: Vec<Keyword> = Vec::with_capacity(keywords.len());
    for keyword in &keywords {
        let kind = keyword.kind();
        if !(crate::tuning::sums_across_sources(kind) || kind == KeywordKind::SpellDamage) {
            out.push(keyword.clone());
            continue;
        }
        if out.iter().any(|held| held.kind() == kind) {
            continue;
        }
        let sum = crate::tuning::numbered_sum(&keywords, kind).unwrap_or(0);
        if sum > 0 || kind == KeywordKind::Durability {
            out.push(Keyword::of_kind(kind, sum));
        }
    }
    out
}

/// R940: drops `KeywordKind::RETIRED`, which the client's types do not name.
fn shown_keywords(keywords: &[Keyword]) -> Vec<Keyword> {
    keywords
        .iter()
        .filter(|keyword| !KeywordKind::RETIRED.contains(&keyword.kind()))
        .cloned()
        .collect()
}

/// Where a viewed field card lies in its pile (§3.2).
#[derive(Clone, Copy)]
enum PilePlace<'a> {
    /// It acts, before these cards beneath it, top first: its Two-Man rears, then the dormant ones (R13).
    Top(&'a [CardInstance]),
    /// R10343025: it acts from behind its zone's top.
    Rear,
    /// R10178000: dormant: its state is shown, and nothing it could do.
    Beneath,
}

impl<'a> PilePlace<'a> {
    fn acts(self) -> bool {
        !matches!(self, PilePlace::Beneath)
    }

    fn rears(self) -> &'a [CardInstance] {
        match self {
            PilePlace::Top(beneath) => crate::zones::rears_among(beneath),
            PilePlace::Rear | PilePlace::Beneath => &[],
        }
    }

    /// The dormant cards beneath it.
    fn under(self) -> &'a [CardInstance] {
        match self {
            PilePlace::Top(beneath) => &beneath[self.rears().len()..],
            PilePlace::Rear | PilePlace::Beneath => &[],
        }
    }
}

/// R10178000: the cards beneath a pile's top, top first, or no key. Each is judged by itself, never by the
/// card over it; an unreadable one is a bare back, without the cost, Plague Counters or marks a top's back
/// wears.
fn beneath_views(
    state: &GameState,
    auras: &AuraTable<'_>,
    judging: Judging,
    under: &[CardInstance],
    viewer: PlayerId,
) -> Option<Vec<BackrowView>> {
    let views: Vec<BackrowView> = under
        .iter()
        .map(|card| {
            if is_face_down_to(state, card, viewer) {
                BackrowView::FaceDown(FaceDownBackrowView {
                    face_down: true,
                    cost: None,
                    plague: None,
                    buried: None,
                    beneath: None,
                    marks: None,
                    giga: None,
                    wide: None,
                })
            } else {
                let view = public_backrow_view(state, auras, judging, card, PilePlace::Beneath, viewer);
                BackrowView::Public(view)
            }
        })
        .collect();
    (!views.is_empty()).then_some(views)
}

/// R10343025: a pile's Two-Man rears, or no key.
fn rear_views(
    state: &GameState,
    auras: &AuraTable<'_>,
    judging: Judging,
    place: PilePlace<'_>,
    viewer: PlayerId,
) -> Option<Vec<UnitView>> {
    let views: Vec<UnitView> = place
        .rears()
        .iter()
        .filter(|rear| !is_face_down(state, rear))
        .map(|rear| unit_view_of(state, auras, judging, rear, PilePlace::Rear, viewer))
        .collect();
    (!views.is_empty()).then_some(views)
}

/// R10742012: a face-down Trap lying on a unit zone, which `SideView::set_in_units` shows, never `units`. So it
/// shows one behind a Unit in the backrow, which is never among the `rears`.
fn set_in_unit_zone(state: &GameState, card: &CardInstance) -> bool {
    matches!(card.zone, Zone::Field { row: Row::Units, .. }) && is_face_down(state, card)
}

/// R10742012: those of one side, its unit zones' by lane and then its backrow's, or no key.
fn set_in_units_view(
    state: &GameState,
    auras: &AuraTable<'_>,
    judging: Judging,
    player: PlayerId,
    viewer: PlayerId,
) -> Option<Vec<SetInUnitsView>> {
    let views: Vec<SetInUnitsView> = crate::zones::lying_on_unit_zones_of(state, player)
        .into_iter()
        .filter(|card| set_in_unit_zone(state, card))
        .chain(
            slots_of(player, Row::Backrow)
                .into_iter()
                .flat_map(|slot| crate::zones::rears_at(state, slot))
                .filter(|rear| is_face_down(state, rear)),
        )
        .filter_map(|card| {
            let slot = slot_of(state, card)?;
            let behind = crate::zones::is_rear(state, card);
            let under = if behind { &[] } else { beneath_at(state, slot) };
            Some(SetInUnitsView {
                row: (slot.row == Row::Backrow).then_some(slot.row),
                lane: slot.lane,
                behind: behind.then_some(true),
                card: backrow_view_over(state, auras, judging, card, under, viewer),
            })
        })
        .collect();
    (!views.is_empty()).then_some(views)
}

/// A Unit on the field, or any card in a unit zone (R4665000).
fn unit_view_of(
    state: &GameState,
    auras: &AuraTable<'_>,
    judging: Judging,
    top: &CardInstance,
    place: PilePlace<'_>,
    viewer: PlayerId,
) -> UnitView {
    let acts = place.acts();
    let layers = auras.unit_view(top);
    // B3.1, R383: the backrow lane an animated card returns to, `reserved` meanwhile.
    let lies = crate::zones::lies_on_unit_zone(state, top);
    let is_animated = is_animated(state, top) && !lies;
    let home: Option<i32> = if is_animated {
        home_of(state, &top.id).map(|home| home.zone.lane)
    } else {
        None
    };
    let animated = if is_animated {
        Some(AnimatedView { home })
    } else {
        None
    };
    let card = if acts {
        field_card_view(state, judging, top, viewer)
    } else {
        card_view(state, judging, top, viewer)
    };
    // R5236031: Durability shows what is left.
    let keywords = crate::subsystems::activate::with_durability_left(&layers.keywords, top);
    UnitView {
        instance_id: card.instance_id,
        def_id: card.def_id,
        radiant: card.radiant,
        cost: card.cost,
        power: card.power,
        condition_active: card.condition_active,
        countered_on_play: card.countered_on_play,
        preview: card.preview,
        type_: card.type_,
        tags: card.tags,
        brittle: card.brittle,
        element: card.element,
        params: card.params,
        tuning: card.tuning,
        enchantments: card.enchantments,
        marks: card.marks,
        activations: card.activations,
        mode_cards: card.mode_cards,
        quest: card.quest,
        copies: card.copies,
        condition_targets: acts
            .then(|| condition_targets_of(state, auras, top, viewer))
            .flatten(),
        owner: top.owner,
        controller: top.controller,
        attack: layers.attack,
        max_health: layers.max_health,
        health: layers.health,
        // R5238001: a secret grant's disguise, to the other seat.
        keywords: crate::effects::secret_grant::keywords_shown_to(
            top,
            viewer,
            folded_keywords(shown_keywords(&keywords)),
        ),
        armor: layers.armor,
        position: layers.position,
        counters: top.counters,
        buried: crate::capped_i32(place.under().len()),
        beneath: beneath_views(state, auras, judging, place.under(), viewer),
        rears: rear_views(state, auras, judging, place, viewer),
        can_act: acts && can_act(state, auras, top),
        // R243, §6.3 Vanilla: text gone, which the client's definition cannot say.
        vanilla: if top.vanilla { Some(true) } else { None },
        animated,
        // B5 E35: a status, public like the unit.
        berserk: if top.berserk == Some(true) {
            Some(true)
        } else {
            None
        },
        // R1174000: likewise.
        frozen: top.frozen.map(|_| true),
        // R1839000: likewise, its countdown included.
        slumber: top.slumber,
        // R1848000: likewise.
        frozen_forever: crate::freeze::frozen_forever(top).then_some(true),
        // R1852005: likewise.
        starship: top.starship.clone(),
        // ME-CN, R1301: likewise (the pile's top, R13).
        chinese: card.chinese,
        // MD-B6, R943: likewise.
        created: card.created,
        created_by: card.created_by,
        maker: card.maker,
        // R3536005: likewise.
        evolved: card.evolved,
        // R3546004: from the instance; the covered zones read empty.
        giga: top.giga,
        wide: top.wide,
        // R3554007: its damage chains, likewise.
        shared_chain: top.shared_chain,
        split_chain: top.split_chain,
        aura_chain: acts
            .then(|| crate::items::aura_chain_of(state, top.controller))
            .flatten(),
        // R5865314: public plays it tracks.
        tracked_plays: top.tracked_plays.clone(),
        // ME-GRANT (MD-D13): granted Death abilities.
        grants: crate::grants::grant_texts(state, top),
        // R8394000
        has_death: if crate::grants::has_death_ability(state, top) {
            Some(true)
        } else {
            None
        },
        // R849000: sick with neither Rush nor Charge, from public facts.
        attacks: acts
            .then(|| crate::combat::several_attacks_in(auras, top))
            .flatten(),
        sick: if acts && !lies && is_asleep(state, top, &layers.keywords) {
            Some(true)
        } else {
            None
        },
        // R3548001: the blur, if for this viewer.
        woozy_blur: card.woozy_blur,
        attack_reason: acts
            .then(|| attack_reason_of(state, auras, top, viewer))
            .flatten(),
        switch_reason: acts
            .then(|| switch_reason_of(state, auras, top, viewer))
            .flatten(),
        // R2321000: counts readable field cards keep.
        tallies: acts
            .then(|| crate::preview::tallies_on(state, top, viewer))
            .flatten(),
        heroic: card.heroic,
        // R7771000: its rank, public as the unit.
        rank: card.rank,
    }
}

/// R849000: why an own unit that may act, or is Frozen (R1174000), cannot attack; gated as
/// `condition_targets_of`.
fn attack_reason_of(
    state: &GameState,
    auras: &AuraTable<'_>,
    top: &CardInstance,
    viewer: PlayerId,
) -> Option<String> {
    let frozen_in_its_turn = top.frozen.is_some() && turn_open_to(state, top);
    if top.controller != viewer || !(frozen_in_its_turn || can_act(state, auras, top)) {
        return None;
    }
    why_cannot_declare_in(auras, top).err().map(|error| error.message)
}

/// R3821000: why an own unit cannot switch now, gated by `turn_open_to` so a spent one says it has acted.
fn switch_reason_of(
    state: &GameState,
    auras: &AuraTable<'_>,
    top: &CardInstance,
    viewer: PlayerId,
) -> Option<String> {
    if top.controller != viewer || !turn_open_to(state, top) {
        return None;
    }
    why_cannot_switch_in(auras, top, position_after_switch(top), true)
        .err()
        .map(|error| error.message)
}

/// MD-D5, R1121: enemy Units a drag paints yellow, where an `attack_mods` entry applies now, on own attackers
/// that may act (R195); tags are public (§10.8).
fn condition_targets_of(
    state: &GameState,
    auras: &AuraTable<'_>,
    top: &CardInstance,
    viewer: PlayerId,
) -> Option<Vec<String>> {
    if top.controller != viewer || !can_act(state, auras, top) {
        return None;
    }
    let targets: Vec<String> = crate::combat::attack_targets_in(auras, top)
        .into_iter()
        .filter_map(|target| match target {
            crate::damage::DamageTarget::Unit { instance } => {
                let bonus = crate::combat::attack_mod_for(state, top, &instance);
                if bonus.attack != 0 || bonus.poisonous {
                    Some(instance.id.clone())
                } else {
                    None
                }
            }
            crate::damage::DamageTarget::Hero { .. } => None,
        })
        .collect();
    if targets.is_empty() { None } else { Some(targets) }
}

/// §4.1: a unit may act while an exertion (attack or switch; Deft's two, R49) is unspent.
fn can_act(state: &GameState, auras: &AuraTable<'_>, card: &CardInstance) -> bool {
    turn_open_to(state, card)
        && !crate::zones::lies_on_unit_zone(state, card)
        && (has_exertion_in(auras, card, ExertionKind::Attack)
            || has_exertion_in(auras, card, ExertionKind::Switch))
}

/// The game on, its controller's main phase, no prompt open.
fn turn_open_to(state: &GameState, card: &CardInstance) -> bool {
    state.result.is_none()
        && state.phase == crate::wire::Phase::Main
        && state.pending.is_none()
        && state.active == card.controller
}

/// A public backrow card names owner and controller (R33); a face-down one, its controller's cost (§10.8,
/// R351).
fn backrow_view(
    state: &GameState,
    auras: &AuraTable<'_>,
    judging: Judging,
    card: Option<&CardInstance>,
    viewer: PlayerId,
) -> Option<BackrowView> {
    let card = card?;
    let under: &[CardInstance] = slot_of(state, card).map_or(&[], |slot| beneath_at(state, slot));
    Some(backrow_view_over(state, auras, judging, card, under, viewer))
}

/// A backrow card, or a Trap set on a unit zone (R10742012), over the cards `under` it.
fn backrow_view_over(
    state: &GameState,
    auras: &AuraTable<'_>,
    judging: Judging,
    card: &CardInstance,
    under: &[CardInstance],
    viewer: PlayerId,
) -> BackrowView {
    // R437: a face-down card's mark rides its back, all the other player sees (R33); R8352003: none in a
    // puzzle.
    if is_face_down_to(state, card, viewer) {
        return BackrowView::FaceDown(FaceDownBackrowView {
            face_down: true,
            cost: Some(effective_cost(state, card, Default::default())),
            // B5 E19, R471: Plague Counters are public even face-down; B5 E21: so is a pile's count (R13,
            // R447).
            plague: plague_shown_on(card),
            buried: buried_shown(under),
            beneath: beneath_views(state, auras, judging, under, viewer),
            marks: with_backrow_marks(state, card),
            // R3546004: public face-down too.
            giga: card.giga,
            wide: card.wide,
        });
    }
    let view = public_backrow_view(state, auras, judging, card, PilePlace::Top(under), viewer);
    BackrowView::Public(view)
}

/// A card's Plague Counters, or no key at none.
fn plague_shown_on(card: &CardInstance) -> Option<i32> {
    Some(plague_on(card)).filter(|plague| *plague != 0)
}

/// How many cards lie beneath, or no key at none.
fn buried_shown(under: &[CardInstance]) -> Option<i32> {
    (!under.is_empty()).then(|| crate::capped_i32(under.len()))
}

/// A backrow card the viewer reads, or (R10178000) any readable card beneath a pile's top, whose row says
/// whether it wears a `unit` block.
fn public_backrow_view(
    state: &GameState,
    auras: &AuraTable<'_>,
    judging: Judging,
    card: &CardInstance,
    place: PilePlace<'_>,
    viewer: PlayerId,
) -> PublicBackrowView {
    let grade = card.counters.grade;
    let view = if place.acts() {
        field_card_view(state, judging, card, viewer)
    } else {
        // A Heroic Power's rolled power is its text (R43), which `HeroView.powers` names for a top alone.
        CardView {
            power: power_of(card).map(|power| power.name.to_string()),
            ..card_view(state, judging, card, viewer)
        }
    };
    let in_unit_zone = matches!(card.zone, Zone::Field { row: Row::Units, .. });
    // The pile rides the backrow card, never its `unit` block.
    let unit_place = match place {
        PilePlace::Top(_) => PilePlace::Top(&[]),
        PilePlace::Rear | PilePlace::Beneath => place,
    };
    PublicBackrowView {
        instance_id: view.instance_id,
        def_id: view.def_id,
        radiant: view.radiant,
        chinese: view.chinese,
        created: view.created,
        created_by: view.created_by,
        maker: view.maker,
        evolved: view.evolved,
        // R3546004: its size, from the instance.
        giga: card.giga,
        wide: card.wide,
        tags: view.tags,
        cost: view.cost,
        attack: view.attack,
        health: view.health,
        power: view.power,
        condition_active: view.condition_active,
        countered_on_play: view.countered_on_play,
        preview: view.preview,
        brittle: view.brittle,
        element: view.element,
        params: view.params,
        spell_damage: place
            .acts()
            .then(|| crate::preview::spell_damage_on_field(state, card, viewer))
            .flatten(),
        tuning: view.tuning,
        enchantments: view.enchantments,
        // R5236031: Durability shows what is left.
        keywords: view
            .keywords
            .or_else(|| crate::instance_view::durability_keywords_view(state, card))
            .map(folded_keywords),
        marks: with_backrow_marks(state, card),
        activations: view.activations,
        mode_cards: view.mode_cards,
        quest: view.quest,
        copies: view.copies,
        face_down: false,
        type_: card_type_of(state, card),
        // R372: named here so no client works it out.
        counters: BackrowCounters {
            grade,
            grade_letter: grade.map(|grade| grade_name(grade).to_string()),
            plague: plague_shown_on(card),
            // R3540000: a standing Unit's, public like its keywords.
            burn: card.counters.burn,
            toxic: card.counters.toxic,
        },
        owner: card.owner,
        controller: card.controller,
        // R351, R371: tells a face-down trap's controller the other player cannot read it.
        unrevealed: if is_face_down(state, card) {
            Some(true)
        } else {
            None
        },
        // R1046, D3: how it reveals, in the controller's view only.
        reveal_at: if card.controller == viewer {
            card.set_as.as_ref().map(|set| set.reveal)
        } else {
            None
        },
        // R243, §6.3 Vanilla: as on a unit view.
        vanilla: if card.vanilla { Some(true) } else { None },
        buried: buried_shown(place.under()),
        beneath: beneath_views(state, auras, judging, place.under(), viewer),
        rears: rear_views(state, auras, judging, place, viewer),
        // R1081000: a standing backrow Unit, as `active_units_of` counts it. R10178000: every card of a unit
        // pile wears one.
        unit: (in_unit_zone || is_standing_unit(state, card))
            .then(|| unit_view_of(state, auras, judging, card, unit_place, viewer)),
        // R3556000: a Dormant Field Spell's countdown (R1839000).
        slumber: card.slumber,
        // R3548001: the blur, if for this viewer.
        woozy_blur: view.woozy_blur,
    }
}

/// R446: the Units this side's carriers hold, by backrow lane.
fn carried_view(
    state: &GameState,
    auras: &AuraTable<'_>,
    judging: Judging,
    player: PlayerId,
    viewer: PlayerId,
) -> Option<Vec<Option<UnitView>>> {
    if carried_units_of(state, player).is_empty() {
        return None;
    }
    Some(
        slots_of(player, Row::Backrow)
            .into_iter()
            .map(|zone_ref| {
                carried_at(state, zone_ref)
                    .map(|unit| unit_view_of(state, auras, judging, unit, PilePlace::Top(&[]), viewer))
            })
            .collect(),
    )
}

/// R43: Heroic Powers (§8 #98) are public Field Spells (§2's hero panel) following control, each once a turn
/// by `activatePower`'s `instanceId` (§10.2). R1447: a face-down card has none, as naming it would reveal it.
fn hero_powers_of(state: &GameState, player: PlayerId) -> Vec<HeroPowerView> {
    let mut powers: Vec<HeroPowerView> = Vec::new();
    for side in PLAYER_IDS {
        for card in state.players[side].backrow.iter().flatten() {
            if card.controller != player || is_face_down(state, card) {
                continue;
            }
            let Some(power) = power_of(card) else {
                continue;
            };
            powers.push(HeroPowerView {
                instance_id: card.id.clone(),
                def_id: card.def_id.clone(),
                name: power.name.to_string(),
                title: power_title_of(power, card.radiant).to_string(),
                x: power_price(state, card).unwrap_or(power.x),
                used_this_turn: used_this_turn(state, card),
            });
        }
    }
    powers
}

// Player modifiers (§10.1 `mods`, §10.3 `modifierChanged`)

/// A `costDiscount`'s label (R48's cost gate, §8 #35's "next Spell").
fn discount_label(
    amount: i32,
    only_type: Option<CardType>,
    min_current_cost: Option<i32>,
    once_per_turn: Option<bool>,
) -> String {
    let once = once_per_turn == Some(true);
    let less = format!("cost{} {amount} less", if once { "s" } else { "" });
    // R363, R432: #77's own words.
    if let Some(min) = min_current_cost {
        return format!("({min})+ Cost cards cost ({amount}) less");
    }
    if let Some(only) = only_type {
        return if once {
            format!("Next {only} {less}")
        } else {
            format!("{only}s {less}")
        };
    }
    if once {
        format!("Next card {less}")
    } else {
        format!("Your cards {less}")
    }
}

/// R449: a definition by id, match-made first; a private copy of `catalog::find_def` (fullsend rule 5).
fn find_def_in<'a>(state: &'a GameState, def_id: &str) -> Option<&'a CardDef> {
    state
        .transient_defs
        .get(def_id)
        .or_else(|| registered_catalog().get(def_id))
}

/// A badge caption, never from `sourceId`, so no card identity leaks; no wildcard, so a new `ModifierKind`
/// decides what it tells. `echo`: the grant now (R209, §5.2).
fn modifier_label(state: &GameState, player: PlayerId, modifier: &PlayerModifier, echo: i32) -> String {
    match &modifier.kind {
        ModifierKind::CostDiscount {
            amount,
            only_type,
            min_current_cost,
            once_per_turn,
        } => discount_label(*amount, *only_type, *min_current_cost, *once_per_turn),
        ModifierKind::EchoNextSpell { .. } => format!("Next Spell gains Echo +{echo}"),
        ModifierKind::RadiantFirstCheapCard { max_cost, .. } => {
            format!("First card costing {max_cost} or less becomes Radiant")
        }
        ModifierKind::ComboDraw { amount } => format!("Your cards gain \"Combo: draw {amount}\""),
        ModifierKind::QuickstrikerDamage => {
            "Your cards gain \"Combo X: X damage to the enemy hero\"".to_string()
        }
        // R831005: Meditative #53.
        ModifierKind::RadiantNextPlay => "The next card you play becomes Radiant".to_string(),
        // R9067000: VG #190.
        ModifierKind::RadiantPlays => "Each card you play becomes Radiant".to_string(),
        // R9994005: VG #190's Midas's Touch.
        ModifierKind::RadiantFirstPlays { plays: 1 } => {
            "The first card you play each turn becomes Radiant".to_string()
        }
        ModifierKind::RadiantFirstPlays { plays } => {
            format!("The first {plays} cards you play each turn become Radiant")
        }
        // B5 E10, R456: how much of the turn is left.
        ModifierKind::TurnEnds { actions_left, .. } => {
            if *actions_left == 0 {
                "Your turn ends".to_string()
            } else {
                format!(
                    "Your turn ends after {actions_left} more action{}",
                    if *actions_left == 1 { "" } else { "s" }
                )
            }
        }
        // B5 E28, R458: the card's own words.
        ModifierKind::StartOfTurnEffect { label, .. } => label.clone(),
        // B5 E15, E39 (R455): price rules and Forever&'s rider, in their owner's words.
        ModifierKind::CostRule { rule } => {
            cost_rule_text(rule, matches!(modifier.expiry, ModifierExpiry::Used)).to_string()
        }
        ModifierKind::EnchantNextSpell { enchantment } => enchant_next_spell_label(enchantment).to_string(),
        // B5 E8: Classic+ #22's base face.
        ModifierKind::HealToDamage { .. } => {
            "Healing on your enemies deals Pierce damage instead".to_string()
        }
        // R757: #98's Armor Up.
        // R5865312: VG #80.3's lasts the game.
        ModifierKind::HeroArmor { amount } => match modifier.expiry {
            ModifierExpiry::Never => format!("Your hero has {amount} Armor that cannot be lowered"),
            _ => format!("Your hero has {amount} Armor until your next turn"),
        },
        // R7767007: VG #215.3's frozen hero.
        ModifierKind::HeroFrozen { .. } => {
            "Your hero is frozen: you take no action until the end of your next turn".to_string()
        }
        // R7767006: VG #190's Payday Loan.
        ModifierKind::MaxManaUpkeep {
            amount, no_growth, ..
        } => match no_growth {
            // R8566015.
            Some(true) => {
                format!("You gain no mana crystals, and at the end of your turn lose {amount} max mana")
            }
            _ => format!("At the end of your turn, lose {amount} max mana"),
        },
        // MD-C21: Tranquility's immunity badge.
        // R5865305: VG #82's lasts more turns.
        ModifierKind::HeroImmune => match modifier.expiry {
            ModifierExpiry::ThroughOwnTurn { .. } => "Your hero is immune to damage".to_string(),
            _ => "Your hero is immune to damage until your next turn".to_string(),
        },
        // R4591004: Impenetrable's immunity badge.
        // R7774001: VG #108 War Treads' lasts this turn.
        ModifierKind::UnitsImmune => match modifier.expiry {
            ModifierExpiry::ThisTurn { .. } => "Your Units are immune to damage this turn".to_string(),
            _ => "Your Units are immune to damage until your next turn".to_string(),
        },
        // R4353020: S+ #79's, for the rest of the game.
        ModifierKind::FatigueImmune => "You are immune to fatigue damage".to_string(),
        // R5700060: FvH #100's, read from the affected side.
        ModifierKind::GigaUnitsAndFieldSpells => "Your Units and Field Spells are GIGA".to_string(),
        // R449: Classic #23's, named as the card every play becomes.
        ModifierKind::ReplacePlays { def_id, radiant } => {
            let name = find_def_in(state, def_id).map_or_else(|| def_id.clone(), |def| def.name.clone());
            format!(
                "Each card you play becomes {}{name}",
                if *radiant { "a Radiant " } else { "a " }
            )
        }
        // R848: a held alternative win, with progress.
        ModifierKind::AltWin { condition, threshold } => {
            crate::win_conditions::alt_win_label(state, player, *condition, *threshold)
        }
        // MD-B22, R946: the watcher's own words.
        ModifierKind::LaneWatch { label, .. } => label.clone(),
        // R1863000: Stinkyscape #44's watcher.
        ModifierKind::PlayWatch { label, .. } => label.clone(),
        // R1882004: Stinkyscape #150's.
        ModifierKind::DeathWatch { label, .. } => label.clone(),
        // R3570004: Stinkyscape+ #142's.
        ModifierKind::LaunchWatch { label, .. } => label.clone(),
        ModifierKind::CritWatch { label, .. } => label.clone(),
        ModifierKind::DisenchantWatch { label, .. } => label.clone(),
        // R5237000: FvH #4's.
        ModifierKind::SummonWatch { label, .. } => label.clone(),
        // R1180001: Meditative+ #11's.
        ModifierKind::SpellDamage { amount } => match modifier.expiry {
            ModifierExpiry::Never => format!("You have Spell Damage +{amount}"),
            _ => format!("You have Spell Damage +{amount} this turn"),
        },
        // R1180004: Meditative+ #6's health price, with its Radiant Echo. R1852006: Stinkyscape #144's price.
        ModifierKind::StarshipLaunchCost { cost } => format!("Your Starship launch costs ({cost})"),
        ModifierKind::HealthPrice { multiple, echo } => match echo {
            Some(echo) if *echo > 0 => format!(
                "Your next Spell costs health equal to {multiple} times its cost instead of mana, and has Echo {echo}"
            ),
            _ => format!("Your next Spell costs health equal to {multiple} times its cost instead of mana"),
        },
        // R1848002: Stinkyscape #13's.
        ModifierKind::KeywordNextSpell { keyword } => format!(
            "Your next Spell this turn has {}",
            crate::wire::keyword_key(keyword)
        ),
        // R5865312: VG #80.5's.
        ModifierKind::InfiniteLuck => "You have infinite luck".to_string(),
        // R7783003.
        ModifierKind::HandHasKeyword { keyword } => {
            format!("Your cards in hand have {}", crate::wire::keyword_key(keyword))
        }
        // R7783000.
        ModifierKind::PlayerLucky { amount } => format!("Your cards have Lucky +{amount}"),
        // R5865301: VG #19's, summed.
        ModifierKind::LuckyNextCard { amount } => format!("Your next card has Lucky +{amount}"),
        // R4590001: IA #130's, read from the affected side.
        ModifierKind::RandomTargetsNextSpell => "Your next Spell has its targets chosen randomly".to_string(),
        // R1859007: Stinkyscape's War Doctrines. R1870004: #4.4's, the turn named until it comes.
        ModifierKind::UnitsHaveKeyword { keyword, .. } => format!(
            "Your Units have {}{}",
            crate::wire::keyword_key(keyword),
            if crate::mana::modifier_is_live(state, modifier) {
                ""
            } else {
                " during your next turn"
            }
        ),
        // R4586006: Infinite Assault #33's, likewise.
        ModifierKind::UnitsAttack { amount, .. } => format!("Your Units have {amount:+} Attack"),
        // R5237007: FvH #73's, the tags named, or "Units" for all.
        ModifierKind::UnitsStats {
            attack, health, tags, ..
        } => {
            let named = tags
                .as_ref()
                .filter(|tags| !tags.is_empty())
                .map(|tags| {
                    tags.iter()
                        .map(|tag| tag.as_str())
                        .collect::<Vec<_>>()
                        .join(" and ")
                })
                .map_or_else(|| "Units".to_string(), |named| format!("{named} Units"));
            format!("Your {named} have {attack:+}/{health:+}")
        }
        // R5237008: FvH #95's.
        ModifierKind::CardsHaveKeyword { keyword, .. } => {
            format!("Your cards have {}", crate::wire::keyword_key(keyword))
        }
    }
}

/// R169 (§10.8 omits them): on both seats, as face-up plays install them and `modifierChanged` is public.
/// R48: a next-turn one says so, lest it claim a discount not yet given.
fn modifier_views(state: &GameState, player: PlayerId) -> Vec<ModifierView> {
    let mut views: Vec<ModifierView> = state.players[player]
        .mods
        .iter()
        .map(|modifier| {
            let label = modifier_label(state, player, modifier, echo_grant_of(state, player, modifier));
            ModifierView {
                id: modifier.id.clone(),
                label: if modifier_is_live(state, modifier) {
                    label
                } else {
                    format!("{label} (next turn)")
                },
            }
        })
        .collect();
    // §6.3 Mana: the next refresh's rider, under `modifierChanged`'s id (R169).
    let rider = state.players[player].mana.next_turn_mod;
    if rider != 0 {
        views.push(ModifierView {
            id: NEXT_REFRESH_MODIFIER_ID.to_string(),
            label: format!(
                "Next refresh {}{} mana",
                if rider > 0 { "+" } else { "−" },
                rider.abs()
            ),
        });
    }
    // R844: a pending lost refresh likewise.
    if state.players[player].lost_refresh_through.is_some() {
        let total = crate::mana::lost_refreshes_left(&state.players[player]);
        views.push(ModifierView {
            id: crate::mana::LOST_REFRESH_MODIFIER_ID.to_string(),
            label: if total == 1 {
                "Your next refresh gives 0 mana".to_string()
            } else {
                format!("Your next {total} refreshes give 0 mana")
            },
        });
    }
    // R846: owed extra turns likewise.
    if let Some(owed) = state.players[player].extra_turns {
        views.push(ModifierView {
            id: crate::turn::EXTRA_TURN_MODIFIER_ID.to_string(),
            label: format!("Extra turns owed: {owed}"),
        });
    }
    // R1181000: a waiting "in N turns" effect is a badge, its card not in play to bear a mark (R437).
    for entry in state.delayed.iter().filter(|entry| entry.owner == player) {
        if let (Some(due), Some(label)) = (entry.due_own_turn, &entry.label) {
            let left = due - state.players[entry.at.player].turns_started;
            views.push(ModifierView {
                id: entry.id.clone(),
                label: match left {
                    ..=0 => format!("{label} now"),
                    1 => format!("{label} in 1 turn"),
                    _ => format!("{label} in {left} turns"),
                },
            });
        }
    }
    views
}

// One side of the board

/// R64: zones held for a dying Reborn unit or (B3.1 rule 6) an animated card's return.
fn reserved_mask(state: &GameState, player: PlayerId) -> RowFlags {
    let mask = |row: Row| -> Vec<bool> {
        slots_of(player, row)
            .into_iter()
            .map(|zone_ref| is_reserved(state, zone_ref))
            .collect()
    };
    RowFlags {
        units: mask(Row::Units),
        backrow: mask(Row::Backrow),
    }
}

/// R1141: how many opposing hand cards carry a mark, while that hand is a count; R7599000: less the cards
/// revealed to the viewer, which show their own.
fn hand_marked_view(state: &GameState, player: PlayerId, viewer: PlayerId) -> Option<i32> {
    if player == viewer
        || state.result.is_some()
        || sees_all(state)
        || crate::revealed_hand::hand_revealed_to(state, player, viewer)
    {
        return None;
    }
    let marked = state.players[player]
        .hand
        .iter()
        .filter(|card| {
            !marks_on(state, &card.id).is_empty()
                && !crate::revealed_hand::hand_card_revealed_to(state, card, viewer)
        })
        .count() as i32;
    (marked > 0).then_some(marked)
}

/// R5865300: the opponent's cards revealed one at a time, while their hand is a count.
fn revealed_hand_view(
    state: &GameState,
    judging: Judging,
    player: PlayerId,
    viewer: PlayerId,
) -> Option<Vec<RevealedHandCard>> {
    if player == viewer
        || state.result.is_some()
        || sees_all(state)
        || crate::revealed_hand::hand_revealed_to(state, player, viewer)
    {
        return None;
    }
    let shown: Vec<RevealedHandCard> = state.players[player]
        .hand
        .iter()
        .enumerate()
        .filter(|(_, card)| crate::revealed_hand::hand_card_revealed_to(state, card, viewer))
        .map(|(index, card)| RevealedHandCard {
            index: crate::capped_i32(index),
            card: hand_card_view(state, judging, card, viewer),
        })
        .collect();
    (!shown.is_empty()).then_some(shown)
}

/// R1223–R1225: this seat's credit line, `None` when idle; public (face-up lenders, the schedule).
fn credit_view(state: &GameState, player: PlayerId) -> Option<CreditView> {
    let terms = crate::credit::credit_terms(state, player);
    let owed: Vec<i32> = state.players[player].owed_instalments.clone().unwrap_or_default();
    let locked = state.players[player].turn_log.mana_locked;
    if terms.is_none() && owed.iter().all(|owed| *owed == 0) && locked.is_none() {
        return None;
    }
    Some(CreditView {
        available: terms.map(|_| crate::credit::credit_available(state, player)),
        owed,
        locked,
        used: crate::credit::lapsing_face_acts(state, player)
            .then_some(crate::query::credit_used_this_turn(state, player)),
    })
}

fn side_view(
    state: &GameState,
    auras: &AuraTable<'_>,
    judging: Judging,
    player: PlayerId,
    viewer: PlayerId,
    offers: bool,
) -> SideView {
    let side: &PlayerState = &state.players[player];
    let powers = hero_powers_of(state, player);
    // R10440000: a step's piles are `board_at`'s.
    let (graveyard, exile): (&[CardInstance], &[CardInstance]) = if offers {
        (&side.graveyard, &side.exile)
    } else {
        (&[], &[])
    };
    // R667: own hand only.
    let countered: IndexSet<String> = if player == viewer && offers {
        countered_hand_cards(state, viewer)
            .into_iter()
            .map(|id| id.to_string())
            .collect()
    } else {
        IndexSet::new()
    };
    // R10176000: likewise.
    let allured: IndexSet<String> = if player == viewer && offers {
        allured_hand_cards(state, viewer)
    } else {
        IndexSet::new()
    };
    // R1844001: the Pareto hint, likewise.
    let hinted: IndexSet<String> = if player == viewer && offers {
        pareto_hint_ids(state, viewer).into_iter().collect()
    } else {
        IndexSet::new()
    };
    // §10.8: the viewer's own hand in full, the opponent's a count until game over (R434).
    let hand = if player == viewer {
        HandView::Cards(
            side.hand
                .iter()
                .map(|card| {
                    let view = with_preview(
                        with_allure_warning(
                            with_counter_warning(
                                with_condition(
                                    with_embiggen_cost(
                                        hand_card_view(state, judging, card, viewer),
                                        state,
                                        card,
                                    ),
                                    condition_active(state, card, viewer, ConditionZone::Hand),
                                ),
                                countered.contains(&card.id),
                            ),
                            allured.contains(&card.id),
                        ),
                        preview_of(state, card, viewer, ConditionZone::Hand),
                    );
                    let view = if offers {
                        let view = with_play_reason(view, state, card, viewer);
                        let view =
                            with_choices_truncated(view, hand_play_choices_truncated(state, viewer, card));
                        with_trade_reason(view, state, card, viewer)
                    } else {
                        view
                    };
                    let view = CardView {
                        spell_damage: spell_damage_shown(state, card, viewer),
                        perfect_target: perfect_target_of(state, card, viewer),
                        ..view
                    };
                    let view = with_mode_cards(view, state, card, viewer);
                    let view = with_hand_attack(view, state, card, viewer);
                    with_mode_preview(
                        with_disenchant(
                            with_tradable(
                                with_tribute(with_pareto_hint(view, hinted.contains(&card.id)), state, card),
                                state,
                                card,
                            ),
                            state,
                            card,
                            viewer,
                        ),
                        mode_preview_of(state, card, viewer),
                    )
                })
                .collect(),
        )
    } else if state.result.is_some()
        || sees_all(state)
        || crate::revealed_hand::hand_revealed_to(state, player, viewer)
    {
        HandView::Cards(
            side.hand
                .iter()
                .map(|card| hand_card_view(state, judging, card, viewer))
                .collect(),
        )
    } else {
        HandView::Count {
            count: side.hand.len() as i32,
        }
    };
    SideView {
        player,
        hero: HeroView {
            health: side.hero.health,
            // §10.8: what §4.4 step 2 subtracts, backrow grants summed (R124).
            armor: hero_armor_of(state, player),
            // R3540000: public, absent at none.
            burn: side.hero_burn,
            toxic: side.hero_toxic,
            power: powers.first().cloned(),
            powers,
            // #936 S3: a Duos duel's pool and spent flag, public.
            duos: side.duos,
        },
        // R987: the side's Luck, absent at 0 (D14).
        luck: match crate::query::luck_of(state, player) {
            0 => None,
            luck => Some(luck),
        },
        // R4595000: public on both seats.
        deck_sets: side.deck_sets.clone(),
        // R169: public on both seats.
        modifiers: modifier_views(state, player),
        mana: ManaView {
            current: side.mana.current,
            max: side.mana.max,
        },
        hand,
        // §9.1: no order; R310–R312: the viewer's own also lists what they saw, unordered, without ids.
        library_count: side.library.len() as i32,
        own_library: if player == viewer {
            Some(own_library_view(state, player))
        } else {
            None
        },
        // R8352003: a puzzle shows both libraries, the next draw first.
        library: sees_all(state).then(|| {
            side.library
                .iter()
                .map(|card| card_view(state, judging, card, viewer))
                .collect()
        }),
        // R1571000: only the viewer's own says why a card cannot be played now.
        graveyard: graveyard
            .iter()
            .map(|card| {
                if player == viewer {
                    with_play_reason(card_view(state, judging, card, viewer), state, card, viewer)
                } else {
                    card_view(state, judging, card, viewer)
                }
            })
            .collect(),
        exile: exile
            .iter()
            .map(|card| card_view(state, judging, card, viewer))
            .collect(),
        // §10.5 step 4, R98: public as its play was; R448: one to be set face-down shows the other a back.
        resolving: side
            .resolving
            .iter()
            .map(|card| {
                if !sees_all(state) && announced_face_down_to(state, card, viewer) {
                    bare_card_view(HIDDEN_ID.to_string(), HIDDEN_ID.to_string(), false, HIDDEN_COST)
                } else {
                    with_copies(card_view(state, judging, card, viewer), state, card)
                }
            })
            .collect(),
        units: side
            .units
            .iter()
            .map(|pile| {
                let (top, under) = pile.as_ref()?.split_first()?;
                if set_in_unit_zone(state, top) {
                    return None;
                }
                let place = PilePlace::Top(under);
                Some(unit_view_of(state, auras, judging, top, place, viewer))
            })
            .collect(),
        backrow: side
            .backrow
            .iter()
            .map(|card| backrow_view(state, auras, judging, card.as_ref(), viewer))
            .collect(),
        carried: carried_view(state, auras, judging, player, viewer),
        set_in_units: set_in_units_view(state, auras, judging, player, viewer),
        hand_cap: side.hand_cap,
        hand_marked: hand_marked_view(state, player, viewer),
        revealed_hand: revealed_hand_view(state, judging, player, viewer),
        credit: credit_view(state, player),
        locks: RowFlags {
            units: side.locks.units.clone(),
            backrow: side.locks.backrow.clone(),
        },
        reserved: reserved_mask(state, player),
        fatigue_count: side.fatigue_count,
        // R961: public, absent until it first rises (D14).
        jade: side.jade.filter(|value| *value > 0),
        // R8190007: public.
        jade_beauty: side.jade_beauty,
        // R3548000: public, absent at none.
        woozy: side.woozy.map(|counter| counter.count).filter(|count| *count > 0),
        // R3548004: public, while its giver acts on this field.
        infinite_mana: crate::mana::has_infinite_mana(state, player).then_some(true),
        // R1840005: public, absent until first gained.
        market_credits: side.market_credits,
        // R846, R847: public.
        extra_turns: side.extra_turns,
        rift_extra_turn: side.rift_extra_turn,
        // R860: the choice only where the viewer may read it.
        secrets: crate::secrets::secret_views(state, player, viewer),
        // R1847000: public, absent until the first travel.
        starscape: crate::subsystems::starscape::starscape_view(state, player),
        // R7770008: public.
        tripwires: side.tripwires.clone(),
        // R7770010, R7770011: public.
        lane_sigils: side.lane_sigils.clone(),
        bulwarks: crate::effects::lanes::bulwark_views(state, player),
    }
}

// The open prompt

fn bare_option(key: String, label: String) -> PendingOption {
    PendingOption {
        key,
        label,
        text: None,
        instance_id: None,
        def_id: None,
        player: None,
        row: None,
        lane: None,
        cost: None,
        radiant: None,
        chinese: None,
        recipe: None,
        created: None,
        code: None,
        at: None,
        face: None,
    }
}

/// §10.8: a card revealed from a library shows only as its prompt's option, in full, to the chooser (R81).
fn option_view(state: &GameState, viewer: PlayerId, option: &PromptOption) -> PendingOption {
    // B5 E18: a `pick` option's cost against the budget, and a Radiant face.
    let mut base = bare_option(option.key.clone(), option.label.clone());
    base.cost = option.cost;
    base.radiant = if option.radiant == Some(true) {
        Some(true)
    } else {
        None
    };
    match &option.selection {
        Selection::Instance { instance_id } => {
            let card = find_instance(state, instance_id);
            // R177: an unreadable option (enemy face-down trap) is its id alone; B5 E17's hand look is a
            // reveal.
            if let Some(card) = card
                && is_face_down_to(state, card, viewer)
            {
                let mut hidden =
                    bare_option(format!("instance:{instance_id}"), HIDDEN_OPTION_LABEL.to_string());
                hidden.instance_id = Some(instance_id.clone());
                // R821000: the back's zone is public, so a client can answer by clicking it.
                if let Zone::Field { player, row, lane } = &card.zone {
                    hidden.player = Some(*player);
                    hidden.row = Some(*row);
                    hidden.lane = Some(*lane);
                }
                return hidden;
            }
            base.instance_id = Some(instance_id.clone());
            if let Some(card) = card {
                base.def_id = Some(card.def_id.clone());
                if card.radiant {
                    base.radiant = Some(true);
                }
                // ME-CN, R1301: the chooser reads it, so its language travels.
                if card.chinese == Some(true) {
                    base.chinese = Some(true);
                }
                // MD-B6, R943: so does Created.
                if card.created == Some(true) {
                    base.created = Some(true);
                }
            }
            base
        }
        Selection::Hero { player } => {
            base.player = Some(*player);
            base
        }
        Selection::Zone { player, row, lane } => {
            base.player = Some(*player);
            base.row = Some(*row);
            base.lane = Some(*lane);
            base
        }
        Selection::Mode { option } => {
            // R1183005: its slot and code alone; its card stays in resume data, never sent.
            if option.starts_with(crate::effects::choose::CODE_OPTION_PREFIX) {
                base.code = Some(true);
                return base;
            }
            // §6.3 Discover: a `mode` option is a def id; a night market's Radiant lot adds a suffix
            // (R831002).
            let id = option
                .strip_suffix(crate::subsystems::MARKET_RADIANT_SUFFIX)
                .unwrap_or(option);
            if let Some(def) = find_def_in(state, id) {
                base.def_id = Some(def.id.clone());
            } else if let Some(face) = past_face(state, id) {
                // R8688000: a past version not yet minted draws as itself under its card's id.
                base.def_id = Some(face.id.clone());
                base.face = Some(Box::new(face));
            }
            base
        }
        // ME-CRAFT (R880): the recipe, to the prompt's holder alone (§10.8).
        Selection::Craft { recipe } => {
            base.recipe = Some(recipe.clone());
            base
        }
        Selection::None => base,
    }
}

/// §10.6, R81: the other player sees only that a prompt is open, whose, and a safe picker's count (R2739000).
fn pending_view(state: &GameState, viewer: PlayerId) -> Option<PendingView> {
    let Some(pending) = &state.pending else {
        return mulligan_pending_view(state, viewer);
    };
    if pending.player_id != viewer {
        return Some(PendingView::Elsewhere(PendingElsewhereView {
            for_you: false,
            pending_for: pending.player_id,
            option_count: shown_option_count(state, viewer, pending),
        }));
    }
    Some(prompt_view(state, viewer, pending))
}

/// R2646000: the asker's definition and face, if the chooser may read it now (R1088); none if no card asked
/// or it is gone or changed, so the view says nothing the board does not. R10803000: a Cry run's prompt, whose
/// resume names no card, reads the one it runs.
fn prompt_source(state: &GameState, viewer: PlayerId, pending: &PendingChoice) -> Option<(String, bool)> {
    if let Some(id) = crate::cry_trigger::running_card(&pending.resume) {
        let card = find_instance(state, id)?;
        return may_read(state, viewer, id, &Replacements::default())
            .then(|| (card.def_id.clone(), card.radiant));
    }
    let id = pending.resume.instance_id.as_deref()?;
    let card = find_instance(state, id)?;
    // The state holds the card, so no replacement is needed.
    if card.def_id != pending.resume.def_id || !may_read(state, viewer, id, &Replacements::default()) {
        return None;
    }
    Some((pending.resume.def_id.clone(), pending.resume.radiant))
}

/// R2739000: the `optionCount` `viewer` sees on the other seat's prompt; the AI's redaction (R185) keeps that
/// many blank options, so a world counts as the true view does.
pub fn other_seats_option_count(state: &GameState, viewer: PlayerId) -> Option<i32> {
    let pending = state
        .pending
        .as_ref()
        .filter(|pending| pending.player_id != viewer)?;
    shown_option_count(state, viewer, pending)
}

/// R2739000: the other seat's picker's card count, or `None` (§10.6's bare notice): only for a Discover or a
/// short `mode`, `reward` or `answer`, asked by a readable card reading no hidden zone, every option a mode
/// or readable card.
fn shown_option_count(state: &GameState, viewer: PlayerId, pending: &PendingChoice) -> Option<i32> {
    let def_id = pending.resume.def_id.as_str();
    let asking = pending.resume.instance_id.as_deref()?;
    let card = find_instance(state, asking)?;
    // R81: a prompt's shape narrows a hidden asker, so a hidden or changed one shows nothing; every card here
    // is in the state.
    if card.def_id != def_id || !may_read(state, viewer, asking, &Replacements::default()) {
        return None;
    }
    let scripts = crate::scripts::script_of(state, def_id);
    if scripts.base.secret_option_counts || scripts.radiant.secret_option_counts {
        return None;
    }
    // R1184000: a question sequence's Stop is a button, never a card.
    let cards: Vec<&PromptOption> = pending
        .options
        .iter()
        .filter(|option| {
            !(pending.kind == PromptKind::Answer && option.key == crate::prompts::ANSWER_STOP_KEY)
        })
        .collect();
    let readable = cards.iter().all(|option| match &option.selection {
        Selection::Mode { .. } => true,
        Selection::Instance { instance_id } => {
            find_instance(state, instance_id).is_some()
                && may_read(state, viewer, instance_id, &Replacements::default())
        }
        _ => false,
    });
    let drawn = match pending.kind {
        PromptKind::Discover => true,
        PromptKind::Mode | PromptKind::Reward | PromptKind::Answer => cards.len() <= PROMPT_CARD_OPTION_LIMIT,
        _ => false,
    };
    if !readable || !drawn || cards.is_empty() {
        return None;
    }
    i32::try_from(cards.len()).ok()
}

/// R8688000: a past id's definition (R3538002) under its card's own id.
fn past_face(state: &GameState, def_id: &str) -> Option<CardDef> {
    crate::catalog::split_past_id(def_id)?;
    let mut def = crate::catalog::find_def(Some(state), def_id)?.clone();
    def.id = crate::catalog::past_card_of(def_id).to_string();
    Some(def)
}

/// R8688001: the card a mode stands for by the asking face's `mode_cards`, and whether drawn Radiant.
pub(crate) fn mode_card_of(
    state: &GameState,
    pending: &PendingChoice,
    mode: &str,
) -> Option<(&'static str, bool)> {
    let playing = || {
        crate::play_steps::is_play_resume(&pending.resume)
            .then(|| find_instance(state, pending.resume.instance_id.as_deref()?))
            .flatten()
    };
    // The asking card reads its running face, a copier's copied one (R399).
    let card = if pending.resume.def_id.is_empty() {
        Some(find_instance(
            state,
            crate::cry_trigger::running_card(&pending.resume)?,
        )?)
    } else {
        playing()
    };
    let face = card.map(|card| crate::subsystems::copied_text::text_face_of(state, card));
    let (script, radiant) = match &face {
        Some(face) => (crate::scripts::script_of(state, face), face.radiant),
        None => (
            crate::scripts::face_ref(state, &pending.resume.def_id, pending.resume.radiant),
            pending.resume.radiant,
        ),
    };
    script
        .mode_cards
        .iter()
        .find(|declared| declared.mode == mode)
        .map(|declared| (declared.card, radiant && !declared.plain))
}

/// R8688000: the definition behind a place-keyed option (R5239008), under its card's own id.
fn offered_face(state: &GameState, pending: &PendingChoice, option: &PromptOption) -> Option<CardDef> {
    let Selection::Mode { option } = &option.selection else {
        return None;
    };
    let at: usize = option
        .strip_prefix(crate::effects::choose::OFFER_OPTION_PREFIX)?
        .parse()
        .ok()?;
    let behind = pending
        .resume
        .data
        .get(crate::effects::choose::DISCOVER_OFFERS_KEY)?
        .as_array()?
        .get(at)?
        .as_str()?;
    past_face(state, behind).or_else(|| crate::catalog::find_def(Some(state), behind).cloned())
}

/// I33 (R8688000): the options as the chooser's own view draws them.
pub(crate) fn chooser_options(state: &GameState, pending: &PendingChoice) -> Vec<PendingOption> {
    match prompt_view(state, pending.player_id, pending) {
        PendingView::ForYou(prompt) => prompt.options,
        PendingView::Elsewhere(_) => Vec::new(),
    }
}

/// The chooser's own prompt: `resume` never travels, so nothing kept for the answer (B5 E18's continuing
/// owner, R465's problem key) leaves, save a readable asker (R2646000).
fn prompt_view(state: &GameState, viewer: PlayerId, pending: &PendingChoice) -> PendingView {
    let source = prompt_source(state, viewer, pending);
    let places = crate::prompts::prompt_places(pending);
    PendingView::ForYou(PendingPromptView {
        for_you: true,
        choice_id: pending.id.clone(),
        kind: pending.kind,
        options: pending
            .options
            .iter()
            .map(|option| {
                let mut view = option_view(state, viewer, option);
                if let Some(face) = offered_face(state, pending, option) {
                    view.def_id = Some(face.id.clone());
                    view.face = Some(Box::new(face));
                } else if let Selection::Mode { option: mode } = &option.selection
                    && let Some((card, radiant)) = mode_card_of(state, pending, mode)
                {
                    view.def_id = Some(card.to_string());
                    if radiant {
                        view.radiant = Some(true);
                    }
                }
                if let Selection::Mode { option: mode } = &option.selection {
                    view.text = crate::effects::field_craft::field_option_text(&pending.resume, mode);
                }
                view.at = places
                    .as_ref()
                    .and_then(|places| places.get(&option.key))
                    .cloned();
                view
            })
            .collect(),
        min: pending.min,
        max: pending.max,
        prompt: pending.prompt.clone(),
        budget: pending.budget,
        craft_mode: pending.craft_mode,
        craft_offer: pending.craft_offer.clone(),
        streak: pending.streak,
        money: pending.money,
        source_def_id: source.as_ref().map(|(def_id, _)| def_id.clone()),
        source_radiant: source.map(|(_, radiant)| radiant),
    })
}

/// R265, R266: in the mulligans, a seat owing one sees its prompt; one that answered, that the other owes.
fn mulligan_pending_view(state: &GameState, viewer: PlayerId) -> Option<PendingView> {
    if let Some(own) = mulligan_prompt_for(state, viewer) {
        return Some(prompt_view(state, viewer, own));
    }
    let other = opponent_of(viewer);
    if mulligan_prompt_for(state, other).is_none() {
        None
    } else {
        // R265: no count, its hand being hidden.
        Some(PendingView::Elsewhere(PendingElsewhereView {
            for_you: false,
            pending_for: other,
            option_count: None,
        }))
    }
}

/// R265, R266: who answered and what the viewer kept.
fn mulligan_view(state: &GameState, viewer: PlayerId) -> Option<MulliganView> {
    let open = state.mulligan.as_ref()?;
    let own = &open[viewer].keep;
    Some(MulliganView {
        you_ready: own.is_some(),
        opponent_ready: open[opponent_of(viewer)].keep.is_some(),
        kept: own.clone(),
    })
}

/// R269: the standing draw offer, public.
fn draw_offer_view(state: &GameState) -> Option<DrawOfferView> {
    standing_draw_offer(state).map(|by| DrawOfferView { by })
}

/// R36: own turns a decline still blocks, to the last before `blocked_until`, not its own (its offer spent).
fn draw_offer_blocked_turns(state: &GameState, viewer: PlayerId) -> Option<i32> {
    let side = &state.players[viewer];
    let blocked_until = side.draw_offer.blocked_until?;
    let from = side.turns_started + i32::from(state.active != viewer);
    let left = (blocked_until - from).min(DRAW_OFFER_BLOCK_TURNS);
    (left > 0).then_some(left)
}

// Events (§10.10)

/// An event as `redact_event` edits it, its JSON written only on a first change, as round-tripping every
/// event was most of a view's cost.
struct Shown<'e> {
    event: &'e GameEvent,
    map: Option<Map<String, Value>>,
}

impl<'e> Shown<'e> {
    fn new(event: &'e GameEvent) -> Shown<'e> {
        Shown { event, map: None }
    }

    /// The JSON, written out on first need.
    fn map(&mut self) -> &mut Map<String, Value> {
        let event = self.event;
        self.map.get_or_insert_with(|| match serde_json::to_value(event) {
            Ok(Value::Object(map)) => map,
            _ => panic!("an event serializes to an object"),
        })
    }

    fn get(&self, key: &str) -> Option<Value> {
        match &self.map {
            Some(map) => map.get(key).cloned(),
            None => field_of(self.event, key),
        }
    }

    fn insert(&mut self, key: String, value: Value) {
        self.map().insert(key, value);
    }

    fn remove(&mut self, key: &str) -> Option<Value> {
        if self.map.is_none() && self.get(key).is_none() {
            return None;
        }
        self.map().remove(key)
    }
}

/// One field of `event`'s JSON, without writing out the rest.
fn field_of(event: &GameEvent, key: &str) -> Option<Value> {
    match serde::Serialize::serialize(event, field_capture::FieldOf { key }) {
        Ok(found) => found,
        Err(_) => serde_json::to_value(event)
            .ok()
            .and_then(|value| value.get(key).cloned()),
    }
}

/// `field_of`'s serializer: writes only the field asked for (the last if a key repeats, as a `Map` keeps). On
/// a non-object's error `field_of` writes the event out.
mod field_capture {
    use serde::ser::{self, Impossible, Serialize};
    use serde_json::{Error, Value};

    pub struct FieldOf<'k> {
        pub key: &'k str,
    }

    pub struct Fields<'k> {
        key: &'k str,
        found: Option<Value>,
        /// A map's last key was the one asked for.
        matched: bool,
    }

    fn not_an_object<T>() -> Result<T, Error> {
        Err(ser::Error::custom("not an object"))
    }

    impl<'k> ser::Serializer for FieldOf<'k> {
        type Ok = Option<Value>;
        type Error = Error;
        type SerializeSeq = Impossible<Option<Value>, Error>;
        type SerializeTuple = Impossible<Option<Value>, Error>;
        type SerializeTupleStruct = Impossible<Option<Value>, Error>;
        type SerializeTupleVariant = Impossible<Option<Value>, Error>;
        type SerializeMap = Fields<'k>;
        type SerializeStruct = Fields<'k>;
        type SerializeStructVariant = Impossible<Option<Value>, Error>;

        fn serialize_map(self, _len: Option<usize>) -> Result<Fields<'k>, Error> {
            Ok(Fields {
                key: self.key,
                found: None,
                matched: false,
            })
        }
        fn serialize_struct(self, _name: &'static str, _len: usize) -> Result<Fields<'k>, Error> {
            Ok(Fields {
                key: self.key,
                found: None,
                matched: false,
            })
        }
        fn serialize_bool(self, _v: bool) -> Result<Option<Value>, Error> {
            not_an_object()
        }
        fn serialize_i8(self, _v: i8) -> Result<Option<Value>, Error> {
            not_an_object()
        }
        fn serialize_i16(self, _v: i16) -> Result<Option<Value>, Error> {
            not_an_object()
        }
        fn serialize_i32(self, _v: i32) -> Result<Option<Value>, Error> {
            not_an_object()
        }
        fn serialize_i64(self, _v: i64) -> Result<Option<Value>, Error> {
            not_an_object()
        }
        fn serialize_u8(self, _v: u8) -> Result<Option<Value>, Error> {
            not_an_object()
        }
        fn serialize_u16(self, _v: u16) -> Result<Option<Value>, Error> {
            not_an_object()
        }
        fn serialize_u32(self, _v: u32) -> Result<Option<Value>, Error> {
            not_an_object()
        }
        fn serialize_u64(self, _v: u64) -> Result<Option<Value>, Error> {
            not_an_object()
        }
        fn serialize_f32(self, _v: f32) -> Result<Option<Value>, Error> {
            not_an_object()
        }
        fn serialize_f64(self, _v: f64) -> Result<Option<Value>, Error> {
            not_an_object()
        }
        fn serialize_char(self, _v: char) -> Result<Option<Value>, Error> {
            not_an_object()
        }
        fn serialize_str(self, _v: &str) -> Result<Option<Value>, Error> {
            not_an_object()
        }
        fn serialize_bytes(self, _v: &[u8]) -> Result<Option<Value>, Error> {
            not_an_object()
        }
        fn serialize_none(self) -> Result<Option<Value>, Error> {
            not_an_object()
        }
        fn serialize_some<T: Serialize + ?Sized>(self, _value: &T) -> Result<Option<Value>, Error> {
            not_an_object()
        }
        fn serialize_unit(self) -> Result<Option<Value>, Error> {
            not_an_object()
        }
        fn serialize_unit_struct(self, _name: &'static str) -> Result<Option<Value>, Error> {
            not_an_object()
        }
        fn serialize_unit_variant(
            self,
            _name: &'static str,
            _index: u32,
            _variant: &'static str,
        ) -> Result<Option<Value>, Error> {
            not_an_object()
        }
        fn serialize_newtype_struct<T: Serialize + ?Sized>(
            self,
            _name: &'static str,
            _value: &T,
        ) -> Result<Option<Value>, Error> {
            not_an_object()
        }
        fn serialize_newtype_variant<T: Serialize + ?Sized>(
            self,
            _name: &'static str,
            _index: u32,
            _variant: &'static str,
            _value: &T,
        ) -> Result<Option<Value>, Error> {
            not_an_object()
        }
        fn serialize_seq(self, _len: Option<usize>) -> Result<Self::SerializeSeq, Error> {
            not_an_object()
        }
        fn serialize_tuple(self, _len: usize) -> Result<Self::SerializeTuple, Error> {
            not_an_object()
        }
        fn serialize_tuple_struct(
            self,
            _name: &'static str,
            _len: usize,
        ) -> Result<Self::SerializeTupleStruct, Error> {
            not_an_object()
        }
        fn serialize_tuple_variant(
            self,
            _name: &'static str,
            _index: u32,
            _variant: &'static str,
            _len: usize,
        ) -> Result<Self::SerializeTupleVariant, Error> {
            not_an_object()
        }
        fn serialize_struct_variant(
            self,
            _name: &'static str,
            _index: u32,
            _variant: &'static str,
            _len: usize,
        ) -> Result<Self::SerializeStructVariant, Error> {
            not_an_object()
        }
    }

    impl ser::SerializeStruct for Fields<'_> {
        type Ok = Option<Value>;
        type Error = Error;
        fn serialize_field<T: Serialize + ?Sized>(
            &mut self,
            key: &'static str,
            value: &T,
        ) -> Result<(), Error> {
            if key == self.key {
                self.found = Some(serde_json::to_value(value)?);
            }
            Ok(())
        }
        fn end(self) -> Result<Option<Value>, Error> {
            Ok(self.found)
        }
    }

    impl ser::SerializeMap for Fields<'_> {
        type Ok = Option<Value>;
        type Error = Error;
        fn serialize_key<T: Serialize + ?Sized>(&mut self, key: &T) -> Result<(), Error> {
            self.matched = serde_json::to_value(key)?.as_str() == Some(self.key);
            Ok(())
        }
        fn serialize_value<T: Serialize + ?Sized>(&mut self, value: &T) -> Result<(), Error> {
            if self.matched {
                self.found = Some(serde_json::to_value(value)?);
            }
            Ok(())
        }
        fn end(self) -> Result<Option<Value>, Error> {
            Ok(self.found)
        }
    }
}

/// A string field, or "" when absent (every key read is always set).
fn text_at(shown: &Shown, key: &str) -> String {
    shown
        .get(key)
        .as_ref()
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_string()
}

/// `None` for `null` or absent.
fn nullable_at(shown: &Shown, key: &str) -> Option<String> {
    shown
        .get(key)
        .as_ref()
        .and_then(Value::as_str)
        .map(str::to_string)
}

/// A string list (`targets`, `instanceIds`, `hiddenFrom`).
fn texts_at(shown: &Shown, key: &str) -> Option<Vec<String>> {
    shown.get(key).as_ref().and_then(Value::as_array).map(|items| {
        items
            .iter()
            .filter_map(Value::as_str)
            .map(str::to_string)
            .collect()
    })
}

/// Sets each key to `HIDDEN_ID`.
fn hide(shown: &mut Shown, keys: &[&str]) {
    for key in keys {
        shown.insert((*key).to_string(), Value::String(HIDDEN_ID.to_string()));
    }
}

/// The redacted JSON as its event, or the event when unchanged.
fn rebuild(shown: Shown) -> GameEvent {
    let Some(map) = shown.map else {
        return shown.event.clone();
    };
    match serde_json::from_value(Value::Object(map)) {
        Ok(event) => event,
        Err(error) => panic!("a redacted event no longer reads as an event: {error}"),
    }
}

/// R97: an event naming an unreadable card keeps its type and §10.10's animation fields, so the cue plays as
/// a back. No wildcard (§10.3): a new event type must decide what it reveals.
fn redact_event(
    state: &GameState,
    viewer: PlayerId,
    event: &GameEvent,
    replaced: &Replacements,
) -> GameEvent {
    let hidden = |id: &str| -> bool { !may_read(state, viewer, id, replaced) };
    let mut shown = Shown::new(event);
    let instance = text_at(&shown, "instanceId");

    match event.event_type() {
        // R1853003: named as on `addedToHand`, face included.
        GameEventType::MarketBought => {
            if hidden(&instance) {
                shown.remove("radiant");
                hide(&mut shown, &["instanceId", "defId"]);
            }
            rebuild(shown)
        }

        // §19.6: a purchase is public, its card's id only while readable.
        GameEventType::Bought => {
            if !hidden(&instance) {
                return event.clone();
            }
            hide(&mut shown, &["instanceId"]);
            rebuild(shown)
        }

        // §19.3, R10743000: a take names only its public pile, card and count (§19.6).
        GameEventType::PileTaken => event.clone(),

        // §19.1: a hand that left for the graveyard may be back in the library or a hand.
        GameEventType::HandCleared => {
            let ids = texts_at(&shown, "instanceIds").unwrap_or_default();
            if !ids.iter().any(|id| hidden(id)) {
                return event.clone();
            }
            let ids = ids.into_iter().map(|id| if hidden(&id) { HIDDEN_ID.to_string() } else { id });
            shown.insert("instanceIds".to_string(), ids.collect());
            rebuild(shown)
        }

        // `cardResolved` (§10.5 step 7) is judged where the card is now (R97). `player` and `permanent` (R61)
        // are not identity; `radiant` is.
        GameEventType::CardResolved => {
            // R119's `arrivedDuring` (it names face-down traps) and exit mark (R174, R212): bookkeeping.
            shown.remove("arrivedDuring");
            shown.remove("exitsFrom");
            // R1180005: bookkeeping that names a hand or deck card.
            shown.remove("answer");
            if hidden(&instance) {
                shown.remove("radiant");
                hide(&mut shown, &["instanceId", "defId"]);
            }
            rebuild(shown)
        }

        // R97, R177: `killerId` too may since have gone unreadable.
        GameEventType::Destroyed => {
            // R8974001: it would tell a hidden killer's side.
            shown.remove("killerController");
            let killer_hidden = nullable_at(&shown, "killerId").is_some_and(|killer| hidden(&killer));
            if hidden(&instance) {
                shown.remove("radiant");
                // R4395001: what it stood as is the card's too.
                shown.remove("animated");
                // R4423000: what it died as is the card's too.
                shown.remove("diedAs");
                // R8817000: so is what it was summoned as.
                shown.remove("tokenFace");
                // R2783001: the keyword it died by is the card's.
                shown.remove("via");
                hide(&mut shown, &["instanceId", "defId"]);
            }
            if killer_hidden {
                hide(&mut shown, &["killerId"]);
            }
            rebuild(shown)
        }

        // R119: as above. R227: `formerId` goes with the identity, lest it name the face-down card (R177).
        GameEventType::CardPlayed | GameEventType::Summoned => {
            shown.remove("arrivedDuring");
            shown.remove("exitsFrom");
            // R2089000: the game record's; R4672000's `modes` likewise.
            shown.remove("creator");
            shown.remove("modes");
            if hidden(&instance) {
                // R1046: one Cloaked face-down hides these; other hidden plays keep both (D14).
                if find_instance(state, &instance).is_some_and(|card| card.set_as.is_some()) {
                    shown.remove("x");
                    shown.remove("embiggened");
                }
                shown.remove("formerId");
                // R2783001: as the card's Reborn is.
                shown.remove("via");
                // R7600000: its Fruits go with its identity.
                shown.remove("runs");
                hide(&mut shown, &["instanceId", "defId"]);
            }
            // R1088: the summoner, hidden as `killerId` is.
            if nullable_at(&shown, "sourceId").is_some_and(|source| hidden(&source)) {
                hide(&mut shown, &["sourceId"]);
            }
            rebuild(shown)
        }

        // R316: a refused card is judged as below; one never created reads as the card it copies (`copyOf`,
        // never sent), openly if none.
        GameEventType::LibraryOverflow => {
            let copy_of = shown
                .remove("copyOf")
                .and_then(|value| value.as_str().map(str::to_string));
            let unread = hidden(&instance) || copy_of.is_some_and(|copied| hidden(&copied));
            if unread {
                // Its face goes with the identity.
                shown.remove("radiant");
                hide(&mut shown, &["instanceId", "defId"]);
            }
            rebuild(shown)
        }

        // R317: a burned card hits its graveyard or ceases (R11): public until it goes somewhere hidden.
        GameEventType::EnteredGraveyard
        | GameEventType::Exiled
        | GameEventType::Bounced
        | GameEventType::Burned
        | GameEventType::Discarded
        // R7760020: named as it is now, in a graveyard both read.
        | GameEventType::Disenchanted
        | GameEventType::Drawn
        // R1843000: named as the card is.
        | GameEventType::VoteCast => {
            if !hidden(&instance) {
                return event.clone();
            }
            // R5355000: a burned card's face goes with the identity.
            shown.remove("radiant");
            hide(&mut shown, &["instanceId", "defId"]);
            rebuild(shown)
        }
        // R2734000 (amending R154, R763): a fired trap is named as the card is, face-up until it leaves the
        // field. `row`, `lane` and `controller` always travel (§10.10). R4586007: likewise the attacker it
        // answered, a back if bounced to a hand.
        GameEventType::TrapFired => {
            let attacker_hidden = nullable_at(&shown, "attackerId").is_some_and(|id| hidden(&id));
            if !hidden(&instance) && !attacker_hidden {
                return event.clone();
            }
            if hidden(&instance) {
                hide(&mut shown, &["instanceId", "defId"]);
            }
            if attacker_hidden {
                hide(&mut shown, &["attackerId"]);
            }
            rebuild(shown)
        }
        // As above; R2089000's `creator` is the game record's, which no view forwards.
        GameEventType::AddedToHand => {
            shown.remove("creator");
            if hidden(&instance) {
                hide(&mut shown, &["instanceId", "defId"]);
            }
            rebuild(shown)
        }

        // R1843000: each card that agreed, named as the card is.
        GameEventType::VotedOut => match event {
            GameEvent::VotedOut { player, ballots } => GameEvent::VotedOut {
                player: *player,
                ballots: ballots
                    .iter()
                    .map(|ballot| {
                        if hidden(&ballot.instance_id) {
                            crate::wire::Ballot {
                                instance_id: HIDDEN_ID.to_string(),
                                def_id: HIDDEN_ID.to_string(),
                            }
                        } else {
                            ballot.clone()
                        }
                    })
                    .collect(),
            },
            other => other.clone(),
        },

        // R177: a Make Radiant in a library stays unread (§3), as its batch place would tell where the card
        // lay. One on the other's unread card names their hand: a random pick takes only base faces (R60), so
        // the real zone would tell one lay there (R33).
        GameEventType::RadiantSet | GameEventType::Deradianted => {
            let zone = shown.get("zone").unwrap_or(Value::Null);
            let in_library = zone.get("z").and_then(Value::as_str) == Some("library");
            let unread = in_library || hidden(&instance);
            if !unread {
                return event.clone();
            }
            let owner = zone
                .get("player")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_string();
            let shown_zone = if owner == viewer.as_str() {
                zone
            } else {
                serde_json::json!({ "z": "hand", "player": owner })
            };
            hide(&mut shown, &["instanceId", "defId"]);
            shown.insert("zone".to_string(), shown_zone);
            rebuild(shown)
        }

        // §9.1: library order is hidden from both, so the slot never travels.
        GameEventType::ShuffledIn => {
            // R2089000: as on `addedToHand`.
            shown.remove("creator");
            if hidden(&instance) {
                hide(&mut shown, &["instanceId", "defId"]);
            }
            shown.insert("position".to_string(), Value::from(HIDDEN_POSITION));
            rebuild(shown)
        }

        // R177: judged by its successor's zone (§6.3, R35); one replaced in a library or face down never
        // reads.
        GameEventType::Transformed => {
            let new_hidden = hidden(&text_at(&shown, "newInstanceId"));
            shown.remove("hiddenFrom");
            // R2089000: as on `addedToHand`.
            shown.remove("creator");
            if new_hidden || hidden(&instance) {
                hide(&mut shown, &["instanceId", "fromDefId"]);
            }
            if new_hidden {
                hide(&mut shown, &["newInstanceId", "toDefId"]);
            }
            rebuild(shown)
        }

        GameEventType::Fused => {
            let ids: Vec<Value> = texts_at(&shown, "instanceIds")
                .unwrap_or_default()
                .into_iter()
                .map(|id| Value::String(if hidden(&id) { HIDDEN_ID.to_string() } else { id }))
                .collect();
            shown.insert("instanceIds".to_string(), Value::Array(ids));
            if hidden(&text_at(&shown, "resultInstanceId")) {
                hide(&mut shown, &["resultInstanceId", "defId"]);
            }
            rebuild(shown)
        }

        // R177: a buff's size is the card's, so a hidden one's keeps only its type.
        GameEventType::Buffed => {
            if !hidden(&instance) {
                return event.clone();
            }
            hide(&mut shown, &["instanceId"]);
            shown.insert("attack".to_string(), Value::from(0));
            shown.insert("health".to_string(), Value::from(0));
            rebuild(shown)
        }

        // The id alone would still name a card in a hidden zone.
        GameEventType::DivineShieldLost
        | GameEventType::KeywordGranted
        | GameEventType::PositionSwitched
        | GameEventType::UnitMoved => {
            if !hidden(&instance) {
                return event.clone();
            }
            hide(&mut shown, &["instanceId"]);
            rebuild(shown)
        }
        // R227: `formerId` goes with the identity (C+ #35, R419).
        GameEventType::ControlChanged => {
            if !hidden(&instance) {
                return event.clone();
            }
            shown.remove("formerId");
            hide(&mut shown, &["instanceId"]);
            rebuild(shown)
        }

        // R385: a Brittle count goes with its card's id.
        GameEventType::CounterChanged => {
            if !hidden(&instance) {
                return event.clone();
            }
            hide(&mut shown, &["instanceId"]);
            if text_at(&shown, "counter") == "brittle" {
                shown.insert("value".to_string(), Value::from(HIDDEN_COUNT));
            }
            rebuild(shown)
        }

        // R177: the cost is the card's, and over a library tells the order: unread for good (`hiddenFrom`).
        GameEventType::CostChanged => {
            let hidden_from = texts_at(&shown, "hiddenFrom");
            shown.remove("hiddenFrom");
            if hidden_from.is_some_and(|players| players.iter().any(|p| p == viewer.as_str()))
                || hidden(&instance)
            {
                hide(&mut shown, &["instanceId"]);
                shown.insert("cost".to_string(), Value::from(HIDDEN_COST));
            }
            rebuild(shown)
        }

        GameEventType::Healed => {
            if !hidden(&text_at(&shown, "targetId")) {
                return event.clone();
            }
            hide(&mut shown, &["targetId"]);
            rebuild(shown)
        }

        // R1361: Armor's absorbed hit hides as `damage` does; R5045000: so do a pool's soak and pool card.
        GameEventType::Damage | GameEventType::DamageAbsorbed | GameEventType::DamageNullified => {
            if nullable_at(&shown, "sourceId").is_some_and(|source| hidden(&source)) {
                // R2783001: the hit's keyword goes with its source.
                shown.remove("via");
                hide(&mut shown, &["sourceId"]);
            }
            for key in ["targetId", "instanceId"] {
                if nullable_at(&shown, key).is_some_and(|id| hidden(&id)) {
                    hide(&mut shown, &[key]);
                }
            }
            rebuild(shown)
        }

        GameEventType::AttackDeclared => {
            if hidden(&text_at(&shown, "attackerId")) {
                hide(&mut shown, &["attackerId"]);
            }
            // R1202: the Windfast a substitute attacks for.
            if nullable_at(&shown, "insteadOf").is_some_and(|windfast| hidden(&windfast)) {
                hide(&mut shown, &["insteadOf"]);
            }
            if hidden(&text_at(&shown, "targetId")) {
                hide(&mut shown, &["targetId"]);
            }
            rebuild(shown)
        }

        GameEventType::AttackCancelled => {
            for key in ["attackerId", "targetId", "byInstanceId"] {
                if hidden(&text_at(&shown, key)) {
                    hide(&mut shown, &[key]);
                }
            }
            rebuild(shown)
        }

        // R81, §10.6: to the other seat, only open and whose: a kind narrows the asker, an id counts prompts.
        GameEventType::PromptOpened | GameEventType::PromptAnswered => {
            if text_at(&shown, "player") == viewer.as_str() {
                return event.clone();
            }
            shown.remove("choiceId");
            shown.remove("kind");
            rebuild(shown)
        }

        // Public: a player, zone or number, no card; R315: a fatigue draw too, its count public (§10.8).
        GameEventType::HealthLost
        | GameEventType::Fatigue
        | GameEventType::ModifierChanged
        | GameEventType::Rotated
        | GameEventType::Swapped
        | GameEventType::Locked
        | GameEventType::ManaChanged
        | GameEventType::ManaSpent
        | GameEventType::TurnStarted
        | GameEventType::TurnEnded
        | GameEventType::TurnAutoEnded
        | GameEventType::DrawOffered
        | GameEventType::DrawAnswered
        // MD-D29, R1127: an emote names no card.
        | GameEventType::Emoted
        // R7053001: the card that won is public.
        | GameEventType::GameOver
        // R961: Jade is public.
        | GameEventType::JadeChanged
        // R3857000: a hero's Armor is public; R5183000: so is its wear.
        | GameEventType::ArmorGained
        | GameEventType::ArmorWorn
        // R3925000: a seat, public.
        | GameEventType::LoopCapped
        // R860, R864: a kept secret names its player and id; the rest are public.
        | GameEventType::SecretChosen
        | GameEventType::SecretRevealed
        | GameEventType::Predicted
        // R831003: the curve is board positions only.
        | GameEventType::CurveDrawn
        // R3554005: the line is board positions only.
        | GameEventType::LineDrawn
        // R1183002: names a player and a turn.
        | GameEventType::AutopilotEngaged
        // R1838001: names its player alone; its `shuffledIn` and `drawn` are judged as any are.
        | GameEventType::Traded
        // R1840005: Credits are a player and a number.
        | GameEventType::MarketCreditsChanged
        // R7769005: a player, a kind and a number.
        | GameEventType::ResourceGained
        // §19.6: the shop and both sides' counts are public.
        | GameEventType::ValorChanged
        | GameEventType::ProphetChanged
        | GameEventType::BuysChanged
        | GameEventType::GloryReached
        | GameEventType::PileLocked
        | GameEventType::LibraryRecycled
        // R1853003, R1861000: a sold card ceased where both saw it go, as a burned one (R317).
        | GameEventType::MarketSold => event.clone(),
        // R1843002: names a player and what the flight leaves the other.
        | GameEventType::Fled
        // R1847001: player, node and reward are public.
        | GameEventType::StarscapeTravelled
        // R1855000: names its player alone.
        | GameEventType::BoardReplaced => event.clone(),

        // R1852000, R97: the dead piece and Dormant Starship, each judged where it is now; the count is the
        // Starship's.
        GameEventType::StarshipFused => {
            if hidden(&instance) {
                hide(&mut shown, &["instanceId"]);
            }
            if hidden(&text_at(&shown, "pieceId")) {
                hide(&mut shown, &["pieceId", "defId"]);
            }
            rebuild(shown)
        }
        // R1852003, R97: judged as the card; name and pieces are public memory (R1852005).
        GameEventType::StarshipLaunched => {
            if hidden(&instance) {
                hide(&mut shown, &["instanceId", "defId"]);
            }
            rebuild(shown)
        }

        // R1850003: only face-up cards are held, read by both, then each by where it is now (R97); a holder
        // with no zone has no id.
        GameEventType::Held => {
            if hidden(&instance) {
                hide(&mut shown, &["instanceId", "defId"]);
            }
            if nullable_at(&shown, "holderId").is_some_and(|holder| !holder.is_empty() && hidden(&holder)) {
                hide(&mut shown, &["holderId"]);
            }
            rebuild(shown)
        }

        // docs/classic-sets.md B3, B5

        // B5 E1: an announce shows what `cardPlayed` would; to the other player a face-down set is its zone
        // (R97, R227).
        GameEventType::CardAnnounced => {
            let face_down = shown.get("faceDown").as_ref().and_then(Value::as_bool) == Some(true);
            let unread = (face_down && text_at(&shown, "player") != viewer.as_str()) || hidden(&instance);
            let targets = texts_at(&shown, "targets").unwrap_or_default();
            if !unread {
                let shown_targets: Vec<Value> = targets
                    .into_iter()
                    .map(|id| Value::String(if hidden(&id) { HIDDEN_ID.to_string() } else { id }))
                    .collect();
                shown.insert("targets".to_string(), Value::Array(shown_targets));
                return rebuild(shown);
            }
            // R448: Trap or Field Trap is the card's (R33): the other reads a Trap, as its backrow will show.
            if face_down {
                shown.insert(
                    "cardType".to_string(),
                    Value::String(CardType::Trap.as_str().to_string()),
                );
            }
            hide(&mut shown, &["instanceId", "defId"]);
            let hidden_targets: Vec<Value> = targets
                .iter()
                .map(|_| Value::String(HIDDEN_ID.to_string()))
                .collect();
            shown.insert("targets".to_string(), Value::Array(hidden_targets));
            rebuild(shown)
        }

        // B5 E1, E2, B3.3: judged where it is now (R97), as is `byInstanceId` (a fired trap by then).
        GameEventType::Countered => {
            let by_hidden = nullable_at(&shown, "byInstanceId").is_some_and(|by| hidden(&by));
            if hidden(&instance) {
                hide(&mut shown, &["instanceId", "defId"]);
            }
            if by_hidden {
                hide(&mut shown, &["byInstanceId"]);
            }
            rebuild(shown)
        }
        // B5 E2, E16, R466: read by whoever could where it was taken or can now (R97).
        GameEventType::Stolen => {
            shown.remove("readableFrom");
            let readable = match event {
                GameEvent::Stolen {
                    zone,
                    from,
                    readable_from,
                    ..
                } => readable_where_stolen(*zone, *from, readable_from.as_deref(), viewer),
                _ => false,
            };
            if hidden(&instance) && !readable {
                hide(&mut shown, &["instanceId", "defId"]);
            }
            rebuild(shown)
        }
        GameEventType::Crumbled => {
            if !hidden(&instance) {
                return event.clone();
            }
            hide(&mut shown, &["instanceId", "defId"]);
            rebuild(shown)
        }

        // B3.4, R386, R177: a change in a library or hidden hand would tell which card and how: unread to
        // whoever could not read it there (`hiddenFrom`) or now.
        GameEventType::Degraded | GameEventType::Upgraded => {
            let hidden_from = texts_at(&shown, "hiddenFrom");
            shown.remove("hiddenFrom");
            if hidden_from.is_some_and(|players| players.iter().any(|p| p == viewer.as_str()))
                || hidden(&instance)
            {
                hide(&mut shown, &["instanceId", "defId"]);
                let change = serde_json::to_value(hidden_tuning_change()).unwrap_or(Value::Null);
                shown.insert("change".to_string(), change);
            }
            rebuild(shown)
        }
        // Classic+ #41: as `degraded`.
        GameEventType::NumberChanged => {
            let hidden_from = texts_at(&shown, "hiddenFrom");
            shown.remove("hiddenFrom");
            if hidden_from.is_some_and(|players| players.iter().any(|p| p == viewer.as_str()))
                || hidden(&instance)
            {
                hide(&mut shown, &["instanceId", "defId", "key"]);
                shown.insert("value".to_string(), Value::from(0));
            }
            rebuild(shown)
        }

        // B5 E9: a redirect is between public field cards or heroes; one unreadable since is the sentinel.
        GameEventType::Redirected => {
            if hidden(&text_at(&shown, "fromId")) {
                hide(&mut shown, &["fromId"]);
            }
            if hidden(&text_at(&shown, "toId")) {
                hide(&mut shown, &["toId"]);
            }
            if nullable_at(&shown, "byInstanceId").is_some_and(|by| hidden(&by)) {
                hide(&mut shown, &["byInstanceId"]);
            }
            rebuild(shown)
        }

        // A field card acting face-up: public until hidden (R97).
        GameEventType::Activated
        | GameEventType::Animated
        | GameEventType::Deanimated
        | GameEventType::Flickered
        // R1839002, R3536005: public as the card is (field or graveyard).
        | GameEventType::Awakened
        | GameEventType::Evolved
        // R5865402, R5865403: public as their card is.
        | GameEventType::HeroicOption
        | GameEventType::OptionTaken
        | GameEventType::OutcomeRolled
        | GameEventType::Unlucky => {
            if !hidden(&instance) {
                return event.clone();
            }
            hide(&mut shown, &["instanceId", "defId"]);
            rebuild(shown)
        }
        // R7781009: public as its card is; R8850000: `odds` never travels.
        GameEventType::CritRolled => {
            shown.remove("odds");
            if hidden(&instance) {
                hide(&mut shown, &["instanceId", "defId"]);
            }
            rebuild(shown)
        }
        GameEventType::QuestProgressed
        | GameEventType::QuestCompleted
        | GameEventType::Marked
        | GameEventType::Translated => {
            if !hidden(&instance) {
                return event.clone();
            }
            hide(&mut shown, &["instanceId"]);
            rebuild(shown)
        }

        // R2652000: a roll a viewer reads at all (`withheld_rolls` drops the rest) shows every face, its card
        // per R97. `faceDown` (the engine's) and R4707000's `hit` (the game record's) never travel.
        GameEventType::Rolled => {
            shown.remove("faceDown");
            shown.remove("hit");
            shown.remove("worstKept");
            if !instance.is_empty() && hidden(&instance) {
                hide(&mut shown, &["instanceId", "defId"]);
            }
            rebuild(shown)
        }

        // R2783000: a marker read at all (`withheld_rolls`) names its card as now (R97). R5189000: one naming
        // no card names its definition only while that is no hidden card's alone for this viewer now.
        GameEventType::HookResolving => {
            shown.remove("hiddenFrom");
            let source = text_at(&shown, "sourceId");
            if !source.is_empty() && hidden(&source) {
                hide(&mut shown, &["sourceId", "defId"]);
            } else if source.is_empty()
                && crate::hook_marks::unread_definition(state, &text_at(&shown, "defId"))
                    .contains(&viewer)
            {
                hide(&mut shown, &["defId"]);
            }
            rebuild(shown)
        }

        // R436: Call to Chaos's roll is public, the card per R97; R4707000's table places never travel.
        GameEventType::ChaosRolled => {
            shown.remove("indices");
            shown.remove("tableSize");
            if hidden(&instance) {
                hide(&mut shown, &["instanceId", "defId"]);
            }
            rebuild(shown)
        }

        // R983: only a face-up play is judged (R982); the card and its judge go by where each is now.
        GameEventType::FengShui => {
            let source_hidden = nullable_at(&shown, "sourceId").is_some_and(|source| hidden(&source));
            if !hidden(&instance) && !source_hidden {
                return event.clone();
            }
            if hidden(&instance) {
                hide(&mut shown, &["instanceId"]);
            }
            if source_hidden {
                hide(&mut shown, &["sourceId"]);
            }
            rebuild(shown)
        }

        GameEventType::TurnCutShort => {
            if !nullable_at(&shown, "byInstanceId").is_some_and(|by| hidden(&by)) {
                return event.clone();
            }
            hide(&mut shown, &["byInstanceId"]);
            rebuild(shown)
        }

        // Public: a zone, a player, a number.
        GameEventType::Unlocked
        | GameEventType::HealthSet
        | GameEventType::RolledBack
        | GameEventType::Glitched
        | GameEventType::DrawLimited
        | GameEventType::DiscardPrevented => {
            let source_hidden = event.event_type() == GameEventType::HealthSet
                && nullable_at(&shown, "sourceId").is_some_and(|source| hidden(&source));
            if !source_hidden {
                return event.clone();
            }
            hide(&mut shown, &["sourceId"]);
            rebuild(shown)
        }
    }
}

/// Could `viewer` read a `stolen` card where taken (`readableFrom`)? Else by pile: a hand its holder's
/// (§9.1), a public pile all's (R98), a library or field nobody's (the event omits face-down).
fn readable_where_stolen(
    zone: ZoneName,
    from: PlayerId,
    readable_from: Option<&[PlayerId]>,
    viewer: PlayerId,
) -> bool {
    if let Some(readable_from) = readable_from {
        return readable_from.contains(&viewer);
    }
    match zone {
        ZoneName::Hand => from == viewer,
        ZoneName::Graveyard | ZoneName::Exile | ZoneName::Resolving => true,
        // A stolen card never comes out of "gone".
        ZoneName::Library | ZoneName::Field | ZoneName::Gone => false,
    }
}

/// R386, R177: shows that a card changed, never how.
fn hidden_tuning_change() -> TuningChange {
    TuningChange::Number {
        key: HIDDEN_ID.to_string(),
        delta: 0,
    }
}

/// Whether `viewer` never reads `event`, unless its card is a trap that fires later in the action.
pub(crate) fn may_withhold(event: &GameEvent, viewer: PlayerId) -> bool {
    match event {
        GameEvent::Rolled {
            player, face_down, ..
        } => *face_down == Some(true) && *player != viewer,
        GameEvent::HookResolving { hidden_from, .. } => hidden_from
            .as_ref()
            .is_some_and(|hidden| hidden.contains(&viewer)),
        // R8856000: the game record's, no seat's.
        GameEvent::OutcomeRolled { .. } => true,
        _ => false,
    }
}

/// R2652000: the places (in `state.applied`, oldest first) of `rolled` batches `viewer` never reads: a
/// face-down backrow card's, for the other player, unless its `trapFired` follows in that action (as a
/// Secret), judged per action so no batch later enters or leaves a window. R2783000: also `hookResolving`
/// markers of cards `viewer` could not read as the hook began (`hiddenFrom`), same exception.
pub(crate) fn withheld_rolls(state: &GameState, viewer: PlayerId) -> IndexSet<usize> {
    let mut withheld = IndexSet::new();
    let mut base = 0;
    for entry in &state.applied {
        for (at, event) in entry.events.iter().enumerate() {
            if !may_withhold(event, viewer) {
                continue;
            }
            let (GameEvent::Rolled {
                instance_id: card_id, ..
            }
            | GameEvent::HookResolving {
                source_id: card_id, ..
            }) = event
            else {
                withheld.insert(base + at);
                continue;
            };
            let fired = entry.events[at + 1..].iter().any(
                |later| matches!(later, GameEvent::TrapFired { instance_id: trap, .. } if trap == card_id),
            );
            if !fired {
                withheld.insert(base + at);
            }
        }
        base += entry.events.len();
    }
    withheld
}

/// R2652000: how many of `state.applied`'s newest `fresh` events `viewer` sees (all but `withheld_rolls`), so
/// a host slicing by a step's count (the server's bot personas, R645) reads that step's alone.
pub fn viewed_of_newest(state: &GameState, viewer: PlayerId, fresh: usize) -> usize {
    let total: usize = state.applied.iter().map(|entry| entry.events.len()).sum();
    let from = total.saturating_sub(fresh);
    let withheld = withheld_rolls(state, viewer)
        .iter()
        .filter(|at| **at >= from)
        .count();
    (total - from) - withheld
}

/// §10.8's "last N events for animation": the tail of `state.applied` (the only history, §9.3).
/// `VIEW_EVENT_LIMIT` is a floor (SPEC §11 R168): the window holds the whole newest action, which can emit
/// more (#96 plus the §10.7 AI turn), as events are the client's only §10.3 animation channel (BUILD M5-T4).
///
/// R8517001: with `causes::view_causes`. R10440000: and how many of them come before the newest action's `n`th
/// event.
fn recent_events(
    state: &GameState,
    viewer: PlayerId,
) -> (Vec<GameEvent>, Vec<EventCause>, impl Fn(usize) -> usize) {
    let all: Vec<&GameEvent> = state
        .applied
        .iter()
        .flat_map(|entry| entry.events.iter())
        .collect();
    // R2652000: the window counts only events `viewer` reads, so it is as long as had hidden cards never
    // rolled (one short would tell).
    let withheld = withheld_rolls(state, viewer);
    let read: Vec<usize> = (0..all.len()).filter(|at| !withheld.contains(at)).collect();
    let newest_from = all.len() - state.applied.last().map_or(0, |entry| entry.events.len());
    // R2783000: `hookResolving` markers take no room in R168's floor; the window keeps those among and just
    // before its first event (a marker precedes its hook's first effect). R3857000: nor do `armorGained`, a
    // pool's `damageNullified` (R5045000), `armorWorn` (R5183000) or `resourceGained` (R7769005), so windows
    // hold what they did before.
    let marker = |at: &usize| {
        matches!(
            all[*at],
            GameEvent::HookResolving { .. }
                | GameEvent::ArmorGained { .. }
                | GameEvent::ArmorWorn { .. }
                | GameEvent::DamageNullified { .. }
                | GameEvent::ResourceGained { .. }
        )
    };
    let counted: Vec<usize> = read.iter().copied().filter(|at| !marker(at)).collect();
    let newest = counted.iter().filter(|at| **at >= newest_from).count();
    let window = VIEW_EVENT_LIMIT.max(newest);
    let from = match counted.len().checked_sub(window) {
        Some(skip) if skip > 0 => {
            let first = counted[skip];
            let mut start = read.partition_point(|at| *at < first);
            while start > 0 && marker(&read[start - 1]) {
                start -= 1;
            }
            read[start].min(newest_from)
        }
        _ => 0,
    };
    let replaced = replacements_of(&all, Some(state));
    // R764: a Glitch's reset or boards (R676, R678) take cards out unseen: to its action's end a lost card is
    // not public, as a gone token is (R11).
    let mut voided_until = 0;
    let mut end = 0;
    for entry in &state.applied {
        end += entry.events.len();
        let glitched = entry.events.iter().any(|event| {
            matches!(
                event,
                GameEvent::Glitched {
                    outcome: GlitchOutcome::Reset | GlitchOutcome::Boards,
                    ..
                }
            )
        });
        if glitched {
            voided_until = end;
        }
    }
    let earlier = Replacements {
        voided: true,
        ..replaced.clone()
    };
    let kept: Vec<usize> = read.iter().copied().filter(|at| *at >= from).collect();
    let events = kept
        .iter()
        .map(|&at| {
            redact_event(
                state,
                viewer,
                all[at],
                if at < voided_until { &earlier } else { &replaced },
            )
        })
        .collect();
    let causes = crate::causes::view_causes(&crate::causes::flatten(&state.applied), &kept, |at, source| {
        may_read(
            state,
            viewer,
            source,
            if at < voided_until { &earlier } else { &replaced },
        )
    });
    let seen_before = move |at: usize| kept.partition_point(|&held| held < newest_from + at);
    (events, causes, seen_before)
}

/// R10440000: the part of a view a trail's step holds, by the view's own builders.
#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
struct Board<'v> {
    turn: i32,
    active: PlayerId,
    phase: crate::wire::Phase,
    you: &'v SideView,
    opponent: &'v SideView,
    #[serde(skip_serializing_if = "Option::is_none")]
    marketplace: Option<&'v crate::wire::MarketplaceView>,
    #[serde(skip_serializing_if = "Option::is_none")]
    jlards: Option<&'v crate::wire::JlardsView>,
    #[serde(skip_serializing_if = "Option::is_none")]
    black_hole: Option<&'v BlackHoleView>,
    #[serde(skip_serializing_if = "Option::is_none")]
    slashed_lane: Option<i32>,
}

/// `finish` fills in what `board` leaves out.
fn board_value(state: &GameState, board: &Board<'_>, finish: impl FnOnce(&mut Value)) -> Value {
    let mut value = serde_json::to_value(board).unwrap_or_else(|error| panic!("a board serializes: {error}"));
    finish(&mut value);
    let defs = defs_named(state, &value);
    if let Value::Object(fields) = &mut value
        && !defs.is_empty()
    {
        let defs = serde_json::to_value(defs).unwrap_or_else(|error| panic!("defs serialize: {error}"));
        fields.insert("defs".to_string(), defs);
    }
    value
}

/// R10440000: `view`'s board, as its trail's last step is patched from.
pub fn board_of(state: &GameState, view: &PlayerView) -> Value {
    board_value(
        state,
        &Board {
            turn: view.turn,
            active: view.active,
            phase: view.phase,
            you: &view.you,
            opponent: &view.opponent,
            marketplace: view.marketplace.as_ref(),
            jlards: view.jlards.as_ref(),
            black_hole: view.black_hole.as_ref(),
            slashed_lane: view.slashed_lane,
        },
        |_| (),
    )
}

/// The JSON of a pile's cards as a trail's last steps drew them, by id.
pub(crate) type PileFaces = IndexMap<String, (CardView, Value)>;

/// R10440000: the board `view_for` would give `viewer` now, for a step: without what its hand's and graveyard's
/// cards could do and any premoves, since a step offers no move, and with the JSON of a pile's unchanged cards out of `faces`.
pub(crate) fn board_at(state: &GameState, viewer: PlayerId, faces: &mut PileFaces) -> Value {
    #[cfg(feature = "testkit")]
    crate::testkit::seams::probe_view(state, viewer);
    let auras = AuraTable::lazy(state);
    let judging = crate::subsystems::feng_shui::judging(state);
    let side = |player| side_view(state, &auras, judging, player, viewer, false);
    board_value(
        state,
        &Board {
            turn: state.turn,
            active: state.active,
            phase: state.phase,
            you: &side(viewer),
            opponent: &side(opponent_of(viewer)),
            marketplace: crate::marketplace::marketplace_view(state, viewer).as_ref(),
            jlards: crate::jlards::view::jlards_view(state, viewer, false).as_ref(),
            black_hole: black_hole_view(state).as_ref(),
            slashed_lane: state.slashed_lane,
        },
        |board| {
            for (key, player) in [("you", viewer), ("opponent", opponent_of(viewer))] {
                let side = &state.players[player];
                for (pile, cards) in [("graveyard", &side.graveyard), ("exile", &side.exile)] {
                    board[key][pile] = cards
                        .iter()
                        .map(|card| pile_face(state, judging, card, viewer, faces))
                        .collect();
                }
            }
        },
    )
}

fn pile_face(
    state: &GameState,
    judging: Judging,
    card: &CardInstance,
    viewer: PlayerId,
    faces: &mut PileFaces,
) -> Value {
    // Built every time: a card's cost, marks and numbers move with the board, not with the card alone.
    let view = card_view(state, judging, card, viewer);
    if let Some((drawn, face)) = faces.get(&card.id)
        && *drawn == view
    {
        return face.clone();
    }
    let face = serde_json::to_value(&view).unwrap_or_else(|error| panic!("a card view serializes: {error}"));
    faces.insert(card.id.clone(), (view, face.clone()));
    face
}

/// R3554000: public on both seats.
fn black_hole_view(state: &GameState) -> Option<BlackHoleView> {
    state
        .black_hole
        .as_ref()
        .map(|hole| BlackHoleView::of(hole, hole.closes_at()))
}

// §10.8

/// A player's window onto a match (SPEC §10.8), sharing nothing mutable; no clock.
pub fn view_for(state: &GameState, player_id: PlayerId) -> PlayerView {
    view_for_with_clock(state, player_id, None)
}

/// With the server's turn clock (R79), passed in as the engine reads none; `None` when none runs.
pub fn view_for_with_clock(state: &GameState, player_id: PlayerId, clock_ms: Option<i32>) -> PlayerView {
    #[cfg(feature = "testkit")]
    crate::testkit::seams::probe_view(state, player_id);
    // One of each for the whole view.
    let auras = AuraTable::lazy(state);
    let judging = crate::subsystems::feng_shui::judging(state);
    let (events, causes, seen_before) = recent_events(state, player_id);
    let jlards = crate::jlards::view::jlards_view(state, player_id, true);
    let premoves = jlards.as_ref().and_then(|jlards| jlards.premoves.as_deref());
    let hidden_targets = hidden_targets_of(state, player_id, premoves.unwrap_or_default());
    let mut view = PlayerView {
        viewer: player_id,
        turn: state.turn,
        active: state.active,
        phase: state.phase,
        you: side_view(state, &auras, judging, player_id, player_id, true),
        opponent: side_view(state, &auras, judging, opponent_of(player_id), player_id, true),
        pending: pending_view(state, player_id),
        events,
        result: state.result.as_ref().map(|result| GameResult {
            winner: result.winner,
            reason: result.reason,
        }),
        clock_ms,
        mulligan: mulligan_view(state, player_id),
        draw_offer: draw_offer_view(state),
        // R36: own block only.
        draw_offer_blocked_turns: draw_offer_blocked_turns(state, player_id),
        // R345: own preference, only when off, so other views are unchanged.
        auto_end_turn: if state.players[player_id].auto_end_turn == Some(false) {
            Some(false)
        } else {
            None
        },
        defs: None,
        // R1200: one flag for both seats: a Mayor acts or none does.
        random_targets: if crate::random_targets::targets_random(state) {
            Some(true)
        } else {
            None
        },
        // MD-D29, R1127: the client sends `Emote` only while this is true.
        emotes_heard: if crate::query::emotes_heard(state, player_id) {
            Some(true)
        } else {
            None
        },
        // R1838000: own Trades, while a Tradable card is in hand.
        trades: trades_view(state, player_id),
        // R1853000, R1853003: the open Marketplace.
        marketplace: crate::marketplace::marketplace_view(state, player_id),
        // §19.6.
        jlards,
        // R3554000, R3554002: public on both seats.
        black_hole: black_hole_view(state),
        slashed_lane: state.slashed_lane,
        // R3777001: with zones.
        hidden_targets,
        // R8517001: index for index with `events`.
        causes,
        trail: Vec::new(),
    };
    let defs = match_defs_in(state, &view);
    if !defs.is_empty() {
        view.defs = Some(defs);
    }
    view.trail = crate::trail::steps_on(state, player_id, || board_of(state, &view), seen_before);
    view
}

/// R243: the match-made definitions (`state.transient_defs`; R77, R102, R179) the finished view names, which
/// no client catalog has. Read after redaction, so an unreadable card (R97) brings none; R2783000: nor does a
/// `hookResolving` marker, its card shown by its events and the board.
fn match_defs_in(state: &GameState, view: &PlayerView) -> IndexMap<String, CardDef> {
    if state.transient_defs.is_empty() {
        return IndexMap::new();
    }
    match serde_json::to_value(view) {
        Ok(mut value) => {
            if let Some(Value::Array(events)) = value.get_mut("events") {
                events.retain(|event| event["type"].as_str() != Some("hookResolving"));
            }
            defs_named(state, &value)
        }
        Err(error) => panic!("a view serializes: {error}"),
    }
}

/// The match-made definitions `value` names.
fn defs_named(state: &GameState, value: &Value) -> IndexMap<String, CardDef> {
    fn visit(value: &Value, state: &GameState, defs: &mut IndexMap<String, CardDef>) {
        match value {
            Value::String(text) => {
                if defs.contains_key(text) {
                    return;
                }
                if let Some(def) = state.transient_defs.get(text) {
                    defs.insert(text.clone(), def.clone());
                }
            }
            Value::Array(items) => {
                for item in items {
                    visit(item, state, defs);
                }
            }
            Value::Object(fields) => {
                for item in fields.values() {
                    visit(item, state, defs);
                }
            }
            Value::Null | Value::Bool(_) | Value::Number(_) => {}
        }
    }
    let mut defs: IndexMap<String, CardDef> = IndexMap::new();
    if !state.transient_defs.is_empty() {
        visit(value, state, &mut defs);
    }
    defs
}
