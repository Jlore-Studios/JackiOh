//! SPEC §8.16 VG #93 Crystal Infusion (R5865100, R71, R119, R1748001, R2179002, R7773002).
//! Spell Damage +1 and Brittle 2 are catalog data (its Spell Damage counts from the backrow, R1563002). A
//! trigger on its controller's resolved plays (§10.5 step 7, S+ #74 Galaxia's shape, R7773002): after the
//! first damaging Spell (`dealsDamage`, R1748001) they cast each turn while it stands resolves, a fresh copy
//! of the event's definition (M #11's, R71) is added to their hand, its price there lowered by the declared
//! `discount` while it stays (R174); Radiant: the copy is Radiant. A copy of a Radiant Spell is Radiant. A
//! cast on draw is no play (R2179002).

use jackioh_engine::prelude::*;

pub const ID: &str = "vainglorious-093";

const COPIED_TURN: &str = "copiedTurn";

/// Its controller's resolved play of a damaging Spell: the Spell's definition and whether it was Radiant.
fn damaging_spell(ctx: &EffectContext<'_>, event: &GameEvent) -> Option<(String, bool)> {
    let GameEvent::CardResolved {
        player,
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
    Some((def_id.clone(), *radiant == Some(true)))
}

fn first_damaging_spell(radiant: bool) -> TriggerDef {
    TriggerDef::new("crystal-infusion-first-spell", &[GameEventType::CardResolved], move |ctx, event| {
        let Some((def_id, was_radiant)) = damaging_spell(&*ctx, event) else {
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
            }))),
        ]
    })
}

fn face(radiant: bool) -> Script {
    Script {
        triggers: vec![first_damaging_spell(radiant)],
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: face(false),
        radiant: face(true),
    }
}

#[cfg(test)]
mod tests {
    use super::ID;
    use crate::testing::*;
    use jackioh_engine::damage::spell_damage_of;

    /// VG #204 Fireball: a damaging Spell, 6 damage, (2).
    const FIREBALL: &str = "vainglorious-204";
    const FIREBALL_COST: i32 = 2;
    /// A Spell that deals no damage.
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

    /// After the first damaging Spell each turn, a copy of it, cheaper by `discount`, Radiant on the Radiant
    /// face; none after the second; the next turn's first is copied again.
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

    /// A Spell that deals no damage is not copied and spends no offer.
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
}
