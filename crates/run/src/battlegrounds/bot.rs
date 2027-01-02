//! BG11's bots: one policy over the actions a person has, by rules of thumb and without search. It is a function of
//! `BgView`, so it knows what a person in its seat knows and no more; `worth` is what it thinks things are worth.

use jackioh_engine::rng::Rng;

use super::content::{BG_TRIBES, BgBackrowKind, BgContent, BgEffect, BgRule, BgTribe, BgTrigger, BgWho};
use super::shop::poor;
use super::view::{BgCardView, BgOwnView, BgRivalView, BgView, bg_view};
use super::{BgAction, BgFindTo, BgPhase, BgState, BgStep, bg_all_ready};
use crate::config::{
    BG_BACKROW_UNITS, BG_BOT_BODY, BG_BOT_CARE, BG_BOT_FREEZES_FROM, BG_BOT_GOLD, BG_BOT_HAND_FULL,
    BG_BOT_LANE_STEP, BG_BOT_LOOK, BG_BOT_NOISE, BG_BOT_ORDERS_FROM, BG_BOT_PICKS_KEPT,
    BG_BOT_REPLACE_MARGIN, BG_BOT_SHOP_BUDGET, BG_BOT_STAT, BG_BOT_TASTE_AUGMENT, BG_BOT_TASTE_HERO,
    BG_BOT_TASTE_TRIBE, BG_BOT_TIER_LAG, BG_BOT_TIER_ROUNDS, BG_BOT_TRAP, BG_HAND_MAX, BG_LANES,
    BG_UNIT_PRICE,
};

mod glue;
mod tricks;
mod worth;

/// Whether a bot may play at `strength`: 1 to 5.
pub(super) fn is_strength(strength: usize) -> bool {
    (1..=BG_BOT_NOISE.len()).contains(&strength)
}

/// What a bot of `strength` does next in `seat`: always an action `bg_step` takes, `Ready` once it is done with the
/// phase, and `None` when it has nothing to do.
pub fn bg_bot_action(state: &BgState, content: &BgContent, seat: usize, strength: usize) -> Option<BgAction> {
    bg_bot_leaning(state, content, seat, strength, BG_BOT_TASTE_TRIBE)
}

/// `bg_bot_action` of a bot that likes a Unit of the tribe it leans to by `liking`: far more than any does by itself,
/// and the simulator reads what aiming at a tribe is worth.
pub fn bg_bot_leaning(
    state: &BgState,
    content: &BgContent,
    seat: usize,
    strength: usize,
    liking: i32,
) -> Option<BgAction> {
    let own = state.seats.get(seat)?;
    if !own.alive() || own.ready || state.phase == BgPhase::Over {
        return None;
    }
    chosen(&bg_view(state, content, seat), content, strength, liking)
}

/// `bg_bot_leaning` from what the seat sees.
pub(super) fn chosen(view: &BgView, content: &BgContent, strength: usize, liking: i32) -> Option<BgAction> {
    let bot = Bot {
        view,
        content,
        own: &view.own,
        seat: view.seats.get(view.seat)?,
        strength: is_strength(strength).then_some(strength)?,
        liking,
        lean: leaning(view.seat, view.seats.iter().map(|seat| seat.hero.as_deref())),
        sold: false,
    };
    let action = match view.phase {
        BgPhase::Hero if bot.seat.hero.is_none() => bot.hero(),
        BgPhase::Shop => bot.shop(),
        _ => None,
    };
    Some(action.unwrap_or(BgAction::Ready {
        round: view.round,
        phase: view.phase,
    }))
}

/// The tribe a bot in `seat` leans to all game (R9264000). It is drawn from what the table shows, so a seat's is
/// another in each lobby.
pub fn bg_bot_lean(state: &BgState, seat: usize) -> BgTribe {
    leaning(seat, state.seats.iter().map(|own| own.hero.as_deref()))
}

fn leaning<'a>(seat: usize, heroes: impl Iterator<Item = Option<&'a str>>) -> BgTribe {
    let heroes: Vec<&str> = heroes.flatten().collect();
    let mut rng = Rng::new(&format!("lean{seat}-{}", heroes.join(" ")), 0);
    BG_TRIBES[rng.int(BG_TRIBES.len() as i32) as usize]
}

/// The step a lobby takes on its own: a bot seat's next action, else the phase's end once everyone is ready.
/// `None` while a person still has to act, and once the game is over.
pub fn bg_bot_step(state: &BgState, content: &BgContent) -> Option<BgStep> {
    bg_bot_leaning_step(state, content, BG_BOT_TASTE_TRIBE)
}

/// `bg_bot_step` with every bot liking the tribe it leans to by `liking`, as in `bg_bot_leaning`.
pub fn bg_bot_leaning_step(state: &BgState, content: &BgContent, liking: i32) -> Option<BgStep> {
    if state.phase == BgPhase::Over {
        return None;
    }
    state
        .seats
        .iter()
        .enumerate()
        .find_map(|(seat, own)| {
            let action = bg_bot_leaning(state, content, seat, own.bot?, liking)?;
            Some(BgStep::Act { seat, action })
        })
        .or_else(|| bg_all_ready(state).then_some(BgStep::EndPhase))
}

struct Bot<'a> {
    view: &'a BgView,
    content: &'a BgContent,
    own: &'a BgOwnView,
    /// Its own seat as the table shows it.
    seat: &'a BgRivalView,
    strength: usize,
    lean: BgTribe,
    /// What a Unit of that tribe is worth to it on top.
    liking: i32,
    /// It stands as a sale would leave it, and weighs no second one.
    sold: bool,
}

/// The entry with the highest score, the first of equals.
fn best<T>(scored: impl IntoIterator<Item = (i32, T)>) -> Option<(i32, T)> {
    scored.into_iter().reduce(|a, b| if b.0 > a.0 { b } else { a })
}

fn id(card: &BgCardView) -> &str {
    card.id.as_deref().unwrap_or_default()
}

impl Bot<'_> {
    fn of(&self, by_strength: &[i32; 5]) -> i32 {
        by_strength[self.strength - 1]
    }

    fn care(&self) -> i32 {
        self.of(&BG_BOT_CARE)
    }

    /// The Units it fields, by lane, the one in front first.
    fn units(&self) -> impl Iterator<Item = &BgCardView> {
        let rows = self.own.board.iter().zip(&self.own.backrow);
        rows.flat_map(|(front, behind)| [front, behind])
            .flatten()
            .filter(|card| self.is_unit(card))
    }

    fn is_unit(&self, card: &BgCardView) -> bool {
        self.content.units.contains_key(id(card))
    }

    fn empty_lanes(&self) -> usize {
        self.own.board.iter().filter(|lane| lane.is_none()).count()
    }

    /// Its open backrow slots with nothing on them, from the left.
    fn empty_slots(&self) -> impl Iterator<Item = usize> {
        (0..self.own.slots as usize).filter(|slot| self.own.backrow[*slot].is_none())
    }

    /// Whether the backrow takes one more Unit, on an empty slot or over a card.
    fn takes_unit(&self) -> bool {
        let behind = self.own.backrow.iter().flatten();
        behind.filter(|card| self.is_unit(card)).count() < BG_BACKROW_UNITS
    }

    /// The empty slot the next Unit behind would have.
    fn unit_slot(&self) -> Option<usize> {
        self.empty_slots().next().filter(|_| self.takes_unit())
    }

    /// The rightmost Unit in front that could stand behind, so another has its lane.
    fn steps_back(&self) -> Option<&BgCardView> {
        self.own.board.iter().flatten().rfind(|card| card.flexible)
    }

    /// Whether this Unit could be fielded now with nobody making way: on a lane, or in the backrow, or on the lane of
    /// one that steps back there.
    fn has_room(&self, card: &BgCardView) -> bool {
        self.empty_lanes() > 0
            || (self.unit_slot().is_some() && (card.flexible || self.steps_back().is_some()))
    }

    fn hero(&self) -> Option<BgAction> {
        let offered = self.own.hero_offer.join(" ");
        best(self.own.hero_offer.iter().map(|id| {
            let key = format!("{offered} {id}");
            let worth = self.hero_worth(id) + self.noise(&key) + self.taste(&key, BG_BOT_TASTE_HERO);
            (worth, BgAction::PickHero { id: id.clone() })
        }))
        .map(|(_, action)| action)
    }

    fn shop(&self) -> Option<BgAction> {
        let left = BG_BOT_SHOP_BUDGET - self.own.actions;
        if left <= 0 {
            return None;
        }
        let spare = left > BG_BOT_PICKS_KEPT;
        self.augment()
            .or_else(|| self.find(spare))
            .or_else(|| if spare { self.wants() } else { None })
    }

    /// Swaps cost nothing, so a careful bot swaps all but the best before it picks.
    fn augment(&self) -> Option<BgAction> {
        let offer = self.own.offer.as_ref()?;
        let scored = |index: usize| {
            let id = &offer.options[index];
            self.augment_worth(id) + self.noise(id) + self.taste(id, BG_BOT_TASTE_AUGMENT)
        };
        let (_, liked) = best((0..offer.options.len()).map(|index| (scored(index), index)))?;
        let swap = (0..offer.options.len())
            .find(|index| *index != liked && offer.swappable[*index])
            .filter(|_| self.strength >= BG_BOT_ORDERS_FROM);
        Some(match swap {
            Some(index) => BgAction::SwapAugment {
                id: offer.options[index].clone(),
            },
            None => BgAction::PickAugment {
                id: offer.options[liked].clone(),
            },
        })
    }

    fn find(&self, spare: bool) -> Option<BgAction> {
        let find = self.own.finds.first()?;
        if find.to != BgFindTo::Cast && self.own.hand.len() >= BG_HAND_MAX {
            let played = if spare { self.play() } else { None };
            return played.or_else(|| self.make_room());
        }
        best(
            find.options
                .iter()
                .map(|card| (self.card_worth(card), BgAction::PickFind { uid: card.uid })),
        )
        .map(|(_, action)| action)
    }

    fn wants(&self) -> Option<BgAction> {
        let market = best(self.market());
        let good = |least: i32| market.clone().filter(|(score, _)| *score >= least);
        self.play()
            .or_else(|| self.tier_up())
            .or_else(|| good(BG_BOT_LOOK).map(|(_, action)| action))
            .or_else(|| self.sell_to_afford())
            .or_else(|| self.sell_to_use())
            .or_else(|| {
                let refresh = self.refresh(BG_UNIT_PRICE)?;
                Some(self.keep_wanted().unwrap_or(refresh))
            })
            .or_else(|| good(1).map(|(_, action)| action))
            .or_else(|| self.cast(true))
            .or_else(|| self.order())
            .or_else(|| self.last_look())
    }

    // ---- The hand ----

    /// Everything in hand that has a place, but for spells that wait for the board to be whole.
    fn play(&self) -> Option<BgAction> {
        self.cast(false)
            .or_else(|| self.play_unit())
            .or_else(|| self.set())
            .or_else(|| self.replace_field())
    }

    /// The first spell in hand that does some good now, `aimed` or not.
    fn cast(&self, aimed: bool) -> Option<BgAction> {
        self.own
            .hand
            .iter()
            .filter(|card| card.targets.is_some() == aimed)
            .find_map(|card| self.cast_of(card, 1))
    }

    fn cast_of(&self, card: &BgCardView, least: i32) -> Option<BgAction> {
        let (worth, target) = self.spell(card)?;
        (worth >= least).then_some(BgAction::Play {
            uid: card.uid,
            lane: None,
            target,
        })
    }

    /// R9254004: a keep on a Unit worth buying that costs more than its gold, cast before a refresh loses the Unit.
    /// No other: on a Unit it passed over, a keep holds a place in its next shop for nothing.
    fn keep_wanted(&self) -> Option<BgAction> {
        let keeps = |card: &&BgCardView| {
            let spell = self.content.spells.get(id(card));
            spell.is_some_and(|spell| spell.rules.iter().any(|rule| rule.in_shop))
        };
        let wanted = |uid: u32| {
            self.own.shop.units.iter().any(|unit| {
                unit.uid == uid
                    && unit.gold > self.own.gold
                    && self.gain(unit).is_some_and(|gain| gain >= BG_BOT_LOOK)
            })
        };
        let casts = self.own.hand.iter().filter(keeps);
        casts
            .filter_map(|card| self.cast_of(card, 1))
            .find(|action| matches!(action, BgAction::Play { target: Some(uid), .. } if wanted(*uid)))
    }

    fn play_unit(&self) -> Option<BgAction> {
        let hand = || self.own.hand.iter().filter(|card| self.is_unit(card));
        let (_, first) = best(hand().map(|card| (self.played(card), card)))?;
        let empty = self.empty_lanes();
        if empty > 0 {
            // Of those there is room for, the ones with a Cry last, when it has more to touch.
            let mut fit: Vec<(i32, &BgCardView)> = hand().map(|card| (self.played(card), card)).collect();
            fit.sort_by_key(|(worth, _)| -worth);
            fit.truncate(empty);
            let next = fit
                .iter()
                .find(|(_, card)| self.rules(card).iter().all(|rule| rule.on != BgTrigger::Cry))
                .map_or(first, |(_, card)| card);
            return Some(self.play_on_best_lane(next));
        }
        if let Some(step) = self.play_behind() {
            return Some(step);
        }
        if let Some(join) = self.equip() {
            return Some(join);
        }
        let over = |card| {
            let (kept, weakest) = self.weakest(card)?;
            Some((self.played(card) - kept, weakest))
        };
        if let Some((over, weakest)) = best(hand().filter_map(over))
            && over >= BG_BOT_REPLACE_MARGIN
        {
            return Some(BgAction::Sell { uid: weakest.uid });
        }
        // One that will not make the board and has no twin is a gold.
        let (_, least) = best(hand().map(|card| (-self.played(card) - self.matched(card), card)))?;
        (self.matched(least) == 0 || self.own.hand.len() >= BG_BOT_HAND_FULL)
            .then_some(BgAction::Sell { uid: least.uid })
    }

    /// With every lane taken, a Unit in hand that the backrow takes onto a slot there, or one of the lanes' to a
    /// slot, so the next in hand has its lane (R9948000).
    fn play_behind(&self) -> Option<BgAction> {
        let hand = || self.own.hand.iter().filter(|card| self.is_unit(card));
        let flexible = best(
            hand()
                .filter(|card| card.flexible)
                .map(|card| (self.played(card), card)),
        );
        let place = back_lane;
        let Some(slot) = self.unit_slot() else {
            // None is empty: the one whose card is worth least against that Unit.
            let (played, card) = flexible?;
            let (worth, slot, held) = self.weakest_set()?;
            if played + BG_BOT_BODY - worth < BG_BOT_REPLACE_MARGIN {
                return None;
            }
            return Some(if held.sells {
                BgAction::Sell { uid: held.uid }
            } else {
                self.play_at(card, place(slot))
            });
        };
        if let Some((_, card)) = flexible {
            return Some(self.play_at(card, place(slot)));
        }
        hand().next()?;
        let back = self.steps_back()?;
        Some(BgAction::Move {
            uid: back.uid,
            lane: place(slot),
        })
    }

    /// The card a Unit could be fielded over, the one worth least of those that are no Units: its worth, slot and card.
    fn weakest_set(&self) -> Option<(i32, usize, &BgCardView)> {
        let backrow = self.own.backrow.iter().filter(|_| self.takes_unit());
        let set = (0..).zip(backrow).filter_map(|(slot, held)| {
            let held = held.as_ref().filter(|held| !self.is_unit(held))?;
            // One hidden from it too is a Trap.
            let entry = self.content.backrow.get(id(held));
            Some((
                entry.map_or(BG_BOT_TRAP, |entry| self.backrow_worth(entry)),
                slot,
                held,
            ))
        });
        set.min_by_key(|(worth, ..)| *worth)
    }

    /// The best card with Equip in hand onto the best Unit it may join, a half of a pair apart.
    fn equip(&self) -> Option<BgAction> {
        let spare = |card: &&BgCardView| self.matched(card) == 0 || self.own.hand.len() >= BG_BOT_HAND_FULL;
        let held = self.own.hand.iter().filter(spare);
        let (_, (uid, hosts)) = best(held.filter_map(|card| {
            let hosts = card.hosts.as_ref().filter(|hosts| !hosts.is_empty())?;
            Some((self.played(card), (card.uid, hosts)))
        }))?;
        let lanes = (1..).zip(self.own.board.iter().chain(&self.own.backrow));
        let (_, lane) = best(lanes.filter_map(|(lane, host)| {
            let host = host.as_ref().filter(|host| hosts.contains(&host.uid))?;
            Some((self.kept(host), lane))
        }))?;
        Some(BgAction::Play {
            uid,
            lane: Some(lane),
            target: None,
        })
    }

    fn play_on_best_lane(&self, card: &BgCardView) -> BgAction {
        let beside = |at: usize| {
            let there = |at: Option<usize>| {
                at.and_then(|at| self.own.board.get(at))
                    .is_some_and(Option::is_some)
            };
            let (left, right) = (there(at.checked_sub(1)), there(Some(at + 1)));
            let any = |lanes: &[Option<BgCardView>]| i32::from(lanes.iter().any(Option::is_some));
            let gains = |rule: &BgRule| {
                rule.effects
                    .iter()
                    .map(|effect| match effect {
                        BgEffect::Buff { to, .. } => match to.who {
                            BgWho::Left => 2 * any(&self.own.board[..at]),
                            BgWho::Right => 2 * any(&self.own.board[at + 1..]),
                            BgWho::Adjacent => 2 * (i32::from(left) + i32::from(right)),
                            _ => 0,
                        },
                        _ => 0,
                    })
                    .sum::<i32>()
            };
            self.rules(card).iter().map(gains).sum::<i32>()
        };
        let empty = (0..BG_LANES).filter(|at| self.own.board[*at].is_none());
        let lane = best(empty.map(|at| (beside(at), at))).map_or(0, |(_, at)| at);
        self.play_at(card, lane as i32 + 1)
    }

    fn play_at(&self, card: &BgCardView, lane: i32) -> BgAction {
        let targets = card.targets.as_deref().unwrap_or_default();
        BgAction::Play {
            uid: card.uid,
            lane: Some(lane),
            target: self.aim(self.rules(card), BgTrigger::Cry, Some(card), targets).1,
        }
    }

    fn set(&self) -> Option<BgAction> {
        self.own.hand.iter().find_map(|card| {
            let slot = self.empty_slots().find(|slot| self.may_set(card, *slot))?;
            Some(set_on(card, slot))
        })
    }

    /// The weakest set Field Spell, and its slot, by its entry's worth: sold to set a better backrow card
    /// (R9941000). Traps spring and vanish on their own, so the bot never sells them.
    fn weakest_field(&self) -> Option<(i32, usize, &BgCardView)> {
        self.own
            .backrow
            .iter()
            .enumerate()
            .filter_map(|(at, held)| {
                let held = held.as_ref()?;
                let entry = self.content.backrow.get(id(held))?;
                (entry.kind == BgBackrowKind::FieldSpell).then_some((self.backrow_worth(entry), at, held))
            })
            .min_by_key(|(worth, _, _)| *worth)
    }

    /// The weakest set Field Spell if this backrow card is worth taking its slot, and by how much it is better.
    fn over_field(&self, card: &BgCardView) -> Option<(i32, &BgCardView)> {
        let entry = self.content.backrow.get(id(card))?;
        let (weak, at, weakest) = self.weakest_field()?;
        let over = self.backrow_worth(entry) - weak;
        (over >= BG_BOT_REPLACE_MARGIN && self.may_set(card, at)).then_some((over, weakest))
    }

    /// A backrow card in hand worth setting over the weakest set Field Spell: sell that one first (R9941000).
    fn replace_field(&self) -> Option<BgAction> {
        let (_, weakest) = best(self.own.hand.iter().filter_map(|card| self.over_field(card)))?;
        Some(BgAction::Sell { uid: weakest.uid })
    }

    /// Whether this card may go on `slot`: no Unit stands there, and a Trap has no twin its player can see.
    fn may_set(&self, card: &BgCardView, slot: usize) -> bool {
        let Some(entry) = self.content.backrow.get(id(card)) else {
            return false;
        };
        if self.own.backrow[slot]
            .as_ref()
            .is_some_and(|held| self.is_unit(held))
        {
            return false;
        }
        let twin = |(at, held): (usize, &Option<BgCardView>)| {
            at != slot && held.as_ref().is_some_and(|held| held.id == card.id)
        };
        entry.kind == BgBackrowKind::FieldSpell || !self.own.backrow.iter().enumerate().any(twin)
    }

    /// Frees a place in a full hand, whatever it costs: a find is worth more than the worst card held.
    fn make_room(&self) -> Option<BgAction> {
        let hand = &self.own.hand;
        best(
            hand.iter()
                .filter(|card| self.is_unit(card))
                .map(|card| (-self.card_worth(card), BgAction::Sell { uid: card.uid })),
        )
        .map(|(_, action)| action)
        .or_else(|| hand.iter().find_map(|card| self.cast_of(card, i32::MIN)))
        .or_else(|| {
            hand.iter().find_map(|card| {
                let slot = (0..self.own.slots as usize).find(|slot| self.may_set(card, *slot))?;
                Some(set_on(card, slot))
            })
        })
    }

    // ---- The gold ----

    /// Everything its gold can do now, by what it is worth over its price.
    fn market(&self) -> Vec<(i32, BgAction)> {
        let own = self.own;
        let mut all = Vec::new();
        if own.hand.len() < BG_HAND_MAX {
            let shown = own
                .shop
                .units
                .iter()
                .chain(&own.shop.spell)
                .chain(&own.shop.backrow);
            for card in shown.filter(|card| card.gold <= own.gold) {
                if let Some(gain) = self.gain(card) {
                    all.push((gain, BgAction::Buy { uid: card.uid }));
                }
            }
        }
        if let Some((worth, target)) = self.power() {
            let round = self.view.round;
            all.push((worth, BgAction::HeroPower { round, target }));
        }
        all
    }

    /// What buying this gains over its price, whatever gold there is; `None` for what could not be used.
    fn gain(&self, card: &BgCardView) -> Option<i32> {
        let price = card.gold * BG_BOT_GOLD;
        if self.is_unit(card) {
            return Some(self.unit_gain(card) + self.stirred(BgTrigger::FriendPlayed, card) - price);
        }
        if let Some(entry) = self.content.backrow.get(id(card)) {
            let open = self.empty_slots().any(|slot| self.may_set(card, slot));
            let waiting = |held: &BgCardView| self.content.backrow.contains_key(id(held));
            // `set` runs before any buy, so a card left in hand fills none of these slots. With none open, it
            // takes the weakest Field Spell's, which `replace_field` sells.
            let worth = if open {
                self.backrow_worth(entry)
            } else if !self.own.hand.iter().any(waiting) {
                self.over_field(card)?.0
            } else {
                return None;
            };
            return Some(worth + self.stirred(BgTrigger::Bought, card) - price);
        }
        // A spell nothing can cast yet is worth holding; the play path never plays it.
        self.spell(card)
            .map(|(worth, _)| worth + self.stirred(BgTrigger::SpellCast, card) - price)
            .or_else(|| self.hold_worth(card))
    }

    /// A gold short of a Unit much better than the weakest: that one pays for it.
    fn sell_to_afford(&self) -> Option<BgAction> {
        let gold = self.own.gold;
        self.own.shop.units.iter().find_map(|card| {
            let (_, weakest) = self.weakest(card).filter(|_| !self.has_room(card))?;
            (card.gold > gold
                && card.gold <= gold + weakest.gold
                && self.gain(card).is_some_and(|gain| gain >= BG_BOT_LOOK))
            .then_some(BgAction::Sell { uid: weakest.uid })
        })
    }

    /// A gold short of a tavern spell, backrow card or hero power: the Unit it would miss least pays, if that
    /// play is what it does next without the Unit and is still worth more than the Unit was.
    fn sell_to_use(&self) -> Option<BgAction> {
        if self.sold {
            return None;
        }
        let (missed, unit) = self.least_missed(|_| true)?;
        let (gold, shop) = (self.own.gold, &self.own.shop);
        let bridged = |price: i32| price > gold && price <= gold + unit.gold;
        let mut cards = shop.spell.iter().chain(&shop.backrow);
        let power = self.power_price().is_some_and(bridged);
        if !power && !cards.clone().any(|card| bridged(card.gold)) {
            return None;
        }
        let own = self.without(unit);
        let after = Bot {
            own: &own,
            sold: true,
            ..*self
        };
        let next = after.shop()?;
        // Sold for a spell only that Unit could take, it would leave the spell dead in hand.
        let castable = |bot: &Bot| {
            let spell = bot.own.shop.spell.as_ref();
            spell.and_then(|card| bot.spell(card)).is_some()
        };
        let spoiled = castable(self) && !castable(&after);
        let spell = shop.spell.as_ref().map(|card| card.uid);
        let paid_for = match &next {
            BgAction::HeroPower { .. } => power,
            BgAction::Buy { uid } if spoiled && spell == Some(*uid) => false,
            BgAction::Buy { uid } => cards.any(|card| card.uid == *uid && bridged(card.gold)),
            _ => false,
        };
        let (gain, _) = after.market().into_iter().find(|(_, action)| *action == next)?;
        (paid_for && gain - missed >= BG_BOT_LOOK).then_some(BgAction::Sell { uid: unit.uid })
    }

    /// What it holds once `unit` is sold, as far as its own view tells.
    fn without(&self, unit: &BgCardView) -> BgOwnView {
        let mut own = self.own.clone();
        own.gold += unit.gold;
        own.actions += 1;
        for place in own.board.iter_mut().chain(&mut own.backrow) {
            place.take_if(|card| card.uid == unit.uid);
        }
        let cards = own.hand.iter_mut().chain(&mut own.shop.spell);
        let named = cards.flat_map(|card| [&mut card.targets, &mut card.hosts]);
        for uids in named.chain([&mut own.power_targets]).flatten() {
            uids.retain(|uid| *uid != unit.uid);
        }
        // Gold is the last thing a power is refused for.
        let price = self.power_price().filter(|price| *price <= own.gold);
        own.power_refusal
            .take_if(|refusal| price.is_some_and(|price| *refusal == poor(price)));
        own
    }

    fn power_price(&self) -> Option<i32> {
        self.content.heroes.get(self.seat.hero.as_ref()?)?.power.price
    }

    /// By the curve, a round later for a hero about to go out.
    fn tier_up(&self) -> Option<BgAction> {
        let price = self.own.shop.tier_up_price?;
        let due = BG_BOT_TIER_ROUNDS.get(self.seat.tier as usize - 1)?;
        let late = self.of(&BG_BOT_TIER_LAG) + i32::from(self.in_danger());
        (self.view.round >= due + late && self.own.gold >= price).then_some(BgAction::TierUp {
            tier: self.seat.tier + 1,
        })
    }

    /// Looks again while that leaves `gold` over.
    fn refresh(&self, gold: i32) -> Option<BgAction> {
        let shop = &self.own.shop;
        (!shop.closed && !shop.frozen && self.own.gold >= shop.refresh_price + gold).then_some(
            BgAction::Refresh {
                round: self.view.round,
            },
        )
    }

    /// Nothing more to buy: the shop is kept when it holds a match or a prize, and looked at again when gold is left.
    fn last_look(&self) -> Option<BgAction> {
        let shop = &self.own.shop;
        if self.strength < BG_BOT_FREEZES_FROM || shop.closed || shop.frozen {
            return None;
        }
        let prize = |card: &BgCardView| {
            self.gain(card).is_some_and(|gain| {
                gain >= if self.matched(card) > 0 {
                    0
                } else {
                    3 * BG_BOT_LOOK
                }
            })
        };
        if shop.units.iter().any(prize) {
            return Some(BgAction::Freeze { on: true });
        }
        self.refresh(0)
    }

    // ---- The lanes ----

    /// One step towards the best order of its Units in front, compact from the left, if that is better than this
    /// one, else one towards the best order of its Units behind.
    fn order(&self) -> Option<BgAction> {
        if self.strength < BG_BOT_ORDERS_FROM {
            return None;
        }
        let mut units: Vec<&BgCardView> = self.own.board.iter().flatten().collect();
        // By uid, so equal orders are settled the same way from any order they stand in.
        units.sort_by_key(|card| card.uid);
        let leads: Vec<i32> = units.iter().map(|card| self.lead(card)).collect();
        let beside: Vec<Vec<i32>> = units
            .iter()
            .map(|left| units.iter().map(|right| self.beside(left, right)).collect())
            .collect();
        let bait = self.bait(&units);
        // More than all the others lose by going a lane later.
        let worth_it = 1 + leads.iter().sum::<i32>() * BG_BOT_LANE_STEP / 100;
        let score = |lanes: &[Option<usize>]| {
            let led: i32 = (0..)
                .zip(lanes)
                .map(|(at, unit)| unit.map_or(0, |unit| leads[unit] * (100 - BG_BOT_LANE_STEP * at) / 100))
                .sum();
            let pairs = lanes
                .windows(2)
                .filter_map(|pair| Some(beside[pair[0]?][pair[1]?]));
            let baited = bait.is_some_and(|small| lanes.first() == Some(&Some(small)));
            led + pairs.sum::<i32>() + if baited { worth_it } else { 0 }
        };
        let now: Vec<Option<usize>> = self
            .own
            .board
            .iter()
            .map(|lane| {
                let uid = lane.as_ref()?.uid;
                units.iter().position(|card| card.uid == uid)
            })
            .collect();
        let mut wanted = (score(&now), Vec::new());
        orders(&mut Vec::new(), units.len(), &mut |order| {
            let scored = score(order);
            if scored > wanted.0 {
                wanted = (scored, order.to_vec());
            }
        });
        if let Some((lane, unit)) = (0..).zip(wanted.1).find(|(at, unit)| now[*at] != *unit) {
            return Some(BgAction::Move {
                uid: units[unit?].uid,
                lane: lane as i32 + 1,
            });
        }
        self.order_behind()
    }

    /// One step towards the best order of its Units behind, by lane, if that is better than this one. Backrow
    /// cards stay where they are: only open slots holding nothing or a Unit ever take one.
    fn order_behind(&self) -> Option<BgAction> {
        let mut behind: Vec<&BgCardView> = self
            .own
            .backrow
            .iter()
            .flatten()
            .filter(|card| self.is_unit(card))
            .collect();
        // By uid, so equal orders are settled the same way from any order they stand in.
        behind.sort_by_key(|card| card.uid);
        if behind.is_empty() {
            return None;
        }
        let open = self.own.slots as usize;
        let eligible: Vec<usize> = (0..open)
            .filter(|slot| {
                self.own.backrow[*slot]
                    .as_ref()
                    .is_none_or(|held| self.is_unit(held))
            })
            .collect();
        let leads: Vec<i32> = behind.iter().map(|card| self.lead(card)).collect();
        let beside: Vec<Vec<i32>> = behind
            .iter()
            .map(|left| behind.iter().map(|right| self.beside(left, right)).collect())
            .collect();
        let score = |lanes: &[Option<usize>]| {
            let led: i32 = (0..)
                .zip(lanes)
                .map(|(at, unit)| unit.map_or(0, |unit| leads[unit] * (100 - BG_BOT_LANE_STEP * at) / 100))
                .sum();
            let pairs = lanes
                .windows(2)
                .filter_map(|pair| Some(beside[pair[0]?][pair[1]?]));
            led + pairs.sum::<i32>()
        };
        let now: Vec<Option<usize>> = (0..open)
            .map(|slot| {
                let uid = self.own.backrow[slot].as_ref()?.uid;
                behind.iter().position(|card| card.uid == uid)
            })
            .collect();
        let mut wanted = (score(&now), Vec::new());
        let mut placed: Vec<usize> = Vec::with_capacity(behind.len());
        assign(&mut placed, eligible.len(), behind.len(), &mut |order| {
            let mut lanes: Vec<Option<usize>> = vec![None; open];
            for (unit, at) in order.iter().enumerate() {
                lanes[eligible[*at]] = Some(unit);
            }
            let scored = score(&lanes);
            if scored > wanted.0 {
                wanted = (scored, lanes);
            }
        });
        // The best order may leave a slot empty that a Unit stands on now: the step is to one that takes a Unit.
        (0..).zip(wanted.1).find_map(|(slot, unit)| {
            let unit = unit.filter(|_| now[slot] != unit)?;
            Some(BgAction::Move {
                uid: behind[unit].uid,
                lane: back_lane(slot),
            })
        })
    }

    /// What going early is worth to this Unit.
    fn lead(&self, card: &BgCardView) -> i32 {
        use jackioh_engine::wire::KeywordKind::{Cleave, Taunt};
        let attack = card.attack * BG_BOT_STAT;
        let cleave = if self.shows(card, Cleave) { 2 * attack } else { 0 };
        let taunt = if self.shows(card, Taunt) { attack / 2 } else { 0 };
        attack + cleave - taunt
    }

    /// What `left` and `right` do for each other as neighbors.
    fn beside(&self, left: &BgCardView, right: &BgCardView) -> i32 {
        self.gift(left, right, BgWho::Right) + self.gift(right, left, BgWho::Left)
    }
}

fn set_on(card: &BgCardView, slot: usize) -> BgAction {
    BgAction::Play {
        uid: card.uid,
        lane: Some(slot as i32 + 1),
        target: None,
    }
}

/// `BgAction`'s lane for backrow `slot`: the lanes from 1, then the backrow's slots.
fn back_lane(slot: usize) -> i32 {
    (BG_LANES + slot) as i32 + 1
}

/// Every order of `n` things.
fn orders(order: &mut Vec<Option<usize>>, n: usize, each: &mut impl FnMut(&[Option<usize>])) {
    if order.len() == n {
        each(order);
        return;
    }
    for next in 0..n {
        if !order.contains(&Some(next)) {
            order.push(Some(next));
            orders(order, n, each);
            order.pop();
        }
    }
}

/// Every way `n` things take `e` places: each thing's place among the eligible ones, in thing order.
fn assign(order: &mut Vec<usize>, e: usize, n: usize, each: &mut impl FnMut(&[usize])) {
    if order.len() == n {
        each(order);
        return;
    }
    for next in 0..e {
        if !order.contains(&next) {
            order.push(next);
            assign(order, e, n, each);
            order.pop();
        }
    }
}
