//! Copy the last Spell's text (docs/classic-sets.md B5 E14; Classic #57 Echo; SPEC §8.6 row 57, R399,
//! R545–R547): a face setting `staticFlags.copiesLastSpell` HAS the text of `state.lastSpell`, written at
//! §10.5 step 4 by every Spell play and cast but a countered one (B5 E1) or a copier's (it records what it
//! copied, `recordsPlayAs`, so copiers never loop, E4).
//!
//! The copy follows the record live in hand or deck and is fixed once played (§10.5 step 1) or cast (R546),
//! so declarations (R81), Echo repeats and prompts keep it until R215's reset. Readers use `text_face_of`
//! (R280, R195); the view shows it (R243). With no Spell yet a copier has no text but its fallback
//! (R3048000). X (R545): the copier pays its own price; a copied X-cost text chooses X (B5 E12). Text
//! answering from a pile the card landed in (§5.1, #23, #24, #31) is not had (R547). Name, Cost, type, tags
//! and "this" stay the copier's; a fused card never copies (R77).

use serde_json::{Value, json};

use crate::script::{HookArgs, StaticFlags};
use crate::scripts::ScriptRef;
use crate::state::{CardInstance, GameState, PlayRecord};
use crate::wire::CardCost;

/// R546: a copier's fixed copy, from the resolving zone until R215's reset. `null` ("fixed to nothing")
/// differs from absent.
pub const COPIED_TEXT_KEY: &str = "__copiedText";

/// None for a Vanilla; `copies_text` has no state in hand and a fused id never reaches it.
fn registry_flags_of(card: &CardInstance) -> StaticFlags {
    if card.vanilla {
        return StaticFlags::default();
    }
    crate::scripts::registered_entry(card.def_id.as_str())
        .and_then(|entry| {
            let face = if card.radiant { &entry.radiant } else { &entry.base };
            face.static_flags.clone()
        })
        .unwrap_or_default()
}

/// None for a Vanilla (§5.2, §6.3, R115); `scripts::script_of` composes a fused card's (SURFACE §6.6).
fn face_script_of(state: &GameState, card: &CardInstance) -> ScriptRef {
    crate::scripts::script_of(state, card)
}

/// None for a non-copier; a fused card is never one (R77).
fn copier_flags_of(card: &CardInstance) -> Option<StaticFlags> {
    if crate::catalog::fused_id_parts(None, &card.def_id).is_some() {
        return None;
    }
    Some(registry_flags_of(card)).filter(|flags| flags.copies_last_spell == Some(true))
}

/// Whether this card's running face sets `staticFlags.copiesLastSpell`.
pub fn copies_text(card: &CardInstance) -> bool {
    copier_flags_of(card).is_some()
}

/// R8850001: whether the definition is a copier's (Classic #57 Echo), either face.
pub fn copies_text_by_id(def_id: &str) -> bool {
    crate::scripts::registered_entry(def_id).is_some_and(|entry| {
        [&entry.base, &entry.radiant].into_iter().any(|face| {
            face.static_flags
                .as_ref()
                .is_some_and(|flags| flags.copies_last_spell == Some(true))
        })
    })
}

/// `null` is `Some(None)`, a record with a string `defId` the copy, anything else `None`.
fn record_from(raw: &Value) -> Option<Option<PlayRecord>> {
    if raw.is_null() {
        return Some(None);
    }
    let record = raw.as_object()?;
    let def_id = record.get("defId")?.as_str()?;
    Some(Some(PlayRecord {
        def_id: def_id.to_string(),
        radiant: record.get("radiant") == Some(&Value::Bool(true)),
    }))
}

fn fixed_copy_of(card: &CardInstance) -> Option<Option<PlayRecord>> {
    let raw = card.memory.get(COPIED_TEXT_KEY)?;
    record_from(raw)
}

/// R399, R546, R3048000: the copy fixed while played, else the last Spell, else the base face's
/// `staticFlags.copyFallback`; null for none.
pub fn copied_text_of(state: &GameState, card: &CardInstance) -> Option<PlayRecord> {
    let flags = copier_flags_of(card)?;
    if let Some(fixed) = fixed_copy_of(card) {
        return fixed;
    }
    state
        .last_spell
        .as_ref()
        .map(|last| PlayRecord {
            def_id: last.def_id.clone(),
            radiant: last.radiant,
        })
        .or_else(|| {
            flags.copy_fallback.map(|def_id| PlayRecord {
                def_id,
                radiant: false,
            })
        })
}

/// R546: `record` if fixed at play (§10.5 step 1), else the last Spell now.
pub fn fix_copied_text(state: &mut GameState, card_id: &str, record: Option<Option<PlayRecord>>) {
    let Some(card) = crate::state::find_instance(state, card_id) else {
        return;
    };
    if !copies_text(card) {
        return;
    }
    let copy = match record {
        None => copied_text_of(state, card),
        Some(given) => given,
    };
    let value = match copy {
        None => Value::Null,
        Some(copy) => json!({ "defId": copy.def_id, "radiant": copy.radiant }),
    };
    if let Some(card) = crate::state::find_instance_mut(state, card_id) {
        card.memory.insert(COPIED_TEXT_KEY.to_string(), value);
    }
}

/// R399, R546: a copier with a copy as its own instance under the copied definition and face, as every
/// declaration, target check, `preview` and `conditionMet` reads it; else itself.
pub fn text_face_of(state: &GameState, card: &CardInstance) -> CardInstance {
    match copied_text_of(state, card) {
        None => card.clone(),
        Some(copy) => CardInstance {
            def_id: copy.def_id,
            radiant: copy.radiant,
            ..card.clone()
        },
    }
}

/// The copied face's script, if any, else its own.
pub fn running_script_of(state: &GameState, card: &CardInstance) -> ScriptRef {
    match copied_text_of(state, card) {
        None => face_script_of(state, card),
        Some(copy) => crate::scripts::face_ref(state, &copy.def_id, copy.radiant),
    }
}

/// R546: the copied face's Echo X, added to the copier's own. R802: a larger computed Echo X wins, computed
/// on the copier under the copied face.
pub fn copied_echo(state: &GameState, card: &CardInstance) -> i32 {
    if copied_text_of(state, card).is_none() {
        return 0;
    }
    let script = running_script_of(state, card);
    let echo = script
        .static_flags
        .as_ref()
        .and_then(|flags| flags.echo)
        .unwrap_or(0);
    let face = text_face_of(state, card);
    let computed = script.echo_x.as_ref().map_or(0, |hook| {
        hook(HookArgs {
            state,
            self_: &face,
            radiant: face.radiant,
        })
    });
    echo.max(computed).max(0)
}

/// R547: whether the copied face casts on draw (§2.4).
pub fn copied_casts_on_draw(state: &GameState, card: &CardInstance) -> bool {
    if copied_text_of(state, card).is_none() {
        return false;
    }
    running_script_of(state, card)
        .static_flags
        .as_ref()
        .and_then(|flags| flags.cast_on_draw)
        == Some(true)
}

/// R545: whether a play chooses X for an X-cost copied Spell no `cost` hook fixes (§2.3, R43); the copier
/// pays its own price.
pub fn copied_chooses_x(state: &GameState, card: &CardInstance) -> bool {
    let Some(copy) = copied_text_of(state, card) else {
        return false;
    };
    if crate::catalog::def_of(Some(state), &copy.def_id).cost != CardCost::X {
        return false;
    }
    running_script_of(state, card).cost.is_none()
}
