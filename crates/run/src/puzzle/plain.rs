//! §17.4, R8445000: the plain cards, whose whole effect the solver's bound (`bound.rs`) and the tight deals
//! (`tight.rs`) can state as numbers.

use jackioh_engine::catalog::{is_x_cost_card, query_cost};
use jackioh_engine::scripts::face_ref;
use jackioh_engine::state::GameState;
use jackioh_engine::wire::{CardDef, CardType, KeywordKind};

use crate::config::{SOLVER_PLAIN_ENEMY_KEYWORDS, SOLVER_PLAIN_SPELL_KEYWORDS, SOLVER_PLAIN_UNIT_KEYWORDS};

const DEATH: &str = "death:";
const CRY: &str = "cry:";
const HURT: &str = "whenever this takes damage";
const WORTH: &str = "worth ";

/// R8445000: what a plain spell does to its one target.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum PlainSpell {
    Damage {
        n: i32,
        hero: bool,
        pierce: bool,
        lifesteal: bool,
    },
    Destroy,
    Buff {
        attack: i32,
        health: i32,
    },
    Set {
        attack: i32,
        health: i32,
    },
    Double,
    Heal {
        n: i32,
    },
    /// R8363005: mana this turn (PB #4 Mana Key); it has no target.
    Mana {
        n: i32,
    },
}

/// Whether `word` is `keyword`, alone or with its number ("armor 1").
fn names(word: &str, keyword: &str) -> bool {
    word.strip_prefix(keyword)
        .is_some_and(|rest| rest.is_empty() || rest.trim().parse::<i32>().is_ok())
}

/// A base face's text with its numbers written in, lowercased, cut into sentences, its keyword line dropped.
fn sentences(def: &CardDef) -> Vec<String> {
    let mut text = def.base.text.to_lowercase();
    for param in def.params.iter().flatten() {
        text = text.replace(
            &format!("{{{}}}", param.key.to_lowercase()),
            &param.base.to_string(),
        );
    }
    let keywords: Vec<String> = def
        .base
        .keywords
        .iter()
        .map(|keyword| keyword.kind().as_str().to_lowercase())
        .collect();
    text.split('\n')
        .flat_map(|line| line.split(". "))
        .map(|sentence| sentence.trim().trim_end_matches('.').to_string())
        .filter(|sentence| {
            !sentence.is_empty()
                && !sentence
                    .split(", ")
                    .all(|word| keywords.iter().any(|keyword| names(word, keyword)))
        })
        .collect()
}

/// R9689004: whether a Unit that stands on a puzzle's board has no text there that never does anything: none past
/// its keywords, or what it does as it dies or is hurt, beside no more than what it is worth as Tribute.
pub(super) fn acts_where_it_stands(def: &CardDef) -> bool {
    let sentences = sentences(def);
    let starts = |word: &'static str| move |sentence: &&String| sentence.starts_with(word);
    let acts = sentences.iter().filter(starts(DEATH)).count() + sentences.iter().filter(starts(HURT)).count();
    let worth = sentences.iter().filter(starts(WORTH)).count();
    sentences.is_empty() || (acts > 0 && acts + worth == sentences.len())
}

/// R9689004: whether a Unit in hand has none that never does: none past its keywords, or a Cry or a Death.
pub(super) fn acts_when_played(def: &CardDef) -> bool {
    let sentences = sentences(def);
    sentences.is_empty()
        || sentences
            .iter()
            .any(|sentence| sentence.starts_with(CRY) || sentence.starts_with(DEATH))
}

fn quiet(state: &GameState, def: &CardDef) -> bool {
    face_ref(state, &def.id, false).is_quiet()
}

fn fixed_cost(def: &CardDef) -> bool {
    !is_x_cost_card(def) && serde_json::to_value(def.cost).is_ok_and(|cost| cost.is_number())
}

fn pair(text: &str) -> Option<(i32, i32)> {
    let (attack, health) = text.split_once('/')?;
    Some((attack.parse().ok()?, health.parse().ok()?))
}

/// R8445000: `def` as a plain spell: a quiet Spell of a fixed cost and keywords the bound reads, its text one
/// of the sentences below beside "Exile this" and an Overload, which this turn never feels.
pub(super) fn plain_spell(state: &GameState, def: &CardDef) -> Option<PlainSpell> {
    let keywords_read = def
        .base
        .keywords
        .iter()
        .all(|keyword| SOLVER_PLAIN_SPELL_KEYWORDS.contains(&keyword.kind()));
    if def.type_ != CardType::Spell || !fixed_cost(def) || !keywords_read || !quiet(state, def) {
        return None;
    }
    let said: Vec<String> = sentences(def)
        .into_iter()
        .filter(|sentence| sentence != "exile this" && !sentence.starts_with("overload ("))
        .collect();
    let [said] = said.as_slice() else {
        return None;
    };
    let has = |kind: KeywordKind| def.base.keywords.iter().any(|keyword| keyword.kind() == kind);
    if let Some(rest) = said.strip_prefix("deal ") {
        let (n, hero) = match rest.strip_suffix(" damage to a unit") {
            Some(n) => (n, false),
            None => (rest.strip_suffix(" damage")?, true),
        };
        return Some(PlainSpell::Damage {
            n: n.parse().ok()?,
            hero,
            pierce: has(KeywordKind::Pierce),
            lifesteal: has(KeywordKind::Lifesteal),
        });
    }
    if let Some(rest) = said.strip_prefix("give a unit +") {
        let (attack, health) = pair(&rest.replace('+', ""))?;
        return Some(PlainSpell::Buff { attack, health });
    }
    if let Some(rest) = said.strip_prefix("set a unit's attack and health to ") {
        let (attack, health) = pair(rest)?;
        return Some(PlainSpell::Set { attack, health });
    }
    if let Some(n) = said.strip_prefix("heal a target ") {
        return Some(PlainSpell::Heal { n: n.parse().ok()? });
    }
    if let Some(rest) = said.strip_prefix("gain ") {
        let n = rest.strip_suffix(" mana this turn")?;
        return Some(PlainSpell::Mana { n: n.parse().ok()? });
    }
    match said.as_str() {
        "destroy a unit" => Some(PlainSpell::Destroy),
        "double a friendly unit's attack and health" => Some(PlainSpell::Double),
        _ => None,
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Seat {
    Solver,
    Enemy,
}

/// R8445000: a Unit that, standing on `seat`'s field, does only what its Attack, its Health and keywords the
/// bound reads do; its Cry, which only a play fires, may be anything.
pub(super) fn plain_unit(state: &GameState, def: &CardDef, seat: Seat) -> bool {
    def.type_ == CardType::Unit
        && def.base.attack.is_some()
        && def.base.health.is_some()
        && def.base.keywords.iter().all(|keyword| {
            SOLVER_PLAIN_UNIT_KEYWORDS.contains(&keyword.kind())
                || (seat == Seat::Enemy && SOLVER_PLAIN_ENEMY_KEYWORDS.contains(&keyword.kind()))
        })
        && quiet(state, def)
}

/// R8445000: a plain Unit that may also be played: no Cry, no word past its keyword line, a fixed cost, and no
/// Stack, which would bury a Unit.
pub(super) fn plain_play(state: &GameState, def: &CardDef) -> bool {
    plain_unit(state, def, Seat::Solver)
        && fixed_cost(def)
        && sentences(def).is_empty()
        && face_ref(state, &def.id, false).cry.is_none()
        && def
            .base
            .keywords
            .iter()
            .all(|keyword| keyword.kind() != KeywordKind::Stack)
}

/// R8364006: a Unit that does nothing but win the game for its controller as it dies (PB #16 The Puzzle Box).
pub(super) fn wins_dying(def: &CardDef) -> bool {
    def.type_ == CardType::Unit
        && def.base.health.is_some()
        && sentences(def) == ["death: you win the game"]
        && def
            .base
            .keywords
            .iter()
            .all(|keyword| SOLVER_PLAIN_UNIT_KEYWORDS.contains(&keyword.kind()))
}

/// R8445000: a card that stays in the hand all turn: it costs more than `mana`, and nothing it holds makes it
/// cheaper, acts from the hand or leaves it unplayed.
pub(super) fn never_played(state: &GameState, def: &CardDef, mana: i32) -> bool {
    let leaves = [KeywordKind::Tradable, KeywordKind::Disenchant];
    fixed_cost(def)
        && query_cost(def) > mana
        && quiet(state, def)
        && !def
            .base
            .keywords
            .iter()
            .any(|keyword| leaves.contains(&keyword.kind()))
}
