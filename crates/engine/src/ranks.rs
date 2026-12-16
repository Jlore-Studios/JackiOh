//! The Vainglorious rank system (issue #7771, E29; VG #209 to #213): R7771000 to R7771006.
//!
//! A ranked Field Spell (`Script.ranks`, "Cards are affected by Vainglorious Rank system") turns the system on
//! while it stands, on either side. Then every card in a hand, a graveyard or on the field has a rank: its
//! natural rank (`CardInstance.rank`, drawn once and kept, R7771000), plus its rank shifts this stay
//! (`CardInstance.rank_shift`, R7771004), plus, for a Unit on the field, every BOOST its controller's ranked
//! Field Spells give (R7771001), never below `RANK_MIN`. Each text a ranked Field Spell holds is one rule here:
//! the fight before combat (`fight`, R7771002), the bonus effects (`bonus_of`, R7771003) and the played
//! rank's memory (`memory_makes_radiant`, R7771005). Many sources of one rule act as one (R7771006).
//!
//! No rank is drawn and no rule reads one while no ranked Field Spell stands, so no other game draws, plays
//! or hashes differently.

use crate::config::{
    NATURAL_RANK_MAX, NATURAL_RANK_MIN, RANK_BONUS_TOP, RANK_BONUS_TOP_FROM, RANK_BONUSES, RANK_MIN,
    RankBonus,
};
use crate::script::{EffectContext, EngineSink};
use crate::state::{CardInstance, GameState, find_instance, find_instance_mut};
use crate::wire::{Keyword, PLAYER_IDS, PlayerId, ZoneName};

/// R7771005: when VG #212's memory makes a played card Radiant.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RankMemory {
    /// "a card that is a lower rank than the previous card" (#212's base face).
    Lower,
    /// "equal to or a lower rank" (#212's Radiant face).
    LowerOrEqual,
}

/// R7771000: what a ranked Field Spell's face says, each line one rule of `ranks.rs`. A face that prints the
/// line "Cards are affected by Vainglorious Rank system" declares one, whatever else it holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct RankText {
    /// "Your units are BOOSTED N ranks" (`RANK_BOOST`, R7771001).
    pub boost: i32,
    /// VG #209: "When a unit attacks another unit the unit with the lower rank is destroyed" (R7771002).
    pub fight: bool,
    /// VG #210: "Units gain their Bonus effect from their rank" (R7771003).
    pub bonus: bool,
    /// VG #212: "Remember the rank of the last card you played…" (R7771005).
    pub memory: Option<RankMemory>,
}

impl RankText {
    /// R7771001: the face of a ranked Field Spell printing "Your units are BOOSTED one rank" (base) or "three
    /// ranks" (Radiant), `RANK_BOOST`'s; its other lines are set on it.
    pub fn boosting(radiant: bool) -> RankText {
        RankText {
            boost: crate::config::RANK_BOOST.on(radiant),
            ..RankText::default()
        }
    }
}

/// R7771006: a fusion's ranked texts (R102) as one: BOOSTs summed, a line held if any holds it, the memory that
/// counts more (`LowerOrEqual` over `Lower`).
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
    })
}

/// One standing ranked Field Spell and its text, in §10.4's aura order (`layers::aura_sources`, R68).
#[derive(Clone, Debug)]
pub struct RankSource {
    pub card: CardInstance,
    pub text: RankText,
}

/// R7771000: the ranked Field Spells standing now: acting, not Dormant, not Vanilla, their text on.
pub fn rank_sources(state: &GameState) -> Vec<RankSource> {
    crate::layers::aura_sources(state)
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

/// R7771000: whether the rank system is on: a ranked Field Spell stands.
pub fn ranks_on(state: &GameState) -> bool {
    !rank_sources(state).is_empty()
}

/// R7771001: a Unit standing on the field, the only card a BOOST raises and a bonus reaches.
fn is_unit_on_field(state: &GameState, card: &CardInstance) -> bool {
    crate::zones::acts_on_field(state, card) && crate::zones::in_units_row_or_standing(state, card)
}

/// R7771001: the ranks `player`'s ranked Field Spells BOOST their Units by, summed.
fn boost_for(sources: &[RankSource], player: PlayerId) -> i32 {
    sources
        .iter()
        .filter(|source| source.card.controller == player)
        .map(|source| source.text.boost)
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
        rank += boost_for(sources, card.controller);
    }
    Some(rank.max(RANK_MIN))
}

/// R7771000, R7771001, R7771004: a card's rank now, or `None` while no ranked Field Spell stands or before its
/// natural rank is drawn: natural rank, plus shifts, plus its controller's BOOSTs for a Unit on the field, never
/// below `RANK_MIN`.
pub fn rank_of(state: &GameState, card: &CardInstance) -> Option<i32> {
    rank_under(state, &rank_sources(state), card)
}

/// R7771003: the bonus effect of a rank: the table's below `RANK_BONUS_TOP`, every bonus from
/// `RANK_BONUS_TOP_FROM` on at it and past it.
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

/// R7771003: a rank's bonus, the table's entries it gathers made one (rank 10 gathers nine).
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
            // §6.1: a keyword is had once; Ranged is in two entries.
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

/// R7771003: a Unit's bonus effect while a bonus aura stands (VG #210, #213), its rank's; `None` for a card that
/// is no Unit on the field, has no rank yet, or under no bonus aura.
pub fn bonus_of(state: &GameState, card: &CardInstance) -> Option<RankBonusSet> {
    let sources = rank_sources(state);
    if !sources.iter().any(|source| source.text.bonus) || !is_unit_on_field(state, card) {
        return None;
    }
    rank_under(state, &sources, card).map(bonus_at)
}

/// R7771003: the keywords a Unit's bonus gives it, read as an aura's on §10.4's layer 5.
pub fn bonus_keywords(state: &GameState, card: &CardInstance) -> Vec<Keyword> {
    bonus_of(state, card).map_or_else(Vec::new, |bonus| bonus.keywords)
}

/// R7771003: "Worthy Foe rk4": the most one hit may deal the Unit (§4.4 step 3).
pub fn bonus_hit_cap(state: &GameState, card: &CardInstance) -> Option<i32> {
    bonus_of(state, card).and_then(|bonus| bonus.hit_cap)
}

/// The first source holding a rule, the card its effects come from.
fn first_source(state: &GameState, holds: impl Fn(&RankText) -> bool) -> Option<CardInstance> {
    rank_sources(state)
        .into_iter()
        .find(|source| holds(&source.text))
        .map(|source| source.card)
}

/// R7771000: draws a natural rank for each card lacking one in a hand, a graveyard or on the field (a resolving
/// card too), p1's then p2's in `find_instance`'s order; then, R7771003, makes Radiant each Unit whose bonus is
/// "Always Radiant". The state check runs it first; it draws nothing while no ranked Field Spell stands.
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

/// R7771003: "Pinnacle of Awesomeness rk9": a Unit whose bonus says "Always Radiant" is made Radiant (§6.3) and
/// stays so.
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

/// A context running a ranked Field Spell's text, as its controller.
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

/// R7771003: "Unranked rk0"'s "End of turn: Destroy this": at the end of `player`'s turn, ahead of their
/// end-of-turn hooks, each of their Units with that bonus is marked destroyed, for the state check.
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

/// R7771003: "The Hotness rk7": a Unit with that bonus that deals 1 or more damage to an enemy Unit Allures it
/// (§6.3 Allure), as its controller.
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
    // Allured already by this side: a second hit (Windfury, Cleave) adds no second steal.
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

/// R7771002: VG #209's fight, as a Unit attacks a Unit (§4.2 step 5, before the combat): the lower rank is
/// destroyed. A tie goes to the side holding a fight source; when both sides hold one, or both Units are one
/// player's, a coin picks the loser. Says whether it fought; the combat goes on only if neither falls.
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
    // The text the destroy comes from: the winner's side's fight source, else the first.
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

/// R7771005: whether `player`'s play of `card` is made Radiant by a memory they hold (VG #212): its rank is
/// lower than the last remembered (or equal, under `LowerOrEqual`). §10.5 step 1 reads it for the face and
/// step 3 applies it, as Feng Shui's reward (R983).
pub fn memory_makes_radiant(state: &GameState, player: PlayerId, card: &CardInstance) -> bool {
    let Some(last) = state.players[player].last_played_rank else {
        return false;
    };
    let sources = rank_sources(state);
    let Some(rank) = rank_under(state, &sources, card) else {
        return false;
    };
    sources
        .iter()
        .filter(|source| source.card.controller == player)
        .filter_map(|source| source.text.memory)
        .any(|memory| match memory {
            RankMemory::Lower => rank < last,
            RankMemory::LowerOrEqual => rank <= last,
        })
}

/// R7771005: at §10.5 step 4, a card played while the rank system stands is remembered as its player's last
/// played rank, as played: a hand card's, no BOOST, though a Unit has landed by then; a card with no rank yet
/// leaves the memory as it is.
pub fn remember_played(state: &mut GameState, player: PlayerId, card: &CardInstance) {
    if !ranks_on(state) {
        return;
    }
    let Some(natural) = card.rank else {
        return;
    };
    let rank = (natural + card.rank_shift.unwrap_or(0)).max(RANK_MIN);
    state.players[player].last_played_rank = Some(rank);
}

/// R7771004 (VG #211): `player`'s Units on the field with a rank, highest first, a tie in lane order (the
/// leftmost first).
pub fn units_by_rank(state: &GameState, player: PlayerId) -> Vec<(CardInstance, i32)> {
    let sources = rank_sources(state);
    let mut ranked: Vec<(CardInstance, i32)> = crate::zones::active_units_of(state, player)
        .into_iter()
        .filter_map(|unit| rank_under(state, &sources, unit).map(|rank| (unit.clone(), rank)))
        .collect();
    // A stable sort keeps lane order within a rank.
    ranked.sort_by_key(|(_, rank)| std::cmp::Reverse(*rank));
    ranked
}

/// R7771004 (VG #211): `player`'s highest-ranked Unit, the leftmost on a tie.
pub fn highest_ranked_unit(state: &GameState, player: PlayerId) -> Option<CardInstance> {
    units_by_rank(state, player)
        .into_iter()
        .next()
        .map(|(unit, _)| unit)
}

/// R7771000: the rank a view shows on a card the viewer may read: its rank now, while the system is on.
pub fn shown_rank(state: &GameState, card: &CardInstance) -> Option<i32> {
    rank_of(state, card)
}
