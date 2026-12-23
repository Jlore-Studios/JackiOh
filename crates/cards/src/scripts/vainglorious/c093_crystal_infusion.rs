//! SPEC §8.16 VG #93 Crystal Infusion (R5865100, R71, R2179002, R7773002).
//! S+ #74's first-play trigger: a fresh copy of its controller's first damaging Spell each turn, cheaper.
//! R8686001 (R2476000): whether this turn's copy is spent shows after "your first damaging Spell each turn".
//! R8973000: the copy keeps the numbers printed on the Spell.

use jackioh_engine::prelude::*;

pub const ID: &str = "vainglorious-093";

const COPIED_TURN: &str = "copiedTurn";

fn damaging_spell<'e>(ctx: &EffectContext<'_>, event: &'e GameEvent) -> Option<(&'e str, &'e str, bool)> {
    let GameEvent::CardResolved {
        player,
        instance_id,
        def_id,
        radiant,
        ..
    } = event
    else {
        return None;
    };
    let state: &GameState = &*ctx.state;
    let damaging = def_of(Some(state), def_id).deals_damage == Some(true);
    if *player != ctx.controller
        || cast_on_draw_event(event)
        || played_type_of(state, event) != Some(CardType::Spell)
        || !damaging
    {
        return None;
    }
    Some((instance_id, def_id, *radiant == Some(true)))
}

/// `numbers`: the copy keeps those printed on the Spell (R8973000).
fn first_damaging_spell(radiant: bool, numbers: bool) -> TriggerDef {
    TriggerDef::new("crystal-infusion-first-spell", &[GameEventType::CardResolved], move |ctx, event| {
        let Some((played, def_id, was_radiant)) = damaging_spell(&*ctx, event) else {
            return vec![];
        };
        let turn = ctx.state.turn;
        if recalled(&*ctx, COPIED_TURN) == Some(json!(turn)) {
            return vec![];
        }
        vec![
            remember(json_as(json!({ "key": COPIED_TURN, "value": turn }))),
            add_to_hand(json_as(json!({
                "defId": def_id,
                "radiant": radiant || was_radiant,
                "costMod": -param(&*ctx, "discount"),
                "copiedStamp": copied_numbers(ctx.state, played, def_id).filter(|_| numbers),
            }))),
        ]
    })
}

/// R8686001: whether this turn's copy is spent.
fn preview() -> PreviewHook {
    condition_hook(|ctx: ConditionContext<'_>| -> Vec<PreviewValue> {
        if ctx.zone != ConditionZone::Field {
            return vec![];
        }
        let spent = i32::from(ctx.self_.memory.get(COPIED_TURN) == Some(&json!(ctx.state.turn)));
        vec![PreviewValue {
            label: "your first damaging Spell each turn".to_string(),
            value: spent,
            display: Some(format!("{spent}/1")),
            ids: None,
        }]
    })
}

fn face(radiant: bool, numbers: bool) -> Script {
    Script {
        triggers: vec![first_damaging_spell(radiant, numbers)],
        preview: Some(preview()),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: face(false, true),
        radiant: face(true, true),
    }
}

/// R767000, R8973000: before #8973 its copy dropped the numbers printed on the Spell.
pub fn script_before_8973() -> CardScripts {
    CardScripts {
        base: face(false, false),
        radiant: face(true, false),
    }
}

#[cfg(test)]
mod tests {
    use super::ID;
    use crate::testing::*;
    use jackioh_engine::damage::spell_damage_of;

    const FIREBALL: &str = "vainglorious-204";
    const FIREBALL_COST: i32 = 2;
    const PLAIN: &str = "stand-in (0) Spell";

    fn board(radiant: bool, hand: Value) -> Scenario {
        scenario(json!({
            "p1": {
                "backrow": [{ "def": ID, "radiant": radiant, "faceUp": true, "lane": 1 }],
                "hand": hand,
                "library": filler(6),
                "mana": 10,
            },
            "p2": { "hand": [FILLER], "field": ["stand-in (1) 0/40"], "library": filler(6) },
        }))
    }

    fn fireballs(s: &Scenario) -> Vec<CardInstance> {
        s.hand(P1).into_iter().filter(|card| card.def_id == FIREBALL).collect()
    }

    fn throw(s: &mut Scenario, id: &str) {
        let enemy = s.unit_at(P2, 1);
        s.play(id, pick::targets(pick::instance(&enemy)));
    }

    fn first_is_copied(radiant: bool, discount: i32) {
        let mut s = board(radiant, json!([FIREBALL, FIREBALL, FILLER]));
        let enemy = s.unit_at(P2, 1);
        let [first, second] = [fireballs(&s)[0].id.clone(), fireballs(&s)[1].id.clone()];
        throw(&mut s, &first);
        s.expect_stats(&enemy, json!({ "health": 40 - 7 }));
        s.expect_in_zone(&first, "graveyard");
        let copies: Vec<CardInstance> =
            fireballs(&s).into_iter().filter(|card| card.id != second).collect();
        assert_eq!(copies.len(), 1, "a copy");
        let copy = copies[0].clone();
        assert_eq!(copy.radiant, radiant);
        assert_eq!(effective_cost(s.state(), &copy, Default::default()), (FIREBALL_COST - discount).max(0));

        throw(&mut s, &second);
        assert_eq!(fireballs(&s).len(), 1, "no copy of the second");

        s.end_turn().end_turn();
        throw(&mut s, &copy.id);
        assert_eq!(fireballs(&s).len(), 1, "the next turn's first is copied");
    }

    fn plain_spell_passes(radiant: bool) {
        let mut s = board(radiant, json!([PLAIN, FIREBALL, FILLER]));
        let plain = s.hand(P1)[0].id.clone();
        let fireball = fireballs(&s)[0].id.clone();
        s.play(&plain, json!({}));
        assert!(!s.hand(P1).iter().any(|card| card.def_id == PLAIN), "no copy of it");
        throw(&mut s, &fireball);
        assert_eq!(fireballs(&s).len(), 1, "the Fireball is copied");
    }

    fn adds_spell_damage(radiant: bool) {
        let s = board(radiant, json!([FILLER]));
        assert_eq!(spell_damage_of(s.state(), P1), 1);
    }

    mod base {
        use super::*;

        #[test]
        fn r7773002_after_the_first_damaging_spell_each_turn_a_copy_costing_1_less() {
            first_is_copied(false, 1);
        }

        #[test]
        fn r7773002_a_spell_that_deals_no_damage_passes_it_by() {
            plain_spell_passes(false);
        }

        #[test]
        fn it_gives_spell_damage_1_from_the_backrow() {
            adds_spell_damage(false);
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn r7773002_after_the_first_damaging_spell_each_turn_a_radiant_copy_costing_2_less() {
            first_is_copied(true, 2);
        }

        #[test]
        fn r7773002_a_spell_that_deals_no_damage_passes_it_by() {
            plain_spell_passes(true);
        }

        #[test]
        fn it_gives_spell_damage_1_from_the_backrow() {
            adds_spell_damage(true);
        }
    }

    mod r8686001_shows_what_it_remembers {
        use super::*;
        fn board(def: Value) -> Scenario {
            scenario(json!({
                "seed": "remembered",
                "p1": { "backrow": [def], "hand": [FILLER, FILLER], "library": crate::filler(4), "mana": 10 },
                "p2": idle(),
            }))
        }

        #[test]
        fn r8686001_it_shows_whether_this_turns_offer_is_spent() {
            let mut s = board(json!({ "def": super::super::ID, "faceUp": true }));
            let id = s.card(super::super::ID).id.clone();
            let shown = |spent: i32| vec![("your first damaging Spell each turn".to_string(), spent, Some(format!("{spent}/1")))];
            assert_eq!(crate::preview_seen(&s, P1, &id), shown(0));
            let turn = s.state().turn;
            crate::remembering(&mut s, &id, super::super::COPIED_TURN, json!(turn));
            assert_eq!(crate::preview_seen(&s, P2, &id), shown(1));
            crate::remembering(&mut s, &id, super::super::COPIED_TURN, json!(turn - 1));
            assert_eq!(crate::preview_seen(&s, P1, &id), shown(0));
        }
    }

    /// VG #62 Tributes a (3) 7/6 for a Second Jolt; the Infusion copies it as it resolves.
    fn copies_a_made_jolt(radiant: bool) {
        const CURRENT: &str = "vainglorious-062";
        const TRIBUTE: &str = "stand-in (3) 7/6";
        let mut s = scenario(json!({
            "p1": {
                "field": [TRIBUTE],
                "backrow": [
                    { "def": ID, "radiant": radiant, "faceUp": true, "lane": 1 },
                    { "def": CURRENT, "faceUp": true, "lane": 2 },
                ],
                "hand": [FILLER],
                "library": filler(6),
                "mana": 10,
            },
            "p2": { "hand": [FILLER], "field": ["stand-in (1) 0/90"], "library": filler(6) },
        }));
        let tribute = s.unit_at(P1, 1);
        s.activate(CURRENT, json!({ "targets": pick::instance(&tribute) }));
        let made = s.card(crate::JOLT).clone();
        assert_eq!(made.fixed_x, Some(3));
        let enemy = s.unit_at(P2, 1);
        s.play(&made.id, pick::targets(pick::instance(&enemy)));
        let hit = 90 - s.stats(&enemy).health;
        assert!(hit >= 7, "the made one dealt {hit}");

        let copy = s.hand(P1).into_iter().find(|card| card.def_id == crate::JOLT).expect("the copy");
        assert_eq!((copy.stamped.clone(), copy.fixed_x), (made.stamped, Some(3)));
        assert_eq!(effective_cost(s.state(), &copy, Default::default()), 3, "a set X takes no discount (R65)");
        s.play(&copy.id, pick::targets(pick::instance(&enemy)));
        let times = if radiant { 14 - 7 } else { 0 };
        s.expect_stats(&enemy, json!({ "health": 90 - hit - (hit + times) }));
    }

    #[test]
    fn r8973000_a_copied_second_jolt_keeps_its_damage_heal_and_cost_and_deals_it() {
        copies_a_made_jolt(false);
        copies_a_made_jolt(true);
    }
}
