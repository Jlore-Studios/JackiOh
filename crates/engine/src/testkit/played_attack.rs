//! What one attack did, from the step's events and the state after (R3100000): the one reading the forecast's
//! rules tests and the fuzz's I18 hold `query::combat_forecast` to. Cleave splash and Trample overflow come
//! from route-tagged damage events (R4290000, R2783001).

use crate::query::{AttackForecast, SplashHit, TrampleOverflow};
use crate::state::{GameState, find_instance};
use crate::wire::{GameEvent, KeywordKind, PlayerId, Zone};

use crate::combat::hero_seat_of;

/// A forecast entry's facts (R3100000): `kills` (for a hero, the game won on it), Divine Shield `pops`, and
/// (R4290000) Cleave `splash` and Trample `overflow` onto the hero.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlayedAttack {
    pub dealt: i32,
    pub taken: i32,
    pub kills: bool,
    pub survives: bool,
    pub pops: bool,
    pub splash: Vec<SplashHit>,
    pub overflow: Option<TrampleOverflow>,
}

impl PlayedAttack {
    /// What `entry` forecasts.
    pub fn forecast(entry: &AttackForecast) -> PlayedAttack {
        PlayedAttack {
            dealt: entry.dealt,
            taken: entry.taken,
            kills: entry.kills,
            survives: entry.survives,
            pops: entry.pops,
            splash: entry.splash.clone(),
            overflow: entry.overflow.clone(),
        }
    }

    /// What the attack did. A unit is gone if destroyed or off the field after (one that attacked from its hand
    /// may stay there, R9663030; Reborn keeps its id, R83; an
    /// exile on damage has no `destroyed`, R1124). `splashed` lists the forecast's splash ids (R4290000): a
    /// stopped Cleave hit leaves no `damage` event, so those are read first, then other Cleave-damaged units.
    pub fn read(
        events: &[GameEvent],
        after: &GameState,
        attacker_id: &str,
        target_id: &str,
        splashed: &[String],
    ) -> PlayedAttack {
        let damage = || {
            events.iter().filter_map(|event| match event {
                GameEvent::Damage {
                    target_id,
                    amount,
                    via,
                    ..
                } => Some((target_id.as_str(), *amount, *via)),
                _ => None,
            })
        };
        let sum_into = |id: &str| -> i32 { damage().filter(|hit| hit.0 == id).map(|hit| hit.1).sum() };
        let sum_via = |id: &str, route: KeywordKind| -> i32 {
            damage()
                .filter(|hit| hit.0 == id && hit.2 == Some(route))
                .map(|hit| hit.1)
                .sum()
        };
        let bounced = |id: &str| {
            events
                .iter()
                .any(|event| matches!(event, GameEvent::Bounced { instance_id, .. } if instance_id == id))
        };
        let gone = |id: &str| -> bool {
            events
                .iter()
                .any(|event| matches!(event, GameEvent::Destroyed { instance_id, .. } if instance_id == id))
                || !find_instance(after, id).is_some_and(|card| {
                    matches!(card.zone, Zone::Field { .. })
                        || (crate::hand_attack::in_own_hand(card) && !bounced(id))
                })
        };
        let popped = |id: &str| -> bool {
            events.iter().any(
                |event| matches!(event, GameEvent::DivineShieldLost { instance_id } if instance_id == id),
            )
        };
        // An alternative win (R850) is no kill of a standing hero.
        let hero_falls = |seat: PlayerId| after.result.is_some() && after.players[seat].hero.health <= 0;
        let kills = match hero_seat_of(target_id) {
            Some(seat) => hero_falls(seat),
            None => gone(target_id),
        };
        let mut cleaved: Vec<String> = splashed.to_vec();
        for (id, _, via) in damage() {
            if via == Some(KeywordKind::Cleave) && !cleaved.iter().any(|met| met == id) {
                cleaved.push(id.to_string());
            }
        }
        let splash = cleaved
            .into_iter()
            .map(|id| SplashHit {
                dealt: sum_via(&id, KeywordKind::Cleave),
                kills: gone(&id),
                pops: popped(&id),
                instance_id: id,
            })
            .collect();
        // A hero's `dealt` already holds its trample (R4221003).
        let overflow = if hero_seat_of(target_id).is_some() {
            None
        } else {
            damage()
                .find_map(|(id, _, via)| {
                    let seat = hero_seat_of(id)?;
                    (via == Some(KeywordKind::Trample)).then_some((id, seat))
                })
                .map(|(id, seat)| TrampleOverflow {
                    hero_id: id.to_string(),
                    dealt: sum_via(id, KeywordKind::Trample),
                    kills: hero_falls(seat),
                })
        };
        PlayedAttack {
            dealt: sum_into(target_id),
            taken: sum_into(attacker_id),
            kills,
            survives: !gone(attacker_id),
            pops: popped(target_id),
            splash,
            overflow,
        }
    }
}

impl std::fmt::Display for PlayedAttack {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "dealt {}, taken {}, {}, {}, {}",
            self.dealt,
            self.taken,
            if self.kills { "kills" } else { "no kill" },
            if self.survives {
                "attacker survives"
            } else {
                "attacker falls"
            },
            if self.pops {
                "pops the shield"
            } else {
                "no shield pop"
            },
        )?;
        for hit in &self.splash {
            write!(
                f,
                ", splash {} on {}{}{}",
                hit.dealt,
                hit.instance_id,
                if hit.kills { " destroyed" } else { "" },
                if hit.pops { " shield popped" } else { "" },
            )?;
        }
        if let Some(overflow) = &self.overflow {
            write!(
                f,
                ", overflow {} onto {}{}",
                overflow.dealt,
                overflow.hero_id,
                if overflow.kills { " ends the game" } else { "" },
            )?;
        }
        Ok(())
    }
}
