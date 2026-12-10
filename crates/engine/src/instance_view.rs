//! A card view's instance data (docs/classic-sets.md B2.7, B3.3, B3.4, B5 E38, E39; R243): its own type,
//! Brittle count, declared numbers, tuning, enchantments and a hand card's gained keywords.
//!
//! `view_for` builds card views only for a card the viewer may read, so none of this reaches a player who may
//! not (R351, R311). Every key is absent when it has nothing to say.

use indexmap::IndexMap;
use serde::{Deserialize, Serialize};

use crate::state::{CardInstance, GameState};
use crate::wire::{CardType, Enchantment, Keyword, Tag, Tuning, keyword_key};

/// The instance-data keys of a card view. Serializes as those keys of `CardView` do.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[serde(rename_all = "camelCase")]
pub struct InstanceData {
    #[serde(rename = "type", default, skip_serializing_if = "Option::is_none")]
    pub type_: Option<CardType>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub brittle: Option<i32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub params: Option<IndexMap<String, i32>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tuning: Option<Tuning>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub enchantments: Option<Vec<Enchantment>>,
    /// MD-B15, R923: the tags where they differ from the definition's; a granted tag is the card's, as CN is
    /// (R1176000).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tags: Option<Vec<Tag>>,
}

/// The instance-data keys of a card view (this file's header).
pub fn instance_data_view(state: &GameState, card: &CardInstance) -> InstanceData {
    let mut out = InstanceData::default();
    // B2.7: the type, where the running face's differs (Blood Moon's Radiant).
    let type_ = crate::faces::card_type_of(state, card);
    if type_ != crate::catalog::def_of(Some(state), &card.def_id).type_ {
        out.type_ = Some(type_);
    }
    // MD-B15, R923, R1176000: the tags where they differ from the definition's.
    let tags = crate::query::tags_of(state, card);
    if tags != crate::catalog::def_of(Some(state), &card.def_id).tags {
        out.tags = Some(tags);
    }
    // B3.3 rule 6: public on the field, the owner's in a hand.
    let brittle = crate::brittle_count::active_brittle_count(card);
    if let Some(brittle) = brittle {
        out.brittle = Some(brittle);
    }
    // B3.4 rule 5, R386: the numbers for the face's `{key}`s.
    let params = crate::params::params_view(state, card);
    if let Some(params) = params {
        out.params = Some(params);
    }
    // B3.4 rule 7: for the client's Degrade and Upgrade marks.
    let tuning = if crate::tuning::is_tuned(card) {
        card.tuning.clone()
    } else {
        None
    };
    if let Some(tuning) = tuning {
        out.tuning = Some(tuning);
    }
    // E39: the enchantments, if any.
    let enchantments: &[Enchantment] = card.enchantments.as_deref().unwrap_or(&[]);
    if !enchantments.is_empty() {
        out.enchantments = Some(enchantments.to_vec());
    }
    out
}

fn same_keywords(a: &[Keyword], b: &[Keyword]) -> bool {
    // SURFACE §4.4.1: a plain sort of the keys.
    let key = |list: &[Keyword]| -> String {
        let mut keys: Vec<String> = list.iter().map(keyword_key).collect();
        keys.sort();
        keys.join("|")
    };
    key(a) == key(b)
}

/// B5 E38, R243: a hand card's keywords as it will carry them onto the field, only where they differ from its
/// face's printed ones. R5236031: a Durability shows its count left.
pub fn hand_keywords_view(state: &GameState, card: &CardInstance) -> Option<Vec<Keyword>> {
    let now: Vec<Keyword> =
        crate::subsystems::activate::with_durability_left(&crate::layers::card_keywords(state, card), card);
    let face = crate::faces::running_face(state, card);
    if same_keywords(&now, &face.keywords) {
        None
    } else {
        Some(now)
    }
}

/// R5236031: a face-up backrow card's keywords where it has Durability, whose count left no definition
/// prints.
pub fn durability_keywords_view(state: &GameState, card: &CardInstance) -> Option<Vec<Keyword>> {
    let now = crate::layers::card_keywords(state, card);
    crate::tuning::numbered_sum(&now, crate::wire::KeywordKind::Durability)?;
    Some(crate::subsystems::activate::with_durability_left(&now, card))
}
