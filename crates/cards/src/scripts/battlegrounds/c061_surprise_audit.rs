//! SPEC §8.18 BG #61 Surprise Audit (R9249052, R9254001, R9249020, R4588001).
//! The Attack as shown, a tie by the seed; one of 1 or less has no half to lose, so it stays set.

use jackioh_engine::prelude::*;

use crate::battlegrounds_traps::{attack_of, enemy_units, instance, strongest};

pub const ID: &str = "battlegrounds-061";

const HALF: i32 = 2;

fn audit(more: bool) -> TriggerDef {
    TriggerDef::new(
        "surprise-audit",
        &[GameEventType::TurnStarted],
        move |ctx, _event| {
            let n = if more { param(&*ctx, "units") } else { 1 };
            let enemies = enemy_units(ctx);
            let enemies = ctx.rng.shuffle(&enemies);
            strongest(&*ctx.state, enemies, n)
                .into_iter()
                .map(|id| (attack_of(&*ctx.state, &id) / HALF, id))
                .filter(|(lost, _)| *lost > 0)
                .map(|(lost, id)| buff(json_as(json!({ "target": instance(&id), "attack": -lost }))))
                .collect()
        },
    )
    .with_when(|ctx, event| {
        matches!(event, GameEvent::TurnStarted { player, .. } if *player == ctx.controller)
            && enemy_units(ctx)
                .iter()
                .any(|id| attack_of(&*ctx.state, id) >= HALF)
    })
}

pub fn script() -> CardScripts {
    let face = |radiant| Script {
        triggers: vec![audit(radiant)],
        ..Script::default()
    };
    CardScripts {
        base: face(false),
        radiant: face(true),
    }
}

#[cfg(test)]
mod tests {
    use super::ID;
    use crate::battlegrounds_traps::stage::*;
    use crate::testing::*;

    /// Whether it sprang, and p2's Attacks.
    fn audited(radiant: bool, theirs: &[&str]) -> (usize, Vec<i32>) {
        let mut s = staged(ID, radiant, &[WALL], theirs);
        s.end_turn();
        (
            springs(&s),
            stats(&s, P2).into_iter().map(|(attack, _)| attack).collect(),
        )
    }

    const FOES: [&str; 3] = ["stand-in (1) 6/9", "stand-in (1) 7/9", "stand-in (1) 5/9"];

    #[test]
    fn base_halves_the_highest_attack_rounded_up() {
        assert_eq!(audited(false, &FOES), (1, vec![6, 4, 5]));
    }

    #[test]
    fn radiant_halves_the_2_highest_that_have_a_half_to_lose() {
        assert_eq!(audited(true, &FOES), (1, vec![3, 4, 5]));
        assert_eq!(
            audited(true, &["stand-in (1) 6/9", "stand-in (1) 1/9"]),
            (1, vec![3, 1])
        );
    }

    #[test]
    fn it_stays_set_with_nothing_to_halve() {
        assert_eq!(audited(false, &["stand-in (1) 1/9", WALL]), (0, vec![1, 0]));
        assert_eq!(audited(false, &[]).0, 0);
    }
}
