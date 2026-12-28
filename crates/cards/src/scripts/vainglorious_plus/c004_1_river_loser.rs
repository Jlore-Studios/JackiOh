//! SPEC §8.19 VG+ #4.1 River Loser (R9663000, R9663014, R9663015, R1440, R987, R2652001, R5238012, R174). One luck-based
//! coin, shown first: heads buffs its controller's other Units; tails has each of them attack it (R53) in board
//! order, a forced attack on an ally, while it stands.

use jackioh_engine::prelude::*;

pub const ID: &str = "vaingloriousplus-004-1";

/// Its controller's Units but itself, in board order.
fn others(ctx: &EffectContext<'_>) -> Vec<String> {
    let me = ctx.live_self().map(|card| card.id.as_str());
    active_units_of(ctx.state, ctx.controller)
        .into_iter()
        .filter(|unit| me != Some(unit.id.as_str()))
        .map(|unit| unit.id.clone())
        .collect()
}

fn instance(id: &str) -> Value {
    json!({ "of": "instance", "instanceId": id })
}

fn cry(ctx: &mut EffectContext<'_>) -> Vec<Effect> {
    let Some(me) = ctx.live_self().cloned() else {
        return vec![];
    };
    let lucky = lucky_on(ctx.state, &me) + luck_of(ctx.state, ctx.controller);
    let coin = flip_coin(ctx, lucky);
    let amount = param(&*ctx, "buff");
    let each: ForEachCardEach = if coin.heads() {
        Arc::new(move |id: &str| {
            buff(json_as(
                json!({ "target": instance(id), "attack": amount, "health": amount }),
            ))
        })
    } else {
        Arc::new(move |id: &str| {
            forced_attack(json_as(
                json!({ "attacker": instance(id), "target": instance(&me.id), "allies": true }),
            ))
        })
    };
    vec![
        report_rolls(RollKind::Coin, ROLL_COIN_SIDES, vec![coin]),
        for_each_card(ForEachCardArgs {
            cards: Arc::new(|ctx: &mut EffectContext<'_>| others(ctx)),
            each,
        }),
    ]
}

pub fn script() -> CardScripts {
    let base = Script {
        cry: Some(hook(cry)),
        ..Script::default()
    };
    // The Radiant face's larger Buff is its `buff` param, and its Lucky 1 is printed.
    CardScripts { radiant: base.clone(), base }
}

#[cfg(test)]
mod tests {
    use super::ID;
    use crate::testing::*;

    const BODY: &str = "stand-in (1) 1/9";
    const BRUTE: &str = "stand-in (1) 9/9";

    /// Played into lane 2 between two of its side's Units, on a seed whose first `flips` coins hold a heads or none.
    fn played(radiant: bool, flips: usize, heads: bool, mates: [&str; 2]) -> Scenario {
        for n in 0..200 {
            let mut s = scenario(json!({
                "seed": format!("river-{n}"),
                "p1": {
                    "hand": [card_spec(ID, radiant), FILLER],
                    "field": [{ "def": mates[0], "lane": 1 }, { "def": mates[1], "lane": 3 }],
                    "library": filler(4),
                    "mana": 10,
                },
                "p2": { "field": [BODY], "hand": [FILLER], "library": filler(4) },
            }));
            let mut rng = Rng::new(&s.state().seed, s.state().rng_cursor);
            let landed = (0..flips).filter(|_| rng.coin()).count() > 0;
            if landed == heads {
                s.play(ID, json!({ "zone": 2 }));
                return s;
            }
        }
        panic!("no seed");
    }

    fn stats(s: &Scenario, lane: i32) -> (i32, i32) {
        let view = s.stats(s.unit_at(P1, lane).id.as_str());
        (view.attack, view.health)
    }

    fn heads_buffs_the_others(radiant: bool, flips: usize, buff: i32, own: i32) {
        let s = played(radiant, flips, true, [BODY, BODY]);
        assert_eq!([stats(&s, 1), stats(&s, 3)], [(1 + buff, 9 + buff); 2]);
        assert_eq!(stats(&s, 2), (own, own), "never itself");
        assert_eq!(s.unit_at(P2, 1).buffs, AttackHealth { attack: 0, health: 0 });
    }

    fn tails_has_the_others_attack_it(radiant: bool, flips: usize, own: i32) {
        let s = played(radiant, flips, false, [BODY, BODY]);
        assert_eq!(s.unit_at(P1, 2).damage, 2, "one hit from each");
        assert_eq!([1, 3].map(|lane| s.unit_at(P1, lane).damage), [own; 2], "it strikes back");
        let forced: Vec<bool> =
            collect_events!(s.last_events(), GameEvent::AttackDeclared { forced, .. } => *forced);
        assert_eq!(forced, [true, true]);
    }

    #[test]
    fn r9663015_base_heads_gives_its_sides_other_units_2_2() {
        heads_buffs_the_others(false, 1, 2, 3);
    }

    #[test]
    fn r9663015_radiant_heads_of_two_flips_gives_its_sides_other_units_4_4() {
        heads_buffs_the_others(true, 2, 4, 6);
    }

    #[test]
    fn r9663015_base_tails_has_its_sides_other_units_attack_it() {
        tails_has_the_others_attack_it(false, 1, 3);
    }

    #[test]
    fn r9663015_radiant_tails_of_two_flips_has_its_sides_other_units_attack_it() {
        tails_has_the_others_attack_it(true, 2, 6);
    }

    #[test]
    fn r9663015_once_it_falls_the_rest_attack_nothing() {
        let s = played(false, 1, false, [BRUTE, BRUTE]);
        assert!(s.unit(P1, 2).is_none(), "the first fells it");
        assert_eq!([1, 3].map(|lane| s.unit_at(P1, lane).damage), [3, 0]);
    }

    #[test]
    fn alone_either_side_of_the_coin_does_nothing() {
        for radiant in [false, true] {
            let mut s = scenario(json!({
                "p1": { "hand": [card_spec(ID, radiant), FILLER], "library": filler(4), "mana": 10 },
                "p2": idle(),
            }));
            s.play(ID, json!({}));
            assert_eq!(s.unit_at(P1, 1).damage, 0);
            assert_eq!(s.unit_at(P1, 1).buffs, AttackHealth { attack: 0, health: 0 });
        }
    }
}
