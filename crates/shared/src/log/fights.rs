//! An event of a Battlegrounds fight into its line, in the mode's words (R10317001). The fight is played on the card
//! game's engine, whose piles, prices and mana it has none of.

use jackioh_engine::catalog::identity_of;
use jackioh_engine::wire::{CardType, CounterKind, GameEvent, Row};

use crate::face::fused::DORMANT_STARSHIP_ID;
use crate::face::types::Span;

use super::lines;
use super::names::Names;
use super::say::{Part, capitalised, capitalised_spans, sentence};

const FROZEN: &str = "frozen";
/// How a hero's instance id begins: no hero is in the fight.
const HERO: &str = "hero-";

/// `lines::describe` for a fight.
pub fn describe(names: &Names<'_>, event: &GameEvent, aims: Option<&[String]>) -> Option<Vec<Span>> {
    let w = names.words;
    let s = |english: &str, parts: Vec<(&'static str, Part)>| sentence(w, english, &parts);
    let line = match event {
        GameEvent::ManaChanged { .. }
        | GameEvent::EnteredGraveyard { .. }
        | GameEvent::AddedToHand { .. }
        | GameEvent::ShuffledIn { .. }
        | GameEvent::Drawn { .. }
        | GameEvent::DrawLimited { .. }
        | GameEvent::Fatigue { .. }
        | GameEvent::Burned { .. }
        | GameEvent::Discarded { .. }
        | GameEvent::LibraryOverflow { .. }
        | GameEvent::CostChanged { .. }
        | GameEvent::JadeChanged { .. }
        | GameEvent::ArmorGained { .. }
        | GameEvent::ArmorWorn { .. }
        | GameEvent::HealthLost { .. }
        | GameEvent::HealthSet { .. } => return None,
        GameEvent::Damage { target_id, .. }
        | GameEvent::DamageAbsorbed { target_id, .. }
        | GameEvent::DamageNullified { target_id, .. }
        | GameEvent::Healed { target_id, .. }
            if target_id.starts_with(HERO) =>
        {
            return None;
        }
        // The launch says all of these at once.
        GameEvent::Summoned { def_id, .. }
        | GameEvent::Fused { def_id, .. }
        | GameEvent::Awakened { def_id, .. }
            if identity_of(def_id) == DORMANT_STARSHIP_ID =>
        {
            return None;
        }
        GameEvent::StarshipFused { player, def_id, .. } => s(
            "{card} joined {whose} Starship",
            vec![
                ("card", names.def(def_id).into()),
                ("whose", names.whose(*player).into()),
            ],
        ),
        GameEvent::CardPlayed { player, def_id, .. } => {
            let parts = vec![
                ("seat", names.seat(*player).into()),
                ("card", names.def(def_id).into()),
            ];
            match names.type_of(def_id) {
                Some(CardType::Spell) => s("{seat} cast {card}", parts),
                _ => s("{seat} played {card}", parts),
            }
        }
        GameEvent::Marked {
            instance_id,
            mark,
            added: true,
            ..
        } if mark == FROZEN => {
            let target = names.instance(instance_id, Some("a card"));
            s(
                "{target} was Frozen",
                vec![("target", capitalised(w, &target).into())],
            )
        }
        GameEvent::Marked { .. } => return None,
        GameEvent::DamageNullified {
            instance_id,
            target_id,
            amount,
            ..
        } => {
            let pool = capitalised(w, &names.instance(instance_id, Some("a card")));
            s(
                "{pool} prevented {amount} damage to {target}",
                vec![
                    ("pool", pool.into()),
                    ("amount", (*amount).into()),
                    ("target", names.instance(target_id, None).into()),
                ],
            )
        }
        // Every blow here is one "in combat".
        GameEvent::Damage { combat: true, .. } | GameEvent::DamageAbsorbed { combat: true, .. } => {
            return lines::describe(names, &off_combat(event), aims);
        }
        GameEvent::Exiled {
            instance_id, def_id, ..
        } => capitalised_spans(
            w,
            s(
                "{card} left the fight",
                vec![("card", names.card(instance_id, def_id).into())],
            ),
        ),
        GameEvent::AttackDeclared {
            attacker_id,
            target_id,
            ..
        } => {
            let attacker = capitalised(w, &names.instance(attacker_id, None));
            s(
                "{attacker} attacked {target}",
                vec![
                    ("attacker", attacker.into()),
                    ("target", names.instance(target_id, None).into()),
                ],
            )
        }
        GameEvent::Buffed {
            instance_id,
            attack,
            health,
        } => match changed(*attack, *health) {
            None => return lines::describe(names, event, aims),
            Some(english) => {
                let target = capitalised(w, &names.instance(instance_id, Some("a card")));
                let amount = |n: i32| if n < 0 { -n } else { n };
                let mut parts = vec![("target", Part::from(target))];
                if *attack != 0 {
                    parts.push(("attack", amount(*attack).into()));
                }
                if *health != 0 {
                    parts.push(("health", amount(*health).into()));
                }
                s(english, parts)
            }
        },
        GameEvent::CounterChanged {
            counter: CounterKind::Burn,
            value: ..=0,
            ..
        } => return None,
        GameEvent::CounterChanged {
            instance_id,
            counter: CounterKind::Burn,
            value,
            ..
        } => {
            let target = capitalised(w, &names.instance(instance_id, Some("a card")));
            s(
                "{target} takes {value} more damage after its side's next attack",
                vec![("target", target.into()), ("value", (*value).into())],
            )
        }
        GameEvent::Locked { player, row, lane } => {
            let whose = capitalised(w, &names.whose(*player));
            let parts = vec![("whose", whose.into()), ("lane", (*lane).into())];
            match row {
                Row::Units => s("{whose} lane {lane} is closed for the rest of the fight", parts),
                Row::Backrow => s(
                    "{whose} backrow slot {lane} is closed for the rest of the fight",
                    parts,
                ),
            }
        }
        GameEvent::Held {
            instance_id,
            def_id,
            holder_id,
            ..
        } => capitalised_spans(
            w,
            s(
                "{card} is in {holder} now",
                vec![
                    ("card", names.card(instance_id, def_id).into()),
                    ("holder", names.instance(holder_id, None).into()),
                ],
            ),
        ),
        GameEvent::TrapFired {
            def_id, controller, ..
        } if names.type_of(def_id) == Some(CardType::FieldTrap) => s(
            "{whose} Field Trap {card} fired",
            vec![
                ("whose", capitalised(w, &names.whose(*controller)).into()),
                ("card", names.def(def_id).into()),
            ],
        ),
        _ => return lines::describe(names, event, aims),
    };
    Some(line)
}

/// How a change of a Unit's stats is told, `None` where the card game's own words do: one that adds to both.
fn changed(attack: i32, health: i32) -> Option<&'static str> {
    Some(match (attack.signum(), health.signum()) {
        (-1, -1) => "{target} lost {attack} Attack and {health} Health",
        (-1, 0) => "{target} lost {attack} Attack",
        (0, -1) => "{target} lost {health} Health",
        (1, 0) => "{target} gained {attack} Attack",
        (0, 1) => "{target} gained {health} Health",
        (-1, 1) => "{target} lost {attack} Attack and gained {health} Health",
        (1, -1) => "{target} gained {attack} Attack and lost {health} Health",
        _ => return None,
    })
}

fn off_combat(event: &GameEvent) -> GameEvent {
    let mut event = event.clone();
    if let GameEvent::Damage {
        combat, source_id, ..
    }
    | GameEvent::DamageAbsorbed {
        combat, source_id, ..
    } = &mut event
    {
        *combat = false;
        *source_id = None;
    }
    event
}
