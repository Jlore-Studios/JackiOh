//! SPEC §8.19 VG+ #10 Fufuka (R9663141, R1107, R81, R78, R8817000, R64, R1, R5653000, R767000, R10742010).
//! One declared Unit of either side (R81) is granted a Death (`grant_ability`) that summons a fresh copy of it for
//! the controller it died under: its card on its face, a token at its summoned X/X (R8817000), no Cry (R1). Once:
//! the copy holds no Death from it. Embiggened: the copy is granted the same Death again. Radiant's Cleave: the
//! Units beside the pick (§3.1), read as the Spell resolves, are granted it too. The AI
//! trades it with no Unit worth it (R10742010).

use jackioh_engine::prelude::*;

pub const ID: &str = "vaingloriousplus-010";

/// The two halves of the Deaths' names, registered in `Script.grants` and quoted by the faces.
const ONCE: &str = "resummonOnce";
const FOR_GOOD: &str = "resummonForGood";

fn named(key: &str) -> String {
    format!("{ID}#{key}")
}

fn give(id: &str, key: &str, radiant: bool) -> Effect {
    grant_ability(json_as(json!({ "instanceId": id, "grant": named(key), "radiant": radiant })))
}

/// The dying card summoned again; `for_good`: that copy, the list's last of its card, with the Death again.
fn resummon(for_good: bool, radiant: bool) -> Hook {
    hook(move |ctx| {
        let Some(dead) = ctx.self_.clone() else {
            return vec![];
        };
        let copy = DeadCopy::of_unit(&*ctx.state, &dead);
        let def_id = copy.def_id.clone();
        let mut effects = vec![summon(copy.summon_args())];
        if for_good {
            effects.push(for_each_card(ForEachCardArgs {
                cards: Arc::new(move |ctx: &mut EffectContext<'_>| {
                    let landed = summoned_so_far(ctx).pop();
                    landed
                        .filter(|id| find_instance(ctx.state, id).is_some_and(|card| card.def_id == def_id))
                        .into_iter()
                        .collect()
                }),
                each: Arc::new(move |id: &str| give(id, FOR_GOOD, radiant)),
            }));
        }
        effects
    })
}

fn fufuka(radiant: bool) -> Script {
    Script {
        targets: vec![TargetDecl {
            aim: Some(TargetAim::Help),
            ..TargetDecl::target(1, 1, json!({ "side": "any", "of": ["unit"] }))
        }],
        cry: Some(hook(move |ctx| {
            let key = if ctx.embiggened { FOR_GOOD } else { ONCE };
            let chosen = TargetSpec::Chosen { index: None };
            let mut units: Vec<CardInstance> = instance_of(&*ctx, &chosen).into_iter().collect();
            if radiant {
                units.extend(adjacent_to(&*ctx, &chosen, &BoardScope::default()));
            }
            units.iter().map(|unit| give(&unit.id, key, radiant)).collect()
        })),
        grants: IndexMap::from([
            (ONCE, resummon(false, radiant)),
            (FOR_GOOD, resummon(true, radiant)),
        ]),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: fufuka(false),
        radiant: fufuka(true),
    }
}

#[cfg(test)]
mod tests {
    use super::ID;
    use crate::testing::*;

    /// Classic+ #12.1, (0): destroys a Unit.
    const DEVOUR: &str = "classicplus-012-1";

    fn board(radiant: bool, field: Value) -> Scenario {
        weapon_board(
            "vgp-010",
            json!({ "hand": [card_spec(ID, radiant), FILLER, DEVOUR, DEVOUR, DEVOUR], "mana": 10, "field": field }),
            json!({ "field": [{ "def": VANILLA, "lane": 1, "radiant": true }], "hand": [FILLER] }),
        )
    }

    fn cast(s: &mut Scenario, unit: &CardInstance, embiggen: bool) {
        s.play(ID, json!({ "targets": pick::instance(unit), "embiggen": embiggen }));
    }

    /// Devours the Unit in `player`'s lane; the one then there.
    fn kill(s: &mut Scenario, player: PlayerId, lane: i32) -> Option<CardInstance> {
        let unit = s.unit_at(player, lane);
        let devour = s.hand(P1).into_iter().find(|card| card.def_id == DEVOUR).expect("a Devour");
        s.play(devour.id.as_str(), json!({ "targets": pick::instance(&unit) }));
        let now = s.unit(player, lane);
        assert!(now.as_ref().is_none_or(|back| back.id != unit.id), "a new card (R78)");
        now
    }

    fn one() -> Value {
        json!([{ "def": VANILLA, "lane": 1 }])
    }

    #[test]
    fn r9663141_once_the_unit_that_comes_back_holds_no_death() {
        for radiant in [false, true] {
            let mut s = board(radiant, one());
            let unit = s.unit_at(P1, 1);
            cast(&mut s, &unit, false);
            let back = kill(&mut s, P1, 1).expect("resummoned");
            assert_eq!((back.def_id.as_str(), back.controller), (unit.def_id.as_str(), P1));
            assert!(back.grants.is_none());
            assert!(kill(&mut s, P1, 1).is_none(), "once");
        }
    }

    #[test]
    fn r9663141_embiggened_it_comes_back_every_time() {
        for radiant in [false, true] {
            let mut s = board(radiant, one());
            let unit = s.unit_at(P1, 1);
            cast(&mut s, &unit, true);
            for _ in 0..3 {
                assert!(kill(&mut s, P1, 1).is_some(), "for good");
            }
        }
    }

    #[test]
    fn r9663141_an_enemy_unit_comes_back_for_its_own_side_on_its_face() {
        let mut s = board(false, json!([]));
        let unit = s.unit_at(P2, 1);
        cast(&mut s, &unit, false);
        let back = kill(&mut s, P2, 1).expect("resummoned");
        assert_eq!((back.controller, back.radiant), (P2, true));
    }

    #[test]
    fn r9663141_radiant_cleaves_onto_the_units_beside_and_base_does_not() {
        for radiant in [false, true] {
            let field = json!([
                { "def": VANILLA, "lane": 1 },
                { "def": VANILLA, "lane": 2 },
                { "def": VANILLA, "lane": 3 },
                { "def": VANILLA, "lane": 5 },
            ]);
            let mut s = board(radiant, field);
            let middle = s.unit_at(P1, 2);
            cast(&mut s, &middle, false);
            let granted: Vec<bool> = [1, 2, 3, 5].iter().map(|lane| s.unit_at(P1, *lane).grants.is_some()).collect();
            assert_eq!(granted, vec![radiant, true, radiant, false]);
        }
    }

    #[test]
    fn r9663141_an_x_x_token_comes_back_at_its_size() {
        let mut s = board(false, json!([merged(xx_token(BREAD, 5), json!({ "lane": 1 }))]));
        let bread = s.unit_at(P1, 1);
        cast(&mut s, &bread, false);
        let back = kill(&mut s, P1, 1).expect("resummoned");
        s.expect_stats(back.id.as_str(), json!({ "attack": 5, "health": 5 }));
    }

    #[test]
    fn on_an_empty_board_it_does_nothing() {
        let mut s = weapon_board(
            "vgp-010-empty",
            json!({ "hand": [ID, FILLER], "mana": 10 }),
            json!({}),
        );
        s.play(ID, json!({}));
        s.expect_in_zone(ID, "graveyard");
        assert_no_prompt(&s);
    }

    #[test]
    fn the_view_quotes_the_death_it_gives() {
        for (embiggen, text) in [(false, "Death: Resummon this, once."), (true, "Death: Resummon this.")] {
            let mut s = board(false, one());
            let unit = s.unit_at(P1, 1);
            cast(&mut s, &unit, embiggen);
            let live = s.unit_at(P1, 1);
            assert_eq!(grant_texts(s.state(), &live), Some(vec![text.to_string()]));
        }
    }
}
