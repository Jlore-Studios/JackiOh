//! R6554000: Lucky and Unlucky cancel as +1/+1 and -1/-1 counters do (MTG CR 704.5q): the smaller comes off
//! both, for good. Settled in order: a face printing both (`net_print`); the tuned face against itself
//! (`Tuning.luckCancelled`, kept as tuning is, R78, R386); given keywords against each other, then the face
//! (`givenLuckCancelled`, gone with them, R215). Pure: no rng.

use indexmap::IndexMap;

use crate::state::{CardInstance, GameState, every_instance, find_instance, find_instance_mut};
use crate::tuning::numbered_sum;
use crate::wire::{Keyword, KeywordKind};

/// The two kinds that cancel.
const LUCKY: KeywordKind = KeywordKind::Lucky;
const UNLUCKY: KeywordKind = KeywordKind::Unlucky;

/// An amount off each of Lucky and Unlucky.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Pair {
    lucky: i32,
    unlucky: i32,
}

impl Pair {
    fn of(record: Option<&IndexMap<String, i32>>) -> Pair {
        let read = |kind: KeywordKind| {
            record
                .and_then(|map| map.get(kind.as_str()))
                .copied()
                .unwrap_or(0)
                .max(0)
        };
        Pair {
            lucky: read(LUCKY),
            unlucky: read(UNLUCKY),
        }
    }

    /// As stored: absent when nothing came off, each kind only when above 0 (§9.3: hashes as never set).
    fn record(self) -> Option<IndexMap<String, i32>> {
        let mut map: IndexMap<String, i32> = IndexMap::new();
        if self.lucky > 0 {
            map.insert(LUCKY.as_str().to_string(), self.lucky);
        }
        if self.unlucky > 0 {
            map.insert(UNLUCKY.as_str().to_string(), self.unlucky);
        }
        if map.is_empty() { None } else { Some(map) }
    }
}

/// What cancellation took off the face's `(lucky, unlucky)`, tuned and given.
pub fn face_offsets(card: &CardInstance) -> (i32, i32) {
    let tuned = Pair::of(card.tuning.as_ref().and_then(|t| t.luck_cancelled.as_ref()));
    let given = Pair::of(card.given_luck_cancelled.as_ref());
    (tuned.lucky + given.lucky, tuned.unlucky + given.unlucky)
}

/// A face number less `off`, never below 0.
pub fn shown(tuned: i32, off: i32) -> i32 {
    (tuned - off).max(0)
}

/// A face printing both (a fusion's, R5359002) reads as their difference.
pub fn net_print(keywords: Vec<Keyword>) -> Vec<Keyword> {
    let (Some(lucky), Some(unlucky)) = (numbered_sum(&keywords, LUCKY), numbered_sum(&keywords, UNLUCKY))
    else {
        return keywords;
    };
    let gone = lucky.min(unlucky).max(0);
    if gone == 0 {
        return keywords;
    }
    with_kind_at(
        with_kind_at(keywords, LUCKY, lucky - gone),
        UNLUCKY,
        unlucky - gone,
    )
}

/// A tuned face's keywords less what cancellation took.
pub(crate) fn shown_face(keywords: Vec<Keyword>, card: &CardInstance) -> Vec<Keyword> {
    let (off_lucky, off_unlucky) = face_offsets(card);
    let mut out = keywords;
    for (kind, off) in [(LUCKY, off_lucky), (UNLUCKY, off_unlucky)] {
        if off <= 0 {
            continue;
        }
        if let Some(held) = numbered_sum(&out, kind) {
            out = with_kind_at(out, kind, shown(held, off));
        }
    }
    out
}

/// `kind`'s entries as one carrying `n`, at the first one's place, or none at all when `n` is 0 or less.
fn with_kind_at(keywords: Vec<Keyword>, kind: KeywordKind, n: i32) -> Vec<Keyword> {
    let first = keywords.iter().position(|keyword| keyword.kind() == kind);
    let mut out: Vec<Keyword> = keywords
        .into_iter()
        .filter(|keyword| keyword.kind() != kind)
        .collect();
    if n > 0 {
        let at = first.unwrap_or(out.len()).min(out.len());
        out.insert(at, Keyword::of_kind(kind, n));
    }
    out
}

/// Whether anything beside the print gives the card Lucky or Unlucky, so it may hold both.
fn may_hold_both(card: &CardInstance) -> bool {
    let luck = |kind: KeywordKind| kind == LUCKY || kind == UNLUCKY;
    let keyed = |map: Option<&IndexMap<String, i32>>| {
        map.is_some_and(|map| map.contains_key(LUCKY.as_str()) || map.contains_key(UNLUCKY.as_str()))
    };
    card.given_luck_cancelled.is_some()
        || card.granted_keywords.iter().any(|keyword| luck(keyword.kind()))
        || card.tuning.as_ref().is_some_and(|tuning| {
            tuning.luck_cancelled.is_some()
                || tuning
                    .add_keywords
                    .iter()
                    .flatten()
                    .any(|keyword| luck(keyword.kind()))
                || keyed(tuning.x.as_ref())
                || keyed(tuning.set.as_ref())
        })
}

/// Settle a card not (or not yet) in `state`: the face, then the given keywords (none while Vanilla or
/// Dormant, §10.4).
pub fn settle_instance(state: &GameState, card: &mut CardInstance) {
    if !may_hold_both(card) {
        return;
    }
    let face = crate::layers::tuned_face_keywords(state, card);
    let face_lucky = numbered_sum(&face, LUCKY).unwrap_or(0).max(0);
    let face_unlucky = numbered_sum(&face, UNLUCKY).unwrap_or(0).max(0);
    let had_tuned = Pair::of(card.tuning.as_ref().and_then(|t| t.luck_cancelled.as_ref()));
    let had_given = Pair::of(card.given_luck_cancelled.as_ref());
    let had_lucky = numbered_sum(&card.granted_keywords, LUCKY).unwrap_or(0).max(0);
    let had_unlucky = numbered_sum(&card.granted_keywords, UNLUCKY).unwrap_or(0).max(0);
    let (mut tuned, mut given) = (had_tuned, had_given);
    let (mut given_lucky, mut given_unlucky) = (had_lucky, had_unlucky);

    // A shrunk source has no more to give; what it cancelled stays gone.
    tuned.lucky = tuned.lucky.min(face_lucky);
    tuned.unlucky = tuned.unlucky.min(face_unlucky);
    given.lucky = given.lucky.min(face_lucky - tuned.lucky);
    given.unlucky = given.unlucky.min(face_unlucky - tuned.unlucky);

    // 2. The face against itself, whatever a given keyword took off it.
    let both = (face_lucky - tuned.lucky)
        .min(face_unlucky - tuned.unlucky)
        .max(0);
    tuned.lucky += both;
    tuned.unlucky += both;
    // What the face's own opposite took from a given keyword's share goes back to cancel below.
    let back_unlucky = (given.lucky - (face_lucky - tuned.lucky)).max(0);
    given.lucky -= back_unlucky;
    given_unlucky += back_unlucky;
    let back_lucky = (given.unlucky - (face_unlucky - tuned.unlucky)).max(0);
    given.unlucky -= back_lucky;
    given_lucky += back_lucky;

    // 3. The given keywords against each other, then against the face.
    let both = given_lucky.min(given_unlucky);
    given_lucky -= both;
    given_unlucky -= both;
    if !card.vanilla && !crate::alt_play::is_dormant(card) {
        let off_lucky = given_unlucky.min(face_lucky - tuned.lucky - given.lucky).max(0);
        given_unlucky -= off_lucky;
        given.lucky += off_lucky;
        let off_unlucky = given_lucky
            .min(face_unlucky - tuned.unlucky - given.unlucky)
            .max(0);
        given_lucky -= off_unlucky;
        given.unlucky += off_unlucky;
    }

    if tuned != had_tuned {
        let record = crate::tuning::tuning_of(card);
        record.luck_cancelled = tuned.record();
        crate::tuning::tidy_tuning(card);
    }
    if given != had_given {
        card.given_luck_cancelled = given.record();
    }
    if given_lucky != had_lucky || given_unlucky != had_unlucky {
        let granted = std::mem::take(&mut card.granted_keywords);
        card.granted_keywords =
            with_kind_at(with_kind_at(granted, LUCKY, given_lucky), UNLUCKY, given_unlucky);
    }
}

/// Settle `card_id` wherever it is, after anything gives it Lucky or Unlucky.
pub fn settle(state: &mut GameState, card_id: &str) {
    let Some(card) = find_instance(state, card_id) else {
        return;
    };
    if !may_hold_both(card) {
        return;
    }
    let mut settled = card.clone();
    settle_instance(state, &mut settled);
    if let Some(live) = find_instance_mut(state, card_id)
        && *live != settled
    {
        *live = settled;
    }
}

/// Settle every card that may hold both as the state check begins (§4.5), for what no write site settled.
pub fn settle_all(state: &mut GameState) {
    let ids: Vec<String> = every_instance(state)
        .filter(|card| may_hold_both(card))
        .map(|card| card.id.clone())
        .collect();
    for id in ids {
        settle(state, &id);
    }
}
