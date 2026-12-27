//! "A number on a card" (docs/classic-sets.md B3.4, R386): what Degrade, Upgrade and Classic+ #41 KY's
//! Constant move: own cost (never X), attack and health (R2280000), numbered keyword values, declared numbers
//! (`params.rs`). R2657006: KY's Constant also reads Temporary counts and Plague Counters. Read here, moved
//! by `effects/tune.rs`; every read is pure, so scripts (`targetChecks` over `numbers_on`), `legal_actions`
//! and `view_for` agree.

use serde::{Deserialize, Serialize};

use crate::brittle_count::active_brittle_count;
use crate::effects::tune_live::{is_live, numbered_acts, param_acts, tune_zone_of};
use crate::layers::{card_keywords, has_stat_line, printed_keywords_of, stats_with_buffs, unit_view};
use crate::script::{ActivationUses, Log2Utility, Script};
use crate::state::{CardInstance, GameState};
use crate::wire::{AttackHealth, CardType, Keyword, KeywordKind, ParamBetter, PlayerId, Zone};

/// B3.4 rule 3: by tuning key (`tuning::tuned_count`).
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub enum NumberedKey {
    Armor,
    Lucky,
    #[serde(rename = "Spell Damage")]
    SpellDamage,
    Brittle,
    Echo,
    Activate,
    Tribute,
    /// R5236005: Durability X, more is better.
    Durability,
    /// R5236021: Unlucky X, less is better, tuned from 0.
    Unlucky,
    /// R5865000: Crit X, more is better.
    Crit,
}

impl NumberedKey {
    /// The literal, as wire and tuning key.
    pub fn as_str(self) -> &'static str {
        match self {
            NumberedKey::Armor => "Armor",
            NumberedKey::Lucky => "Lucky",
            NumberedKey::SpellDamage => "Spell Damage",
            NumberedKey::Brittle => "Brittle",
            NumberedKey::Echo => "Echo",
            NumberedKey::Activate => "Activate",
            NumberedKey::Tribute => "Tribute",
            NumberedKey::Durability => "Durability",
            NumberedKey::Unlucky => "Unlucky",
            NumberedKey::Crit => "Crit",
        }
    }
}

/// Which number on a card.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum NumberRef {
    Cost,
    Attack,
    Health,
    Keyword {
        key: NumberedKey,
    },
    Param {
        key: String,
    },
    /// R2657006: Temporary count (R2179001).
    Temporary,
    /// R2657006: Plague Counters (§6.3).
    Plague,
}

/// A `numbers_on` entry: `id` for prompts and continuations (`number_ref_id`), `label` shown, `value` now.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct NumberOnCard {
    pub id: String,
    #[serde(rename = "ref")]
    pub ref_: NumberRef,
    pub label: String,
    pub value: i32,
}

/// Value, better direction, and the printed value tuning steps from (`tuning::tuned_count`); null for an
/// in-force Brittle count (B3.3 rule 5).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct NumberedKeyword {
    pub key: NumberedKey,
    pub value: i32,
    pub better: ParamBetter,
    pub printed: Option<i32>,
}

/// `Keyword`-printed numbers, more being better, in `numbers_on` order (R5236005: Durability's X); Unlucky
/// apart (`unlucky_entry`).
const PRINTED_NUMBERED: &[(NumberedKey, KeywordKind)] = &[
    (NumberedKey::Armor, KeywordKind::Armor),
    (NumberedKey::Lucky, KeywordKind::Lucky),
    (NumberedKey::SpellDamage, KeywordKind::SpellDamage),
    (NumberedKey::Durability, KeywordKind::Durability),
    (NumberedKey::Crit, KeywordKind::Crit),
];

/// Stats read through all five layers (§10.4) here: the unit row, or a Unit's backrow zone (R1081000).
fn in_unit_row(state: &GameState, card: &CardInstance) -> bool {
    crate::zones::in_units_row_or_standing(state, card)
}

/// R65, B3.4 rule 3: `costOverride` or printed (an Embiggened version's own, R1181003, no premium, R4350000)
/// plus `costMod`, no discount: a Degrade changes the card, not a price. `None` for X.
pub fn own_cost(state: &GameState, card: &CardInstance) -> Option<i32> {
    if crate::mana::is_x_cost(state, card) {
        return None;
    }
    let base = match crate::mana::override_of(card) {
        Some(cost) => cost,
        None => crate::mana::printed_cost(state, card),
    };
    Some(base + card.cost_mod)
}

/// B3.4 rule 3: a Unit, or a card with stats (`layers::has_stat_line`, R2280000).
pub fn has_stats(state: &GameState, card: &CardInstance) -> bool {
    crate::faces::card_type_of(state, card) == CardType::Unit || has_stat_line(state, card)
}

/// B3.4 rule 6: attack and current health: all five layers in the unit row (§10.4), else layers 1 to 4
/// (§10.4, R243) less kept damage (an Animated card in its backrow, B3.1 rule 5).
pub fn current_stats(state: &GameState, card: &CardInstance) -> Option<AttackHealth> {
    if !has_stats(state, card) {
        return None;
    }
    if in_unit_row(state, card) {
        let view = unit_view(state, card);
        return Some(AttackHealth {
            attack: view.attack,
            health: view.health,
        });
    }
    let stats = stats_with_buffs(state, card);
    Some(AttackHealth {
        attack: stats.attack.max(0),
        health: stats.max_health - card.damage,
    })
}

/// B3.4 rule 3: the running face's Armor, Lucky and Spell Damage; Brittle (in force, else printed); declared
/// Echo, Activate and Tribute. A Vanilla has none (§6.3) but keeps a given Brittle count (B3.3 rule 5).
/// R6554000: Lucky and Unlucky as shown, less what cancelled off them; a Lucky cancelled to 0 is not listed.
pub fn numbered_keywords_on(state: &GameState, card: &CardInstance) -> Vec<NumberedKeyword> {
    let mut out: Vec<NumberedKeyword> = Vec::new();
    let (off_lucky, _) = crate::luck::face_offsets(card);
    let add = |out: &mut Vec<NumberedKeyword>, key: NumberedKey, printed: i32, better: ParamBetter| {
        if printed > 0 {
            let tuned = crate::tuning::tuned_count(card, key.as_str(), printed);
            let value = if key == NumberedKey::Lucky {
                crate::luck::shown(tuned, off_lucky)
            } else {
                tuned
            };
            if value <= 0 {
                return;
            }
            out.push(NumberedKeyword {
                key,
                value,
                better,
                printed: Some(printed),
            });
        }
    };
    let removed: Vec<KeywordKind> = card
        .tuning
        .as_ref()
        .and_then(|tuning| tuning.remove_keywords.clone())
        .unwrap_or_default();
    let keywords: Vec<Keyword> = if card.vanilla {
        Vec::new()
    } else {
        printed_keywords_of(state, card)
    };
    for &(key, kind) in PRINTED_NUMBERED {
        if !removed.contains(&kind) {
            add(
                &mut out,
                key,
                crate::tuning::numbered_sum(&keywords, kind).unwrap_or(0),
                ParamBetter::Up,
            );
        }
    }
    match active_brittle_count(card) {
        Some(count) => {
            if count > 0 {
                out.push(NumberedKeyword {
                    key: NumberedKey::Brittle,
                    value: count,
                    better: ParamBetter::Up,
                    printed: None,
                });
            }
        }
        None => add(
            &mut out,
            NumberedKey::Brittle,
            crate::tuning::numbered_sum(&keywords, KeywordKind::Brittle).unwrap_or(0),
            ParamBetter::Up,
        ),
    }
    let script = crate::scripts::script_of(state, card);
    let flags = script.flags();
    add(
        &mut out,
        NumberedKey::Echo,
        flags.echo.unwrap_or(0),
        ParamBetter::Up,
    );
    if let Some(entry) = unlucky_entry(state, card, &keywords, &removed) {
        out.push(entry);
    }
    add(
        &mut out,
        NumberedKey::Activate,
        activate_uses(&script).unwrap_or(0),
        ParamBetter::Up,
    );
    add(
        &mut out,
        NumberedKey::Tribute,
        crate::play_choices::tribute_set_on(card).unwrap_or(flags.tribute.unwrap_or(0)),
        ParamBetter::Down,
    );
    out
}

/// R5236021: printed Unlucky plus tuning steps from 0 (`tuning::unlucky_of`), listed while printed or the
/// card rolls luck (`catalog::is_luck_based`), so a Nerf may add it. R6554000: less what cancelled off it.
fn unlucky_entry(
    state: &GameState,
    card: &CardInstance,
    keywords: &[Keyword],
    removed: &[KeywordKind],
) -> Option<NumberedKeyword> {
    let printed = if removed.contains(&KeywordKind::Unlucky) {
        0
    } else {
        crate::tuning::numbered_sum(keywords, KeywordKind::Unlucky).unwrap_or(0)
    };
    let def = crate::catalog::def_of(Some(state), &card.def_id);
    if printed <= 0 && (card.vanilla || !crate::catalog::is_luck_based(def)) {
        return None;
    }
    Some(NumberedKeyword {
        key: NumberedKey::Unlucky,
        value: crate::luck::shown(
            crate::tuning::unlucky_of(card, printed),
            crate::luck::face_offsets(card).1,
        ),
        better: ParamBetter::Down,
        printed: Some(printed),
    })
}

/// B3.2 rule 9, B3.4: the first numbered Activate's printed N ("Activate" is 1; Activate ♾️ has none).
fn activate_uses(script: &Script) -> Option<i32> {
    script.activations.iter().find_map(|ability| match ability.uses {
        ActivationUses::Count(uses) if uses > 0 => Some(uses),
        _ => None,
    })
}

/// A `NumberRef` as a prompt option or continuation datum.
pub fn number_ref_id(ref_: &NumberRef) -> String {
    match ref_ {
        NumberRef::Keyword { key } => format!("keyword:{}", key.as_str()),
        NumberRef::Param { key } => format!("param:{key}"),
        NumberRef::Cost => "cost".to_string(),
        NumberRef::Attack => "attack".to_string(),
        NumberRef::Health => "health".to_string(),
        NumberRef::Temporary => "temporary".to_string(),
        NumberRef::Plague => "plague".to_string(),
    }
}

const NUMBERED_KEYS: &[NumberedKey] = &[
    NumberedKey::Armor,
    NumberedKey::Lucky,
    NumberedKey::SpellDamage,
    NumberedKey::Brittle,
    NumberedKey::Echo,
    NumberedKey::Activate,
    NumberedKey::Tribute,
    NumberedKey::Durability,
    NumberedKey::Unlucky,
    NumberedKey::Crit,
];

/// The inverse of `number_ref_id`.
pub fn parse_number_ref(id: &str) -> Option<NumberRef> {
    match id {
        "cost" => return Some(NumberRef::Cost),
        "attack" => return Some(NumberRef::Attack),
        "health" => return Some(NumberRef::Health),
        "temporary" => return Some(NumberRef::Temporary),
        "plague" => return Some(NumberRef::Plague),
        _ => {}
    }
    if let Some(key) = id.strip_prefix("keyword:") {
        return NUMBERED_KEYS
            .iter()
            .find(|known| known.as_str() == key)
            .map(|&key| NumberRef::Keyword { key });
    }
    if let Some(key) = id.strip_prefix("param:") {
        return if key.is_empty() {
            None
        } else {
            Some(NumberRef::Param { key: key.to_string() })
        };
    }
    None
}

/// `numberChanged.key`: the stat, keyword or param key.
pub fn number_key(ref_: &NumberRef) -> String {
    match ref_ {
        NumberRef::Keyword { key } => key.as_str().to_string(),
        NumberRef::Param { key } => key.clone(),
        NumberRef::Cost => "cost".to_string(),
        NumberRef::Attack => "attack".to_string(),
        NumberRef::Health => "health".to_string(),
        NumberRef::Temporary => "temporary".to_string(),
        NumberRef::Plague => "plague".to_string(),
    }
}

/// B3.4, Classic+ #41 KY's Constant: cost, attack, health, numbered keywords, declared numbers in reach
/// (`params::param_in_reach`: R749, R1431, R1430), then R2657006's Temporary count and Plague Counters.
/// Immutable: none (B3.4 rule 2).
pub fn numbers_on(state: &GameState, card: &CardInstance) -> Vec<NumberOnCard> {
    let keywords = if in_unit_row(state, card) {
        unit_view(state, card).keywords
    } else {
        card_keywords(state, card)
    };
    if crate::layers::immutable_by(state, card, &keywords) {
        return Vec::new();
    }
    let mut out: Vec<NumberOnCard> = Vec::new();
    let add = |out: &mut Vec<NumberOnCard>, ref_: NumberRef, label: String, value: i32| {
        out.push(NumberOnCard {
            id: number_ref_id(&ref_),
            ref_,
            label,
            value,
        });
    };
    if let Some(cost) = own_cost(state, card) {
        add(&mut out, NumberRef::Cost, "Cost".to_string(), cost);
    }
    if let Some(stats) = current_stats(state, card) {
        add(&mut out, NumberRef::Attack, "Attack".to_string(), stats.attack);
        add(&mut out, NumberRef::Health, "Health".to_string(), stats.health);
    }
    for entry in numbered_keywords_on(state, card) {
        // R5236021: zero Unlucky is only for a Nerf's X row to add.
        if entry.key == NumberedKey::Unlucky && entry.value <= 0 {
            continue;
        }
        add(
            &mut out,
            NumberRef::Keyword { key: entry.key },
            entry.key.as_str().to_string(),
            entry.value,
        );
    }
    for param in crate::params::params_of(state, &card.def_id).iter() {
        // R749, R1431: unprinted is not on it; R1430: nor is an absent power's.
        if !crate::params::param_in_reach(state, card, param) {
            continue;
        }
        // A word, never a raw `{key}` placeholder.
        let value = crate::params::param_value(state, Some(card), &param.key, Default::default());
        add(
            &mut out,
            NumberRef::Param {
                key: param.key.clone(),
            },
            param.key.clone(),
            value,
        );
    }
    // R2657006: Temporary count (R2179001), Plague Counters.
    if let Some(count) = crate::temporary::temporary_number(&keywords) {
        add(&mut out, NumberRef::Temporary, "Temporary".to_string(), count);
    }
    let plague = crate::plague::plague_on(card);
    if plague > 0 {
        add(&mut out, NumberRef::Plague, "Plague Counters".to_string(), plague);
    }
    out
}

/// R8854002: `numbers_on` a set to `value` would change: live where the card is (R3888000), and not already
/// what the set comes to within the number's bounds.
pub fn settable_numbers(state: &GameState, card: &CardInstance, value: i32) -> Vec<NumberOnCard> {
    let Some(zone) = tune_zone_of(state, card) else {
        return Vec::new();
    };
    let lands = |entry: &NumberOnCard| match &entry.ref_ {
        NumberRef::Param { key } => crate::params::param_decl_of(state, &card.def_id, key)
            .filter(|param| is_live(state, card, zone, param_acts(state, card, param)))
            .map(|_| {
                let mut after = card.clone();
                crate::params::set_param(&mut after, key, value);
                crate::params::param_value(state, Some(&after), key, Default::default())
            }),
        NumberRef::Keyword { key } => is_live(state, card, zone, numbered_acts(*key)).then_some(value),
        _ => Some(value),
    };
    numbers_on(state, card)
        .into_iter()
        .filter(|entry| lands(entry).is_some_and(|after| after != entry.value))
        .collect()
}

/// `ref_`'s number now, if any.
pub fn number_on(state: &GameState, card: &CardInstance, ref_: &NumberRef) -> Option<i32> {
    let id = number_ref_id(ref_);
    numbers_on(state, card)
        .into_iter()
        .find(|entry| entry.id == id)
        .map(|entry| entry.value)
}

// R5237011, R5237012: FvH #92's "log 2 utility"

/// R5237011: "log 2 utility": bit length, ⌊log₂N⌋ + 1 (2 and 3 are 2, 9999 is 14); 0 and below unchanged.
pub fn log2_utility(n: i32) -> i32 {
    if n <= 0 {
        return n;
    }
    // `n` is positive, so its bit length is at most 31 and the cast is exact.
    (u32::BITS - n.unsigned_abs().leading_zeros()) as i32
}

/// R5237011, R5237012: acting "log 2 utility" sources (`StaticFlags.log2_utility`) and controllers, found as
/// the layers' auras. By reference: every unit read walks it.
pub fn log2_utility_acting(state: &GameState) -> Vec<(PlayerId, Log2Utility)> {
    let mut acting: Vec<(PlayerId, Log2Utility)> = Vec::new();
    for source in crate::layers::aura_sources_with(state, crate::texts::Feature::log2_utility) {
        if source.vanilla {
            continue;
        }
        let mode = log2_utility_in(&crate::scripts::script_of(state, source));
        if let Some(mode) = mode {
            acting.push((source.controller, mode));
        }
    }
    acting
}

/// The mode a text's flag names.
pub(crate) fn log2_utility_in(script: &Script) -> Option<Log2Utility> {
    script.static_flags.as_ref().and_then(|flags| flags.log2_utility)
}

/// R5237011, R5237012: counts this card's Attack and max Health: on the field, under `All` or the other
/// player's `Helpful`. Never twice.
pub fn log2_utility_reaches_stats(state: &GameState, card: &CardInstance) -> bool {
    // The zone first: a card off the field walks no board.
    matches!(card.zone, Zone::Field { .. }) && log2_utility_counts_stats(&log2_utility_acting(state), card)
}

/// `log2_utility_reaches_stats` with the acting texts already found, as `layers::board_auras` finds them.
pub(crate) fn log2_utility_counts_stats(acting: &[(PlayerId, Log2Utility)], card: &CardInstance) -> bool {
    matches!(card.zone, Zone::Field { .. })
        && acting
            .iter()
            .any(|(controller, mode)| *mode == Log2Utility::All || *controller != card.controller)
}

/// R5237011, R5237012: counts its own cost: `All`, or its controller's `Helpful`. The caller skips X.
pub fn log2_utility_reaches_cost(state: &GameState, card: &CardInstance) -> bool {
    log2_utility_acting(state)
        .into_iter()
        .any(|(controller, mode)| mode == Log2Utility::All || controller == card.controller)
}
