//! SPEC §8.18 BG #58 Siphon Squad (R9249052, R9249053, R9254001, R686, R1149000).
//! C #88 at 1× their number and without its Tribute: asleep until its start of combat reveals it.

use jackioh_engine::prelude::*;

pub const ID: &str = "battlegrounds-058";

fn drain(read: HookArgs<'_>) -> Option<i32> {
    let me = read.self_;
    let awake = me.zone.z() == ZoneName::Field && (me.face_up == Some(true) || me.revealed == Some(true));
    let enemies = active_units_of(read.state, opponent_of(me.controller)).len() as i32;
    awake.then(|| param(&read, "multiplier") * enemies)
}

pub fn script() -> CardScripts {
    let base = Script {
        start_of_turn: Some(hook(|_ctx| vec![reveal(Default::default())])),
        aura: Some(aura_hook(|read| {
            drain(read)
                .map(|x| AuraEntry {
                    applies: Box::new(move |unit: &CardInstance| {
                        unit.zone.z() == ZoneName::Field && unit.controller != read.self_.controller
                    }),
                    mod_: StatMod {
                        attack: Some(-x),
                        ..StatMod::default()
                    },
                })
                .into_iter()
                .collect()
        })),
        preview: Some(condition_hook(|ctx| {
            let read = HookArgs {
                state: ctx.state,
                self_: ctx.self_,
                radiant: ctx.radiant,
            };
            let shown = drain(read).into_iter();
            shown.map(|x| count_preview("−X Attack", x)).collect()
        })),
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

    /// The enemy's Attacks before and after its start of turn, and what it shows its controller then.
    fn attacks(radiant: bool) -> (Vec<i32>, Vec<i32>, String) {
        let foes = ["stand-in (1) 7/9", "stand-in (1) 1/9"];
        let mut s = staged(ID, radiant, &["stand-in (1) 5/5"], &foes);
        let of = |s: &Scenario| {
            stats(s, P2)
                .into_iter()
                .map(|(attack, _)| attack)
                .collect::<Vec<_>>()
        };
        let before = of(&s);
        s.end_turn();
        assert_eq!(stats(&s, P1), [(5, 5)]);
        let shown = braced(&s, P1, s.backrow(P1, 1).expect("the Squad"));
        (before, of(&s), shown)
    }

    #[test]
    fn base_takes_1_attack_for_each_enemy_once_revealed() {
        assert_eq!(
            attacks(false),
            (vec![7, 1], vec![5, 0], "−X Attack {2}".to_string())
        );
    }

    #[test]
    fn radiant_takes_2_for_each() {
        assert_eq!(
            attacks(true),
            (vec![7, 1], vec![3, 0], "−X Attack {4}".to_string())
        );
    }
}
