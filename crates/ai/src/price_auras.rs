//! Price Auras and waiting discounts in the AI's evaluation (#9125: R9125000).
//!
//! A Unit's price Aura (`Script.cost_aura`: IA #58 Overclocked Core, IA #129 Signal Jammer, C #68 Small Card
//! Lobbyist) and an "until used" price rule (C #2 The Trickster, #77 Professor Curvature) move what each side's
//! next plays cost. `price_rules_worth` counts the crystals they take off the seat's less those they take off
//! the opponent's. It reads the board as it stands, so a source that has left, sleeps or is buried counts
//! nothing, and neither does a spent discount: killing the Unit is worth what its Aura was.
//!
//! The seat's own hand is read card by card; the opponent's only by its size (R185), at
//! `EvalWeights::opponent_hand_cost` a card. A next-turn price rule is `evaluate::coming_cost_hike`'s (R5122000).

use jackioh_engine::config::GLITCH_DEF_ID;
use jackioh_engine::numbers::{log2_utility, log2_utility_reaches_cost};
use jackioh_engine::state::ModifierExpiry;
use jackioh_engine::{
    CardInstance, CostAura, CostRule, CostRuleModifier, GameState, PlayerId, PriceRules, climb_price_rules,
    cost_auras_over, cost_floor_of, find_def, is_temporary_card, never_played, own_cost, rule_reaches,
};

use crate::config::{AI_AURA_PLAYS, AI_LIMITED_PRICE_SHARE, EvalWeights};
use crate::evaluate::{discards_hand, next_turn_crystals};

/// The crystals a side's price rules take off its next plays, negative when they add.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Saved {
    auras: f64,
    waiting: f64,
}

/// A side's acting price Auras and its waiting "until used" rules; never both empty.
struct Rules {
    auras: Vec<CostAura>,
    waiting: Vec<CostRuleModifier>,
}

impl Rules {
    fn of(state: &GameState, player: PlayerId) -> Option<Rules> {
        let auras: Vec<CostAura> = cost_auras_over(state, player).collect();
        let waiting: Vec<CostRuleModifier> = state.players[player]
            .mods
            .iter()
            .filter(|modifier| modifier.expiry == ModifierExpiry::Used)
            .filter_map(CostRuleModifier::of)
            .collect();
        (!auras.is_empty() || !waiting.is_empty()).then_some(Rules { auras, waiting })
    }
}

/// R9125000: what the price Auras and waiting discounts are worth to `seat`, its own side's less its
/// opponent's; 0, with no hand read, on a board that has none.
pub(crate) fn price_rules_worth(state: &GameState, seat: PlayerId, w: &EvalWeights) -> f64 {
    if w.next_turn_mana == 0.0 || (w.price_aura == 0.0 && w.waiting_discount == 0.0) {
        return 0.0;
    }
    let worth = |saved: Saved| w.price_aura * saved.auras + w.waiting_discount * saved.waiting;
    let own = Rules::of(state, seat).map_or(0.0, |rules| worth(own_saved(state, seat, &rules, w)));
    let opp = seat.opponent();
    let enemy = Rules::of(state, opp).map_or(0.0, |rules| {
        worth(unseen_saved(state.players[opp].hand.len(), &rules, w))
    });
    w.next_turn_mana * (own - enemy)
}

// The seat's own hand

/// A card of the seat's a price rule may move at its next plays.
struct Held<'a> {
    card: &'a CardInstance,
    /// Its own cost, no rule applied.
    own: i32,
    /// The floor it carries (R455), at least 0.
    floor: i32,
    /// The Auras reaching it, bans aside.
    auras: Vec<CostAura>,
    /// The least cost a ban reaching it refuses, if one does.
    banned_from: Option<i32>,
    /// Its price under those Auras alone.
    under_auras: i32,
}

impl<'a> Held<'a> {
    /// `None` for a card no rule makes a cheaper or dearer play next turn: an X cost (R65), Glitch (R675), a
    /// Temporary card, gone by then (R637), a Trace (R7767000) and a card the seat cannot read.
    fn of(state: &GameState, card: &'a CardInstance, auras: &[CostAura]) -> Option<Held<'a>> {
        if card.def_id == GLITCH_DEF_ID
            || find_def(Some(state), &card.def_id).is_none()
            || is_temporary_card(state, card)
            || never_played(state, card)
        {
            return None;
        }
        let mut own = own_cost(state, card)?;
        // R5237011: a threshold reads the price "log 2 utility" left.
        if log2_utility_reaches_cost(state, card) {
            own = log2_utility(own);
        }
        let (bans, auras): (Vec<CostAura>, Vec<CostAura>) = auras
            .iter()
            .filter(|aura| rule_reaches(state, &aura.rule, card))
            .cloned()
            .partition(|aura| aura.ban == Some(true));
        let mut held = Held {
            card,
            own,
            floor: cost_floor_of(card).max(0),
            auras,
            banned_from: bans.iter().map(|ban| ban.rule.min_cost.unwrap_or(0)).min(),
            under_auras: 0,
        };
        held.under_auras = held.price(&[]).0;
        Some(held)
    }

    /// Its price under its Auras and `waiting`, with the waiting rules that changed it.
    fn price(&self, waiting: &[CostRuleModifier]) -> (i32, Vec<String>) {
        let rules = PriceRules {
            mods: waiting.to_vec(),
            auras: self.auras.clone(),
        };
        let climbed = climb_price_rules(self.own, &rules, |_| 0);
        (climbed.price.max(self.floor), climbed.used)
    }

    fn banned_at(&self, price: i32) -> bool {
        self.banned_from.is_some_and(|least| price >= least)
    }

    /// The crystals its Auras save on it; a ban costs the price it refuses, as far as `cap`, where a hand card's
    /// cost stops counting too. 0 when neither price fits `crystals`.
    fn aura_shift(&self, crystals: i32, cap: f64) -> f64 {
        let plain = self.own.max(self.floor);
        if plain.min(self.under_auras) > crystals {
            0.0
        } else if self.banned_at(self.under_auras) {
            -f64::from(self.under_auras).min(cap)
        } else {
            f64::from(plain - self.under_auras)
        }
    }
}

/// The seat's side: the `AI_AURA_PLAYS` cards its Auras move most, either way, so an untaxed card never hides a
/// tax; then each waiting rule on the card it saves most on past its Aura price, a card taken once and the
/// rules it spends gone with it (R455).
fn own_saved(state: &GameState, seat: PlayerId, rules: &Rules, w: &EvalWeights) -> Saved {
    if discards_hand(state, seat) {
        return Saved::default();
    }
    let side = &state.players[seat];
    let crystals = next_turn_crystals(side);
    let mut hand: Vec<Held<'_>> = side
        .hand
        .iter()
        .filter_map(|card| Held::of(state, card, &rules.auras))
        .collect();

    let mut shifts: Vec<f64> = hand
        .iter()
        .map(|held| held.aura_shift(crystals, w.hand_cost_cap))
        .collect();
    // A stable sort: ties stay in hand order.
    shifts.sort_by(|a, b| b.abs().total_cmp(&a.abs()));
    let auras = shifts.into_iter().take(AI_AURA_PLAYS).sum();

    let mut waiting = 0;
    let mut left = rules.waiting.clone();
    while !left.is_empty() {
        let mut best: Option<(i32, usize, Vec<String>)> = None;
        for (at, held) in hand.iter().enumerate() {
            let reaching: Vec<CostRuleModifier> = left
                .iter()
                .filter(|modifier| rule_reaches(state, &modifier.rule, held.card))
                .cloned()
                .collect();
            let (price, used) = held.price(&reaching);
            let saved = held.under_auras - price;
            if price <= crystals
                && !held.banned_at(price)
                && saved > best.as_ref().map_or(0, |(most, ..)| *most)
            {
                best = Some((saved, at, used));
            }
        }
        let Some((saved, at, used)) = best else {
            break;
        };
        waiting += saved;
        hand.remove(at);
        left.retain(|modifier| !used.contains(&modifier.id));
    }
    Saved {
        auras,
        waiting: f64::from(waiting),
    }
}

// The opponent's unseen hand

/// The opponent's side, from its hand's size and the public rules alone (R185, R169): each play of an unseen
/// card at `opponent_hand_cost`, which no saving passes. Each waiting rule is one play's.
fn unseen_saved(hand: usize, rules: &Rules, w: &EvalWeights) -> Saved {
    let unseen = w.opponent_hand_cost;
    let a_play = rules
        .auras
        .iter()
        .map(|aura| unseen_shift(&aura.rule, aura.ban == Some(true), unseen))
        .sum::<f64>()
        .min(unseen);
    let mut waiting: Vec<f64> = rules
        .waiting
        .iter()
        .map(|modifier| unseen_shift(&modifier.rule, false, unseen).min(unseen - a_play))
        .collect();
    waiting.sort_by(|a, b| b.total_cmp(a));
    Saved {
        auras: hand.min(AI_AURA_PLAYS) as f64 * a_play,
        waiting: waiting.into_iter().take(hand).sum(),
    }
}

/// The crystals `rule` is read to save on one unseen play, `AI_LIMITED_PRICE_SHARE` of them when it reaches
/// only some cards. A ban denies the least cost it refuses.
fn unseen_shift(rule: &CostRule, ban: bool, unseen: f64) -> f64 {
    let limited = rule.types.as_ref().is_some_and(|types| !types.is_empty())
        || rule.min_cost.is_some()
        || rule.created == Some(true)
        || rule.from_opponents_deck == Some(true);
    let share = if limited { AI_LIMITED_PRICE_SHARE } else { 1.0 };
    let saved = if ban {
        -rule.min_cost.map_or(unseen, f64::from)
    } else if let Some(set_to) = rule.set_to {
        (unseen - f64::from(set_to)).max(0.0)
    } else {
        let room = (unseen - f64::from(rule.floor.unwrap_or(0))).max(0.0);
        (-f64::from(rule.amount.unwrap_or(0))).min(room)
    };
    share * saved
}
