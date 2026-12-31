//! The one interpreter of the shop rules (`content`): Units' Cries and shop triggers, tavern spells, hero powers
//! and augments all run through `Table::fire` and `Table::run`.

use std::collections::BTreeMap;

use jackioh_engine::effects::buff::{candidates_beside, skirmish_pool_keywords};
use jackioh_engine::layers::grants_flexible;
use jackioh_engine::rng::Rng;
use jackioh_engine::wire::{Keyword, KeywordKind, has_keyword};

use super::combat::WarbandCast;
use super::content::{
    BG_TRIBES, BgBackrowKind, BgCondition, BgContent, BgEffect, BgFilter, BgKind, BgOnce, BgPassive, BgPick,
    BgRule, BgSelect, BgTiers, BgTribe, BgTrigger, BgWho,
};
use super::grow::held_at;
use super::puzzle::Fixed;
use super::shop::{held_passives, slots_at};
use super::{BgCard, BgFind, BgFindTo, BgLater, BgMeal, BgSeat, BgStanding, BgState, BgWorn};
use crate::config::{
    BG_BACKROW_UNITS, BG_FIND_OPTIONS, BG_HEALTH_FLOOR, BG_LANES, BG_NESTED_MAX, BG_TIER_MAX,
};

/// A lobby being changed by one step: the state's copy, its content and its rng.
pub(super) struct Table<'a> {
    pub(super) state: BgState,
    pub(super) content: &'a BgContent,
    /// What every stream of this step is drawn from beside its own name.
    tail: String,
    streams: BTreeMap<Stream, Rng>,
    /// How deep the running effect is inside others (`BG_NESTED_MAX`).
    nested: i32,
    /// A puzzle's shop, which draws nothing: what each refresh and each fused copy's find shows (R9971001).
    pub(super) fixed: Option<Fixed>,
}

/// What a step draws from. Each is a stream of its own, so what one seat is dealt says nothing of another's, nor of
/// a fight's.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Stream {
    Seat(usize),
    /// The seed of one of the round's fights, by its place among the pairs.
    Fight(usize),
    Pairs,
    Places,
    /// Drawn as the lobby starts: the round robin's order, and the augment tiers.
    Order,
    AugmentTiers,
}

impl Stream {
    fn label(self) -> String {
        match self {
            Stream::Seat(seat) => format!("seat{seat}"),
            Stream::Fight(fight) => format!("fight{fight}"),
            Stream::Pairs => "pairs".into(),
            Stream::Places => "places".into(),
            Stream::Order => "order".into(),
            Stream::AugmentTiers => "tiers".into(),
        }
    }
}

/// Whose rule is running.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Source {
    Unit(u32),
    Backrow(u32),
    /// A tavern spell being cast, by entry id: it has left the hand.
    Spell(String),
    Power,
    Augment(usize),
    /// Effects kept for later, whose source may be gone.
    Kept,
}

/// What a rule reads as it runs.
#[derive(Clone, Debug)]
struct Scene {
    seat: usize,
    source: Source,
    target: Option<u32>,
    event: Option<u32>,
    /// The place its Unit had, for one that has left it (`Table::sell`).
    place: Option<Place>,
}

impl<'a> Table<'a> {
    /// `state` as entry `steps` of its log, whose salt is `salt`, finds it.
    pub(super) fn new(state: &BgState, content: &'a BgContent, steps: u32, salt: &str) -> Table<'a> {
        let mut state = state.clone();
        state.steps = steps;
        Table {
            tail: format!("{steps}-{salt}-{}", state.seed),
            streams: BTreeMap::new(),
            state,
            content,
            nested: 0,
            fixed: None,
        }
    }

    pub(super) fn done(self) -> BgState {
        self.state
    }

    /// `stream`, where this step has got to in it. Its own name comes first, so streams of one step part early.
    pub(super) fn rng(&mut self, stream: Stream) -> &mut Rng {
        let tail = &self.tail;
        self.streams
            .entry(stream)
            .or_insert_with(|| Rng::new(&format!("{}-{tail}", stream.label()), 0))
    }

    /// Whether this step has drawn anything.
    pub(super) fn drew(&self) -> bool {
        !self.streams.is_empty()
    }

    pub(super) fn seat(&self, seat: usize) -> &BgSeat {
        &self.state.seats[seat]
    }

    pub(super) fn seat_mut(&mut self, seat: usize) -> &mut BgSeat {
        &mut self.state.seats[seat]
    }

    /// Everything of `seat` that hears `on`, left to right: its Units that are awake, its backrow cards, the hero, the
    /// augments. What refuses to run (`BgEffect::ArmTrap` with no slot) does nothing.
    pub(super) fn fire(&mut self, seat: usize, on: BgTrigger, event: Option<u32>) {
        let own = self.seat(seat);
        let mut sources: Vec<Source> = Vec::new();
        let hears = |uid: u32| event != Some(uid) || on == BgTrigger::Ate;
        for unit in standing(self.content, own) {
            if unit.dormant == 0 && hears(unit.uid) {
                sources.push(Source::Unit(unit.uid));
            }
        }
        for card in own.backrow.iter().flatten() {
            if self.content.backrow.contains_key(&card.id) && event != Some(card.uid) {
                sources.push(Source::Backrow(card.uid));
            }
        }
        sources.push(Source::Power);
        sources.extend((0..own.augments.len()).map(Source::Augment));
        for source in sources {
            // A trigger is nobody's action, so nobody is there to tell why it could not run.
            let _refused = self.run(seat, &source, on, None, event);
        }
    }

    /// `source`'s rules for `on`, in order. A rule that names a target does nothing without one. A refused effect
    /// stops no other: the answer is the first refusal, for a caller whose player can still choose otherwise.
    pub(super) fn run(
        &mut self,
        seat: usize,
        source: &Source,
        on: BgTrigger,
        target: Option<u32>,
        event: Option<u32>,
    ) -> Result<(), String> {
        let own = self.seat(seat);
        let rules = match source {
            Source::Augment(index) => held_at(self.content, own, *index)
                .map(|(augment, n)| augment.rules_at(n))
                .unwrap_or_default(),
            _ => rules_of(self.content, own, source).to_vec(),
        };
        let scene = Scene {
            seat,
            source: source.clone(),
            target,
            event,
            place: None,
        };
        self.run_again(&scene, &rules, on)
    }

    /// `run_rules`, as many more times as `seat`'s cards make it happen (R9254005).
    fn run_again(&mut self, scene: &Scene, rules: &[BgRule], on: BgTrigger) -> Result<(), String> {
        let more = match scene.source {
            Source::Unit(_) | Source::Backrow(_) => self.more_times(scene.seat, on),
            _ => 0,
        };
        let mut answer = Ok(());
        for _ in 0..=more {
            answer = answer.and(self.run_rules(scene, rules, on));
        }
        answer
    }

    /// `BgPassive::Again` for `on`.
    pub(super) fn more_times(&self, seat: usize, on: BgTrigger) -> i32 {
        let held = super::shop::passives(self.content, self.seat(seat));
        held.iter()
            .map(|passive| match passive {
                BgPassive::Again { on: again, times } if *again == on => *times,
                _ => 0,
            })
            .sum()
    }

    /// The Cry of an Equipped card, whose "this" is the Unit it joined (R9252000).
    pub(super) fn run_joined(&mut self, seat: usize, card: &BgCard, host: u32) {
        let Some(unit) = self.content.units.get(&card.id) else {
            return;
        };
        let scene = Scene {
            seat,
            source: Source::Unit(host),
            target: None,
            event: None,
            place: None,
        };
        let _refused = self.run_again(&scene, text_of(unit, card), BgTrigger::Cry);
    }

    /// What a Unit that died in the combat just fought does and leaves (`BgTrigger::Death`).
    pub(super) fn last_words(&mut self, seat: usize, uid: u32) {
        let _refused = self.run(seat, &Source::Unit(uid), BgTrigger::Death, None, None);
        let Some(will) = card_of(self.seat(seat), uid).and_then(|card| card.will.clone()) else {
            return;
        };
        for _ in 0..=self.more_times(seat, BgTrigger::Death) {
            let left = self.take(seat, &will);
            self.deal(seat, left);
        }
    }

    /// The Sold rules of a Unit that has left the hand or `place`.
    pub(super) fn run_sold(&mut self, seat: usize, card: &BgCard, place: Option<Place>) {
        let Some(unit) = self.content.units.get(&card.id) else {
            return;
        };
        let scene = Scene {
            seat,
            source: Source::Unit(card.uid),
            target: None,
            event: None,
            place,
        };
        // Nothing a sale sets off can take it back.
        let _refused = self.run_rules(&scene, text_of(unit, card), BgTrigger::Sold);
    }

    fn run_rules(&mut self, scene: &Scene, rules: &[BgRule], on: BgTrigger) -> Result<(), String> {
        let mut answer = Ok(());
        for (index, rule) in rules.iter().enumerate() {
            if rule.on != on
                || (rule.target.is_some() && scene.target.is_none())
                || !rule.when.iter().all(|condition| self.holds(scene, condition))
                || !self.counted_in(scene, index, rule)
            {
                continue;
            }
            answer = answer.and(self.apply_all(scene, &rule.effects));
        }
        answer
    }

    fn apply_all(&mut self, scene: &Scene, effects: &[BgEffect]) -> Result<(), String> {
        let mut answer = Ok(());
        for effect in effects {
            let applied = self.apply(scene, effect);
            answer = answer.and(applied);
        }
        answer
    }

    /// Effects with no source left to read: a `Later`'s and a `NextCombat`'s.
    pub(super) fn run_kept(&mut self, seat: usize, effects: &[BgEffect]) {
        let scene = Scene {
            seat,
            source: Source::Kept,
            target: None,
            event: None,
            place: None,
        };
        let _refused = self.apply_all(&scene, effects);
    }

    /// Counts a rule that is due and says whether this is a time it runs (`every`, `once`).
    fn counted_in(&mut self, scene: &Scene, index: usize, rule: &BgRule) -> bool {
        if !rule.counts() {
            return true;
        }
        let every = rule.every.unwrap_or(1).max(1);
        let Some(counts) = counts_of(self.seat_mut(scene.seat), &scene.source) else {
            return true;
        };
        let count = counts.entry(index).or_default();
        *count += 1;
        *count % every == 0
            && (rule.once.is_none() || *count == every)
            && rule.most.is_none_or(|most| *count <= most * every)
    }

    /// A new shop: what runs once each shop may run again.
    pub(super) fn forget_shop_counts(&mut self, seat: usize) {
        let own = self.seat(seat);
        let mut sources: Vec<Source> = standing(self.content, own)
            .map(|card| Source::Unit(card.uid))
            .collect();
        let backrow = own.backrow.iter().flatten();
        let cards = backrow.filter(|card| self.content.backrow.contains_key(&card.id));
        sources.extend(cards.map(|card| Source::Backrow(card.uid)));
        sources.push(Source::Power);
        sources.extend((0..own.augments.len()).map(Source::Augment));
        for source in sources {
            let due: Vec<usize> = rules_of(self.content, self.seat(seat), &source)
                .iter()
                .enumerate()
                .filter(|(_, rule)| rule.once == Some(BgOnce::Shop))
                .map(|(index, _)| index)
                .collect();
            if let Some(counts) = counts_of(self.seat_mut(seat), &source) {
                counts.retain(|index, _| !due.contains(index));
            }
        }
    }

    fn holds(&self, scene: &Scene, condition: &BgCondition) -> bool {
        let own = self.seat(scene.seat);
        match condition {
            BgCondition::DiedLast => this(own, scene).is_some_and(|card| card.died),
            BgCondition::AttackedLast => this(own, scene).is_some_and(|card| card.attacked),
            BgCondition::UnitLeft => !self.select(scene, &whole(BgWho::Left)).is_empty(),
            BgCondition::Event { filter } => scene
                .event
                .and_then(|uid| card_of(own, uid))
                .is_some_and(|card| fits(self.content, own, card, filter)),
            BgCondition::Rounds { rounds } => rounds.contains(&self.state.round),
            BgCondition::LossesInRow { n } => own.streak < 0 && own.streak % n == 0,
        }
    }

    /// The Units `select` names, by uid, before any is drawn among them.
    fn select(&self, scene: &Scene, select: &BgSelect) -> Vec<u32> {
        let own = self.seat(scene.seat);
        let place = match scene.source {
            Source::Unit(uid) => place_of(own, uid).or(scene.place),
            _ => None,
        };
        let beside = |step: isize| next_to(own, place?, step);
        let nearest = |step: isize| nearest(self.content, own, place?, step);
        let named: Vec<&BgCard> = match select.who {
            BgWho::This => this(own, scene).into_iter().collect(),
            BgWho::Target => scene
                .target
                .and_then(|uid| card_of(own, uid))
                .into_iter()
                .collect(),
            BgWho::Event => scene
                .event
                .and_then(|uid| card_of(own, uid))
                .into_iter()
                .collect(),
            BgWho::Left => nearest(-1).into_iter().collect(),
            BgWho::Right => nearest(1).into_iter().collect(),
            BgWho::Adjacent => beside(-1).into_iter().chain(beside(1)).collect(),
            BgWho::Board => standing(self.content, own).collect(),
            BgWho::Others => standing(self.content, own)
                .filter(|card| scene.source != Source::Unit(card.uid))
                .collect(),
            BgWho::Behind => own.backrow.iter().flatten().collect(),
            BgWho::Hand => own.hand.iter().collect(),
            // One that is gone leaves no other in its place.
            BgWho::FirstFallen => own
                .fallen
                .iter()
                .map_while(|uid| card_of(own, *uid))
                .filter(|card| fits(self.content, own, card, &select.filter))
                .take(1)
                .collect(),
            BgWho::Leftmost => leftmost(self.content, own).into_iter().collect(),
            BgWho::BesideFallen => {
                let fallen = own.fallen.first().and_then(|uid| place_of(own, *uid));
                let lane = |step: isize| next_to(own, fallen?, step);
                lane(-1).into_iter().chain(lane(1)).collect()
            }
            BgWho::TargetRight => scene
                .target
                .and_then(|uid| right_of(self.content, own, uid))
                .into_iter()
                .collect(),
        };
        named
            .into_iter()
            .filter(|card| fits(self.content, own, card, &select.filter))
            .map(|card| card.uid)
            .collect()
    }

    fn drawn(&mut self, scene: &Scene, select: &BgSelect) -> Vec<u32> {
        let named = self.select(scene, select);
        match select.random {
            Some(n) => {
                let shuffled = self.rng(Stream::Seat(scene.seat)).shuffle(&named);
                shuffled.into_iter().take(n).collect()
            }
            None => named,
        }
    }

    /// A random Unit the first rule of `source` for `on` may target, if it targets at all and any may be.
    pub(super) fn random_target(&mut self, seat: usize, source: &Source, on: BgTrigger) -> Option<u32> {
        let targets = targets_of(self.content, self.seat(seat), source, on)?;
        self.rng(Stream::Seat(seat)).pick(&targets).copied()
    }

    pub(super) fn change(&mut self, seat: usize, uid: u32, attack: i32, health: i32, keywords: &[Keyword]) {
        let Some(card) = card_mut(self.seat_mut(seat), uid) else {
            return;
        };
        card.attack += attack;
        card.health += health;
        for keyword in keywords {
            gain_keyword(&mut card.keywords, keyword);
        }
    }

    #[expect(
        clippy::too_many_lines,
        reason = "one arm an effect: the vocabulary's whole meaning in one place"
    )]
    fn apply(&mut self, scene: &Scene, effect: &BgEffect) -> Result<(), String> {
        let seat = scene.seat;
        match effect {
            BgEffect::Buff {
                to,
                attack,
                health,
                keywords,
                per_card_played,
            } => {
                let times = if *per_card_played {
                    self.seat(seat).counts.played
                } else {
                    1
                };
                for uid in self.drawn(scene, to) {
                    self.change(seat, uid, times * attack, times * health, keywords);
                }
            }
            BgEffect::RandomKeyword { to } => {
                for uid in self.drawn(scene, to) {
                    let Some(card) = card_of(self.seat(seat), uid) else {
                        continue;
                    };
                    let lacking =
                        candidates_beside(skirmish_pool_keywords(), &keywords_of(self.content, card));
                    if let Some(keyword) = self.rng(Stream::Seat(seat)).pick(&lacking).cloned() {
                        self.change(seat, uid, 0, 0, &[keyword]);
                    }
                }
            }
            BgEffect::Remember { to, key, n } => {
                for uid in self.drawn(scene, to) {
                    if let Some(card) = card_mut(self.seat_mut(seat), uid) {
                        *card.memory.entry(key.clone()).or_default() += n;
                    }
                }
            }
            BgEffect::Flips { to, n } => {
                for uid in self.drawn(scene, to) {
                    let rng = self.rng(Stream::Seat(seat));
                    let heads = (0..*n).filter(|_| rng.coin()).count() as i32;
                    self.change(seat, uid, heads, n - heads, &[]);
                }
            }
            BgEffect::Standing {
                tribe,
                attack,
                health,
            } => self.seat_mut(seat).standing.push(BgStanding {
                tribe: *tribe,
                also: Vec::new(),
                attack: *attack,
                health: *health,
            }),
            BgEffect::StandingAs { to, attack, health } => {
                for uid in self.drawn(scene, to) {
                    self.stand_as(seat, uid, *attack, *health);
                }
            }
            BgEffect::GrowStarship { attack, health } => {
                self.grow_starship(seat, *attack, *health);
            }
            BgEffect::NextCombat { effects } => {
                self.seat_mut(seat).next_combat.extend(effects.iter().cloned());
            }
            BgEffect::Gold { n } => self.seat_mut(seat).gold += n,
            BgEffect::GoldNext { n } => self.seat_mut(seat).next_gold += n,
            BgEffect::FreeRefreshes { n } => self.seat_mut(seat).counts.free_refreshes += n,
            BgEffect::BackrowLess { n } => self.seat_mut(seat).backrow_less += n,
            BgEffect::Armor { min, max } => {
                let gained = min + self.rng(Stream::Seat(seat)).int(max - min + 1);
                self.seat_mut(seat).armor += gained;
            }
            BgEffect::LoseHealth { n } => {
                let own = self.seat_mut(seat);
                own.health = (own.health - n).max(BG_HEALTH_FLOOR.min(own.health));
            }
            BgEffect::HalveHealth => {
                let own = self.seat_mut(seat);
                own.health -= own.health / 2;
            }
            BgEffect::TierUp { n } => {
                let own = self.seat_mut(seat);
                own.tier = (own.tier + n).min(BG_TIER_MAX);
                own.tier_up_less = 0;
            }
            BgEffect::Find {
                pick,
                times,
                like_target,
            } => {
                let own = self.seat(seat);
                let target = scene.target.filter(|_| *like_target);
                let kin = target
                    .and_then(|uid| card_of(own, uid))
                    .map_or(Vec::new(), |card| tribes_of(self.content, own, card));
                for _ in 0..*times {
                    self.find_like(seat, pick, &kin);
                }
            }
            BgEffect::Add { card, n } => {
                for _ in 0..*n {
                    let added = self.take(seat, card);
                    self.deal(seat, added);
                }
            }
            BgEffect::AddRandom { pick, n, radiant } => {
                for _ in 0..*n {
                    let Some(id) = self.draw(seat, pick, &[]) else {
                        continue;
                    };
                    let mut added = self.take(seat, &id);
                    if *radiant {
                        added.radiant = true;
                        added.copies += self.take_copies(&id, crate::config::BG_FUSE_COPIES as i32 - 1);
                    }
                    self.deal(seat, added);
                }
            }
            BgEffect::AddCopy { to } => {
                for uid in self.drawn(scene, to) {
                    if let Some(id) = card_of(self.seat(seat), uid).map(|card| card.id.clone()) {
                        let copy = self.take(seat, &id);
                        self.deal(seat, copy);
                    }
                }
            }
            BgEffect::AddFoeUnit { up_to_tavern } => {
                let own = self.seat(seat);
                let units: Vec<String> = own
                    .foe_units
                    .iter()
                    .filter(|id| {
                        self.content
                            .units
                            .get(*id)
                            .is_some_and(|unit| !up_to_tavern || unit.tier <= own.tier)
                    })
                    .cloned()
                    .collect();
                if let Some(id) = self.rng(Stream::Seat(seat)).pick(&units).cloned() {
                    let copy = self.take(seat, &id);
                    self.deal(seat, copy);
                }
            }
            BgEffect::SummonCopy { to } => {
                for uid in self.drawn(scene, to) {
                    let own = self.seat(seat);
                    let Some(card) = card_of(own, uid) else {
                        continue;
                    };
                    let Some(place) = room_for(self.content, own, card) else {
                        continue;
                    };
                    let copy = BgCard {
                        uid: 0,
                        created: true,
                        copies: 0,
                        find_tier: None,
                        counts: BTreeMap::new(),
                        worn: card
                            .worn
                            .iter()
                            .map(|worn| BgWorn {
                                copies: 0,
                                ..worn.clone()
                            })
                            .collect(),
                        ..card.clone()
                    };
                    let copy = self.numbered(seat, copy);
                    *place.within(self.seat_mut(seat)) = Some(copy);
                }
            }
            BgEffect::MakeRadiant { to } => {
                for uid in self.drawn(scene, to) {
                    if let Some(card) = card_mut(self.seat_mut(seat), uid) {
                        card.radiant = true;
                        card.counts.clear();
                    }
                }
            }
            BgEffect::Transform { to, up } => {
                for uid in self.drawn(scene, to) {
                    self.transform(seat, uid, *up);
                }
            }
            BgEffect::Fuse { to } => {
                let into = match scene.source {
                    Source::Unit(uid) => Some(uid),
                    _ => scene.target,
                };
                let Some(into) = into else {
                    return Ok(());
                };
                for uid in self.drawn(scene, to) {
                    self.fuse_into(seat, uid, into);
                }
            }
            BgEffect::Eat { to } => {
                let Source::Unit(eater) = scene.source else {
                    return Ok(());
                };
                for uid in self.drawn(scene, to) {
                    let Some(meal) = self.remove(seat, uid) else {
                        continue;
                    };
                    self.give_back(&meal);
                    if let Some(card) = card_mut(self.seat_mut(seat), eater) {
                        card.eaten = Some(BgMeal {
                            id: meal.id,
                            radiant: meal.radiant,
                        });
                    }
                    self.fire(seat, BgTrigger::Ate, Some(eater));
                }
            }
            BgEffect::EatInShop { n } => {
                let eater = match scene.source {
                    Source::Unit(uid) => Some(uid),
                    _ => scene.target,
                };
                if let Some(eater) = eater {
                    self.eat_in_shop(seat, eater, *n);
                }
            }
            BgEffect::TriggerCry { to, times } => {
                if self.nested >= BG_NESTED_MAX {
                    return Ok(());
                }
                self.nested += 1;
                for uid in self.drawn(scene, to) {
                    let unit = Source::Unit(uid);
                    for _ in 0..*times {
                        let target = self.random_target(seat, &unit, BgTrigger::Cry);
                        let _refused = self.run(seat, &unit, BgTrigger::Cry, target, None);
                    }
                }
                self.nested -= 1;
            }
            BgEffect::CastRandom { n } => {
                if self.nested >= BG_NESTED_MAX {
                    return Ok(());
                }
                self.nested += 1;
                for _ in 0..*n {
                    let pick = BgPick {
                        kind: BgKind::Spell,
                        tiers: BgTiers::Tavern,
                        filter: BgFilter::default(),
                        perfect: false,
                    };
                    let Some(id) = self.draw(seat, &pick, &[]) else {
                        continue;
                    };
                    let spell = Source::Spell(id);
                    let target = self.random_target(seat, &spell, BgTrigger::Cast);
                    let _refused = self.run(seat, &spell, BgTrigger::Cast, target, None);
                }
                self.nested -= 1;
            }
            BgEffect::ArmTrap => self.arm_trap(seat)?,
            BgEffect::Letter { word, effects } => {
                let own = self.seat(seat);
                let name = scene
                    .event
                    .and_then(|uid| card_of(own, uid))
                    .map(|card| name_of(self.content, &card.id).to_uppercase())
                    .unwrap_or_default();
                let missing = word
                    .chars()
                    .find(|letter| name.contains(*letter) && !own.letters.contains(*letter));
                if let Some(letter) = missing {
                    self.seat_mut(seat).letters.push(letter);
                }
                if word
                    .chars()
                    .all(|letter| self.seat(seat).letters.contains(letter))
                {
                    self.seat_mut(seat).letters.clear();
                    self.apply_all(scene, effects)?;
                }
            }
            BgEffect::Later { rounds, effects } => {
                let round = self.state.round + rounds;
                self.seat_mut(seat).later.push(BgLater {
                    round,
                    effects: effects.clone(),
                });
            }
            BgEffect::CloseShop { rounds } => {
                // From the next round: the shop this comes from stays open.
                let round = self.state.round;
                let own = self.seat_mut(seat);
                if own.closed_until < round {
                    own.closed_from = round + 1;
                }
                own.closed_until = own.closed_until.max(round + rounds);
            }
            BgEffect::Will { to, card } => {
                for uid in self.drawn(scene, to) {
                    if let Some(heir) = card_mut(self.seat_mut(seat), uid) {
                        heir.will = Some(card.clone());
                    }
                }
            }
            BgEffect::Keep { less } => {
                let shown = &mut self.seat_mut(seat).shop.units;
                if let Some(unit) = shown.iter_mut().find(|unit| Some(unit.uid) == scene.target) {
                    unit.kept = Some(*less);
                }
            }
            BgEffect::Opening { card, radiant } => self.seat_mut(seat).opening.push(WarbandCast {
                card: card.clone(),
                radiant: *radiant,
            }),
            BgEffect::Vanilla { to } => {
                for uid in self.drawn(scene, to) {
                    if let Some(card) = card_mut(self.seat_mut(seat), uid) {
                        card.vanilla = true;
                        card.dormant = 0;
                        card.counts.clear();
                    }
                }
            }
            BgEffect::Trade { to } => {
                for uid in self.drawn(scene, to) {
                    self.trade(seat, uid);
                }
            }
            BgEffect::CastOne { cards } => {
                let options = cards.iter().map(|id| self.take(seat, id)).collect();
                let to = BgFindTo::Cast;
                self.seat_mut(seat).finds.push(BgFind { options, to });
            }
        }
        Ok(())
    }

    /// Puts a find in front of `seat`: up to `BG_FIND_OPTIONS` different cards, held out of the pool while it
    /// chooses. Nothing to offer is no find.
    pub(super) fn find(&mut self, seat: usize, pick: &BgPick) {
        self.find_like(seat, pick, &[]);
    }

    /// `find` among the Units of one of the tribes `kin`, or among all with none named.
    fn find_like(&mut self, seat: usize, pick: &BgPick, kin: &[BgTribe]) {
        let mut ids: Vec<String> = Vec::new();
        while ids.len() < BG_FIND_OPTIONS {
            let Some(id) = self.draw_like(seat, pick, &ids, kin) else {
                break;
            };
            ids.push(id);
        }
        self.show_find(seat, &ids);
    }

    /// A find of the cards `ids`.
    pub(super) fn show_find(&mut self, seat: usize, ids: &[String]) {
        if ids.is_empty() {
            return;
        }
        let options = ids.iter().map(|id| self.take(seat, id)).collect();
        let to = BgFindTo::Hand;
        self.seat_mut(seat).finds.push(BgFind { options, to });
    }

    /// One entry id `pick` allows, none of `skip`: a Unit by the copies left of it, a tavern spell or a backrow
    /// card evenly. With no Unit left on its tiers it looks one tier lower at a time.
    pub(super) fn draw(&mut self, seat: usize, pick: &BgPick, skip: &[String]) -> Option<String> {
        self.draw_like(seat, pick, skip, &[])
    }

    fn draw_like(&mut self, seat: usize, pick: &BgPick, skip: &[String], kin: &[BgTribe]) -> Option<String> {
        let own = self.seat(seat);
        let (mut low, high) = match pick.tiers {
            BgTiers::Tavern => (1, own.tier),
            BgTiers::Above(up) => ((own.tier + up).min(BG_TIER_MAX), (own.tier + up).min(BG_TIER_MAX)),
            BgTiers::Exactly(tier) => (tier, tier),
        };
        let within = |tier: i32, low: i32| (low..=high).contains(&tier);
        match pick.kind {
            BgKind::Spell => {
                let ids: Vec<&String> = self
                    .content
                    .spells
                    .values()
                    .filter(|spell| !spell.token && within(spell.tier, low) && !skip.contains(&spell.id))
                    .map(|spell| &spell.id)
                    .collect();
                self.rng(Stream::Seat(seat)).pick(&ids).map(|id| (*id).clone())
            }
            BgKind::Backrow => {
                let ids: Vec<&String> = self
                    .content
                    .backrow
                    .values()
                    .filter(|card| within(card.tier, low) && !skip.contains(&card.id))
                    .map(|card| &card.id)
                    .collect();
                self.rng(Stream::Seat(seat)).pick(&ids).map(|id| (*id).clone())
            }
            BgKind::Unit => loop {
                let mut candidates: Vec<(&String, i32)> = self
                    .content
                    .units
                    .values()
                    .filter(|unit| {
                        let tribes = BgTribe::expand(&unit.tribes);
                        !unit.token
                            && within(unit.tier, low)
                            && !skip.contains(&unit.id)
                            && (kin.is_empty() || tribes.iter().any(|tribe| kin.contains(tribe)))
                            && entry_fits(unit, &tribes, &unit.keywords, &pick.filter)
                    })
                    .filter_map(|unit| {
                        let left = self.state.pool.get(&unit.id).copied().unwrap_or(0);
                        (left > 0).then_some((&unit.id, left))
                    })
                    .collect();
                if pick.perfect {
                    let own = self.seat(seat);
                    let wanted: Vec<(&String, i32)> = candidates
                        .iter()
                        .filter(|(id, _)| suits(self.content, own, id))
                        .copied()
                        .collect();
                    if !wanted.is_empty() {
                        candidates = wanted;
                    }
                }
                let total: i32 = candidates.iter().map(|(_, left)| left).sum();
                if total > 0 {
                    let mut at = self.rng(Stream::Seat(seat)).int(total);
                    return candidates.into_iter().find_map(|(id, left)| {
                        at -= left;
                        (at < 0).then(|| id.clone())
                    });
                }
                if low <= 1 {
                    return None;
                }
                low -= 1;
            },
        }
    }
}

/// Adds a keyword to those a card has: numbers add up, any other is had or not.
pub(super) fn gain_keyword(held: &mut Vec<Keyword>, gained: &Keyword) {
    for keyword in held.iter_mut() {
        match (keyword, gained) {
            (Keyword::Armor { n }, Keyword::Armor { n: more })
            | (Keyword::Lucky { n }, Keyword::Lucky { n: more })
            | (Keyword::SpellDamage { n }, Keyword::SpellDamage { n: more }) => {
                *n += more;
                return;
            }
            _ => {}
        }
    }
    if !has_keyword(held, gained.kind()) {
        held.push(gained.clone());
    }
}

fn whole(who: BgWho) -> BgSelect {
    BgSelect {
        who,
        filter: BgFilter::default(),
        random: None,
    }
}

/// BG6's "perfect" Unit: one `own` has a plain copy of, or that shares a tribe with its board.
fn suits(content: &BgContent, own: &BgSeat, id: &str) -> bool {
    let copy = own
        .hand
        .iter()
        .chain(standing(content, own))
        .any(|card| card.id == id && !card.radiant);
    copy || content.units.get(id).is_some_and(|unit| {
        BgTribe::expand(&unit.tribes)
            .iter()
            .any(|tribe| fielded_of(content, own, *tribe) > 0)
    })
}

/// The tribes of a card `own` has: every rule reads them here, so what gives a card one is written once. A card of
/// its shop, or of a find, is not its Unit yet (R9255003); an All entry is every tribe (R9946000).
pub(super) fn tribes_of(content: &BgContent, own: &BgSeat, card: &BgCard) -> Vec<BgTribe> {
    let every = held_passives(content, own).any(|passive| *passive == BgPassive::EveryTribe);
    if every && card_of(own, card.uid).is_some() {
        BG_TRIBES.to_vec()
    } else {
        printed_tribes(content, card)
    }
}

/// The tribes `own` fields, the most fielded first, by the tribes its Units bring; of as many, by `BG_TRIBES`. An All
/// entry counts toward each tribe; one an augment gives counts toward none (R9255003, R9946000).
pub(super) fn most_fielded(content: &BgContent, own: &BgSeat) -> Vec<BgTribe> {
    let mut fielded: Vec<(usize, BgTribe)> = BG_TRIBES
        .into_iter()
        .map(|tribe| {
            let of = standing(content, own).filter(|card| printed_tribes(content, card).contains(&tribe));
            (of.count(), tribe)
        })
        .filter(|(count, _)| *count > 0)
        .collect();
    fielded.sort_by_key(|(count, _)| std::cmp::Reverse(*count));
    fielded.into_iter().map(|(_, tribe)| tribe).collect()
}

fn printed_tribes(content: &BgContent, card: &BgCard) -> Vec<BgTribe> {
    let worn = card.worn.iter().map(|worn| &worn.id);
    let mut tribes: Vec<BgTribe> = Vec::new();
    for unit in std::iter::once(&card.id)
        .chain(worn)
        .filter_map(|id| content.units.get(id))
    {
        for tribe in BgTribe::expand(&unit.tribes) {
            if !tribes.contains(&tribe) {
                tribes.push(tribe);
            }
        }
    }
    // R9965004: a Unit that gained Starship Piece is a ship's part as its Fleet is.
    if has_keyword(&card.keywords, KeywordKind::StarshipPiece) && !tribes.contains(&BgTribe::Fleet) {
        tribes.push(BgTribe::Fleet);
    }
    tribes
}

fn this<'s>(own: &'s BgSeat, scene: &Scene) -> Option<&'s BgCard> {
    match scene.source {
        Source::Unit(uid) => card_of(own, uid),
        _ => None,
    }
}

/// The Units of `tribe` it fields.
pub(super) fn fielded_of(content: &BgContent, own: &BgSeat, tribe: BgTribe) -> usize {
    standing(content, own)
        .filter(|card| tribes_of(content, own, card).contains(&tribe))
        .count()
}

/// A card's keywords: its face's and those it gained.
pub(super) fn keywords_of(content: &BgContent, card: &BgCard) -> Vec<Keyword> {
    let unit = content.units.get(&card.id).filter(|_| !card.vanilla);
    let face = unit.map(|unit| {
        if card.radiant {
            &unit.radiant_keywords
        } else {
            &unit.keywords
        }
    });
    face.into_iter()
        .flatten()
        .chain(&card.keywords)
        .cloned()
        .collect()
}

#[cfg(test)]
pub(super) fn shows(content: &BgContent, card: &BgCard, keyword: KeywordKind) -> bool {
    has_keyword(&keywords_of(content, card), keyword)
}

pub(super) fn fits(content: &BgContent, own: &BgSeat, card: &BgCard, filter: &BgFilter) -> bool {
    let Some(unit) = content.units.get(&card.id) else {
        return false;
    };
    let keywords = keywords_of(content, card);
    entry_fits(unit, &tribes_of(content, own, card), &keywords, filter)
        && !(filter.plain && card.radiant)
        && !(filter.cry && card.vanilla)
        && !(filter.text && (card.vanilla || unit.text_of(card.radiant).is_empty()))
        && filter
            .lane
            .is_none_or(|lane| lane_of(&own.board, card.uid).is_some_and(|at| at as i32 + 1 == lane))
        && filter.right.is_none_or(|tribe| {
            right_of(content, own, card.uid)
                .is_some_and(|right| tribes_of(content, own, right).contains(&tribe))
        })
        && !(filter.in_shop && traded_for(content, own, unit.tier).next().is_none())
}

/// The Units of `own`'s shop that one of `tier` may be traded for.
pub(super) fn traded_for<'s>(
    content: &'s BgContent,
    own: &'s BgSeat,
    tier: i32,
) -> impl Iterator<Item = &'s BgCard> {
    let up_to = move |card: &&BgCard| content.units.get(&card.id).is_some_and(|unit| unit.tier <= tier);
    own.shop.units.iter().filter(up_to)
}

/// A place of a seat's: a lane, or the backrow slot behind one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Place {
    pub(super) behind: bool,
    /// 0-based.
    pub(super) at: usize,
}

impl Place {
    /// `BgAction`'s number for it: the lanes from 1, then the backrow slots.
    pub(super) fn numbered(n: i32) -> Option<Place> {
        let at = usize::try_from(n - 1).ok().filter(|at| *at < 2 * BG_LANES)?;
        Some(Place {
            behind: at >= BG_LANES,
            at: at % BG_LANES,
        })
    }

    pub(super) fn number(self) -> i32 {
        (self.at + if self.behind { BG_LANES } else { 0 }) as i32 + 1
    }

    pub(super) fn row(self, own: &BgSeat) -> &[Option<BgCard>] {
        if self.behind { &own.backrow } else { &own.board }
    }

    /// The card that stands there.
    pub(super) fn on(self, own: &BgSeat) -> Option<&BgCard> {
        self.row(own).get(self.at)?.as_ref()
    }

    pub(super) fn within(self, own: &mut BgSeat) -> &mut Option<BgCard> {
        let row = if self.behind {
            &mut own.backrow
        } else {
            &mut own.board
        };
        &mut row[self.at]
    }
}

/// Every place of `own`, in the order its Units take their turns in a fight: by lane, the one in front first
/// (R9948001).
pub(super) fn places() -> impl Iterator<Item = Place> {
    (0..BG_LANES).flat_map(|at| [false, true].map(|behind| Place { behind, at }))
}

/// The Units `own` fields, by `places`.
pub(super) fn standing<'s>(content: &'s BgContent, own: &'s BgSeat) -> impl Iterator<Item = &'s BgCard> {
    places()
        .filter_map(move |place| place.on(own))
        .filter(|card| content.units.contains_key(&card.id))
}

/// Where a card on the board or in the backrow is.
pub(super) fn place_of(own: &BgSeat, uid: u32) -> Option<Place> {
    places().find(|place| place.on(own).is_some_and(|card| card.uid == uid))
}

/// The card `step` lanes from `place`, in its row (R9948002).
fn next_to(own: &BgSeat, place: Place, step: isize) -> Option<&BgCard> {
    let at = place.at.checked_add_signed(step)?;
    Place { at, ..place }.on(own)
}

/// The nearest Unit on that side of `place`, in its row, past the lanes that hold none (R9948002).
fn nearest<'s>(content: &BgContent, own: &'s BgSeat, place: Place, step: isize) -> Option<&'s BgCard> {
    (1..BG_LANES as isize)
        .find_map(|far| next_to(own, place, step * far).filter(|card| content.units.contains_key(&card.id)))
}

/// The leftmost Unit that would fight.
pub(super) fn leftmost<'s>(content: &'s BgContent, own: &'s BgSeat) -> Option<&'s BgCard> {
    standing(content, own).find(|card| card.dormant == 0)
}

fn right_of<'s>(content: &BgContent, own: &'s BgSeat, uid: u32) -> Option<&'s BgCard> {
    nearest(content, own, place_of(own, uid)?, 1)
}

/// R9948000: whether the backrow takes this Unit: Flexible does it, and Flying, as in the card game (R3543000).
pub(super) fn is_flexible(content: &BgContent, card: &BgCard) -> bool {
    let keywords = keywords_of(content, card);
    keywords.iter().any(|keyword| grants_flexible(keyword.kind()))
}

/// Whether as many Units stand in the backrow as may (R9948000).
pub(super) fn backrow_full(content: &BgContent, own: &BgSeat) -> bool {
    let behind = own.backrow.iter().flatten();
    behind.filter(|card| content.units.contains_key(&card.id)).count() >= BG_BACKROW_UNITS
}

/// The first empty lane, or for a Unit the backrow takes the first open slot when no lane is empty.
fn room_for(content: &BgContent, own: &BgSeat, card: &BgCard) -> Option<Place> {
    let first = |row: &[Option<BgCard>], behind: bool| {
        let at = row.iter().position(Option::is_none);
        at.map(|at| Place { behind, at })
    };
    let slots = &own.backrow[..slots_at(own.tier)];
    let behind = || first(slots, true).filter(|_| is_flexible(content, card) && !backrow_full(content, own));
    first(&own.board, false).or_else(behind)
}

/// The rules on the face `card` shows.
fn text_of<'c>(unit: &'c super::BgUnit, card: &BgCard) -> &'c [BgRule] {
    if card.vanilla {
        &[]
    } else {
        unit.rules_of(card.radiant)
    }
}

pub(super) fn entry_fits(
    unit: &super::BgUnit,
    tribes: &[BgTribe],
    keywords: &[Keyword],
    filter: &BgFilter,
) -> bool {
    filter.tribe.is_none_or(|tribe| tribes.contains(&tribe))
        && filter.keyword.is_none_or(|kind| has_keyword(keywords, kind))
        && filter.tier_max.is_none_or(|tier| unit.tier <= tier)
        && (!filter.cry || unit.has_cry())
        && (!filter.tribal || !tribes.is_empty())
        && (!filter.no_token || !unit.token)
}

pub(super) fn name_of<'a>(content: &'a BgContent, id: &str) -> &'a str {
    content
        .units
        .get(id)
        .map(|unit| &unit.name)
        .or_else(|| content.spells.get(id).map(|spell| &spell.name))
        .or_else(|| content.backrow.get(id).map(|card| &card.name))
        .map_or("", String::as_str)
}

/// BG8's Gifted Program apart, a card's own face.
pub(super) fn backrow_radiant(content: &BgContent, own: &BgSeat, card: &BgCard) -> bool {
    card.radiant
        || (held_passives(content, own).any(|passive| *passive == BgPassive::RadiantFields)
            && content
                .backrow
                .get(&card.id)
                .is_some_and(|entry| entry.kind != BgBackrowKind::Trap))
}

pub(super) fn rules_of<'a>(content: &'a BgContent, own: &BgSeat, source: &Source) -> &'a [BgRule] {
    match source {
        Source::Unit(uid) => {
            card_of(own, *uid).and_then(|card| content.units.get(&card.id).map(|unit| text_of(unit, card)))
        }
        Source::Backrow(uid) => card_of(own, *uid).and_then(|card| {
            content
                .backrow
                .get(&card.id)
                .map(|entry| entry.rules_of(backrow_radiant(content, own, card)))
        }),
        Source::Spell(id) => content.spells.get(id).map(|spell| spell.rules.as_slice()),
        Source::Power => own
            .hero
            .as_ref()
            .and_then(|hero| content.heroes.get(hero))
            .map(|hero| hero.power.rules.as_slice()),
        Source::Augment(index) => own
            .augments
            .get(*index)
            .and_then(|held| content.augments.get(&held.id))
            .map(|augment| augment.rules.as_slice()),
        Source::Kept => None,
    }
    .unwrap_or_default()
}

/// Which Units the rules of `source` for `on` are aimed at, and whether those are the shop's; `None` when none is aimed.
pub(super) fn aim_of<'c>(
    content: &'c BgContent,
    own: &BgSeat,
    source: &Source,
    on: BgTrigger,
) -> Option<(&'c BgFilter, bool)> {
    rules_of(content, own, source)
        .iter()
        .filter(|rule| rule.on == on)
        .find_map(|rule| Some((rule.target.as_ref()?, rule.in_shop)))
}

/// The Units the rules of `source` for `on` may be aimed at, never itself; `None` when none of them is aimed. They
/// stand on the board, or in the shop for a rule that aims there, less those kept already.
pub(super) fn targets_of(
    content: &BgContent,
    own: &BgSeat,
    source: &Source,
    on: BgTrigger,
) -> Option<Vec<u32>> {
    let (filter, in_shop) = aim_of(content, own, source, on)?;
    let shown = own.shop.units.iter().filter(|card| card.kept.is_none());
    let (board, shop) = if in_shop {
        (None, Some(shown))
    } else {
        (Some(standing(content, own)), None)
    };
    Some(
        board
            .into_iter()
            .flatten()
            .chain(shop.into_iter().flatten())
            .filter(|card| *source != Source::Unit(card.uid) && fits(content, own, card, filter))
            .map(|card| card.uid)
            .collect(),
    )
}

fn counts_of<'s>(own: &'s mut BgSeat, source: &Source) -> Option<&'s mut BTreeMap<usize, i32>> {
    match source {
        Source::Unit(uid) | Source::Backrow(uid) => card_mut(own, *uid).map(|card| &mut card.counts),
        Source::Power => Some(&mut own.power_counts),
        Source::Augment(index) => own.augments.get_mut(*index).map(|held| &mut held.counts),
        Source::Spell(_) | Source::Kept => None,
    }
}

/// A card in `own`'s hand, on its board or in its backrow.
pub(super) fn card_of(own: &BgSeat, uid: u32) -> Option<&BgCard> {
    own.board
        .iter()
        .chain(&own.backrow)
        .flatten()
        .chain(&own.hand)
        .find(|card| card.uid == uid)
}

pub(super) fn card_mut(own: &mut BgSeat, uid: u32) -> Option<&mut BgCard> {
    own.board
        .iter_mut()
        .chain(own.backrow.iter_mut())
        .flatten()
        .chain(own.hand.iter_mut())
        .find(|card| card.uid == uid)
}

/// 0-based.
pub(super) fn lane_of(row: &[Option<BgCard>], uid: u32) -> Option<usize> {
    row.iter()
        .position(|card| card.as_ref().is_some_and(|card| card.uid == uid))
}
