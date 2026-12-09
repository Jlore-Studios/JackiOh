//! Copy a Unit's text (R1850000; Stinkyscape #20 Tnack Trav): a `{ defId, radiant }` record in the copier's
//! memory (`effects::copy_text`), ended by R78. Text readers (`scripts::script_of`,
//! `layers::printed_keywords_of`, `triggers`, …) ask `text_def_of`; `layers::face_of` and the Radiant flag
//! stay the copier's own.

use serde_json::Value;

use crate::state::{CardInstance, PlayRecord};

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

/// R6216002: the record's `overloadKey`, the number of the card's own definition it Overloads by as it
/// resolves running gained text (`effects::mana::pay_gained_overload`).
pub const OVERLOAD_KEY: &str = "overloadKey";

/// R6216002: the Overload key of the text the card gained (R4440006), if its record names one.
pub fn gained_overload_key(card: &CardInstance) -> Option<&str> {
    card.memory
        .get(UNIT_TEXT_KEY)?
        .as_object()?
        .get(OVERLOAD_KEY)?
        .as_str()
}

/// R1850000: the def and face whose text the card runs (borrowed: layers ask on every read).
pub fn text_def_of(card: &CardInstance) -> (&str, bool) {
    if !card.memory.is_empty()
        && let Some(record) = card.memory.get(UNIT_TEXT_KEY).and_then(Value::as_object)
        && let Some(def_id) = record.get("defId").and_then(Value::as_str)
    {
        return (
            def_id,
            record.get("radiant").and_then(Value::as_bool) == Some(true),
        );
    }
    (card.def_id.as_str(), card.radiant)
}
