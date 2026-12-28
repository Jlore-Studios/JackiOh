//! The Vainglorious rank system (R7771000 to R7771007), on while a ranked Field Spell (`Script.ranks`) stands.

use crate::config::{
    NATURAL_RANK_MAX, NATURAL_RANK_MIN, RANK_BONUS_TOP, RANK_BONUS_TOP_FROM, RANK_BONUSES, RANK_MIN,
    RankBonus,
};
use crate::script::{EffectContext, EngineSink};
use crate::state::{CardInstance, GameState, find_instance, find_instance_mut};
use crate::wire::{Keyword, PLAYER_IDS, PlayerId, ZoneName};

/// R7771005: when the memory makes a play Radiant.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RankMemory {
    Lower,
    LowerOrEqual,
}

/// R7771000: a ranked Field Spell's lines.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct RankText {
    pub boost: i32,
    pub fight: bool,
    pub bonus: bool,
    pub memory: Option<RankMemory>,
    /// R9131004: `memory` judges both players' plays, each against their own last.
    pub memory_for_both: bool,
}

impl RankText {
    /// R7771001: a face BOOSTing by `RANK_BOOST`.
    pub fn boosting(radiant: bool) -> RankText {
        RankText {
            boost: crate::config::RANK_BOOST.on(radiant),
            ..RankText::default()
        }
    }
}

/// R7771006: a fusion's ranked texts as one.
pub fn combined(texts: impl IntoIterator<Item = RankText>) -> Option<RankText> {
    texts.into_iter().reduce(|held, text| RankText {
        boost: held.boost + text.boost,
        fight: held.fight || text.fight,
        bonus: held.bonus || text.bonus,
        memory: match (held.memory, text.memory) {
            (Some(RankMemory::LowerOrEqual), _) | (_, Some(RankMemory::LowerOrEqual)) => {
                Some(RankMemory::LowerOrEqual)
            }
            (held, text) => held.or(text),
        },
        memory_for_both: held.memory_for_both || text.memory_for_both,
    })
}

/// A standing ranked Field Spell, in §10.4's aura order (R68).
#[derive(Clone, Debug)]
pub struct RankSource {
    pub card: CardInstance,
    pub text: RankText,
}

/// R7771000: the acting, non-Vanilla ranked Field Spells.
pub fn rank_sources(state: &GameState) -> Vec<RankSource> {
    crate::layers::aura_sources_with(state, crate::texts::Feature::ranks)
        .into_iter()
        .filter(|card| !card.vanilla)
        .filter_map(|card| {
            let text = crate::scripts::script_of(state, card).ranks?;
            Some(RankSource {
                card: card.clone(),
                text,
            })
        })
        .collect()
}

/// R7771000: whether a ranked Field Spell stands.
pub fn ranks_on(state: &GameState) -> bool {
    !rank_sources(state).is_empty()
}

/// R7771001: a Unit on the field.
fn is_unit_on_field(state: &GameState, card: &CardInstance) -> bool {
    crate::zones::acts_on_field(state, card) && crate::zones::in_units_row_or_standing(state, card)
}

/// R7771001: `player`'s summed BOOST, each source's moved by its tunes.
fn boost_for(state: &GameState, sources: &[RankSource], player: PlayerId) -> i32 {
    sources
        .iter()
        .filter(|source| source.card.controller == player)
        .map(|source| crate::params::declared_or(state, &source.card, "boost", source.text.boost))
        .sum()
}

/// `rank_of` against sources already read.
fn rank_under(state: &GameState, sources: &[RankSource], card: &CardInstance) -> Option<i32> {
    if sources.is_empty() {
        return None;
    }
    let natural = card.rank?;
    let mut rank = natural + card.rank_shift.unwrap_or(0);
    if is_unit_on_field(state, card) {
        rank += boost_for(state, sources, card.controller);
    }
    Some(rank.max(RANK_MIN))
}

/// R7771000: a card's rank now, `None` while the system is off or before it is drawn.
pub fn rank_of(state: &GameState, card: &CardInstance) -> Option<i32> {
    // No card holds a natural rank until a ranked Field Spell has stood, so a game without one never scans.
    card.rank?;
    rank_under(state, &rank_sources(state), card)
}

/// R7771003: a rank's bonus effect.
pub fn bonus_at(rank: i32) -> RankBonusSet {
    let rank = rank.max(RANK_MIN);
    let from = if rank >= RANK_BONUS_TOP {
        RANK_BONUS_TOP_FROM
    } else {
        rank
    };
    let to = rank.min(RANK_BONUS_TOP - 1);
    let mut set = RankBonusSet::default();
    for at in from..=to {
        if let Some(bonus) = usize::try_from(at).ok().and_then(|at| RANK_BONUSES.get(at)) {
            set.add(bonus);
        }
    }
    set
}

/// R7771003: the table's entries a rank gathers.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct RankBonusSet {
    pub keywords: Vec<Keyword>,
    pub destroyed_at_end_of_turn: bool,
    pub hit_cap: Option<i32>,
    pub allures_damaged: bool,
    pub always_radiant: bool,
}

impl RankBonusSet {
    fn add(&mut self, bonus: &RankBonus) {
        for keyword in bonus.keywords {
            // §6.1: a keyword is had once.
            if !self.keywords.contains(keyword) {
                self.keywords.push(keyword.clone());
            }
        }
        self.destroyed_at_end_of_turn |= bonus.destroyed_at_end_of_turn;
        self.hit_cap = match (self.hit_cap, bonus.hit_cap) {
            (Some(held), Some(cap)) => Some(held.min(cap)),
            (held, cap) => held.or(cap),
        };
        self.allures_damaged |= bonus.allures_damaged;
        self.always_radiant |= bonus.always_radiant;
    }
}

/// R7771003: a Unit's bonus effect under a bonus aura.
pub fn bonus_of(state: &GameState, card: &CardInstance) -> Option<RankBonusSet> {
    // Every unit read comes here: no natural rank, no scan.
    card.rank?;
    let sources = rank_sources(state);
    if !sources.iter().any(|source| source.text.bonus) || !is_unit_on_field(state, card) {
        return None;
    }
    rank_under(state, &sources, card).map(bonus_at)
}

/// R7771003: the bonus keywords, on layer 5.
pub fn bonus_keywords(state: &GameState, card: &CardInstance) -> Vec<Keyword> {
    bonus_of(state, card).map_or_else(Vec::new, |bonus| bonus.keywords)
}

/// R7771003: "Worthy Foe rk4"'s hit cap (§4.4 step 3).
pub fn bonus_hit_cap(state: &GameState, card: &CardInstance) -> Option<i32> {
    bonus_of(state, card).and_then(|bonus| bonus.hit_cap)
}

/// The first source holding a rule.
fn first_source(state: &GameState, holds: impl Fn(&RankText) -> bool) -> Option<CardInstance> {
    rank_sources(state)
        .into_iter()
        .find(|source| holds(&source.text))
        .map(|source| source.card)
}

/// R7771000: the state check's draws of natural ranks; R7771003: Always Radiant.
pub fn settle_ranks(sink: &mut EngineSink<'_>) {
    if !ranks_on(sink.state) {
        return;
    }
    let unranked: Vec<String> = crate::state::every_instance(sink.state)
        .filter(|card| card.rank.is_none())
        .filter(|card| !matches!(card.zone.z(), ZoneName::Library | ZoneName::Exile))
        .map(|card| card.id.clone())
        .collect();
    for id in unranked {
        let natural = NATURAL_RANK_MIN + sink.rng.int(NATURAL_RANK_MAX - NATURAL_RANK_MIN + 1);
        if let Some(card) = find_instance_mut(sink.state, &id) {
            card.rank = Some(natural);
        }
    }
    make_always_radiant(sink);
}

/// R7771003: rank 9's "Always Radiant".
fn make_always_radiant(sink: &mut EngineSink<'_>) {
    let Some(source) = first_source(sink.state, |text| text.bonus) else {
        return;
    };
    let owed: Vec<CardInstance> = PLAYER_IDS
        .into_iter()
        .flat_map(|player| crate::zones::active_units_of(sink.state, player))
        .filter(|unit| !unit.radiant)
        .filter(|unit| bonus_of(sink.state, unit).is_some_and(|bonus| bonus.always_radiant))
        .cloned()
        .collect();
    if owed.is_empty() {
        return;
    }
    let mut ctx = source_context(sink, &source);
    for unit in owed {
        crate::effects::radiant::make_radiant(&mut ctx, &unit);
    }
}

/// A context for a ranked Field Spell's text.
fn source_context<'b>(sink: &'b mut EngineSink<'_>, source: &CardInstance) -> EffectContext<'b> {
    crate::resolve::make_context(
        sink,
        Some(source),
        crate::resolve::HookOptions {
            controller: Some(source.controller),
            ..crate::resolve::HookOptions::default()
        },
    )
}

/// R7771003: rank 0's "End of turn: Destroy this".
pub fn destroy_unranked_at_end_of_turn(sink: &mut EngineSink<'_>, player: PlayerId) {
    let Some(source) = first_source(sink.state, |text| text.bonus) else {
        return;
    };
    let doomed: Vec<CardInstance> = crate::zones::active_units_of(sink.state, player)
        .into_iter()
        .filter(|unit| bonus_of(sink.state, unit).is_some_and(|bonus| bonus.destroyed_at_end_of_turn))
        .cloned()
        .collect();
    if doomed.is_empty() {
        return;
    }
    let mut ctx = source_context(sink, &source);
    for unit in doomed {
        crate::effects::destroy::mark_destroyed_by(&mut ctx, &unit);
    }
}

/// R7771003: rank 7's Allure on damage.
pub fn allure_on_damage(sink: &mut EngineSink<'_>, source: &CardInstance, target: &CardInstance, dealt: i32) {
    if dealt < 1 {
        return;
    }
    let Some(source) = find_instance(sink.state, &source.id).cloned() else {
        return;
    };
    if source.controller == target.controller
        || !bonus_of(sink.state, &source).is_some_and(|bonus| bonus.allures_damaged)
    {
        return;
    }
    // One Allure per target per side.
    let allured = sink.state.delayed.iter().any(|delayed| {
        delayed.owner == source.controller
            && delayed.watch.as_deref() == Some(target.id.as_str())
            && delayed.resume.hook == crate::effects::delay::DELAYED_ALLURE_HOOK
    });
    if allured {
        return;
    }
    let mut ctx = source_context(sink, &source);
    let allure = crate::effects::delay::allure_unit(crate::effects::delay::AllureUnitArgs {
        instance_id: Some(target.id.clone()),
        ..crate::effects::delay::AllureUnitArgs::default()
    });
    crate::resolve::apply_effects(&[allure], &mut ctx);
}

/// R7771002: how VG #209's fight would end, read with no draw, for `fight` and the combat forecast.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FightCall {
    Unfought,
    Loser(String),
    /// A tie a coin decides.
    Coin,
}

/// R7771002: the fight's call as `attacker` attacks `defender`.
pub fn fight_call(state: &GameState, attacker: &CardInstance, defender: &CardInstance) -> FightCall {
    // R9663030: nothing fights a card in a hand.
    if attacker.rank.is_none() || defender.rank.is_none() || crate::hand_attack::in_own_hand(attacker) {
        return FightCall::Unfought;
    }
    let sources = rank_sources(state);
    let fighters: Vec<&RankSource> = sources.iter().filter(|source| source.text.fight).collect();
    if fighters.is_empty() {
        return FightCall::Unfought;
    }
    let (Some(attacking), Some(defending)) = (
        rank_under(state, &sources, attacker),
        rank_under(state, &sources, defender),
    ) else {
        return FightCall::Unfought;
    };
    let holds = |player: PlayerId| fighters.iter().any(|source| source.card.controller == player);
    let loser = match attacking.cmp(&defending) {
        std::cmp::Ordering::Less => attacker,
        std::cmp::Ordering::Greater => defender,
        std::cmp::Ordering::Equal => {
            let one_side = attacker.controller == defender.controller;
            match (holds(attacker.controller), holds(defender.controller)) {
                (true, false) if !one_side => defender,
                (false, true) if !one_side => attacker,
                _ => return FightCall::Coin,
            }
        }
    };
    FightCall::Loser(loser.id.clone())
}

/// R7771002: VG #209's fight as a Unit attacks a Unit (§4.2 step 5): the lower rank is destroyed; a tie goes to
/// the lone fight-source side, else a coin. Returns whether it fought.
pub fn fight(sink: &mut EngineSink<'_>, attacker: &CardInstance, defender: &CardInstance) -> bool {
    let loser = match fight_call(sink.state, attacker, defender) {
        FightCall::Unfought => return false,
        FightCall::Loser(id) if id == attacker.id => attacker,
        FightCall::Loser(_) => defender,
        FightCall::Coin => {
            if sink.rng.coin() {
                attacker
            } else {
                defender
            }
        }
    };
    let sources = rank_sources(sink.state);
    let fighters: Vec<&RankSource> = sources.iter().filter(|source| source.text.fight).collect();
    let Some(first) = fighters.first() else {
        return false;
    };
    // Source: the winner's fight source, else the first.
    let winner = if loser.id == attacker.id {
        defender.controller
    } else {
        attacker.controller
    };
    let source = fighters
        .iter()
        .find(|source| source.card.controller == winner)
        .unwrap_or(first)
        .card
        .clone();
    let loser = loser.clone();
    let mut ctx = source_context(sink, &source);
    crate::effects::destroy::mark_destroyed_by(&mut ctx, &loser);
    true
}

/// R7771005: whether a memory makes this play Radiant (§10.5 steps 1 and 3), by its unboosted rank.
pub fn memory_makes_radiant(state: &GameState, player: PlayerId, card: &CardInstance) -> bool {
    let Some(last) = last_played_rank(state, player) else {
        return false;
    };
    let sources = rank_sources(state);
    let Some(rank) = rank_under(state, &sources, card) else {
        return false;
    };
    sources
        .iter()
        .filter(|source| source.text.memory_for_both || source.card.controller == player)
        .filter_map(|source| source.text.memory)
        .any(|memory| match memory {
            RankMemory::Lower => rank < last,
            RankMemory::LowerOrEqual => rank <= last,
        })
}

/// R9131004: the rank `player`'s next play is judged against, `None` before a play while ranks stood.
pub fn last_played_rank(state: &GameState, player: PlayerId) -> Option<i32> {
    state.players[player].last_played_rank
}

/// R7771005, R9686003: §10.5 step 4 remembers a played card's rank, a Unit's BOOSTED (R767000: once unboosted).
pub fn remember_played(state: &mut GameState, player: PlayerId, card: &CardInstance) {
    if !ranks_on(state) {
        return;
    }
    let Some(natural) = card.rank else {
        return;
    };
    let unboosted = (natural + card.rank_shift.unwrap_or(0)).max(RANK_MIN);
    let boosted = find_instance(state, &card.id).and_then(|live| rank_of(state, live));
    let rank = if crate::catalog::remembers_boosts() {
        boosted.unwrap_or(unboosted)
    } else {
        unboosted
    };
    state.players[player].last_played_rank = Some(rank);
}

/// R7771004: ranked Units, highest first, ties in lane order.
pub fn units_by_rank(state: &GameState, player: PlayerId) -> Vec<(CardInstance, i32)> {
    let sources = rank_sources(state);
    let mut ranked: Vec<(CardInstance, i32)> = crate::zones::active_units_of(state, player)
        .into_iter()
        .filter_map(|unit| rank_under(state, &sources, unit).map(|rank| (unit.clone(), rank)))
        .collect();
    // Stable: ties keep lane order.
    ranked.sort_by_key(|(_, rank)| std::cmp::Reverse(*rank));
    ranked
}

/// R7771004 (VG #211): `player`'s highest-ranked Unit.
pub fn highest_ranked_unit(state: &GameState, player: PlayerId) -> Option<CardInstance> {
    units_by_rank(state, player)
        .into_iter()
        .next()
        .map(|(unit, _)| unit)
}

/// R7771000: the rank a view shows.
pub fn shown_rank(state: &GameState, card: &CardInstance) -> Option<i32> {
    rank_of(state, card)
}
