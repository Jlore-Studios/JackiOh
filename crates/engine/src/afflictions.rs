//! Burn and Toxic (SPEC §6.3, Stinkyscape+ E2; R3540000–R3540004), on Units (`CardInstance.counters`) and
//! heroes (`PlayerState.hero_burn`, `hero_toxic`): gains add up (`afflict`, R3540000); Burn ticks piercing
//! at its controller's turn end and goes (R7203000, R7203001), Toxic ticks piercing at its owner's turn
//! start and stays (R3540001); "Immune to Toxic" takes none (R4154001); §4.4 reads the riders and
//! conversion off static flags (R3540002, R3540003, R4783001, R5229000); a Vanilla clears both (R3540004).
//!
//! R78's reset clears a Unit's as it leaves the field. Neither is a keyword: no layer moves them.

use crate::damage::{DamageArgs, DamageFlags, DamageTarget, deal_damage};
use crate::script::EngineSink;
use crate::state::{CardInstance, GameState, find_instance, find_instance_mut};
use crate::wire::{CounterKind, GameEvent, KeywordKind, PlayerId};
use crate::zones::StandingAt;

/// The declared number (R386) for "Damage also Burns N".
pub const BURNS_PARAM: &str = "burns";
/// The declared number (R386) for "Damage also applies Toxic N".
pub const TOXIC_PARAM: &str = "toxic";

/// The two counters.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Affliction {
    Burn,
    Toxic,
}

impl Affliction {
    /// The `counterChanged.counter` that reports it.
    pub fn counter(self) -> CounterKind {
        match self {
            Affliction::Burn => CounterKind::Burn,
            Affliction::Toxic => CounterKind::Toxic,
        }
    }
}

/// The Burn a Unit carries now (0 if none).
pub fn burn_on(card: &CardInstance) -> i32 {
    card.counters.burn.unwrap_or(0).max(0)
}

/// The Toxic a Unit carries now (0 if none).
pub fn toxic_on(card: &CardInstance) -> i32 {
    card.counters.toxic.unwrap_or(0).max(0)
}

/// The Burn on `player`'s hero.
pub fn hero_burn_of(state: &GameState, player: PlayerId) -> i32 {
    state.players[player].hero_burn.unwrap_or(0).max(0)
}

/// The Toxic on `player`'s hero.
pub fn hero_toxic_of(state: &GameState, player: PlayerId) -> i32 {
    state.players[player].hero_toxic.unwrap_or(0).max(0)
}

/// `target`'s count now, a Unit read live by id (0 once gone).
fn counter_on(state: &GameState, target: &DamageTarget, kind: Affliction) -> i32 {
    match (target, kind) {
        (DamageTarget::Unit { instance }, Affliction::Burn) => {
            find_instance(state, &instance.id).map_or(0, burn_on)
        }
        (DamageTarget::Unit { instance }, Affliction::Toxic) => {
            find_instance(state, &instance.id).map_or(0, toxic_on)
        }
        (DamageTarget::Hero { player }, Affliction::Burn) => hero_burn_of(state, *player),
        (DamageTarget::Hero { player }, Affliction::Toxic) => hero_toxic_of(state, *player),
    }
}

/// Store `value`, absent at 0 or less so a game without one hashes as before.
fn store(state: &mut GameState, target: &DamageTarget, kind: Affliction, value: i32) {
    let stored = (value > 0).then_some(value);
    match (target, kind) {
        (DamageTarget::Unit { instance }, Affliction::Burn) => {
            if let Some(card) = find_instance_mut(state, &instance.id) {
                card.counters.burn = stored;
            }
        }
        (DamageTarget::Unit { instance }, Affliction::Toxic) => {
            if let Some(card) = find_instance_mut(state, &instance.id) {
                card.counters.toxic = stored;
            }
        }
        (DamageTarget::Hero { player }, Affliction::Burn) => state.players[*player].hero_burn = stored,
        (DamageTarget::Hero { player }, Affliction::Toxic) => state.players[*player].hero_toxic = stored,
    }
}

/// R3540000: set and report `target`'s count, without `placed` (no gain); no change reports nothing.
pub(crate) fn set_counter(sink: &mut EngineSink<'_>, target: &DamageTarget, kind: Affliction, value: i32) {
    let value = value.max(0);
    if let DamageTarget::Unit { instance } = target
        && find_instance(sink.state, &instance.id).is_none()
    {
        return;
    }
    if value == counter_on(sink.state, target, kind) {
        return;
    }
    store(sink.state, target, kind, value);
    sink.events.push(GameEvent::CounterChanged {
        instance_id: crate::reduce::attack_target_id(target),
        counter: kind.counter(),
        value,
        placed: None,
    });
}

/// R3540000: add `amount` to `target`'s count, reported with `placed`; returns what went on (0 if nothing
/// could).
pub fn afflict(sink: &mut EngineSink<'_>, target: &DamageTarget, kind: Affliction, amount: i32) -> i32 {
    if amount <= 0 || sink.state.result.is_some() {
        return 0;
    }
    if let DamageTarget::Unit { instance } = target {
        let carries = find_instance(sink.state, &instance.id).is_some_and(|live| {
            crate::zones::acts_on_field(sink.state, live)
                && crate::zones::in_units_row_or_standing(sink.state, live)
                // R4154001: "Immune to Toxic" takes none from any source.
                && !(kind == Affliction::Toxic
                    && crate::scripts::flags_of(sink.state, live).immune_to_toxic == Some(true))
        });
        if !carries {
            return 0;
        }
    }
    let value = counter_on(sink.state, target, kind).saturating_add(amount);
    store(sink.state, target, kind, value);
    sink.events.push(GameEvent::CounterChanged {
        instance_id: crate::reduce::attack_target_id(target),
        counter: kind.counter(),
        value,
        placed: Some(amount),
    });
    amount
}

/// R10343024: each enemy Unit paired with a card a `burns_duos_of` text names holds at least the Burn those
/// texts give between them: raised as it is paired, and again once it has triggered.
pub(crate) fn hold_duo_burns(sink: &mut EngineSink<'_>) {
    if !sink.state.may_have(crate::texts::Feature::burns_duos_of) {
        return;
    }
    let state = &*sink.state;
    let mut owed: Vec<(CardInstance, i32)> = Vec::new();
    for player in crate::state::active_first(state) {
        let givers: Vec<(String, i32)> =
            crate::damage::acting_texts_with(state, player.opponent(), crate::texts::Feature::burns_duos_of)
                .into_iter()
                .filter_map(|giver| {
                    let of = crate::scripts::flags_of(state, giver).burns_duos_of.clone()?;
                    let burn = crate::params::param_value(state, Some(giver), "burn", Default::default());
                    Some((of, burn))
                })
                .collect();
        for unit in crate::zones::acting_units_of(state, player) {
            let held: i32 = givers
                .iter()
                .filter(|(of, _)| crate::zones::paired_with(state, unit, of))
                .map(|(_, burn)| burn)
                .sum();
            if held > burn_on(unit) {
                owed.push((unit.clone(), held - burn_on(unit)));
            }
        }
    }
    for (unit, burn) in owed {
        afflict(
            sink,
            &DamageTarget::Unit { instance: unit },
            Affliction::Burn,
            burn,
        );
    }
}

/// R3540004: a Vanilla clears Burn then Toxic, as it clears Frozen.
pub(crate) fn clear_afflictions(sink: &mut EngineSink<'_>, card_id: &str) {
    let Some(live) = find_instance(sink.state, card_id).cloned() else {
        return;
    };
    let target = DamageTarget::Unit { instance: live };
    set_counter(sink, &target, Affliction::Burn, 0);
    set_counter(sink, &target, Affliction::Toxic, 0);
}

/// R3540003, §4.4 step 3a: what `source`'s damage converts to (Burn if both).
pub fn converts_to(state: &GameState, source: &CardInstance) -> Option<Affliction> {
    let flags = crate::scripts::flags_of(state, source);
    if flags.damage_burns == Some(true) {
        Some(Affliction::Burn)
    } else if flags.damage_is_toxic == Some(true) {
        Some(Affliction::Toxic)
    } else {
        None
    }
}

/// R3540002, R4783001, §4.4 step 7: a source's hit riders (R5229000).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Riders {
    /// "Damage also Burns N"'s N (R386); 0 with none.
    pub burn: i32,
    /// R4783001: each hit adds what it dealt to Burn.
    pub burn_dealt: bool,
    /// "Damage also applies Toxic N"'s N (R386); 0 with none.
    pub toxic: i32,
    /// R5239007: each hit adds what it dealt to Toxic.
    pub toxic_dealt: bool,
}

impl Riders {
    /// The Burn and Toxic a hit that dealt `dealt` adds to a survivor, never negative.
    pub fn after(self, dealt: i32) -> (i32, i32) {
        if dealt <= 0 {
            return (0, 0);
        }
        let dealt_burn = if self.burn_dealt { dealt } else { 0 };
        let dealt_toxic = if self.toxic_dealt { dealt } else { 0 };
        (
            self.burn.saturating_add(dealt_burn).max(0),
            self.toxic.saturating_add(dealt_toxic).max(0),
        )
    }
}

/// R3540002, R4783001, R386: `source`'s riders, read off its static flags (R5229000).
pub fn riders_of(state: &GameState, source: &CardInstance) -> Riders {
    let flags = crate::scripts::flags_of(state, source);
    Riders {
        burn: flags
            .burns_on_damage
            .map_or(0, |n| crate::params::declared_or(state, source, BURNS_PARAM, n)),
        burn_dealt: flags.damage_also_burns == Some(true),
        toxic: flags
            .toxic_on_damage
            .map_or(0, |n| crate::params::declared_or(state, source, TOXIC_PARAM, n)),
        toxic_dealt: flags.damage_also_toxic == Some(true),
    }
}

/// R3540002, §4.4 step 7: add `source`'s riders to a target that survived its hit, Burn first, N as declared
/// (R386); R4783001, R5239007: the "dealt" riders add `dealt` (R5229000).
pub(crate) fn ride_damage(
    sink: &mut EngineSink<'_>,
    source: &CardInstance,
    target: &DamageTarget,
    dealt: i32,
) {
    let (burn, toxic) = riders_of(sink.state, source).after(dealt);
    if burn <= 0 && toxic <= 0 {
        return;
    }
    let survived = match target {
        DamageTarget::Unit { instance } => find_instance(sink.state, &instance.id)
            .is_some_and(|live| !crate::damage::already_killed(sink.state, live)),
        DamageTarget::Hero { player } => crate::duos_life::effective_life(sink.state, *player) > 0,
    };
    if !survived {
        return;
    }
    afflict(sink, target, Affliction::Burn, burn);
    afflict(sink, target, Affliction::Toxic, toxic);
}

/// R3540001: at `player`'s turn start, hero then Units (R68's order) take their Toxic as a sourceless
/// piercing §4.4 hit, and it stays (Burn: R4154000). No state check inside (R59): the stage's settle collects
/// the dead.
pub fn tick_at_turn_start(sink: &mut EngineSink<'_>, player: PlayerId) {
    tick_toxic(sink, player);
}

/// R3540001's tick, at `player`'s turn start or by an effect (R9663051).
pub(crate) fn tick_toxic(sink: &mut EngineSink<'_>, player: PlayerId) {
    if sink.state.result.is_some() {
        return;
    }
    for target in carrying(sink.state, player, Affliction::Toxic) {
        let toxic = counter_on(sink.state, &target, Affliction::Toxic);
        if toxic > 0 {
            deal_damage(
                sink,
                DamageArgs {
                    source: None,
                    target: target.clone(),
                    amount: toxic,
                    flags: Some(DamageFlags {
                        ignore_armor: Some(true),
                        via: Some(KeywordKind::Toxic),
                        ..Default::default()
                    }),
                },
            );
        }
    }
}

/// R4154000, R7203000: at the end of `active`'s turn, before cleanup, their hero then their Units (R68's
/// order) take their Burn as a sourceless piercing §4.4 hit, then lose it. No state check inside (R59).
pub fn tick_burn_at_turn_end(sink: &mut EngineSink<'_>, active: PlayerId) {
    if sink.state.result.is_some() {
        return;
    }
    for target in carrying(sink.state, active, Affliction::Burn) {
        let burn = counter_on(sink.state, &target, Affliction::Burn);
        if burn > 0 {
            deal_damage(
                sink,
                DamageArgs {
                    source: None,
                    target: target.clone(),
                    amount: burn,
                    flags: Some(DamageFlags {
                        ignore_armor: Some(true),
                        via: Some(KeywordKind::Burn),
                        ..Default::default()
                    }),
                },
            );
            set_counter(sink, &target, Affliction::Burn, 0);
        }
    }
}

/// `player`'s hero and acting Units (R68's order) carrying `kind`, read before a tick; a Dormant card's waits
/// (§6.1 Dormant, R1839000, R4454004).
fn carrying(state: &GameState, player: PlayerId, kind: Affliction) -> Vec<DamageTarget> {
    let mut targets = vec![DamageTarget::Hero { player }];
    targets.extend(
        crate::zones::acting_on(state, player, StandingAt::AmongUnits)
            .into_iter()
            .filter(|card| !crate::slumber::is_slumbering(card))
            .filter(|card| match kind {
                Affliction::Burn => burn_on(card) > 0,
                Affliction::Toxic => toxic_on(card) > 0,
            })
            .cloned()
            .map(|instance| DamageTarget::Unit { instance }),
    );
    targets
}
