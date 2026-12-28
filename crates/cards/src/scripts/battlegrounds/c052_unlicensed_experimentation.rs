//! SPEC §8.18 BG #52 Unlicensed Experimentation (R9249052, R9249053, R77, R23, R61).
//! It waits for a death that leaves a card to fuse and a Unit to take it: a Token is gone by then (R11).

use jackioh_engine::prelude::*;

use crate::battlegrounds_traps::my_card_died;

pub const ID: &str = "battlegrounds-052";

fn takers(ctx: &EffectContext<'_>) -> Vec<String> {
    active_units_of(&*ctx.state, ctx.controller)
        .into_iter()
        .filter(|unit| !is_immutable(&*ctx.state, unit))
        .map(|unit| unit.id.clone())
        .collect()
}

fn fallen(ctx: &EffectContext<'_>, event: &GameEvent) -> Option<String> {
    my_card_died(ctx, event)
        .filter(|id| find_instance(&*ctx.state, id).is_some_and(|card| card.zone.z() == ZoneName::Graveyard))
}

fn experimentation(pick: &'static str) -> TriggerDef {
    TriggerDef::new(
        "unlicensed-experimentation",
        &[GameEventType::Destroyed],
        move |ctx, event| {
            let onto = takers(ctx);
            let dead = fallen(ctx, event).filter(|_| !onto.is_empty()).into_iter();
            dead.map(|id| {
                fuse_cards(json_as(
                    json!({ "instanceIds": [id], "targetInstanceIds": onto, "pick": pick }),
                ))
            })
            .collect()
        },
    )
    .with_when(|ctx, event| fallen(ctx, event).is_some() && !takers(ctx).is_empty())
}

pub fn script() -> CardScripts {
    let face = |pick| Script {
        triggers: vec![experimentation(pick)],
        ..Script::default()
    };
    CardScripts {
        base: face("random"),
        radiant: face("all"),
    }
}

#[cfg(test)]
mod tests {
    use super::ID;
    use crate::battlegrounds_traps::stage::*;
    use crate::testing::*;

    /// p1's board after the Unit in lane 1 fell beside two of 2/20.
    fn left(radiant: bool, dies: &str) -> (usize, Vec<(i32, i32)>) {
        let mut s = staged(
            ID,
            radiant,
            &[dies, "stand-in (1) 2/20", "stand-in (1) 2/20"],
            &["stand-in (1) 90/90"],
        );
        strike(&mut s, 1, 1);
        (springs(&s), stats(&s, P1))
    }

    #[test]
    fn base_the_first_to_fall_is_fused_onto_another() {
        let (sprung, mut units) = left(false, "stand-in (1) 3/4");
        units.sort_unstable();
        assert_eq!((sprung, units), (1, vec![(2, 20), (5, 24)]));
    }

    #[test]
    fn radiant_onto_every_other() {
        assert_eq!(left(true, "stand-in (1) 3/4"), (1, vec![(5, 24); 2]));
    }

    #[test]
    fn a_token_or_a_last_unit_leaves_it_set() {
        assert_eq!(left(false, RUSH_TOKEN), (0, vec![(2, 20); 2]));
        let mut s = staged(ID, false, &[PREY], &["stand-in (1) 9/9"]);
        strike(&mut s, 1, 1);
        assert_eq!(springs(&s), 0);
    }
}
