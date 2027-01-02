//! Jlore Jlards (§19, R10374000 on): what the search reads of the mode beyond the duel. A position's score adds
//! each side's Valor and Prophet and what its whole deck will give over the turns left (`mode_worth`); a
//! purchase is worth what it adds to that; and before the turn ends, what the mana left may still do counts too,
//! so a line that buys is weighed against one that plays. Every function answers for a game of the mode alone:
//! no other game reads this file past `state.jlards.is_some()`.

use indexmap::IndexMap;
use jackioh_engine::catalog::TRAP_TYPES;
use jackioh_engine::config::{
    COIN_DEF_ID, Difficulty, JLARDS_GLORY_THRESHOLDS, JLARDS_GOAL, JLARDS_HAND, TURN_CAP_PLAYER_TURNS,
};
use jackioh_engine::jlards::levels::draft_pool;
use jackioh_engine::jlards::shop::{is_locked, price_for};
use jackioh_engine::jlards::{Pile, PileKind, deal::starting_deck, owned_cards_of, rules_in, side_of};
use jackioh_engine::{
    ActionBody, CardDef, CardInstance, CardType, GameEvent, GameState, KeywordKind, PLAYER_IDS, PerPlayer,
    Phase, PlayerId, Rng, active_units_of, find_def, has_keyword, play_cost, query_cost, scripts_for,
    unit_view,
};

use crate::config::{AI_BUDGET, AI_EVAL, EvalWeights};
use crate::decide::decide_jlards_mind;
use crate::evaluate::{Prices, expected_turns_left, face_worth};
use crate::observe::HIDDEN_DEF_ID;
use crate::simulate::create_tally_counter;
use crate::skill::{plays_best, skill_miss_action_counted};
use crate::types::{AiOptions, AiStyle, Decision, DecisionReason, NodeCounter, SearchBudget, SearchStats};

/// The numbers of the mode's score, in the evaluation's points (a point of a hero's Health is about one).
/// A screen is training/improve.md's Jlards screen (SPEC §19.7).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct JlardsWeights {
    /// The goal's whole Valor: `valor` of it counts evenly, and `valor_late` with the fourth power of the share
    /// held, so that Valor pays little until enough of it is in sight to win by.
    pub valor: f64,
    pub valor_late: f64,
    /// Added to `valor` as the turn limit nears, where the side with more Valor wins.
    pub valor_cap: f64,
    /// Each Glory reward, once its threshold is reached.
    pub glory: [f64; JLARDS_GLORY_THRESHOLDS.len()],
    /// What a card fair for its cost gives when played: `fair` and `fair_per_cost` a mana.
    pub fair: f64,
    pub fair_per_cost: f64,
    /// How surely a card dearer than the mana beside it in a hand goes unplayed: the spread, in mana, of a hand's
    /// mana about its mean.
    pub mana_spread: f64,
    /// How many times the fair worth of its cost a Unit with no text may be worth.
    pub plain_over_fair: f64,
    /// What an attack point gives over the turns after it is played, while the other side has nothing in its way.
    pub open_attack: f64,
    /// The other side's Units, in points, at which half of that is stopped.
    pub open_guard: f64,
    /// How far a Unit's body may pass the fair worth of its cost while its text says something.
    pub body_over_fair: f64,
    /// The share of what a body lacks of the fair worth that its text is taken to make up.
    pub text_share: f64,
    /// A Radiant Spell's, Trap's or text's worth beside its base face's.
    pub radiant_text: f64,
    /// A mana left for the shop each turn, and the mana by which the second half is worth half as much.
    pub shop_mana: f64,
    pub shop_soft: f64,
    /// The turns left at which a mana for the shop is worth half of that.
    pub shop_turns: f64,
    /// A deck's coming turns beside a point on the board now.
    pub deck: f64,
    /// A later turn's play beside the turn before's.
    pub turn_share: f64,
    /// The turns each player is taken to play when nothing on the board says otherwise, and the least it is ever
    /// taken to have left.
    pub game_turns: f64,
    pub least_turns: f64,
    /// `expected_turns_left` counts the board alone: this many times it, and one more.
    pub board_turns: f64,
    /// A hand card the mana left can pay, beside what playing it gives.
    pub held: f64,
    /// Prophet towards the best Prophet pile, beside that card's worth.
    pub prophet: f64,
}

/// A screen is training/improve.md's Jlards screen (SPEC §19.7), `--a hard:name=value --b hard` on one build.
pub const JLARDS_WEIGHTS: JlardsWeights = JlardsWeights {
    valor: 50.0,
    valor_late: 100.0,
    valor_cap: 1200.0,
    glory: [2.0, 4.0, 6.0],
    fair: 1.0,
    fair_per_cost: 2.1,
    mana_spread: 1.2,
    plain_over_fair: 2.0,
    open_attack: 0.1,
    open_guard: 10.0,
    body_over_fair: 2.0,
    text_share: 0.7,
    radiant_text: 1.7,
    shop_mana: 2.0,
    shop_soft: 6.5,
    shop_turns: 4.0,
    deck: 0.6,
    turn_share: 0.92,
    game_turns: 13.0,
    least_turns: 2.0,
    board_turns: 1.5,
    held: 0.6,
    prophet: 0.7,
};

impl JlardsWeights {
    /// These weights with the one named `name` at `value`, for a simulation that tunes them.
    pub fn with(mut self, name: &str, value: f64) -> Result<JlardsWeights, String> {
        let weight = match name {
            "glory_1" => &mut self.glory[0],
            "glory_2" => &mut self.glory[1],
            "glory_3" => &mut self.glory[2],
            "valor" => &mut self.valor,
            "valor_late" => &mut self.valor_late,
            "valor_cap" => &mut self.valor_cap,
            "fair" => &mut self.fair,
            "fair_per_cost" => &mut self.fair_per_cost,
            "mana_spread" => &mut self.mana_spread,
            "plain_over_fair" => &mut self.plain_over_fair,
            "open_attack" => &mut self.open_attack,
            "open_guard" => &mut self.open_guard,
            "body_over_fair" => &mut self.body_over_fair,
            "text_share" => &mut self.text_share,
            "radiant_text" => &mut self.radiant_text,
            "shop_mana" => &mut self.shop_mana,
            "shop_soft" => &mut self.shop_soft,
            "shop_turns" => &mut self.shop_turns,
            "deck" => &mut self.deck,
            "turn_share" => &mut self.turn_share,
            "game_turns" => &mut self.game_turns,
            "least_turns" => &mut self.least_turns,
            "board_turns" => &mut self.board_turns,
            "held" => &mut self.held,
            "prophet" => &mut self.prophet,
            _ => return Err(format!("no weight \"{name}\"")),
        };
        *weight = value;
        Ok(self)
    }
}

/// The purchases a decision's root tries, and each step after it.
/// A screen is training/improve.md's Jlards screen (SPEC §19.7).
pub const JLARDS_ROOT_BUYS: usize = 4;
/// A screen is training/improve.md's Jlards screen (SPEC §19.7).
pub const JLARDS_STEP_BUYS: usize = 2;
/// The splits of a turn's mana between plays and the shop that `turn_worth` tries.
const MANA_SPLITS: i32 = 4;
/// Mana and costs are whole, so a hand a half short of a cost has it as often as not.
const HALF_A_MANA: f64 = 0.5;
/// The player turns before the turn limit in which `JlardsWeights::valor_cap` grows to its whole.
const CAP_NEARS: i32 = 20;
/// How late `JlardsWeights::valor_late` counts.
const VALOR_LATE_POWER: i32 = 4;
/// The concave part of playing a share of the hand: the best cards go first.
const PLAYED_SHARE: (f64, f64) = (1.5, 0.5);

/// The names a card's numbers go by in the catalog (`CardDef.params`).
const MANA_PARAM: &str = "mana";
const VALOR_PARAM: &str = "valor";
const PROPHET_PARAM: &str = "prophet";
const REFRESH_PARAM: &str = "refresh";

/// What the deck reckoning knows of one face of a card.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct CardRead {
    /// Mana and Valor it gives each time it is drawn, or played.
    pub mana: f64,
    pub valor: f64,
    /// What playing it takes and gives; 0 for a card that casts itself as it is drawn.
    pub cost: f64,
    pub power: f64,
    /// A Unit's Attack, if it may attack.
    pub attack: f64,
    /// The Prophet playing it gives, over its `power`.
    pub prophet: f64,
    pub on_draw: bool,
}

fn face_type(def: &CardDef, radiant: bool) -> CardType {
    let face = if radiant { &def.radiant } else { &def.base };
    face.type_.unwrap_or(def.type_)
}

/// Reads `def_id`'s face from the catalog alone.
pub fn card_read(state: &GameState, def_id: &str, radiant: bool, w: &JlardsWeights) -> CardRead {
    let Some(def) = find_def(Some(state), def_id) else {
        return CardRead::default();
    };
    let face = if radiant { &def.radiant } else { &def.base };
    let number = |key: &str| {
        def.params
            .iter()
            .flatten()
            .find(|param| param.key == key)
            .map_or(0.0, |param| {
                f64::from(if radiant { param.radiant } else { param.base })
            })
    };
    let losing = face.text.contains("Lose {valor}");
    let valor = if losing {
        -number(VALOR_PARAM)
    } else {
        number(VALOR_PARAM)
    };
    let scripts = scripts_for(state, def_id);
    let script = if radiant { &scripts.radiant } else { &scripts.base };
    let on_draw = script.flags().cast_on_draw == Some(true);
    let mana = if on_draw { number(MANA_PARAM) } else { 0.0 };
    let prophet = number(PROPHET_PARAM);
    if on_draw && (mana != 0.0 || valor != 0.0) {
        return CardRead {
            mana,
            valor,
            on_draw,
            ..CardRead::default()
        };
    }
    let cost = f64::from(query_cost(def));
    let fair = w.fair + w.fair_per_cost * cost;
    let power = if face_type(def, radiant) == CardType::Unit {
        let body = |face: &jackioh_engine::CardFace| {
            face_worth(
                face.attack.unwrap_or(0),
                face.health.unwrap_or(0),
                &face.keywords,
                &AI_EVAL,
            )
        };
        let base = body(&def.base);
        // What the text is taken to give is judged on the base face, which the cost is fair for.
        let text = if def.base.text.is_empty() || valor != 0.0 || prophet != 0.0 {
            0.0
        } else {
            w.text_share * (fair - base).max(0.0)
        };
        let (own, text) = if radiant {
            (body(&def.radiant), text * w.radiant_text)
        } else {
            (base, text)
        };
        let over = if def.base.text.is_empty() {
            w.plain_over_fair
        } else {
            w.body_over_fair
        };
        let most = fair * over * if radiant { w.radiant_text } else { 1.0 };
        own.min(most) + text
    } else if valor != 0.0 || prophet != 0.0 {
        0.0
    } else {
        fair * if radiant { w.radiant_text } else { 1.0 }
    };
    CardRead {
        mana: 0.0,
        valor,
        // Mana a play gives back pays for the next one.
        cost: if on_draw {
            0.0
        } else {
            (cost - number(REFRESH_PARAM) - number(MANA_PARAM)).max(0.0)
        },
        power,
        attack: if has_keyword(&face.keywords, KeywordKind::CantAttack) {
            0.0
        } else {
            f64::from(face.attack.unwrap_or(0))
        },
        prophet,
        on_draw,
    }
}

/// The costs a deck's cards are summed by: the last holds every dearer one.
const COSTS: usize = 11;

/// A deck's sums over `CardRead`.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct DeckRead {
    pub cards: f64,
    pub mana: f64,
    pub valor: f64,
    /// Of the cards that are played, by their cost.
    pub played: [Played; COSTS],
}

/// The cards of one cost.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Played {
    pub cards: f64,
    pub power: f64,
    pub attack: f64,
    pub prophet: f64,
}

/// What a deck's worth reads of the game around it.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Around {
    /// The Valor its owner holds, the turns it still gives, and what a Prophet is worth to them.
    pub valor: f64,
    pub turns: f64,
    pub prophet: f64,
    /// What an attack point gives beyond the `power` it is counted in.
    pub attack: f64,
}

impl DeckRead {
    pub fn add(&mut self, card: CardRead) {
        self.cards += 1.0;
        self.mana += card.mana;
        self.valor += card.valor;
        if !card.on_draw {
            let at = (card.cost.max(0.0) as usize).min(COSTS - 1);
            if let Some(row) = self.played.get_mut(at) {
                row.cards += 1.0;
                row.power += card.power;
                row.attack += card.attack;
                row.prophet += card.prophet;
            }
        }
    }

    fn with(mut self, card: CardRead) -> DeckRead {
        self.add(card);
        self
    }

    /// The share of the deck a turn's hand is.
    pub fn seen(&self) -> f64 {
        f64::from(JLARDS_HAND) / self.cards.max(f64::from(JLARDS_HAND))
    }
}

/// What one turn of `deck` gives the board and the next purchases, its mana split between them at its best.
fn turn_worth(deck: &DeckRead, around: &Around, w: &JlardsWeights) -> f64 {
    let seen = deck.seen();
    let turns = around.turns;
    let mana = seen * deck.mana;
    // The mana of the rest of the hand a card is in.
    let beside = deck.mana / (deck.cards - 1.0).max(1.0) * f64::from(JLARDS_HAND - 1);
    let (mut cost, mut power) = (0.0, 0.0);
    for (at, row) in deck.played.iter().enumerate() {
        if row.cards == 0.0 {
            continue;
        }
        let price = at as f64;
        let paid = seen / (1.0 + ((price - HALF_A_MANA - beside) / w.mana_spread).exp());
        cost += paid * price * row.cards;
        power += paid * (row.power + around.prophet * row.prophet + around.attack * row.attack);
    }
    let shop = |left: f64| {
        w.shop_mana * (turns / (turns + w.shop_turns)) * left * w.shop_soft / (left + w.shop_soft)
    };
    let most = cost.min(mana);
    (0..=MANA_SPLITS)
        .map(|split| {
            let spent = most * f64::from(split) / f64::from(MANA_SPLITS);
            let share = if cost > 0.0 { spent / cost } else { 1.0 };
            power * share * (PLAYED_SHARE.0 - PLAYED_SHARE.1 * share) + shop(mana - spent)
        })
        .fold(0.0, f64::max)
}

/// What `held` Valor is worth.
fn valor_worth(held: f64, w: &JlardsWeights) -> f64 {
    let share = (held / f64::from(JLARDS_GOAL)).clamp(0.0, 1.0);
    w.valor * share + w.valor_late * share.powi(VALOR_LATE_POWER)
}

/// The Glory rewards a side at `held` will reach by gaining `gained` more over the turns left, each worth the share of
/// those turns that comes after it: one reached at the end does nothing.
fn glory_ahead(held: f64, gained: f64, w: &JlardsWeights) -> f64 {
    if gained <= 0.0 {
        return 0.0;
    }
    JLARDS_GLORY_THRESHOLDS
        .iter()
        .map(|threshold| f64::from(*threshold))
        .zip(w.glory)
        .filter(|(threshold, _)| *threshold > held)
        .map(|(threshold, worth)| worth * ((held + gained - threshold) / gained).clamp(0.0, 1.0))
        .sum()
}

/// What `deck` gives its owner over the turns left.
fn deck_worth(deck: &DeckRead, around: &Around, w: &JlardsWeights) -> f64 {
    let (valor, turns) = (around.valor, around.turns);
    if turns <= 0.0 {
        return 0.0;
    }
    let whole = turns.floor();
    let mut sum = 0.0;
    let mut share = 1.0;
    let mut left = whole;
    while left >= 1.0 {
        sum += share;
        share *= w.turn_share;
        left -= 1.0;
    }
    sum += share * (turns - whole);
    let gained = deck.seen() * deck.valor * turns;
    w.deck * sum * turn_worth(deck, around, w) + valor_worth(valor + gained, w) - valor_worth(valor, w)
        + glory_ahead(valor, gained, w)
}

/// What a seat ever buys: everything, or a baseline's share of the shop.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum JlardsPlan {
    #[default]
    All,
    /// Resources and Valor alone.
    Money,
    /// Everything but Valor.
    NoValor,
    /// Draft and Prophet cards alone.
    Board,
}

impl JlardsPlan {
    pub fn buys(self, kind: PileKind) -> bool {
        match self {
            JlardsPlan::All => true,
            JlardsPlan::Money => matches!(kind, PileKind::Resource | PileKind::Valor),
            JlardsPlan::NoValor => kind != PileKind::Valor,
            JlardsPlan::Board => matches!(kind, PileKind::Draft | PileKind::Prophet),
        }
    }
}

/// What a decision is told of its seat in the mode: what it ever buys, and its weights.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct JlardsMind {
    pub plan: JlardsPlan,
    pub weights: JlardsWeights,
}

/// A screen is training/improve.md's Jlards screen (SPEC §19.7).
pub const JLARDS_MIND: JlardsMind = JlardsMind {
    plan: JlardsPlan::All,
    weights: JLARDS_WEIGHTS,
};

/// One pile's card for the seat that buys it, on one face.
#[derive(Clone, Debug, PartialEq)]
pub struct PileWorth {
    pub pile: String,
    pub radiant: bool,
    /// What the purchase adds to the deck over the turns left; a buying mistake moves it.
    pub worth: f64,
    /// `worth` less what `deck_worth` says of it, so that a purchase made counts what it was judged at.
    pub judged: f64,
}

/// What a decision's root knows of the mode, which every score of its search reads.
#[derive(Clone, Debug, PartialEq)]
pub struct JlardsPrices {
    pub seat: PlayerId,
    pub root_turn: i32,
    pub weights: JlardsWeights,
    /// The turns each side's deck still has to give, less those before a card bought now is drawn.
    pub turns: PerPlayer<f64>,
    /// Every card either side owns or may buy, on both faces.
    pub reads: IndexMap<(String, bool), CardRead>,
    /// The seat's purchases, best first.
    pub piles: Vec<PileWorth>,
    /// What a Prophet is worth to each side, and how many of them are.
    pub prophet: PerPlayer<(f64, f64)>,
    /// `Around.attack` of each side.
    pub attack: PerPlayer<f64>,
    /// How many purchases each side had made.
    bought: PerPlayer<usize>,
}

/// The turns `player` is taken to have left after this one.
fn turns_left(state: &GameState, decks: &PerPlayer<DeckRead>, w: &JlardsWeights) -> f64 {
    let started = f64::from(state.players[state.active].turns_started);
    let cap = f64::from((TURN_CAP_PLAYER_TURNS - state.turn).max(0) / 2);
    let mut turns = (w.game_turns - started).max(w.least_turns * 2.0);
    turns = turns.min(w.board_turns * f64::from(expected_turns_left(state)) + 1.0);
    for player in PLAYER_IDS {
        let deck = &decks[player];
        let rate = deck.seen() * deck.valor;
        if rate > 0.0 {
            let short = f64::from(JLARDS_GOAL - jackioh_engine::jlards::valor_of(state, player));
            turns = turns.min(short / rate + 1.0);
        }
    }
    turns.max(w.least_turns).min(cap.max(1.0))
}

impl JlardsPrices {
    /// `world` as the root of a decision of `seat`'s; `None` in any other game. `error` is how far its buying
    /// strays, as a share of a purchase's worth (`buy_error`), and `mind` what else is its own.
    pub fn root(world: &GameState, seat: PlayerId, error: f64, mind: &JlardsMind) -> Option<JlardsPrices> {
        let jlards = world.jlards.as_ref()?;
        let rules = rules_in(world);
        let left = (TURN_CAP_PLAYER_TURNS - world.turn).clamp(0, CAP_NEARS);
        let near = 1.0 - f64::from(left) / f64::from(CAP_NEARS);
        let w = &JlardsWeights {
            valor: mind.weights.valor + mind.weights.valor_cap * near * near,
            glory: if rules.glory {
                mind.weights.glory
            } else {
                Default::default()
            },
            ..mind.weights
        };
        let mut reads: IndexMap<(String, bool), CardRead> = IndexMap::new();
        let mut read = |def_id: &str, radiant: bool| {
            *reads
                .entry((def_id.to_string(), radiant))
                .or_insert_with(|| card_read(world, def_id, radiant, w))
        };
        let mut decks: PerPlayer<DeckRead> = PerPlayer::default();
        for player in PLAYER_IDS {
            for card in owned_cards_of(world, player) {
                if counts_in_deck(world, card) {
                    decks[player].add(read(&card.def_id, card.radiant));
                }
            }
        }
        let left = turns_left(world, &decks, w);
        let after_library = |player: PlayerId| {
            let wait = world.players[player].library.len() as f64 / f64::from(JLARDS_HAND);
            (left - wait).max(0.0)
        };
        let turns = PerPlayer::new(after_library(PlayerId::P1), after_library(PlayerId::P2));
        let attack = PerPlayer::new(
            attack_worth(world, PlayerId::P2, &decks, turns.p1, w),
            attack_worth(world, PlayerId::P1, &decks, turns.p2, w),
        );
        let added = |player: PlayerId, card: CardRead, prophet: f64| {
            let around = Around {
                valor: f64::from(jlards.sides[player].valor),
                turns: turns[player],
                prophet,
                attack: attack[player],
            };
            deck_worth(&decks[player].with(card), &around, w) - deck_worth(&decks[player], &around, w)
        };
        let sold = |pile: &&Pile| pile.left > 0 && mind.plan.buys(pile.kind);
        let mut prophet: PerPlayer<(f64, f64)> = PerPlayer::default();
        for pile in jlards
            .piles
            .iter()
            .filter(sold)
            .filter(|pile| pile.kind == PileKind::Prophet)
        {
            let card = read(&pile.def_id, false);
            for player in PLAYER_IDS {
                let rate = w.prophet * (added(player, card, 0.0).max(0.0) + w.held * card.power)
                    / f64::from(pile.price.max(1));
                let best = &mut prophet[player];
                if rate > best.0 {
                    *best = (rate, f64::from(pile.price));
                }
            }
        }
        let mut piles: Vec<PileWorth> = Vec::new();
        for pile in jlards.piles.iter().filter(sold) {
            for radiant in [false, true] {
                if radiant && !rules.radiant {
                    continue;
                }
                let card = read(&pile.def_id, radiant);
                let gain = added(seat, card, prophet[seat].0);
                let mistake = if error > 0.0 {
                    mistake_in(world, seat, pile, radiant, error)
                } else {
                    0.0
                };
                let judged = mistake * (gain.abs() + w.fair_per_cost);
                piles.push(PileWorth {
                    pile: pile.id.clone(),
                    radiant,
                    worth: gain + judged,
                    judged,
                });
            }
        }
        piles.sort_by(|a, b| b.worth.partial_cmp(&a.worth).unwrap_or(std::cmp::Ordering::Equal));
        Some(JlardsPrices {
            seat,
            root_turn: world.turn,
            weights: *w,
            turns,
            reads,
            piles,
            prophet,
            attack,
            bought: PerPlayer::new(jlards.sides.p1.bought.len(), jlards.sides.p2.bought.len()),
        })
    }

    fn read(&self, state: &GameState, card: &CardInstance) -> CardRead {
        // A key of two owned parts is asked for by a scan: a deck names a few dozen cards at most.
        self.reads
            .iter()
            .find(|((def_id, radiant), _)| *radiant == card.radiant && *def_id == card.def_id)
            .map_or_else(
                || card_read(state, &card.def_id, card.radiant, &self.weights),
                |(_, read)| *read,
            )
    }
}

/// What a point of Attack is worth against `foe`'s Units: on the field and in the deck, by the points a turn of
/// theirs puts down.
fn attack_worth(
    state: &GameState,
    foe: PlayerId,
    decks: &PerPlayer<DeckRead>,
    turns: f64,
    w: &JlardsWeights,
) -> f64 {
    let field: Vec<f64> = active_units_of(state, foe)
        .into_iter()
        .map(|unit| {
            let view = unit_view(state, unit);
            face_worth(view.attack, view.health, &view.keywords, &AI_EVAL)
        })
        .collect();
    let deck = &decks[foe];
    let units = deck.played.iter().filter(|row| row.attack > 0.0);
    let power: f64 = units.map(|row| row.power).sum();
    let guard = field.iter().sum::<f64>() + deck.seen() * power;
    w.open_attack * turns / (1.0 + guard / w.open_guard)
}

/// Whether `card` comes around with its owner's deck: no token, and nothing the seat has no face for.
fn counts_in_deck(state: &GameState, card: &CardInstance) -> bool {
    card.def_id != HIDDEN_DEF_ID && find_def(Some(state), &card.def_id).is_some_and(|def| !def.token)
}

/// A buying mistake, about -`error` to `error`: the same all turn for one pile and face, so that a plan holds
/// through a turn, and drawn from what both players see.
fn mistake_in(state: &GameState, seat: PlayerId, pile: &Pile, radiant: bool, error: f64) -> f64 {
    let valor = PLAYER_IDS.map(|player| jackioh_engine::jlards::valor_of(state, player));
    let key = format!("ai:jlards:{seat}:{}:{valor:?}:{}:{radiant}", state.turn, pile.id);
    let mut rng = Rng::new(&key, 0);
    // Two draws, so that small mistakes are the common ones.
    error * (rng.next() + rng.next() - 1.0) * 2.0
}

/// The weights the duel's evaluation reads in the mode: a hand goes to the graveyard at the turn's end, a library
/// comes around and mana left is lost, so none of them is worth anything by itself (`mode_worth` prices them).
pub(crate) fn mode_weights(w: &EvalWeights) -> EvalWeights {
    EvalWeights {
        hand_card: 0.0,
        hand_per_cost: 0.0,
        radiant_in_hand: 0.0,
        radiant_chaos_effect: 0.0,
        radiant_face_share: 0.0,
        extra_turn_in_hand: 0.0,
        graveyard_playable: 0.0,
        library_card: 0.0,
        library_marks: 0.0,
        library_created: 0.0,
        max_mana_upkeep: 0.0,
        lasting_max_mana: 0.0,
        ..*w
    }
}

/// The mode's part of `seat`'s score of `state`; 0 in any other game.
pub(crate) fn mode_worth(state: &GameState, seat: PlayerId, prices: &Prices) -> f64 {
    let kept;
    let root = match &prices.jlards {
        Some(root) => root,
        None => match JlardsPrices::root(state, seat, 0.0, &JLARDS_MIND) {
            Some(root) => {
                kept = root;
                &kept
            }
            None => return 0.0,
        },
    };
    let mine = side_worth(state, seat, root) - side_worth(state, seat.opponent(), root);
    if root.seat == seat && state.active == seat && state.turn == root.root_turn && state.phase == Phase::Main
    {
        mine + turn_potential(state, seat, root)
    } else {
        mine
    }
}

fn side_worth(state: &GameState, player: PlayerId, root: &JlardsPrices) -> f64 {
    let w = &root.weights;
    let Some(side) = side_of(state, player) else {
        return 0.0;
    };
    let mut deck = DeckRead::default();
    for card in owned_cards_of(state, player) {
        if counts_in_deck(state, card) {
            deck.add(root.read(state, card));
        }
    }
    let valor = f64::from(side.valor);
    let glory: f64 = w.glory.iter().take(side.glory.max(0) as usize).sum();
    let (rate, most) = root.prophet[player];
    let judged: f64 = if player == root.seat {
        side.bought
            .iter()
            .skip(root.bought[player])
            .filter_map(|bought| {
                root.piles
                    .iter()
                    .find(|pile| pile.pile == bought.def_id && pile.radiant == bought.radiant)
            })
            .map(|pile| pile.judged)
            .sum()
    } else {
        0.0
    };
    let around = Around {
        valor,
        turns: root.turns[player],
        prophet: rate,
        attack: root.attack[player],
    };
    deck_worth(&deck, &around, w)
        + valor_worth(valor, w)
        + glory
        + rate * f64::from(side.prophet).min(most)
        + judged
}

/// Whether `seat` could pay for `pile` now with `mana`, and what for.
fn affordable(state: &GameState, seat: PlayerId, pile: &Pile, radiant: bool, mana: i32) -> Option<i32> {
    if pile.left <= 0 || pile.kind == PileKind::Prophet || is_locked(state, pile) {
        return None;
    }
    let price = price_for(state, seat, pile, radiant);
    (price <= mana).then_some(price)
}

/// What the turn may still do with the mana left: the hand cards it pays for at `held` of their worth, and the
/// best purchases, whichever goes first.
fn turn_potential(state: &GameState, seat: PlayerId, root: &JlardsPrices) -> f64 {
    let w = &root.weights;
    let Some(jlards) = &state.jlards else {
        return 0.0;
    };
    let side = &state.players[seat];
    let mana = side.mana.current;
    let mut hand: Vec<(i32, f64)> = side
        .hand
        .iter()
        .map(|card| {
            (
                play_cost(state, card).max(0),
                w.held * root.read(state, card).power,
            )
        })
        .filter(|(cost, worth)| *cost <= mana && *worth > 0.0)
        .collect();
    hand.sort_by(|a, b| {
        let per_mana = |(cost, worth): &(i32, f64)| worth / f64::from(cost + 1);
        per_mana(b)
            .partial_cmp(&per_mana(a))
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    let play = |mut left: i32| {
        let mut worth = 0.0;
        for (cost, gain) in &hand {
            if *cost <= left {
                left -= cost;
                worth += gain;
            }
        }
        (worth, left)
    };
    let buys = jlards.sides[seat].buys.max(0) as usize;
    let buy = |mut left: i32| {
        let mut worth = 0.0;
        for entry in root.piles.iter().take_while(|entry| entry.worth > 0.0) {
            if left < 0 {
                break;
            }
            let Some(price) = jlards
                .piles
                .iter()
                .find(|pile| pile.id == entry.pile)
                .and_then(|pile| affordable(state, seat, pile, entry.radiant, left))
            else {
                continue;
            };
            left -= price;
            worth += entry.worth;
            return (worth, left);
        }
        (worth, left)
    };
    let buy_all = |mut left: i32| {
        let mut worth = 0.0;
        for _ in 0..buys {
            let (gain, rest) = buy(left);
            if gain <= 0.0 {
                break;
            }
            worth += gain;
            left = rest;
        }
        (worth, left)
    };
    let (played, left) = play(mana);
    let plays_first = played + buy_all(left).0;
    let (bought, left) = buy_all(mana);
    plays_first.max(bought + play(left).0)
}

/// The purchases of `buys` worth a try, best first: at most `most` of those with mana, and each Prophet card.
pub(crate) fn ranked_buys(
    state: &GameState,
    seat: PlayerId,
    buys: Vec<ActionBody>,
    most: usize,
    prices: &Prices,
) -> Vec<ActionBody> {
    let kept;
    let root = match &prices.jlards {
        Some(root) => root,
        None => match JlardsPrices::root(state, seat, 0.0, &JLARDS_MIND) {
            Some(root) => {
                kept = root;
                &kept
            }
            None => return Vec::new(),
        },
    };
    let is_prophet = |id: &str| {
        jackioh_engine::jlards::shop::pile_by_id(state, id).is_some_and(|pile| pile.kind == PileKind::Prophet)
    };
    let mut with_mana = 0;
    let mut kept = Vec::new();
    for entry in &root.piles {
        let action = buys.iter().find(|buy| {
            matches!(buy, ActionBody::Buy { pile, radiant }
                if *pile == entry.pile && (*radiant == Some(true)) == entry.radiant)
        });
        let Some(action) = action else {
            continue;
        };
        if is_prophet(&entry.pile) {
            kept.push(action.clone());
        } else if entry.worth > 0.0 && with_mana < most {
            with_mana += 1;
            kept.push(action.clone());
        }
    }
    kept
}

/// Whether `action` is a purchase that cannot help win this turn: one with mana goes to the graveyard.
pub(crate) fn buys_for_later(state: &GameState, action: &ActionBody) -> bool {
    let ActionBody::Buy { pile, .. } = action else {
        return false;
    };
    jackioh_engine::jlards::shop::pile_by_id(state, pile).is_some_and(|pile| pile.kind != PileKind::Prophet)
}

/// R10374002: a simulated turn's end, `ender`'s own or R82's after its last purchase, deals the next hand from a
/// sampled library, so the Valor that hand happened to give says nothing about the line: it is taken back off
/// `next`, and the deck's coming turns count it at its mean (`deck_worth`). A deal that wins the game stands.
pub(crate) fn settle_deal(next: &mut GameState, events: &[GameEvent], ender: PlayerId) {
    if next.jlards.is_none() || next.result.is_some() {
        return;
    }
    let dealt = events
        .iter()
        .skip_while(|event| !matches!(event, GameEvent::TurnEnded { player, .. } if *player == ender))
        .skip_while(|event| !matches!(event, GameEvent::BuysChanged { player, .. } if *player == ender));
    let (mut gained, mut reached) = (0, 0);
    for event in dealt {
        match event {
            GameEvent::ValorChanged { player, amount, .. } if *player == ender => gained += amount,
            GameEvent::GloryReached { player, .. } if *player == ender => reached += 1,
            GameEvent::TurnStarted { .. } => break,
            _ => {}
        }
    }
    if (gained, reached) == (0, 0) {
        return;
    }
    if let Some(jlards) = next.jlards.as_mut() {
        let side = &mut jlards.sides[ender];
        side.valor -= gained;
        side.glory -= reached;
        jackioh_engine::views::hold_still(next);
    }
}

/// The mode's part of a position's signature: two orders of the same purchases are one position.
pub(crate) fn signature(state: &GameState, seat: PlayerId) -> Option<String> {
    let jlards = state.jlards.as_ref()?;
    let part = |player: PlayerId| {
        let side = &jlards.sides[player];
        let mut bought: Vec<String> = side
            .bought
            .iter()
            .filter(|bought| bought.turn == state.turn)
            .map(|bought| format!("{}{}", bought.def_id, if bought.radiant { "*" } else { "" }))
            .collect();
        bought.sort();
        format!(
            "{}/{}/{}/{}/{}{}/{}",
            side.valor,
            side.prophet,
            side.buys,
            side.glory,
            side.next_buy.discount,
            if side.next_buy.to_hand { "h" } else { "" },
            bought.join(",")
        )
    };
    let locked: Vec<&str> = jlards
        .piles
        .iter()
        .filter(|pile| is_locked(state, pile))
        .map(|pile| pile.id.as_str())
        .collect();
    Some(format!(
        "J{}|{}|{}",
        part(seat),
        part(seat.opponent()),
        locked.join(",")
    ))
}

/// A card of a deck by its definition and whether it is Radiant.
pub(crate) type Owned = (String, bool);

/// Both players' decks as the table can count them, for `determinize`: the starting deck, The Coin, and every
/// purchase, less the cards `seat` can see.
pub(crate) fn unseen_deck(public: &GameState, player: PlayerId) -> Option<Vec<Owned>> {
    let side = side_of(public, player)?;
    let mut deck: Vec<Owned> = starting_deck(rules_in(public).complexity)
        .into_iter()
        .map(|def_id| (def_id, false))
        .collect();
    if player == PlayerId::P2 {
        deck.push((COIN_DEF_ID.to_string(), false));
    }
    deck.extend(
        side.bought
            .iter()
            .map(|bought| (bought.def_id.clone(), bought.radiant)),
    );
    let seen = owned_cards_of(public, player)
        .into_iter()
        .chain(&public.players[player].exile);
    for card in seen {
        if card.def_id == HIDDEN_DEF_ID {
            continue;
        }
        let at = deck
            .iter()
            .position(|(def_id, radiant)| *def_id == card.def_id && *radiant == card.radiant)
            .or_else(|| deck.iter().position(|(def_id, _)| *def_id == card.def_id));
        if let Some(at) = at {
            deck.remove(at);
        }
    }
    Some(deck)
}

/// The draft pool of this game's level, which a hidden card the count cannot explain (a Glory reward, one an effect made) is drawn from.
pub(crate) fn draft_ids(public: &GameState) -> Vec<String> {
    draft_pool(rules_in(public).complexity)
        .into_iter()
        .map(str::to_string)
        .collect()
}

/// The Traps a face-down card of `player`'s may be: those of their unseen deck, or of the draft pool.
pub(crate) fn trap_ids(public: &GameState, unseen: &[Owned]) -> Vec<String> {
    let is_trap = |def_id: &str| {
        find_def(Some(public), def_id).is_some_and(|def| {
            TRAP_TYPES.contains(&def.type_) || jackioh_engine::alt_play::prints_cloaked(def)
        })
    };
    let mut ids: Vec<String> = Vec::new();
    for (def_id, _) in unseen {
        if is_trap(def_id) && !ids.contains(def_id) {
            ids.push(def_id.clone());
        }
    }
    if ids.is_empty() {
        ids = draft_ids(public).into_iter().filter(|id| is_trap(id)).collect();
    }
    ids
}

/// Deals `player`'s hidden hand and library from `unseen`: the hand from the cards that do not cast themselves,
/// the library from the rest, shuffled.
pub(crate) fn deal_hidden(next: &mut GameState, player: PlayerId, unseen: &[Owned], rng: &mut Rng) {
    let on_draw = |def_id: &str| scripts_for(next, def_id).base.flags().cast_on_draw == Some(true);
    let (cast, held): (Vec<Owned>, Vec<Owned>) =
        unseen.iter().cloned().partition(|(def_id, _)| on_draw(def_id));
    let mut held = rng.shuffle(&held);
    let draft = draft_ids(next);
    let spare = |rng: &mut Rng| {
        let at = rng.int(draft.len() as i32) as usize;
        (draft.get(at).cloned().unwrap_or_default(), false)
    };
    let hidden = |card: &&mut CardInstance| card.def_id == HIDDEN_DEF_ID;
    let side = &mut next.players[player];
    for card in side.hand.iter_mut().filter(hidden) {
        let (def_id, radiant) = held.pop().unwrap_or_else(|| spare(rng));
        card.def_id = def_id;
        card.radiant = radiant;
    }
    held.extend(cast);
    let mut rest = rng.shuffle(&held);
    for card in side.library.iter_mut().filter(hidden) {
        let (def_id, radiant) = rest.pop().unwrap_or_else(|| spare(rng));
        card.def_id = def_id;
        card.radiant = radiant;
    }
}

/// How the AI plays the mode at one strength of the practice game.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct JlardsTier {
    pub budget: SearchBudget,
    /// Its temperature is also how far its buying strays (`JLARDS_BUY_ERROR`).
    pub style: AiStyle,
    /// The chance a decision follows the AI, else the skill miss (R747000).
    pub skill: f64,
    pub mind: JlardsMind,
}

/// The simulations' cheap player (`cargo jackioh jlards-sim`), for hundreds of games a minute.
pub const JLARDS_QUICK: JlardsTier = JlardsTier {
    budget: SearchBudget {
        nodes: 60,
        lethal_nodes: 10,
        determinizations: 1,
        beam_width: 1,
        root_branching: 8,
        branching: 3,
        max_depth: 5,
        finalists: 1,
    },
    style: crate::config::AI_STYLE_EXACT,
    skill: 1.0,
    mind: JLARDS_MIND,
};

/// How far a purchase's worth strays, as a share of it, for each point of `AiStyle.temperature`.
/// Its screen is the Jlards screen at `--a medium`: Hard's temperature is 0, so a `--a hard` run never reads it.
pub const JLARDS_BUY_ERROR: f64 = 0.4;

/// How far a decision under `style` strays in its buying: a seat that plays loosely buys loosely.
pub(crate) fn buy_error(style: &AiStyle) -> f64 {
    JLARDS_BUY_ERROR * style.temperature.max(0.0)
}

/// R10374003: the mode takes no handicap, so its strengths differ in how the AI plays.
pub fn jlards_tier(difficulty: Difficulty) -> JlardsTier {
    match difficulty {
        Difficulty::Easy => JlardsTier {
            budget: SearchBudget {
                nodes: 150,
                lethal_nodes: 40,
                determinizations: 1,
                beam_width: 2,
                root_branching: 10,
                branching: 4,
                max_depth: 6,
                finalists: 2,
            },
            style: AiStyle {
                temperature: 3.0,
                missed_lethal_chance: 0.4,
            },
            skill: 0.4,
            mind: JLARDS_MIND,
        },
        Difficulty::Medium => JlardsTier {
            budget: SearchBudget {
                nodes: 400,
                lethal_nodes: 100,
                determinizations: 2,
                beam_width: 3,
                root_branching: 14,
                branching: 5,
                max_depth: 7,
                finalists: 3,
            },
            style: AiStyle {
                temperature: 1.0,
                missed_lethal_chance: 0.1,
            },
            skill: 0.8,
            mind: JLARDS_MIND,
        },
        Difficulty::Hard => JlardsTier {
            budget: AI_BUDGET,
            style: crate::config::AI_STYLE_EXACT,
            skill: 1.0,
            mind: JLARDS_MIND,
        },
    }
}

/// `decide` for a game of the mode at one of its strengths; `options.budget` is the strength's own.
pub fn decide_jlards(
    state: &GameState,
    seat: PlayerId,
    options: &mut AiOptions,
    difficulty: Difficulty,
) -> Option<Decision> {
    decide_jlards_at(state, seat, options, &jlards_tier(difficulty))
}

/// `decide_jlards` at any strength, with any plan and weights.
pub fn decide_jlards_at(
    state: &GameState,
    seat: PlayerId,
    options: &mut AiOptions,
    tier: &JlardsTier,
) -> Option<Decision> {
    options.budget = tier.budget;
    if plays_best(tier.skill, &mut options.rng) {
        return decide_jlards_mind(state, seat, options, &tier.style, tier.mind);
    }
    let tally = create_tally_counter();
    let action = skill_miss_action_counted(state, seat, &mut options.rng, &tally)?;
    Some(Decision {
        line: vec![action.clone()],
        action,
        reason: DecisionReason::Search,
        // R7672000: a miss searches nothing, but the panics its probes caught count as a search's do.
        stats: SearchStats {
            sim_errors: tally.sim_errors(),
            sim_panics: tally.sim_panics(),
            ..SearchStats::default()
        },
        first_sim_panic: tally.first_sim_panic(),
    })
}
