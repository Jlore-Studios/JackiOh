//! SPEC §8.18 BG #61 Surprise Audit (R9249052, R9254001, R9249020, R4588001).
//! A card new to the mode. The Attack as shown, a tie by the seed; an Attack of 1 or less has no half to lose,
//! so it stays set.

use jackioh_engine::prelude::*;

use crate::battlegrounds_traps::instance;

pub const ID: &str = "battlegrounds-061";

const HALF: i32 = 2;

fn highest(ctx: &EffectContext<'_>) -> Vec<CardInstance> {
    extreme_units_of(
        &*ctx.state,
        opponent_of(ctx.controller),
        UnitExtreme::HighestAttack,
    )
}

fn attack_of(ctx: &EffectContext<'_>, unit: &CardInstance) -> i32 {
    unit_view(&*ctx.state, unit).attack
}

fn audit() -> TriggerDef {
    TriggerDef::new("surprise-audit", &[GameEventType::TurnStarted], |ctx, _event| {
        let tied = highest(ctx);
        let Some(unit) = ctx.rng.pick(&tied) else {
            return Vec::new();
        };
        let lost = attack_of(ctx, unit) / HALF;
        vec![buff(json_as(
            json!({ "target": instance(&unit.id), "attack": -lost }),
        ))]
    })
    .with_when(|ctx, event| {
        matches!(event, GameEvent::TurnStarted { player, .. } if *player == ctx.controller)
            && highest(ctx)
                .first()
                .is_some_and(|unit| attack_of(ctx, unit) >= HALF)
    })
}

pub fn script() -> CardScripts {
    let base = Script {
        triggers: vec![audit()],
        ..Script::default()
    };
    let radiant = base.clone();
    CardScripts { base, radiant }
}

#[cfg(test)]
mod tests {
    use super::ID;
    use crate::battlegrounds_traps::stage::*;
    use crate::testing::*;

    /// p2's Attacks as p1's turn starts, and whether it sprang.
    fn audited(radiant: bool, theirs: &[&str]) -> (usize, Vec<i32>) {
        let mut s = staged(ID, radiant, &[WALL], theirs);
        s.end_turn();
        (
            springs(&s),
            stats(&s, P2).into_iter().map(|(attack, _)| attack).collect(),
        )
    }

    const FOES: [&str; 2] = ["stand-in (1) 6/9", "stand-in (1) 7/9"];

    #[test]
    fn base_halves_the_highest_attack_rounded_up() {
        assert_eq!(audited(false, &FOES), (1, vec![6, 4]));
    }

    #[test]
    fn radiant_does_the_same() {
        assert_eq!(audited(true, &FOES), (1, vec![6, 4]));
    }

    #[test]
    fn it_stays_set_with_nothing_to_halve() {
        assert_eq!(audited(false, &["stand-in (1) 1/9", WALL]), (0, vec![1, 0]));
        assert_eq!(audited(false, &[]).0, 0);
    }
}
