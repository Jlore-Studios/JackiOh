//! Meditative #42 CN Flea Market's night market (ME-MARKET, docs/meditative-set.md M6 #42, SPEC §8.8 row 42,
//! R1000–R1002) in plain-data steps that survive JSON and replay (§9.3). The stall is the one rng roll
//! (R1000), so simulations (R185) agree; each answer is one deal (R113): a lot on either face (R831002) to
//! hand, hidden (R97), a Radiant barter exiling a hand card publicly (R1001), or Leave. Only affordable lots,
//! none on a full hand, so random answers (R452) stay legal. The resume data is in no view (§10.8); a timeout
//! leaves (R1002).
//!
//! R7769010 to R7769012 (VG #101 VG Item Shop, #7769): the same market as the item shop, its money gold
//! (`item_shop_script`), a lot at a fixed price on its base face (`MarketShelf::Priced`), and the barter
//! selling a hand card for what the shop would ask for it.

use std::sync::Arc;

use indexmap::IndexMap;
use serde_json::{Value, json};

use crate::catalog::{
    CatalogQueryArgs, excluding_def_id, find_def, query_cost, query_whole, shuffle_preferring,
};
use crate::config::{YUAN_PER_COST, YUAN_PER_RARITY, YUAN_RADIANT_MULTIPLIER, YUAN_RARITY_RANKS};
use crate::params::param;
use crate::prelude::json_as;
use crate::prompts::{OpenPromptArgs, open_prompt, resume_self};
use crate::script::{Effect, Hook, hook};
use crate::state::{GameState, PromptOption};
use crate::wire::{
    ActionBody, CardDef, GainedResource, MarketMoney, PlayerId, PromptKind, Rarity, Selection,
};

/// Resume-data key: the stall's ids, per lot, rolled order.
pub const MARKET_STALL_KEY: &str = "marketStall";
/// Resume-data key: the yuan left.
pub const MARKET_YUAN_KEY: &str = "marketYuan";
/// Resume-data key: whether it barters (R1001).
pub const MARKET_BARTER_KEY: &str = "marketBarter";
/// R7769010: resume-data key: the shop's money, absent for yuan.
pub const MARKET_MONEY_KEY: &str = "marketMoney";
/// R7769011: resume-data key: fixed-price lots' prices by id, absent when none.
pub const MARKET_PRICES_KEY: &str = "marketPrices";
/// R7769010: the item shop's declared opening gold (VG #101: 50, Radiant 80; R386 tunes it).
pub const MARKET_GOLD_PARAM: &str = "gold";
/// The step every answer re-enters.
pub const MARKET_DEAL_STEP: &str = "deal";
/// The declared opening yuan (50, Radiant 80; R386 tunes it).
pub const MARKET_YUAN_PARAM: &str = "yuan";
/// Leave's option, a `none` pick.
pub const MARKET_LEAVE_KEY: &str = "none";
/// R831002: the option suffix selling a lot's Radiant face.
pub const MARKET_RADIANT_SUFFIX: &str = ":radiant";

/// One shelf of the stall.
#[derive(Clone, Debug)]
pub enum MarketShelf {
    /// `count` different cards from `query` (R60), not the running card (R387).
    Pool {
        query: Box<CatalogQueryArgs>,
        count: i32,
    },
    /// `count` copies of `def_id` (no pool, no R387).
    Named { def_id: String, count: i32 },
    /// R7769011: `count` copies of `def_id` at a fixed `price`, sold on its base face alone (VG #101's
    /// Reforger at 5 gold).
    Priced { def_id: String, count: i32, price: i32 },
}

/// R7769010: a shop's money and its fixed prices, carried across its deals.
#[derive(Clone, Debug, PartialEq)]
struct Till {
    money: MarketMoney,
    prices: IndexMap<String, i32>,
}

impl Till {
    /// R1000, R831002, R7769011: what a lot of `id` asks on the face given, `None` for a fixed-price lot's
    /// Radiant face.
    fn price(&self, def: &CardDef, radiant: bool) -> Option<i32> {
        match self.prices.get(&def.id) {
            Some(price) if !radiant => Some(*price),
            Some(_) => None,
            None => Some(yuan_price(def, radiant)),
        }
    }

    /// R1001, R7769012: what a barter pays for a hand card: what the shop would ask for it, its yuan price
    /// where it has none.
    fn barter_price(&self, def: &CardDef, radiant: bool) -> i32 {
        self.price(def, radiant)
            .unwrap_or_else(|| yuan_price(def, radiant))
    }

    fn gained(&self) -> GainedResource {
        match self.money {
            MarketMoney::Yuan => GainedResource::Yuan,
            MarketMoney::Gold => GainedResource::Gold,
        }
    }

    /// The prompt's line: "Night market: N yuan" or "Item shop: N gold".
    fn line(&self, purse: i32) -> String {
        match self.money {
            MarketMoney::Yuan => format!("Night market: {purse} yuan"),
            MarketMoney::Gold => format!("Item shop: {purse} gold"),
        }
    }

    /// Its resume data beside the stall's, each key only when it holds something.
    fn write(&self, data: &mut IndexMap<String, Value>) {
        if self.money != MarketMoney::Yuan {
            data.insert(MARKET_MONEY_KEY.to_string(), json!(self.money));
        }
        if !self.prices.is_empty() {
            data.insert(MARKET_PRICES_KEY.to_string(), json!(self.prices));
        }
    }

    fn read(data: &IndexMap<String, Value>) -> Till {
        let read = |key: &str| data.get(key).cloned();
        Till {
            money: read(MARKET_MONEY_KEY)
                .and_then(|value| serde_json::from_value(value).ok())
                .unwrap_or(MarketMoney::Yuan),
            prices: read(MARKET_PRICES_KEY)
                .and_then(|value| serde_json::from_value(value).ok())
                .unwrap_or_default(),
        }
    }
}

/// The Cry and its step.
#[derive(Clone)]
pub struct NightMarketScript {
    pub cry: Hook,
    pub resume: IndexMap<&'static str, Hook>,
}

/// R1000: yuan by printed cost out of play (R65, X as 0) and rarity rank, times `YUAN_RADIANT_MULTIPLIER`
/// Radiant (R1001).
pub fn yuan_price(def: &CardDef, radiant: bool) -> i32 {
    let rarity = if def.rarity == Rarity::Token {
        def.printed_rarity
            .and_then(|printed| printed.as_str().parse::<Rarity>().ok())
            .unwrap_or(Rarity::Common)
    } else {
        def.rarity
    };
    let rank = YUAN_RARITY_RANKS
        .iter()
        .find(|(listed, _)| *listed == rarity)
        .map_or(1, |(_, rank)| *rank);
    let price = YUAN_PER_COST * query_cost(def) + YUAN_PER_RARITY * rank;
    if radiant {
        price * YUAN_RADIANT_MULTIPLIER
    } else {
        price
    }
}

/// Room for one more card (§2.4, R1143).
fn hand_has_room(state: &GameState, player: PlayerId) -> bool {
    crate::query::room_in(state, player, crate::zones::OffFieldZone::Hand) > 0
}

/// R1000, R1001, R831002: lots base then Radiant, a barter's hand cards (negative), then Leave.
fn market_options(
    state: &GameState,
    player: PlayerId,
    stall: &[String],
    yuan: i32,
    barter: bool,
    till: &Till,
) -> Vec<PromptOption> {
    let mut options: Vec<PromptOption> = Vec::new();
    if hand_has_room(state, player) {
        let mut seen: Vec<&str> = Vec::new();
        for id in stall {
            if seen.contains(&id.as_str()) {
                continue;
            }
            seen.push(id);
            let Some(def) = find_def(Some(state), id) else {
                continue;
            };
            let copies = stall.iter().filter(|other| *other == id).count();
            let label = if copies > 1 {
                format!("{} ×{copies}", def.name)
            } else {
                def.name.clone()
            };
            for radiant in [false, true] {
                let Some(price) = till.price(def, radiant) else {
                    continue;
                };
                if price > yuan {
                    continue;
                }
                let option = if radiant {
                    format!("{id}{MARKET_RADIANT_SUFFIX}")
                } else {
                    id.clone()
                };
                options.push(PromptOption {
                    key: format!("mode:{option}"),
                    label: label.clone(),
                    selection: Selection::Mode { option },
                    cost: Some(price),
                    radiant: radiant.then_some(true),
                });
            }
        }
    }
    if barter {
        for card in &state.players[player].hand {
            let Some(def) = find_def(Some(state), &card.def_id) else {
                continue;
            };
            options.push(PromptOption {
                key: format!("instance:{}", card.id),
                label: def.name.clone(),
                selection: Selection::Instance {
                    instance_id: card.id.clone(),
                },
                cost: Some(-till.barter_price(def, card.radiant)),
                radiant: card.radiant.then_some(true),
            });
        }
    }
    if options.is_empty() {
        return options;
    }
    options.push(PromptOption {
        key: MARKET_LEAVE_KEY.to_string(),
        label: "Leave".to_string(),
        selection: Selection::None,
        cost: None,
        radiant: None,
    });
    options
}

/// R7769005: the market's money gained by its controller, reported.
fn report_market_gain(resource: GainedResource, amount: i32) -> Effect {
    Effect::new("nightMarketGain", move |ctx| {
        crate::market_auras::report_gain(&mut ctx.sink, ctx.controller, resource, amount);
    })
}

/// R1000, R113: open or reopen, or close with nothing to do. R7769010: in the till's money.
fn open_market(stall: Vec<String>, yuan: i32, barter: bool, till: Till) -> Effect {
    Effect::new("nightMarket", move |ctx| {
        let player = ctx.controller;
        let options = market_options(ctx.state, player, &stall, yuan, barter, &till);
        if options.is_empty() {
            return;
        }
        let mut data: IndexMap<String, Value> = IndexMap::new();
        data.insert(MARKET_STALL_KEY.to_string(), json!(stall));
        data.insert(MARKET_YUAN_KEY.to_string(), json!(yuan));
        data.insert(MARKET_BARTER_KEY.to_string(), json!(barter));
        till.write(&mut data);
        let resume = resume_self(ctx, MARKET_DEAL_STEP, data);
        open_prompt(
            ctx,
            OpenPromptArgs {
                player,
                kind: PromptKind::Market,
                aim: None,
                prompt: till.line(yuan),
                options,
                min: Some(1),
                max: Some(1),
                budget: Some(yuan),
                owner: None,
                resume,
            },
        );
        // R7769010: the prompt says its money where it is not yuan.
        if till.money != MarketMoney::Yuan
            && let Some(pending) = ctx.sink.state.pending.as_mut()
            && pending.kind == PromptKind::Market
            && pending.player_id == player
        {
            pending.money = Some(till.money);
        }
    })
}

/// The Cry rolling `shelves` and opening, and the deal step: the night market, in yuan (R1000).
pub fn night_market_script(shelves: &[MarketShelf]) -> NightMarketScript {
    shop_script(shelves, MarketMoney::Yuan)
}

/// R7769010 (VG #101 VG Item Shop): the night market in gold, its opening gold the declared `gold`.
pub fn item_shop_script(shelves: &[MarketShelf]) -> NightMarketScript {
    shop_script(shelves, MarketMoney::Gold)
}

fn shop_script(shelves: &[MarketShelf], money: MarketMoney) -> NightMarketScript {
    let shelves: Arc<Vec<MarketShelf>> = Arc::new(shelves.to_vec());

    let roll = Effect::new("nightMarketRoll", move |ctx| {
        let own: Option<String> = ctx
            .self_
            .as_ref()
            .map(|card| card.def_id.clone())
            .or_else(|| ctx.def_id.clone());
        let mut stall: Vec<String> = Vec::new();
        let mut till = Till {
            money,
            prices: IndexMap::new(),
        };
        for shelf in shelves.iter() {
            match shelf {
                MarketShelf::Pool { query: args, count } => {
                    // R6369000: every set's, the format's fits shelved first, so a shelf tops up past them.
                    let pool = query_whole(&excluding_def_id(Some(&*ctx.state), args, own.as_deref()));
                    // R129: an empty pool draws nothing.
                    if pool.is_empty() {
                        continue;
                    }
                    let drawn = shuffle_preferring(ctx.sink.rng, &pool, |_| {});
                    stall.extend(
                        drawn
                            .into_iter()
                            .take((*count).max(0) as usize)
                            .map(|def| def.id.clone()),
                    );
                }
                MarketShelf::Named { def_id, count } => {
                    if find_def(Some(&*ctx.state), def_id).is_some() {
                        stall.extend((0..*count).map(|_| def_id.clone()));
                    }
                }
                MarketShelf::Priced { def_id, count, price } => {
                    if find_def(Some(&*ctx.state), def_id).is_some() {
                        stall.extend((0..*count).map(|_| def_id.clone()));
                        till.prices.insert(def_id.clone(), (*price).max(0));
                    }
                }
            }
        }
        let purse = match money {
            MarketMoney::Yuan => param(&*ctx, MARKET_YUAN_PARAM),
            MarketMoney::Gold => param(&*ctx, MARKET_GOLD_PARAM),
        };
        let barter = ctx.radiant;
        // R7769005: the market's money is a resource other than mana gained.
        crate::market_auras::report_gain(&mut ctx.sink, ctx.controller, till.gained(), purse);
        (open_market(stall, purse, barter, till).apply)(ctx);
    });

    let deal: Hook = hook(|ctx| {
        let stall: Vec<String> = ctx
            .data
            .get(MARKET_STALL_KEY)
            .and_then(|value| serde_json::from_value(value.clone()).ok())
            .unwrap_or_default();
        let yuan = ctx
            .data
            .get(MARKET_YUAN_KEY)
            .and_then(Value::as_i64)
            .map_or(0, |yuan| yuan as i32);
        let barter = ctx
            .data
            .get(MARKET_BARTER_KEY)
            .and_then(Value::as_bool)
            .unwrap_or(false);
        let till = Till::read(&ctx.data);
        let player = ctx.controller;
        match ctx.targets.first() {
            Some(Selection::Mode { option }) => {
                // R831002: Radiant face or base.
                let (lot, radiant) = match option.strip_suffix(MARKET_RADIANT_SUFFIX) {
                    Some(lot) => (lot, true),
                    None => (option.as_str(), false),
                };
                let Some(at) = stall.iter().position(|id| id == lot) else {
                    return vec![];
                };
                let Some(price) = find_def(Some(&*ctx.state), lot).and_then(|def| till.price(def, radiant))
                else {
                    return vec![];
                };
                if price > yuan || !hand_has_room(ctx.state, player) {
                    return vec![];
                }
                let mut rest = stall.clone();
                rest.remove(at);
                vec![
                    crate::effects::add_to_hand(json_as(json!({ "defId": lot, "radiant": radiant }))),
                    open_market(rest, yuan - price, barter, till),
                ]
            }
            Some(Selection::Instance { instance_id }) if barter => {
                let Some(card) = ctx.state.players[player]
                    .hand
                    .iter()
                    .find(|card| card.id == *instance_id)
                else {
                    return vec![];
                };
                let price = find_def(Some(&*ctx.state), &card.def_id)
                    .map_or(0, |def| till.barter_price(def, card.radiant));
                vec![
                    crate::effects::exile(json_as(json!({
                        "target": { "of": "instance", "instanceId": instance_id },
                    }))),
                    // R7769005: a barter's money is gained too.
                    report_market_gain(till.gained(), price),
                    open_market(stall, yuan + price, barter, till),
                ]
            }
            // Leave, or a lot gone: the market closes.
            _ => vec![],
        }
    });

    let mut resume: IndexMap<&'static str, Hook> = IndexMap::new();
    resume.insert(MARKET_DEAL_STEP, deal);
    NightMarketScript {
        cry: hook(move |_ctx| vec![roll.clone()]),
        resume,
    }
}

/// R1002: a timeout leaves; `None` for other prompts.
pub fn leave_answer(state: &GameState) -> Option<ActionBody> {
    let pending = state.pending.as_ref()?;
    if pending.kind != PromptKind::Market {
        return None;
    }
    pending
        .options
        .iter()
        .any(|option| option.key == MARKET_LEAVE_KEY)
        .then(|| ActionBody::Answer {
            choice_id: pending.id.clone(),
            selection: vec![Selection::None],
        })
}
