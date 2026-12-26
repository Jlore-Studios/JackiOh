//! BG11's plain bot: a policy over the actions a person has, by rules of thumb and without search. It reads the
//! whole state but only its own seat of it, and draws its noise from a stream of its own, so nothing the lobby
//! deals moves by what a bot thinks.

use jackioh_engine::rng::Rng;

use super::content::{BgAugmentCategory, BgContent, BgTrigger};
use super::rules::{Source, fielded_of, targets_of, tribes_of};
use super::shop::{
    first_empty, power_refusal, price_of, refresh_price, slot_refusal, slots_at, stats_of, tier_up_price,
};
use super::{BG_TRIBES, BgAction, BgCard, BgEntry, BgPhase, BgSeat, BgState, BgStep, bg_all_ready, bg_step};
use crate::config::{
    BG_BOT_ACTIONS_MAX, BG_BOT_HAND_FULL, BG_BOT_NOISE, BG_BOT_PAIR_WORTH, BG_BOT_REPLACE_MARGIN,
    BG_BOT_TIER_ROUNDS, BG_BOT_TIER_WORTH, BG_BOT_TRIBE_WORTH, BG_HAND_MAX, BG_UNIT_PRICE,
};

/// What a bot of `strength` (an index into `BG_BOT_NOISE`) does next in `seat`: always an action `bg_step`
/// takes, `Ready` once it is done with the phase, and `None` when it has nothing to do.
pub fn bg_bot_action(state: &BgState, content: &BgContent, seat: usize, strength: usize) -> Option<BgAction> {
    let own = state.seats.get(seat)?;
    if !own.alive() || own.ready || state.phase == BgPhase::Over {
        return None;
    }
    let mut bot = Bot {
        state,
        content,
        seat,
        own,
        round: state.round,
        noise: *BG_BOT_NOISE.get(strength)?,
        rng: Rng::new(
            &format!("bot{seat}-{}-{}-{}", state.round, own.counts.actions, state.seed),
            0,
        ),
    };
    let chosen = match state.phase {
        BgPhase::Hero if own.hero.is_none() => bot
            .rng
            .pick(&own.hero_offer)
            .map(|id| BgAction::PickHero { id: id.clone() }),
        BgPhase::Shop if own.counts.actions < BG_BOT_ACTIONS_MAX => bot.shop(),
        _ => None,
    };
    Some(chosen.unwrap_or(BgAction::Ready {
        round: state.round,
        phase: state.phase,
    }))
}

/// The step a lobby takes on its own: a bot seat's next action, else the phase's end once everyone is ready.
/// `None` while a person still has to act, and once the game is over.
pub fn bg_bot_step(state: &BgState, content: &BgContent) -> Option<BgStep> {
    if state.phase == BgPhase::Over {
        return None;
    }
    state
        .seats
        .iter()
        .enumerate()
        .find_map(|(seat, own)| {
            let action = bg_bot_action(state, content, seat, own.bot?)?;
            Some(BgStep::Act { seat, action })
        })
        .or_else(|| bg_all_ready(state).then_some(BgStep::EndPhase))
}

struct Bot<'a> {
    state: &'a BgState,
    content: &'a BgContent,
    seat: usize,
    own: &'a BgSeat,
    round: i32,
    noise: i32,
    rng: Rng,
}

impl Bot<'_> {
    fn shop(&mut self) -> Option<BgAction> {
        self.pick()
            .or_else(|| self.play())
            .or_else(|| self.tier_up())
            .or_else(|| self.power())
            .or_else(|| self.buy())
            .or_else(|| self.refresh())
    }

    fn noisy(&mut self, score: i32) -> i32 {
        score + self.rng.int(self.noise + 1)
    }

    /// What a Unit is worth to this board, without noise.
    fn worth(&self, card: &BgCard) -> i32 {
        let Some(unit) = self.content.units.get(&card.id) else {
            return 0;
        };
        let (attack, health) = stats_of(self.content, self.own, card);
        let most = BG_TRIBES
            .into_iter()
            .max_by_key(|tribe| {
                (
                    fielded_of(self.content, self.own, *tribe),
                    std::cmp::Reverse(*tribe),
                )
            })
            .filter(|tribe| fielded_of(self.content, self.own, *tribe) > 1);
        let kin = most.is_some_and(|tribe| tribes_of(self.content, self.own, card).contains(&tribe));
        attack + health + BG_BOT_TIER_WORTH * unit.tier + if kin { BG_BOT_TRIBE_WORTH } else { 0 }
    }

    /// Plain copies of `id` it owns besides `uid`.
    fn copies(&self, id: &str, uid: u32) -> i32 {
        self.own
            .hand
            .iter()
            .chain(self.own.board.iter().flatten())
            .filter(|card| card.id == id && card.uid != uid && !card.radiant && !card.created)
            .count() as i32
    }

    fn pick(&mut self) -> Option<BgAction> {
        if let Some(offer) = &self.own.offer {
            // Early gold pays for itself; later the board is what is short.
            let scored: Vec<(i32, &String)> = offer
                .options
                .iter()
                .map(|id| {
                    let category = self.content.augments.get(id).map(|augment| augment.category);
                    let early = self.round <= crate::config::BG_AUGMENT_ROUNDS[0];
                    let liked = matches!(
                        (category, early),
                        (Some(BgAugmentCategory::Economy | BgAugmentCategory::Shop), true)
                            | (Some(BgAugmentCategory::Board | BgAugmentCategory::Combat), false)
                    );
                    (if liked { BG_BOT_PAIR_WORTH } else { 0 }, id)
                })
                .collect();
            let id = self.best(scored)?.clone();
            return Some(BgAction::PickAugment { id });
        }
        let find = self.own.finds.first()?;
        if self.own.hand.len() >= BG_HAND_MAX {
            return self.make_room();
        }
        let scored: Vec<(i32, u32)> = find
            .options
            .iter()
            .map(|card| {
                (
                    self.worth(card) + BG_BOT_PAIR_WORTH * self.copies(&card.id, card.uid),
                    card.uid,
                )
            })
            .collect();
        let uid = self.best(scored)?;
        Some(BgAction::PickFind { uid })
    }

    fn best<T>(&mut self, scored: Vec<(i32, T)>) -> Option<T> {
        let mut best: Option<(i32, T)> = None;
        for (score, item) in scored {
            let score = self.noisy(score);
            if best.as_ref().is_none_or(|(most, _)| score > *most) {
                best = Some((score, item));
            }
        }
        best.map(|(_, item)| item)
    }

    /// The Unit on the board worth least.
    fn weakest(&self) -> Option<&BgCard> {
        self.own
            .board
            .iter()
            .flatten()
            .min_by_key(|card| self.worth(card))
    }

    /// The best Unit a rule may be aimed at, absent when it is not aimed; `Err` when it is and none may be.
    fn target(&self, source: &Source, on: BgTrigger) -> Result<Option<u32>, ()> {
        let Some(targets) = targets_of(self.content, self.own, source, on) else {
            return Ok(None);
        };
        let best = self
            .own
            .board
            .iter()
            .flatten()
            .filter(|card| targets.contains(&card.uid))
            .max_by_key(|card| self.worth(card))
            .map(|card| card.uid);
        match best {
            Some(uid) => Ok(Some(uid)),
            None if on == BgTrigger::Cry => Ok(None),
            None => Err(()),
        }
    }

    /// Whether the lobby takes `action`. A bot remembers nothing, so one that was refused would come again for ever.
    fn taken(&self, action: &BgAction) -> bool {
        let entry = BgEntry {
            salt: String::new(),
            step: BgStep::Act {
                seat: self.seat,
                action: action.clone(),
            },
        };
        bg_step(self.state, self.content, &entry).is_ok()
    }

    /// Everything in hand that has a place, the strongest Unit first.
    fn play(&self) -> Option<BgAction> {
        let hand = &self.own.hand;
        for card in hand {
            if self.content.spells.contains_key(&card.id) {
                if let Ok(target) = self.target(&Source::Spell(card.id.clone()), BgTrigger::Cast) {
                    let cast = BgAction::Play {
                        uid: card.uid,
                        lane: None,
                        target,
                    };
                    if self.taken(&cast) {
                        return Some(cast);
                    }
                }
            } else if self.content.backrow.contains_key(&card.id) {
                let open = (0..slots_at(self.own.tier)).find(|slot| {
                    self.own.backrow[*slot].is_none()
                        && slot_refusal(self.content, self.own, card, *slot).is_none()
                });
                if let Some(slot) = open {
                    return Some(BgAction::Play {
                        uid: card.uid,
                        lane: Some(slot as i32 + 1),
                        target: None,
                    });
                }
            }
        }
        let unit = hand
            .iter()
            .filter(|card| self.content.units.contains_key(&card.id))
            .max_by_key(|card| self.worth(card))?;
        if let Some(lane) = first_empty(self.own) {
            let target = self
                .target(&Source::Unit(unit.uid), BgTrigger::Cry)
                .unwrap_or(None);
            return Some(BgAction::Play {
                uid: unit.uid,
                lane: Some(lane as i32 + 1),
                target,
            });
        }
        // A full board: the weakest makes way for a better one.
        let weakest = self.weakest()?;
        if self.worth(unit) >= self.worth(weakest) + BG_BOT_REPLACE_MARGIN {
            return Some(BgAction::Sell { uid: weakest.uid });
        }
        if hand.len() >= BG_BOT_HAND_FULL {
            self.make_room()
        } else {
            None
        }
    }

    /// Frees a place in a hand that holds what it cannot play.
    fn make_room(&self) -> Option<BgAction> {
        let hand = &self.own.hand;
        if let Some(unit) = hand
            .iter()
            .filter(|card| self.content.units.contains_key(&card.id))
            .min_by_key(|card| self.worth(card) + BG_BOT_PAIR_WORTH * self.copies(&card.id, card.uid))
        {
            return Some(BgAction::Sell { uid: unit.uid });
        }
        // Only cards that found no place: a backrow card takes the first slot it may.
        hand.iter().find_map(|card| {
            if !self.content.backrow.contains_key(&card.id) {
                return None;
            }
            (0..slots_at(self.own.tier))
                .find(|slot| slot_refusal(self.content, self.own, card, *slot).is_none())
                .map(|slot| BgAction::Play {
                    uid: card.uid,
                    lane: Some(slot as i32 + 1),
                    target: None,
                })
        })
    }

    fn tier_up(&self) -> Option<BgAction> {
        let price = tier_up_price(self.content, self.own)?;
        let due = BG_BOT_TIER_ROUNDS.get(self.own.tier as usize - 1)?;
        (self.round >= *due && self.own.gold >= price).then_some(BgAction::TierUp {
            tier: self.own.tier + 1,
        })
    }

    fn power(&self) -> Option<BgAction> {
        self.own.hero.as_ref()?;
        if power_refusal(self.content, self.own, self.round).is_some() {
            return None;
        }
        // With a slot to spare: a power that arms a Trap needs one.
        let slots = &self.own.backrow[..slots_at(self.own.tier)];
        let target = self.target(&Source::Power, BgTrigger::Power).ok()?;
        (slots.iter().any(Option::is_none)).then_some(BgAction::HeroPower {
            round: self.round,
            target,
        })
    }

    fn buy(&mut self) -> Option<BgAction> {
        if self.own.hand.len() >= BG_HAND_MAX {
            return None;
        }
        let room = first_empty(self.own).is_some();
        let bar = self.weakest().map_or(0, |card| self.worth(card));
        let mut scored: Vec<(i32, u32)> = Vec::new();
        for card in &self.own.shop.units {
            if price_of(self.content, self.own, card) > self.own.gold {
                continue;
            }
            let copies = self.copies(&card.id, card.uid);
            let worth = self.worth(card);
            if room || copies > 0 || worth >= bar + BG_BOT_REPLACE_MARGIN {
                scored.push((worth + BG_BOT_PAIR_WORTH * copies, card.uid));
            }
        }
        if let Some(uid) = self.best(scored) {
            return Some(BgAction::Buy { uid });
        }
        // What is left over goes to the backrow and the spells.
        let slots = slots_at(self.own.tier);
        let free = self
            .own
            .backrow
            .iter()
            .take(slots)
            .filter(|slot| slot.is_none())
            .count();
        let waiting = self
            .own
            .hand
            .iter()
            .filter(|card| self.content.backrow.contains_key(&card.id))
            .count();
        let backrow = self.own.shop.backrow.as_ref().filter(|card| {
            free > waiting
                && (0..slots).any(|slot| {
                    self.own.backrow[slot].is_none()
                        && slot_refusal(self.content, self.own, card, slot).is_none()
                })
        });
        let spell = self.own.shop.spell.as_ref().filter(|card| {
            self.target(&Source::Spell(card.id.clone()), BgTrigger::Cast)
                .is_ok()
        });
        backrow
            .into_iter()
            .chain(spell)
            .find(|card| price_of(self.content, self.own, card) <= self.own.gold)
            .map(|card| BgAction::Buy { uid: card.uid })
    }

    /// Looks again while that leaves the gold for a Unit.
    fn refresh(&self) -> Option<BgAction> {
        if self.own.is_closed(self.round) {
            return None;
        }
        let price = refresh_price(self.content, self.own);
        (self.own.gold >= price + BG_UNIT_PRICE).then_some(BgAction::Refresh { round: self.round })
    }
}
