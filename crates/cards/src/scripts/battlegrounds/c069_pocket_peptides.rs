//! SPEC §8.18 BG #69 Pocket Peptides (R9249052, R9249053, R9964002, R460).
//! S #138 without its CN Peptides: the same `wouldDie` replacement, which heals and Buffs by itself. It answers damage
//! alone, since nothing undoes a destroy's mark, a Poisonous hit's too, and it would be spent on a Unit that dies.

use jackioh_engine::prelude::*;

pub const ID: &str = "battlegrounds-069";

const DOSE_STEP: &str = "dose";
const PERCENT: f64 = 100.0;

/// The first Unit of `controller`'s that damage killed.
fn first_hurt(state: &GameState, event: &ReplacedEvent, controller: PlayerId) -> Option<String> {
    let ReplacedEvent::WouldDie { units } = event else {
        return None;
    };
    let mine = units.iter().filter(|unit| unit.controller == controller);
    mine.filter_map(|unit| find_instance(state, &unit.instance_id))
        .find(|unit| unit.damage > 0 && unit.marked_destroyed != Some(true))
        .map(|unit| unit.id.clone())
}

fn dose(ctx: &mut EffectContext<'_>) -> Vec<Effect> {
    let unit = replacement_of(ctx).and_then(|record| first_hurt(&*ctx.state, &record.event, ctx.controller));
    let Some(id) = unit else {
        return Vec::new();
    };
    let odds = f64::from(param(&*ctx, "chance")) / PERCENT;
    let lives = ctx.rng.chance(odds);
    let mut effects = vec![report_chance(ChanceRoll::of(lives, odds, 0, "Buffed", "Destroyed"))];
    if lives {
        let target = json!({ "of": "instance", "instanceId": id });
        let gain = param(&*ctx, "buff");
        effects.push(heal(json_as(json!({ "target": target, "toFull": true }))));
        effects.push(buff(json_as(json!({ "target": target, "attack": gain, "health": gain }))));
    }
    effects
}

pub fn script() -> CardScripts {
    let base = Script {
        replacements: vec![ReplacementDef {
            id: "pocket-peptides".into(),
            on: ReplacementMoment::WouldDie,
            where_: None,
            when: Some(replacement_when(|rc| {
                first_hurt(rc.state, rc.event, rc.controller).is_some()
            })),
            instead: ReplacementInstead {
                resolve_first: Some(true),
                ..ReplacementInstead::default()
            },
            then: Some(DOSE_STEP.into()),
            by: None,
        }],
        resume: IndexMap::from([(DOSE_STEP, hook(dose))]),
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

    const FOES: [&str; 2] = ["stand-in (1) 9/90", "stand-in (1) 9/90"];

    /// p1's 2/3 after a 9 Attack Unit hit it, and whether the Trap sprang.
    fn hit(seed: &str, radiant: bool, foe: &str) -> (Vec<(i32, i32)>, usize) {
        let mut s = staged(ID, radiant, &["stand-in (1) 2/3"], &[foe]);
        s.state_mut().seed = seed.into();
        strike(&mut s, 1, 1);
        (stats(&s, P1), springs(&s))
    }

    /// What the Unit is left as over the seeds, with the Trap spent each time.
    fn outcomes(radiant: bool) -> Vec<Vec<(i32, i32)>> {
        let mut seen: Vec<_> = (0..32)
            .map(|seed| hit(&format!("peptides-{seed}"), radiant, FOES[0]))
            .map(|(left, sprang)| {
                assert_eq!(sprang, 1);
                left
            })
            .collect();
        seen.sort_unstable();
        seen.dedup();
        seen
    }

    #[test]
    fn r9964002_it_dies_or_is_healed_to_full_and_gains_7_7() {
        assert_eq!(outcomes(false), [vec![], vec![(9, 10)]]);
    }

    #[test]
    fn r9964002_radiant_gives_14_14() {
        assert_eq!(outcomes(true), [vec![], vec![(16, 17)]]);
    }

    #[test]
    fn r9964002_a_poisonous_hit_leaves_it_set() {
        let poison = "stand-in (1) 9/90 Poisonous";
        assert_eq!(hit("peptides-poison", false, poison), (vec![], 0));
    }

    #[test]
    fn it_answers_one_death_and_is_spent() {
        let mut s = staged(ID, false, &[PREY, PREY], &FOES);
        strike(&mut s, 1, 1);
        strike(&mut s, 2, 2);
        assert_eq!(springs(&s), 1);
        assert!(s.backrow(P1, 1).is_none());
    }
}
