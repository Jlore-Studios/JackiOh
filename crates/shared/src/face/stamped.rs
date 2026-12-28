//! R5865303: a card made with numbers printed on it (`CardView.stamped`) words them on its face. The catalog
//! prints the card's words with no `{key}`s (an unstamped one, made some other way, keeps them), so a card
//! that words its stamp has a row here: its templates per face and language, which `stamped_def` puts in the
//! definition as its text and its numbers as `params`, so the face's own `{key}` filling and Radiant marks
//! (R277) work as for any card, a Spell's damage among them raised by Spell Damage as any Spell's is
//! (R8393000). Nothing here is a rule (CLAUDE.md rule 7): the numbers are the engine's.

use indexmap::IndexMap;
use jackioh_engine::wire::{CardDef, Param, ParamBetter};

use super::language::Tongue;

use crate::config::SECOND_JOLT_RADIANT_TIMES;

/// One face's words in one language: the cost line (`{cost}` filled) and the one it has with no cost stamped,
/// the effect, and what joins them.
struct Template {
    costs: &'static str,
    costs_unstamped: &'static str,
    effect: &'static str,
    join: &'static str,
}

struct Row {
    def_id: &'static str,
    /// The stamp's names this card words, in the order its templates read them.
    keys: &'static [&'static str],
    /// The names its Radiant face prints multiplied, and by how much.
    radiant_scaled: &'static [&'static str],
    radiant_times: i32,
    /// The names its script raises by Spell Damage as it deals them (R8393000): the face adds the raise.
    spell_damage: &'static [&'static str],
    english: Template,
    chinese: Template,
}

/// VG #62.1 Second Jolt (R5865904): both faces word the same; the Radiant one's numbers are doubled.
const SECOND_JOLT: Row = Row {
    def_id: "vainglorious-062-1",
    keys: &["cost", "damage", "heal"],
    radiant_scaled: &["damage", "heal"],
    radiant_times: SECOND_JOLT_RADIANT_TIMES,
    spell_damage: &["damage"],
    english: Template {
        costs: "Costs ({cost}).",
        costs_unstamped: "Costs its Unit's Cost.",
        effect: "Deal {damage} damage and heal your hero by {heal}.",
        join: " ",
    },
    chinese: Template {
        costs: "法力值消耗为({cost})。",
        costs_unstamped: "法力值消耗与其单位相同。",
        effect: "造成{damage}点伤害，并为你的英雄恢复{heal}点生命值。",
        join: "",
    },
};

const ROWS: &[Row] = &[SECOND_JOLT];

fn text_of(template: &Template, costed: bool) -> String {
    let costs = if costed {
        template.costs
    } else {
        template.costs_unstamped
    };
    [costs, template.effect].join(template.join)
}

/// R9599000: every English sentence a stamp words, which a language may hold.
pub fn stamped_sentences() -> Vec<String> {
    ROWS.iter()
        .flat_map(|row| [true, false].map(|costed| text_of(&row.english, costed)))
        .collect()
}

/// R9596000: in a `Language`, the whole sentence's entry; `None` without one.
fn text_in(row: &Row, costed: bool, tongue: Tongue<'_>) -> Option<String> {
    match tongue {
        Tongue::English => Some(text_of(&row.english, costed)),
        Tongue::Chinese => Some(text_of(&row.chinese, costed)),
        Tongue::Other(own) => own.sentence(&text_of(&row.english, costed)).map(str::to_string),
    }
}

/// Whether a card's stamp has words in `tongue`; `None` for a card its stamp words nothing on.
pub(crate) fn stamp_words(
    def: &CardDef,
    stamp: Option<&IndexMap<String, i32>>,
    tongue: Tongue<'_>,
) -> Option<bool> {
    let row = ROWS.iter().find(|row| row.def_id == def.id)?;
    let stamp = stamp.filter(|stamp| row.keys.iter().any(|key| stamp.contains_key(*key)))?;
    Some(text_in(row, stamp.contains_key("cost"), tongue).is_some())
}

/// `def` as its stamp words it, in `tongue`'s words: both faces' texts the row's, and the stamped numbers
/// its `params` (a name the stamp lacks is 0, as the script reads it). `def` as given for a card with no row,
/// and for a stamp that holds none of the row's numbers.
pub(crate) fn stamped_def(
    def: CardDef,
    stamp: Option<&IndexMap<String, i32>>,
    tongue: Tongue<'_>,
) -> CardDef {
    let Some(row) = ROWS.iter().find(|row| row.def_id == def.id) else {
        return def;
    };
    let Some(stamp) = stamp.filter(|stamp| row.keys.iter().any(|key| stamp.contains_key(*key))) else {
        return def;
    };
    let costed = stamp.contains_key("cost");
    let mut out = def;
    out.spell_damage = Some(
        row.spell_damage
            .iter()
            .filter(|key| stamp.get(**key).is_some_and(|number| *number > 0))
            .map(|key| (*key).to_string())
            .collect(),
    );
    out.base.text = text_in(row, costed, tongue).unwrap_or_else(|| text_of(&row.english, costed));
    out.radiant.text = out.base.text.clone();
    out.params = Some(
        row.keys
            .iter()
            .filter(|key| **key != "cost" || costed)
            .map(|key| {
                let base = stamp.get(*key).copied().unwrap_or(0);
                let times = if row.radiant_scaled.contains(key) {
                    row.radiant_times
                } else {
                    1
                };
                Param {
                    key: (*key).to_string(),
                    base,
                    radiant: base * times,
                    better: ParamBetter::Up,
                    step: None,
                    min: None,
                    max: None,
                    tuned_on: None,
                    power: None,
                    read: None,
                    read_on: None,
                }
            })
            .collect(),
    );
    out
}
