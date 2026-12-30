//! What each side's `WarbandPerk`s do (R9255000), between the engine's steps and each as steps of its own.

use jackioh_engine::effects::{damage_all, grant_keyword, summon};
use jackioh_engine::query::is_unit_death;
use jackioh_engine::script::Effect;
use jackioh_engine::skirmish::{act, death_again, fighters_of, set_down, summon_again};
use jackioh_engine::state::{CardInstance, GameState, find_instance};
use jackioh_engine::traps::is_field_trap;
use jackioh_engine::wire::{
    GameEvent, HookKind, Keyword, KeywordKind, PLAYER_IDS, PlayerId, Row, Zone, ZoneName, has_keyword,
    opponent_of,
};
use serde_json::{Value, json};

use super::{CombatInput, Fight, Warband, WarbandPerk};

/// The perks one side still has, and what they need to know of the combat so far.
#[derive(Default)]
pub(super) struct Perks {
    left: Vec<WarbandPerk>,
    /// The Units whose next attack has First Strike.
    lent: Vec<String>,
    /// Its cards on the board, as the last step left them.
    stood: Vec<CardInstance>,
    /// The first of its Units that died, as it stood.
    first_dead: Option<CardInstance>,
    /// What the last step set off.
    owed: Vec<Owed>,
}

enum Owed {
    Death(CardInstance, usize),
    Trap(CardInstance),
    /// In this card's place.
    Summon(CardInstance, String, i32),
}

/// Whose `WarbandPerk::AttackFirst` decides it.
pub(super) fn first_by_perk(input: &CombatInput) -> Option<PlayerId> {
    let has = |player: &PlayerId| input.side(*player).perks.contains(&WarbandPerk::AttackFirst);
    let mut sides = PLAYER_IDS.into_iter().filter(has);
    sides.next().filter(|_| sides.next().is_none())
}

impl Perks {
    pub(super) fn of(state: &GameState, player: PlayerId, warband: &Warband) -> Perks {
        let mut perks = Perks {
            left: warband.perks.clone(),
            stood: standing(state, player),
            ..Perks::default()
        };
        if perks.spend(&WarbandPerk::FirstStrikes) {
            let units = fighters_of(state, player);
            perks.lent = units
                .first()
                .into_iter()
                .chain(units.last())
                .map(|unit| unit.id.clone())
                .collect();
            perks.lent.dedup();
        }
        perks
    }

    /// Whether it had `perk`, which it now has once less.
    fn spend(&mut self, perk: &WarbandPerk) -> bool {
        let at = self.left.iter().position(|left| left == perk);
        at.map(|at| self.left.remove(at)).is_some()
    }

    fn stood(&self, id: &str) -> Option<CardInstance> {
        self.stood.iter().find(|card| card.id == id).cloned()
    }

    /// One event of the step just made, `player`'s side of it.
    fn hear(&mut self, state: &GameState, player: PlayerId, event: &GameEvent) {
        match event {
            GameEvent::Transformed {
                instance_id,
                new_instance_id,
                ..
            } => {
                for id in self.lent.iter_mut().filter(|id| *id == instance_id) {
                    id.clone_from(new_instance_id);
                }
            }
            GameEvent::Destroyed {
                instance_id,
                controller,
                ..
            } if *controller == player && self.first_dead.is_none() && is_unit_death(state, event) => {
                self.first_dead = self.stood(instance_id);
                let fall = |perk: &WarbandPerk| matches!(perk, WarbandPerk::FallSummon { .. });
                if let Some(at) = self.left.iter().position(fall)
                    && let Some(fallen) = self.first_dead.clone()
                    && let WarbandPerk::FallSummon { card, health } = self.left.remove(at)
                {
                    self.owed.push(Owed::Summon(fallen, card, health));
                }
            }
            GameEvent::HookResolving {
                source_id,
                controller,
                hook: HookKind::Death,
                ..
            } if *controller == player => {
                let again = |perk: &WarbandPerk| match perk {
                    WarbandPerk::DeathAgain { times } => Some(*times),
                    _ => None,
                };
                if let Some(at) = self.left.iter().position(|perk| again(perk).is_some())
                    && let Some(card) = self.stood(source_id)
                {
                    let times = again(&self.left.remove(at)).unwrap_or_default();
                    self.owed.push(Owed::Death(card, times));
                }
            }
            GameEvent::TrapFired {
                instance_id,
                controller,
                again: None,
                ..
            } if *controller == player => {
                if let Some(trap) = self.stood(instance_id)
                    && self.spend(&WarbandPerk::ResetTrap)
                {
                    self.owed.push(Owed::Trap(trap));
                }
            }
            _ => {}
        }
    }
}

fn standing(state: &GameState, player: PlayerId) -> Vec<CardInstance> {
    let side = &state.players[player];
    let units = side.units.iter().flatten().flatten();
    units.chain(side.backrow.iter().flatten()).cloned().collect()
}

fn args<T: serde::de::DeserializeOwned>(args: Value) -> T {
    serde_json::from_value(args).expect("an effect's own arguments")
}

impl Fight<'_> {
    /// A step that is no attack was made (R9254008).
    pub(super) fn stepped(&mut self) {
        self.others += 1;
        self.shown();
    }

    /// A step was made: it is watched, and what it sets off follows, each a step too. A perk is spent before its
    /// step, so this ends.
    pub(super) fn shown(&mut self) {
        self.steps += 1;
        (self.watch)(&mut self.state);
        let sides = [self.first, opponent_of(self.first)];
        for player in sides {
            let perks = &mut self.perks[player];
            if perks.left.is_empty() && perks.lent.is_empty() {
                continue;
            }
            for event in self
                .state
                .applied
                .last()
                .into_iter()
                .flat_map(|step| &step.events)
            {
                perks.hear(&self.state, player, event);
            }
            perks.stood = standing(&self.state, player);
        }
        for player in sides {
            for owed in std::mem::take(&mut self.perks[player].owed) {
                let (perk, made) = match owed {
                    Owed::Death(card, times) => (
                        WarbandPerk::DeathAgain { times },
                        death_again(&mut self.state, &card, times).is_ok(),
                    ),
                    Owed::Trap(trap) => (WarbandPerk::ResetTrap, self.set_again(player, &trap)),
                    Owed::Summon(fallen, card, health) => {
                        let made = self.summon_for(player, &fallen, &card, health);
                        (WarbandPerk::FallSummon { card, health }, made)
                    }
                };
                if made {
                    self.stepped();
                    self.fired(player, perk);
                }
            }
        }
    }

    fn act(&mut self, player: PlayerId, effect: Effect) -> bool {
        act(&mut self.state, player, &[effect]).is_ok()
    }

    /// Back on its lane, unless its own text took it elsewhere than the graveyard. A Field Trap never left it.
    fn set_again(&mut self, player: PlayerId, trap: &CardInstance) -> bool {
        if is_field_trap(&self.state, trap) {
            return set_down(&mut self.state, trap).is_ok();
        }
        let spent = find_instance(&self.state, &trap.id);
        let Zone::Field { lane, .. } = trap.zone else {
            return false;
        };
        if spent.is_none_or(|card| card.zone.z() != ZoneName::Graveyard) {
            return false;
        }
        let instance = json!({ "of": "instance", "instanceId": trap.id });
        let set = json!({ "instance": instance, "lane": lane, "radiant": trap.radiant });
        self.act(player, summon(args(set)))
    }

    /// On `fallen`'s lane, or the first empty one if something else took that or it stood in the backrow.
    fn summon_for(&mut self, player: PlayerId, fallen: &CardInstance, card: &str, health: i32) -> bool {
        let stats = json!({ "attack": 0, "health": health });
        let mut summoned = json!({ "defId": card, "statsOverride": stats });
        if let Zone::Field {
            lane,
            row: Row::Units,
            ..
        } = fallen.zone
            && standing(&self.state, player)
                .iter()
                .all(|card| card.zone != fallen.zone)
        {
            summoned["lane"] = json!(lane);
        }
        self.act(player, summon(args(summoned)))
    }

    /// `player`'s start of combat is over: its perks for that moment.
    pub(super) fn open(&mut self, player: PlayerId) {
        for perk in self.perks[player].left.clone() {
            let effect = match &perk {
                WarbandPerk::StartDamage { n } => damage_all(args(json!({ "amount": n, "side": "enemy" }))),
                _ => continue,
            };
            self.perks[player].spend(&perk);
            if self.act(player, effect) {
                self.stepped();
            }
            self.fired(player, perk);
        }
    }

    /// Lends `id` First Strike for the attack it is about to make. Whether it did: not to a Unit that has it.
    pub(super) fn lend(&mut self, player: PlayerId, id: &str) -> bool {
        let lent = &mut self.perks[player].lent;
        let Some(at) = lent.iter().position(|due| due == id) else {
            return false;
        };
        lent.remove(at);
        let has = find_instance(&self.state, id).is_some_and(|unit| {
            let keywords = jackioh_engine::layers::unit_view(&self.state, unit).keywords;
            has_keyword(&keywords, KeywordKind::FirstStrike)
        });
        let target = json!({ "of": "instance", "instanceId": id });
        let grant = args(json!({ "target": target, "keyword": Keyword::FirstStrike }));
        let made = !has && self.act(player, grant_keyword(grant));
        if made {
            self.stepped();
        }
        self.fired(player, WarbandPerk::FirstStrikes);
        made
    }

    /// `WarbandPerk::AttackAgain`, for the Unit that has just made its attacks.
    pub(super) fn strike_again(&mut self, player: PlayerId, id: &str) {
        if self.perks[player].spend(&WarbandPerk::AttackAgain) {
            super::refresh_attacks(&mut self.state, id);
            self.strike(player, id);
            self.fired(player, WarbandPerk::AttackAgain);
        }
    }

    /// `WarbandPerk::SummonAgain`, once nobody of `player` is left.
    pub(super) fn stand_again(&mut self, player: PlayerId) -> bool {
        if !fighters_of(&self.state, player).is_empty() {
            return false;
        }
        let perks = &mut self.perks[player];
        let Some(first) = perks.first_dead.clone() else {
            return false;
        };
        let spent = perks.spend(&WarbandPerk::SummonAgain);
        let made = spent && summon_again(&mut self.state, &first).is_ok();
        if made {
            self.stepped();
        }
        if spent {
            self.fired(player, WarbandPerk::SummonAgain);
        }
        made
    }
}
