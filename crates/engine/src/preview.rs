//! The number a formula comes to now (SPEC §10.8, §10.9, R280), which the client may not compute (CLAUDE.md
//! rule 7): the script's pure `preview`, carried by `view_for`.
//!
//! Asked only where the viewer may read the card (§10.8): their hand in any phase (§9.1; not R195's glow), a
//! unit atop its pile (R13), a backrow card face-up or their own (R33). The hook reads as the card's
//! controller (§9.1), so `ids` keep only cards the viewer may read (R1447). An empty answer is no key.

use crate::ownership::readers_where_it_lies;
use crate::script::{ConditionContext, ConditionZone};
use crate::state::{CardInstance, GameState, find_instance};
use crate::texts::Feature;
use crate::wire::{ModePreview, PlayerId, PreviewValue, Row, TallyView, Zone};

/// §10.8 ("traps show as unknown, Field Spells are public"), R33: a backrow Trap or Field Trap only its
/// controller reads until it flips. `view_for` reads this too, so the two cannot drift.
pub fn backrow_is_public(state: &GameState, card: &CardInstance, viewer: PlayerId) -> bool {
    !is_face_down(state, card) || card.controller == viewer
}

/// R33, R371, R686: a backrow Trap or Field Trap neither face-up nor revealed; `view_for` marks the
/// controller's own `unrevealed` from it, so that mark and the opponent's card back agree.
pub fn is_face_down(state: &GameState, card: &CardInstance) -> bool {
    let card_type = crate::faces::card_type_of(state, card);
    if !crate::catalog::TRAP_TYPES.contains(&card_type) {
        return false;
    }
    card.face_up != Some(true) && card.revealed != Some(true)
}

/// R1487000: whether a face-down card's lasting text sleeps until revealed; its triggers and self-Tribute
/// stay live (R1149000). A `Script::live_face_down` card (R767000) and the AI's placeholder (R185) never
/// sleep.
pub fn lasting_text_dormant(state: &GameState, card: &CardInstance) -> bool {
    // Its own marks first: most cards end here, and every unit read asks this of each backrow card.
    card.face_up != Some(true)
        && card.revealed != Some(true)
        && crate::catalog::find_def(Some(state), &card.def_id).is_some_and(|def| {
            // `is_face_down`, by the definition in hand.
            crate::catalog::TRAP_TYPES.contains(&crate::faces::card_type_with(state, card, || def))
        })
        && !crate::scripts::declares(state, card, Feature::live_face_down)
}

/// R1487000, R1839000: lasting text off, face-down or Dormant (`slumber.rs`), as each board walk asks.
pub fn lasting_text_off(state: &GameState, card: &CardInstance) -> bool {
    crate::slumber::is_slumbering(card) || lasting_text_dormant(state, card)
}

/// R1447, §10.8: the `ids` `viewer` may read where each lies (R466).
fn readable_ids(state: &GameState, ids: Vec<String>, viewer: PlayerId) -> Vec<String> {
    ids.into_iter()
        .filter(|id| {
            find_instance(state, id).is_some_and(|card| readers_where_it_lies(state, card).contains(&viewer))
        })
        .collect()
}

/// R280, §10.8: whether `viewer` may read `card` where the question places it.
fn may_preview(state: &GameState, card: &CardInstance, viewer: PlayerId, zone: ConditionZone) -> bool {
    if zone == ConditionZone::Hand {
        return matches!(card.zone, Zone::Hand { player } if player == viewer);
    }
    match card.zone {
        Zone::Field { row: Row::Units, .. } => !crate::zones::is_buried(state, card),
        Zone::Field { .. } => backrow_is_public(state, card, viewer),
        _ => false,
    }
}

/// R5865303: the stamp's name for the damage a made card deals as it is cast.
const STAMPED_DAMAGE_KEY: &str = "damage";

/// R8393000: whether a definition marks numbers Spell Damage raises.
fn marks_spell_damage(state: &GameState, def_id: &str) -> bool {
    crate::catalog::find_def(Some(state), def_id)
        .and_then(|def| def.spell_damage.as_ref())
        .is_some_and(|keys| !keys.is_empty())
}

/// R8855001: what a card on the field "Improved by Spell Damage" adds to its marked numbers, for who may
/// read it: its controller's Spell Damage.
pub fn spell_damage_on_field(state: &GameState, card: &CardInstance, viewer: PlayerId) -> Option<i32> {
    if !may_preview(state, card, viewer, ConditionZone::Field)
        || crate::restrictions::is_spell_source(state, Some(card))
        || !marks_spell_damage(state, &card.def_id)
    {
        return None;
    }
    let raise = crate::damage::spell_damage_of(state, card.controller);
    (raise != 0).then_some(raise)
}

/// R8393000, R5865303: what `viewer`'s own hand card adds to its marked numbers. A card made with a `damage`
/// above 0 stamped on it (a Second Jolt) marks it, though its catalog entry lists none: its script deals the
/// stamp. A stamped 0 is no hit, so Spell Damage adds nothing to it (R63). R8855001: a Spell alone; a crystal
/// waits for the field.
pub fn spell_damage_shown(state: &GameState, card: &CardInstance, viewer: PlayerId) -> Option<i32> {
    if !may_preview(state, card, viewer, ConditionZone::Hand)
        || !crate::restrictions::is_spell_source(state, Some(card))
    {
        return None;
    }
    let marks = |def_id: &str| marks_spell_damage(state, def_id);
    let stamped_damage = card
        .stamped
        .as_ref()
        .and_then(|stamp| stamp.get(STAMPED_DAMAGE_KEY))
        .is_some_and(|damage| *damage > 0);
    let face = crate::subsystems::copied_text::text_face_of(state, card);
    if !stamped_damage && !marks(&card.def_id) && !marks(&face.def_id) {
        return None;
    }
    let raise = crate::damage::spell_damage_if_cast(state, card, viewer);
    (raise > 0).then_some(raise)
}

/// R3047004, R4410000: the label of a card's sell quote.
pub const SELL_QUOTE_LABEL: &str = "Credits";

/// R3047004: a Resource in hand with the Marketplace open previews (R280) its quote
/// (`marketplace::sell_quote`, R1853002), paid as it is played or discarded (R2250001); so does a card paying
/// Credits like one (R4410000).
fn sell_quote_preview(state: &GameState, card: &CardInstance, zone: ConditionZone) -> Option<PreviewValue> {
    if zone != ConditionZone::Hand
        || !(crate::resources::is_resource_card(state, card)
            || crate::resources::pays_credits_like_a_resource(card))
    {
        return None;
    }
    let quote = crate::marketplace::sell_quote(state, card)?;
    Some(count_preview(SELL_QUOTE_LABEL, quote))
}

/// R280: the labeled numbers `viewer` sees on `card`, or `None`, copied from one hook call so the view holds
/// no reference into a script. R3047004, R4410000: plus the sell quote, `preview` or not.
pub fn preview_of(
    state: &GameState,
    card: &CardInstance,
    viewer: PlayerId,
    zone: ConditionZone,
) -> Option<Vec<PreviewValue>> {
    if !may_preview(state, card, viewer, zone) {
        return None;
    }
    // B5 E14, R547: a copier (Classic #57 Echo) previews the text it has, on that face.
    let script = crate::subsystems::copied_text::running_script_of(state, card);
    let quote = sell_quote_preview(state, card, zone);
    // R8855000, R9023000: a private preview answers its controller alone.
    let readable = !script.preview_private || card.controller == viewer;
    let Some(hook) = script.preview.as_ref().filter(|_| readable) else {
        return quote.map(|value| vec![value]);
    };
    let face = crate::subsystems::copied_text::text_face_of(state, card);
    let values = hook(ConditionContext {
        state,
        self_: &face,
        controller: card.controller,
        radiant: face.radiant,
        zone,
        your_turn: state.active == card.controller,
    });
    // R372: a value named by a word (#93's grade letter) carries it as `display`; one counting cards
    // (Classic+ #44, #45) their ids.
    let mut copied: Vec<PreviewValue> = values
        .into_iter()
        .filter(|entry| !entry.label.is_empty())
        .map(|entry| PreviewValue {
            label: entry.label,
            value: entry.value,
            display: entry.display.filter(|display| !display.is_empty()),
            ids: entry.ids.map(|ids| readable_ids(state, ids, viewer)),
        })
        .collect();
    copied.extend(quote);
    if copied.is_empty() { None } else { Some(copied) }
}

/// R7203050, R419: where a redaction that drops the board history (the AI's observation) keeps an own hand
/// card's previews, in its memory, which no view shows.
pub const MODE_PREVIEW_KEY: &str = "@modePreview";

/// R7203050, R419: before a redaction drops `state`'s board history, keep each of `seat`'s hand cards'
/// previews in `next`, so the seat's view of it still shows what `state`'s does (§10.8).
pub fn keep_mode_previews(state: &GameState, next: &mut GameState, seat: PlayerId) {
    for card in &state.players[seat].hand {
        let Some(boards) = mode_preview_of(state, card, seat) else {
            continue;
        };
        let Ok(value) = serde_json::to_value(&boards) else {
            continue;
        };
        if let Some(kept) = next.players[seat].hand.iter_mut().find(|held| held.id == card.id) {
            kept.memory.insert(MODE_PREVIEW_KEY.to_string(), value);
        }
    }
}

/// R7203050: what the viewer's own hand card's `mode_preview` hook says each set of choices declared with its
/// play would leave (R81), read as its controller on its face now; none where it says nothing.
pub fn mode_preview_of(state: &GameState, card: &CardInstance, viewer: PlayerId) -> Option<Vec<ModePreview>> {
    if card.controller != viewer {
        return None;
    }
    // R419: a redaction without the history reads what `keep_mode_previews` kept.
    if state.board_history.is_none()
        && let Some(kept) = card.memory.get(MODE_PREVIEW_KEY)
    {
        return serde_json::from_value(kept.clone()).ok();
    }
    let script = crate::subsystems::copied_text::running_script_of(state, card);
    let hook = script.mode_preview.as_ref()?;
    let face = crate::subsystems::copied_text::text_face_of(state, card);
    let boards = hook(ConditionContext {
        state,
        self_: &face,
        controller: card.controller,
        radiant: face.radiant,
        zone: ConditionZone::Hand,
        your_turn: state.active == card.controller,
    });
    if boards.is_empty() { None } else { Some(boards) }
}

/// R2321000, §10.8: the counts field cards keep on `unit` (`Script.tallies`), from cards `viewer` may read
/// (`may_preview`), in R68's order.
pub fn tallies_on(state: &GameState, unit: &CardInstance, viewer: PlayerId) -> Option<Vec<TallyView>> {
    let holders = crate::triggers::field_holders_where(state, |card| {
        crate::subsystems::copied_text::running_script_of(state, card)
            .tallies
            .is_some()
            && may_preview(state, card, viewer, ConditionZone::Field)
    });
    let tallies: Vec<TallyView> = holders
        .iter()
        .flat_map(|holder| {
            let card = &holder.card;
            let script = crate::subsystems::copied_text::running_script_of(state, card);
            let face = crate::subsystems::copied_text::text_face_of(state, card);
            let counts = script.tallies.as_ref().map_or_else(Vec::new, |hook| {
                hook(ConditionContext {
                    state,
                    self_: &face,
                    controller: card.controller,
                    radiant: face.radiant,
                    zone: ConditionZone::Field,
                    your_turn: state.active == card.controller,
                })
            });
            counts
                .into_iter()
                .filter(|tally| tally.instance_id == unit.id)
                .map(|tally| TallyView {
                    def_id: card.def_id.clone(),
                    value: tally.value,
                    goal: tally.goal,
                })
                .collect::<Vec<_>>()
        })
        .collect();
    if tallies.is_empty() { None } else { Some(tallies) }
}

/// R2476000: a naming value with nothing to name (R982's dash).
pub const NOTHING_REMEMBERED: &str = "—";

const CONDITION_MET: &str = "✓";

fn name_of(state: &GameState, def_id: &str, radiant: bool) -> Option<String> {
    crate::catalog::find_def(Some(state), def_id).map(|def| {
        if radiant {
            format!("Radiant {}", def.name)
        } else {
            def.name.clone()
        }
    })
}

/// R2476000: a remembered card's name (`display`, R372) and 1, or the dash and 0.
pub fn card_preview(state: &GameState, label: &str, named: Option<(&str, bool)>) -> PreviewValue {
    let display = named
        .and_then(|(def_id, radiant)| name_of(state, def_id, radiant))
        .unwrap_or_else(|| NOTHING_REMEMBERED.to_string());
    PreviewValue {
        label: label.to_string(),
        value: i32::from(display != NOTHING_REMEMBERED),
        display: Some(display),
        ids: None,
    }
}

/// R2476000: a value counting what a card remembers.
pub fn count_preview(label: &str, value: i32) -> PreviewValue {
    PreviewValue {
        label: label.to_string(),
        value,
        display: None,
        ids: None,
    }
}

/// R9023000: the plays named in order; past `PREVIEW_NAMES_LIMIT`, their count alone.
pub fn plays_preview(
    state: &GameState,
    label: &str,
    plays: &[crate::recursion_log::FaceUpPlay],
) -> PreviewValue {
    let names: Vec<String> = plays
        .iter()
        .filter_map(|play| name_of(state, &play.def_id, play.radiant))
        .collect();
    let joined = names.join(", ");
    PreviewValue {
        display: if names.is_empty() {
            Some(NOTHING_REMEMBERED.to_string())
        } else {
            (joined.chars().count() <= crate::config::PREVIEW_NAMES_LIMIT).then_some(joined)
        },
        ..count_preview(label, count_of(names.len()))
    }
}

/// R9023000: a check or the dash.
pub fn met_preview(label: &str, met: bool) -> PreviewValue {
    let display = if met { CONDITION_MET } else { NOTHING_REMEMBERED };
    PreviewValue {
        display: Some(display.to_string()),
        ..count_preview(label, i32::from(met))
    }
}

/// R9023000: a number, or the dash for none yet.
pub fn number_preview(label: &str, value: Option<i32>) -> PreviewValue {
    PreviewValue {
        display: value.is_none().then(|| NOTHING_REMEMBERED.to_string()),
        ..count_preview(label, value.unwrap_or(0))
    }
}

pub fn count_of(entries: usize) -> i32 {
    i32::try_from(entries).unwrap_or(i32::MAX)
}
