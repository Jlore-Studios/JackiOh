//! Rematch offers after a finished non-series match (SPEC §9.5, R672, R2685000), pure: either seat may
//! offer, normal or double-or-nothing, and a game is made only when both offer equal stakes. The book is
//! the rendezvous state for two sockets, one entry per finished match, kept by the host in memory (a
//! restart drops it; both clients re-offer). The host makes the game; this module decides whether an offer
//! is taken, what it meets and who is answered what.
//!
//! R2685000: an offer counts only within `REMATCH_OFFER_TTL_MS` of the match's `finished_at`, as a co-op
//! Play again's does (R1398000); past it an offer lapses silently and an entry with no game is dropped.
//!
//! R5296000: a pair of equal offers claims the create and names no game: the host publishes the id
//! ([`RematchBook::made`]) once the game exists with both seats in it, and gives the claim back
//! ([`RematchBook::release`]) however the create ends. An offer landing meanwhile waits with no id.
//!
//! R8804000: a match a bot token drove a seat of takes no offer from either account.

use indexmap::IndexMap;
use serde::{Deserialize, Serialize};

use jackioh_engine::{Format, LeanPick, PlayerId};

use crate::config::REMATCH_OFFER_TTL_MS;
pub use crate::config::{STAKE_DOUBLE, STAKE_NORMAL};

/// `STAKE_NORMAL` or `STAKE_DOUBLE`, nothing else.
pub type RematchStakes = i32;

/// R1285000, R2685000: whether a finished match's rematch window is open at `now`: at most
/// `REMATCH_OFFER_TTL_MS` since its end. A finished row with no end is outside it.
pub fn in_rematch_window(finished_at: Option<i64>, now: i64) -> bool {
    finished_at.is_some_and(|finished_at| super::again::in_again_window(finished_at, now))
}

/// R672: the stakes a request names, or `None` for neither a rematch nor a double-or-nothing.
pub fn stakes_of(requested: Option<f64>) -> Option<RematchStakes> {
    match requested {
        Some(stakes) if stakes == f64::from(STAKE_NORMAL) => Some(STAKE_NORMAL),
        Some(stakes) if stakes == f64::from(STAKE_DOUBLE) => Some(STAKE_DOUBLE),
        _ => None,
    }
}

/// Why an offer is refused, before it is recorded anywhere.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "snake_case")]
pub enum RematchRefusal {
    /// R8804000: a bot token drove a seat, and its account is not the player that sat there.
    AutomatedSeat,
    /// R672: only a ranked match can spawn a double-or-nothing.
    DoubleRequiresRanked,
    MatchNotFinished,
    /// A Conquest series game offers none: its continue flow owns what comes next.
    SeriesGame,
    /// R1638000: a card patch went live since the match began.
    UpdateRequired,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct OfferFacts {
    pub stakes: RematchStakes,
    /// R8804000: whether a bot token drove either seat, as the match's frozen loadouts say (R7859002). A
    /// ladder bot's seat is no token's (R1452).
    pub automated_seat: bool,
    /// Whether the match was ranked; `None` for a row that never said.
    pub ranked: Option<bool>,
    pub finished: bool,
    pub series_game: bool,
    pub catalog_current: bool,
}

pub fn check_offer(facts: &OfferFacts) -> Result<(), RematchRefusal> {
    // R8804000: before every other reason, so each offer on such a match is refused alike.
    if facts.automated_seat {
        return Err(RematchRefusal::AutomatedSeat);
    }
    if facts.stakes == STAKE_DOUBLE && facts.ranked != Some(true) {
        return Err(RematchRefusal::DoubleRequiresRanked);
    }
    if !facts.finished {
        return Err(RematchRefusal::MatchNotFinished);
    }
    if facts.series_game {
        return Err(RematchRefusal::SeriesGame);
    }
    // R1638000: refused before anything is recorded.
    if !facts.catalog_current {
        return Err(RematchRefusal::UpdateRequired);
    }
    Ok(())
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct RematchEntry {
    pub offers: IndexMap<PlayerId, RematchStakes>,
    /// R1372, R924000: seat -> its latest offer's "More cards from" pick.
    #[cfg_attr(feature = "ts", ts(type = "{ [seat in string]?: string | null }"))]
    pub leans: IndexMap<PlayerId, Option<LeanPick>>,
    /// `now` of the latest offer, which the sweep reads (the offer window counts from `finished_at`).
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub at: i64,
    /// The finished match's end, as the offer that made this entry named it: R2685000 counts the window
    /// from it, so a read past it drops an unmet entry even while its latest offer is under the TTL.
    #[cfg_attr(feature = "ts", ts(type = "number | null"))]
    pub finished_at: Option<i64>,
    /// The game equal stakes made: only [`RematchBook::made`] sets it (R5296000), so no seat is told an id
    /// for a game it cannot join yet or whose create then fails.
    pub match_id: Option<String>,
    /// R5296000: whether a pair's create is in flight (claim to `made` or `release`); an offer landing
    /// meanwhile waits and claims nothing, and the entry outlives the TTL and the window.
    pub creating: bool,
    /// Which entry this is: a swept-and-remade entry must not be mistaken for it after a failed create.
    pub generation: u32,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(tag = "outcome", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum OfferOutcome {
    /// R2685000: past the finished match's window. Nothing recorded; `answered` is a game already made,
    /// which a late seat still learns.
    Lapsed { answered: Option<String> },
    /// The offer is in and meets no equal one yet (or a game already made: `answered`).
    Waiting { answered: Option<String> },
    /// Both seats offered equal stakes: the host makes this game from these leans (R5296000).
    Claimed {
        match_id: String,
        generation: u32,
        #[cfg_attr(feature = "ts", ts(type = "[string | null, string | null]"))]
        leans: (Option<LeanPick>, Option<LeanPick>),
    },
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct RematchSeen {
    pub you_offered: Option<RematchStakes>,
    pub opponent_offer: Option<RematchStakes>,
    pub match_id: Option<String>,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct RematchBook {
    entries: IndexMap<String, RematchEntry>,
    next_generation: u32,
}

impl RematchBook {
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Sweeps the entries past `REMATCH_OFFER_TTL_MS`, or whose match had not ended by `now`, with no live
    /// host (`live`); answers how many went.
    pub fn sweep(&mut self, now: i64, live: impl Fn(&str) -> bool) -> usize {
        let before = self.entries.len();
        self.entries.retain(|match_id, entry| {
            let ended = entry.finished_at.is_some_and(|end| now >= end);
            ended && now - entry.at <= REMATCH_OFFER_TTL_MS || entry.creating || live(match_id)
        });
        before - self.entries.len()
    }

    /// The live entry for a match, sweeping one gone stale. An entry that made or is making a game
    /// (R5296000) is never swept here: the id is how a late poller finds it. An unmet entry is stale past the
    /// finished match's window (R2685000) or the TTL on its latest offer's `at`.
    fn live_entry(&mut self, match_id: &str, now: i64) -> Option<&mut RematchEntry> {
        let stale = {
            let entry = self.entries.get(match_id)?;
            entry.match_id.is_none()
                && !entry.creating
                && (now - entry.at > REMATCH_OFFER_TTL_MS || !in_rematch_window(entry.finished_at, now))
        };
        if stale {
            self.entries.shift_remove(match_id);
            return None;
        }
        self.entries.get_mut(match_id)
    }

    pub fn seen(&mut self, match_id: &str, seat: PlayerId, now: i64) -> RematchSeen {
        match self.live_entry(match_id, now) {
            None => RematchSeen {
                you_offered: None,
                opponent_offer: None,
                match_id: None,
            },
            Some(entry) => RematchSeen {
                you_offered: entry.offers.get(&seat).copied(),
                opponent_offer: entry.offers.get(&seat.opponent()).copied(),
                match_id: entry.match_id.clone(),
            },
        }
    }

    /// `seat`'s offer of `stakes` (and lean) for the finished match `match_id`, ended at `finished_at`.
    /// `new_match_id`, minted by the host, is the id if the offer meets an equal one.
    #[expect(
        clippy::too_many_arguments,
        reason = "the host contract's fields, each passed as the host holds it"
    )]
    pub fn offer(
        &mut self,
        match_id: &str,
        finished_at: Option<i64>,
        seat: PlayerId,
        stakes: RematchStakes,
        lean: Option<LeanPick>,
        now: i64,
        new_match_id: &str,
    ) -> OfferOutcome {
        // R2685000: the window is the finished match's (no end: outside it, as R1285000). The offer lapses
        // silently, recording nothing; an entry that made a game keeps its id for a late seat, any other is
        // dropped but one whose create is in flight (R5296000).
        if !in_rematch_window(finished_at, now) {
            let answered = match self.entries.get(match_id) {
                Some(entry) if entry.match_id.is_some() => entry.match_id.clone(),
                Some(entry) if entry.creating => None,
                _ => {
                    self.entries.shift_remove(match_id);
                    None
                }
            };
            return OfferOutcome::Lapsed { answered };
        }
        // One new game per pair of equal offers: the check and the claim are one step.
        if self.live_entry(match_id, now).is_none() {
            self.next_generation = self.next_generation.wrapping_add(1);
            let generation = self.next_generation;
            self.entries.insert(
                match_id.to_string(),
                RematchEntry {
                    offers: IndexMap::new(),
                    leans: IndexMap::new(),
                    at: now,
                    finished_at,
                    match_id: None,
                    creating: false,
                    generation,
                },
            );
        }
        let Some(entry) = self.entries.get_mut(match_id) else {
            return OfferOutcome::Waiting { answered: None };
        };
        entry.at = now;
        entry.finished_at = finished_at;
        entry.offers.insert(seat, stakes);
        entry.leans.insert(seat, lean);
        // R5296000: the claim names no game until `made`; an offer meanwhile waits with no id.
        if entry.offers.get(&seat.opponent()) == Some(&stakes) && entry.match_id.is_none() && !entry.creating
        {
            entry.creating = true;
            let lean_of = |at: PlayerId| entry.leans.get(&at).copied().flatten();
            let leans = (lean_of(PlayerId::P1), lean_of(PlayerId::P2));
            OfferOutcome::Claimed {
                match_id: new_match_id.to_string(),
                generation: entry.generation,
                leans,
            }
        } else {
            OfferOutcome::Waiting {
                answered: entry.match_id.clone(),
            }
        }
    }

    /// R5296000: the claimed create of `generation` made the game `id`, with both seats in it: every read
    /// and offer answers it from now on. Only the claiming entry, in flight.
    pub fn made(&mut self, match_id: &str, generation: u32, id: &str) {
        if let Some(entry) = self.entries.get_mut(match_id)
            && entry.generation == generation
            && entry.creating
        {
            entry.creating = false;
            entry.match_id = Some(id.to_string());
        }
    }

    /// The claimed create of `generation` ended: the claim is given back so the seats can re-offer if
    /// nothing was made (R5296000). Only the claiming entry; a made game keeps its id.
    pub fn release(&mut self, match_id: &str, generation: u32) {
        if let Some(entry) = self.entries.get_mut(match_id)
            && entry.generation == generation
        {
            entry.creating = false;
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct FinishedSeats {
    pub players: (String, String),
    pub decks: (Vec<String>, Vec<String>),
    /// R642: their portraits, if the match froze any.
    pub portraits: Option<(String, String)>,
    /// R1834002: the slots their decks wore, if the match froze its loadouts.
    pub slots: Option<(crate::deck::DeckSlots, crate::deck::DeckSlots)>,
}

/// R1989000, R1372, R924000, R1834002: the seats of a finished match's rematch. They swap: the old p2
/// takes p1 with that profile's deck, portrait, slots and lean, and the old p1 takes p2 with theirs. A
/// Best-of-1 (`random` false) replays the frozen decks, slots and portraits; an All Random one deals fresh
/// decks on each seat's latest "More cards from" pick and portraits, with the accounts' own slots. `leans`
/// stays keyed by the old seats, so the new p1 leans on the old p2's pick. Deals from the host's catalog.
/// R6370000: an All Random rematch deals both seats in `format`, the one the finished match played, and a
/// lean outside it deals with no lean (`LeanPick::resolve_in`).
pub fn next_seats(
    finished: &FinishedSeats,
    random: bool,
    seed: &str,
    leans: (Option<LeanPick>, Option<LeanPick>),
    format: Option<Format>,
) -> (crate::deck::MatchSeat, crate::deck::MatchSeat) {
    use jackioh_ai::{AiDeckOptions, build_ai_deck};
    use jackioh_engine::{DECK_SIZE, Rng};

    let deal = |stream: &str, lean: Option<LeanPick>| {
        build_ai_deck(
            &mut Rng::new(&format!("{seed}:{stream}"), 0),
            DECK_SIZE,
            &AiDeckOptions {
                banned: Some(vec![]),
                include: None,
                theme: None,
                mana_cap: None,
                boost: None,
                lean_set: lean.and_then(|lean| lean.resolve_in(format)),
                gated_sets: Some(vec![]),
                strength: Some(0.0),
                win_rates: None,
                format,
                even: false,
            },
        )
    };
    let dealt_portrait = |seat: &str| {
        Some(jackioh_engine::wire::pick_portrait_from_seed(&format!("{seed}:portrait:{seat}")).to_string())
    };
    let portrait_of = |at: usize| {
        finished.portraits.as_ref().map(|portraits| {
            if at == 0 {
                portraits.0.clone()
            } else {
                portraits.1.clone()
            }
        })
    };
    let slots_of = |at: usize| {
        if random {
            return None;
        }
        finished
            .slots
            .as_ref()
            .map(|slots| if at == 0 { slots.0.clone() } else { slots.1.clone() })
    };
    (
        crate::deck::MatchSeat {
            profile_id: finished.players.1.clone(),
            player: PlayerId::P1,
            deck: if random {
                deal("p1-deck", leans.1)
            } else {
                finished.decks.1.clone()
            },
            portrait: if random {
                dealt_portrait("p1")
            } else {
                portrait_of(1)
            },
            deck_slots: slots_of(1),
        },
        crate::deck::MatchSeat {
            profile_id: finished.players.0.clone(),
            player: PlayerId::P2,
            deck: if random {
                deal("p2-deck", leans.0)
            } else {
                finished.decks.0.clone()
            },
            portrait: if random {
                dealt_portrait("p2")
            } else {
                portrait_of(0)
            },
            deck_slots: slots_of(0),
        },
    )
}
