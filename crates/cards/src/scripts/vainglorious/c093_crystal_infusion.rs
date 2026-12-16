//! SPEC §8.16 VG #93 Crystal Infusion (R5865100, R119, R1748001, R2179002, R7773002).
//! Spell Damage +1 and Brittle 2 are catalog data (its Spell Damage counts from the backrow, R1563002). A
//! trigger on its controller's resolved plays (§10.5 step 7, S+ #74 Galaxia's shape, R7773002): the first
//! damaging Spell (`dealsDamage`, R1748001) they play each turn while it stands, once that play has resolved,
//! returns from their graveyard to their hand (`bounce`), its price there lowered by the declared `discount`
//! for as long as it stays (R174); Radiant: made Radiant first. "First" is the first such play it hears; a
//! cast on draw is no play (R2179002), and a Spell no longer in the graveyard spends the turn's offer.

use jackioh_engine::prelude::*;

pub const ID: &str = "vainglorious-093";

const RETURNED_TURN: &str = "returnedTurn";

/// Its controller's resolved play of a damaging Spell: the Spell's id.
fn damaging_spell(ctx: &EffectContext<'_>, event: &GameEvent) -> Option<String> {
    let GameEvent::CardResolved {
        player,
        instance_id,
        def_id,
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
    Some(instance_id.clone())
}

fn first_damaging_spell(radiant: bool) -> TriggerDef {
    TriggerDef::new("crystal-infusion-first-spell", &[GameEventType::CardResolved], move |ctx, event| {
        let Some(spell) = damaging_spell(&*ctx, event) else {
            return vec![];
        };
        let turn = ctx.state.turn;
        if recalled(&*ctx, RETURNED_TURN) == Some(json!(turn)) {
            return vec![];
        }
        let mut effects = vec![remember(json_as(json!({ "key": RETURNED_TURN, "value": turn })))];
        let in_graveyard =
            find_instance(&*ctx.state, &spell).is_some_and(|card| card.zone.z() == ZoneName::Graveyard);
        if in_graveyard {
            let mut args = json!({
                "target": { "of": "instance", "instanceId": spell },
                "costMod": -param(&*ctx, "discount"),
            });
            if radiant {
                args["radiant"] = json!(true);
            }
            effects.push(bounce(json_as(args)));
        }
        effects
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

    /// The first damaging Spell each turn returns, cheaper by `discount`, Radiant on the Radiant face; the
    /// second stays in the graveyard; the next turn's first returns again.
    fn first_returns(radiant: bool, discount: i32) {
        let mut s = board(radiant, json!([FIREBALL, FIREBALL, FILLER]));
        let enemy = s.unit_at(P2, 1);
        let [first, second] = [fireballs(&s)[0].id.clone(), fireballs(&s)[1].id.clone()];
        throw(&mut s, &first);
        s.expect_stats(&enemy, json!({ "health": 40 - 7 }));
        s.expect_in_zone(&first, "hand");
        let back = s.card(&first).clone();
        assert_eq!(back.radiant, radiant);
        assert_eq!(effective_cost(s.state(), &back, Default::default()), (FIREBALL_COST - discount).max(0));

        throw(&mut s, &second);
        s.expect_in_zone(&second, "graveyard");

        s.end_turn().end_turn();
        throw(&mut s, &first);
        s.expect_in_zone(&first, "hand");
    }

    /// A Spell that deals no damage neither returns nor spends the offer.
    fn plain_spell_passes(radiant: bool) {
        let mut s = board(radiant, json!([PLAIN, FIREBALL, FILLER]));
        let plain = s.hand(P1)[0].id.clone();
        let fireball = fireballs(&s)[0].id.clone();
        s.play(&plain, json!({}));
        s.expect_in_zone(&plain, "graveyard");
        throw(&mut s, &fireball);
        s.expect_in_zone(&fireball, "hand");
    }

    fn adds_spell_damage(radiant: bool) {
        let s = board(radiant, json!([FILLER]));
        assert_eq!(spell_damage_of(s.state(), P1), 1);
    }

    mod base {
        use super::*;

        #[test]
        fn r7773002_the_first_damaging_spell_each_turn_returns_costing_1_less() {
            first_returns(false, 1);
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
        fn r7773002_the_first_damaging_spell_each_turn_returns_radiant_costing_2_less() {
            first_returns(true, 2);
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
