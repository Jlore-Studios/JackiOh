//! Copy a Unit's text (R1850000; Stinkyscape #20 Tnack Trav): a `{ defId, radiant }` record in the copier's
//! memory (`effects::copy_text`), ended by R78. Text readers (`scripts::script_of`,
//! `layers::printed_keywords_of`, `triggers`, …) ask `text_def_of`; `layers::face_of` and the Radiant flag
//! stay the copier's own.

use serde_json::Value;

use crate::state::{CardInstance, GameState, PlayRecord};

/// R1850000: memory key.
pub const UNIT_TEXT_KEY: &str = "__unitText";

/// R1850000: the copied text, if any.
pub fn unit_text_of(card: &CardInstance) -> Option<PlayRecord> {
    card.memory.get(UNIT_TEXT_KEY)?;
    let (def_id, radiant) = text_def_of(card);
    Some(PlayRecord {
        def_id: def_id.to_string(),
        radiant,
    })
}

/// R7600000: the parts of the card's gained text, each on its face: a minted fusion's ingredients (a
/// Smoothie's Fruits, Radiant as R469 forced them), else the record alone.
pub fn gained_parts(state: &GameState, card: &CardInstance) -> Option<Vec<PlayRecord>> {
    let gained = unit_text_of(card)?;
    let Some(specs) = crate::subsystems::fuse::fused_ingredient_specs(state, &gained.def_id) else {
        return Some(vec![gained]);
    };
    Some(
        specs
            .into_iter()
            .map(|spec| PlayRecord {
                def_id: spec.def_id,
                radiant: gained.radiant || spec.radiant == Some(true),
            })
            .collect(),
    )
}

/// R6216002: the gained text's Overload key.
pub const OVERLOAD_KEY: &str = "overloadKey";

/// R6216002: the card's gained text's Overload key, if any.
pub fn gained_overload_key(card: &CardInstance) -> Option<&str> {
    card.memory
        .get(UNIT_TEXT_KEY)?
        .as_object()?
        .get(OVERLOAD_KEY)?
        .as_str()
}

/// R1850000: the def and face whose text the card runs (borrowed: layers ask on every read).
pub fn text_def_of(card: &CardInstance) -> (&str, bool) {
    text_copied_by(card).unwrap_or((card.def_id.as_str(), card.radiant))
}

/// R1850000: the def and face of the text the card copied, if any.
pub(crate) fn text_copied_by(card: &CardInstance) -> Option<(&str, bool)> {
    if card.memory.is_empty() {
        return None;
    }
    let record = crate::state::memory_of(card, UNIT_TEXT_KEY)?.as_object()?;
    let def_id = record.get("defId")?.as_str()?;
    Some((
        def_id,
        record.get("radiant").and_then(Value::as_bool) == Some(true),
    ))
}
