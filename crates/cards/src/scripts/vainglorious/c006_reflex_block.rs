//! SPEC §8.16 VG #6 Reflex Block (R5865100, R5865205, R5865804).
//! A Trap revealed as the opponent announces a damaging Spell (`dealsDamage`, R1748001, A8), before it
//! resolves: its controller's Units and hero gain Armor 5 this turn (Radiant: 10 until the end of its
//! controller's next turn, the Units' given again then), the declared `armor` (R386); the hero's as R757's.

use jackioh_engine::prelude::*;

pub const ID: &str = "vainglorious-006";

/// The `delayed` step that gives the Radiant face's Units their Armor for their controller's next turn.
const AGAIN: &str = "armorAgain";
const UNITS_KEY: &str = "units";

fn damaging_spell(ctx: &EffectContext<'_>, event: &GameEvent) -> bool {
    let GameEvent::CardAnnounced {
        player, instance_id, ..
    } = event
    else {
        return false;
    };
    *player != ctx.controller
        && find_instance(ctx.state, instance_id).is_some_and(|card| is_damaging_spell(ctx.state, card))
}

fn armored(ids: &[String], armor: i32) -> Vec<Effect> {
    ids.iter()
        .map(|id| {
            buff_this_turn(json_as(json!({
                "target": { "of": "instance", "instanceId": id },
                "keywords": [{ "kind": "Armor", "n": armor }],
            })))
        })
        .collect()
}

fn reveal(ctx: &EffectContext<'_>, radiant: bool) -> Vec<Effect> {
    let armor = param(ctx, "armor");
    let turn = ctx.state.turn;
    let expiry = if radiant {
        ModifierExpiry::NextTurnOf {
            player: ctx.controller,
            from_turn: turn,
        }
    } else {
        ModifierExpiry::ThisTurn { turn }
    };
    let units: Vec<String> = active_units_of(ctx.state, ctx.controller)
        .iter()
        .map(|unit| unit.id.clone())
        .collect();
    let mut effects = vec![add_player_modifier(AddPlayerModifierArgs {
        player: None,
        mod_: PlayerModifierSpec {
            expiry,
            kind: ModifierKind::HeroArmor { amount: armor },
        },
    })];
    effects.extend(armored(&units, armor));
    if radiant && !units.is_empty() {
        effects.push(delay(json_as(json!({
            "at": { "phase": "start", "player": "self" },
            "step": AGAIN,
            "data": { UNITS_KEY: units, "armor": armor },
        }))));
    }
    effects
}

fn block(radiant: bool) -> Script {
    Script {
        triggers: vec![
            TriggerDef::new(
                "reflex-block",
                &[GameEventType::CardAnnounced],
                move |ctx, event| {
                    if damaging_spell(ctx, event) {
                        reveal(ctx, radiant)
                    } else {
                        Vec::new()
                    }
                },
            )
            .with_when(|ctx, event| damaging_spell(ctx, event)),
        ],
        delayed: radiant.then(|| {
            hook(|ctx| {
                let units: Vec<String> = ctx
                    .data
                    .get(UNITS_KEY)
                    .and_then(Value::as_array)
                    .map(|ids| {
                        ids.iter()
                            .filter_map(|id| id.as_str().map(str::to_string))
                            .collect()
                    })
                    .unwrap_or_default();
                let armor = ctx.data.get("armor").and_then(Value::as_i64).unwrap_or(0) as i32;
                // R5865804: only those still standing on their controller's side.
                let standing: Vec<String> = units
                    .into_iter()
                    .filter(|id| {
                        find_instance(ctx.state, id).is_some_and(|card| {
                            card.zone.z() == ZoneName::Field && card.controller == ctx.controller
                        })
                    })
                    .collect();
                armored(&standing, armor)
            })
        }),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: block(false),
        radiant: block(true),
    }
}

#[cfg(test)]
mod tests {
    use super::ID;
    use crate::testing::*;
    use jackioh_engine::damage::hero_armor_of;
    use jackioh_engine::wire::armor_of;

    const WALL: &str = "stand-in (1) 0/20";
    /// Classic #3, a Spell that heals: not damaging.
    const MEND: &str = "classic-003";

    fn set(radiant: bool) -> Scenario {
        let mut s = crate::scenario(json!({
            "active": "p2",
            "p1": {
                "hand": [FILLER],
                "field": [WALL],
                "backrow": [{ "def": ID, "radiant": radiant, "faceUp": false }],
                "library": filler(8),
            },
            "p2": { "hand": [LUNAR, MEND, FILLER], "mana": 10, "library": filler(8) },
        }));
        for player in [P1, P2] {
            s.state_mut().players[player].auto_end_turn = Some(false);
        }
        s
    }

    fn wall_armor(s: &Scenario) -> i32 {
        armor_of(&s.stats(s.unit_at(P1, 1)).keywords)
    }

    fn eclipse_at_wall(s: &mut Scenario) {
        let wall = s.unit_at(P1, 1);
        s.play(
            LUNAR,
            json!({ "targets": [{ "pick": "instance", "instanceId": wall.id }] }),
        );
    }

    #[test]
    fn a_spell_that_deals_no_damage_does_not_reveal_it() {
        let mut s = set(false);
        s.play(MEND, json!({ "targets": [{ "pick": "hero", "player": "p2" }] }));
        assert_eq!(hero_armor_of(s.state(), P1), 0);
        assert_eq!(wall_armor(&s), 0);
    }

    /// Its own controller's damaging Spell leaves it set: only the opponent's announcement reveals it.
    #[test]
    fn its_controllers_own_damaging_spell_leaves_it_set() {
        for radiant in [false, true] {
            let mut s = crate::scenario(json!({
                "p1": {
                    "hand": [LUNAR, FILLER],
                    "mana": 10,
                    "field": [WALL],
                    "backrow": [{ "def": ID, "radiant": radiant, "faceUp": false }],
                    "library": filler(8),
                },
                "p2": { "hand": [FILLER], "field": [WALL], "library": filler(8) },
            }));
            let block = must(s.backrow(P1, 1), "the trap").id;
            let target = s.unit_at(P2, 1);
            s.play(LUNAR, json!({ "targets": [{ "pick": "instance", "instanceId": target.id }] }));
            assert!(s.count("damage") > 0, "radiant {radiant}: the Spell dealt damage");
            let trap = s.card(&block);
            assert_eq!(trap.zone.z(), ZoneName::Field, "radiant {radiant}: still set");
            assert_ne!(trap.face_up, Some(true), "radiant {radiant}: still face-down");
            assert_eq!(hero_armor_of(s.state(), P1), 0);
            assert_eq!(wall_armor(&s), 0);
        }
    }

    #[test]
    fn base_armor_five_until_the_end_of_the_turn() {
        let mut s = set(false);
        eclipse_at_wall(&mut s);
        assert_eq!(hero_armor_of(s.state(), P1), 5);
        assert_eq!(wall_armor(&s), 5);
        // The Eclipse's 3 is all taken by the Armor, which came first.
        s.expect_stats(s.unit_at(P1, 1), json!({ "health": 20 }));
        s.end_turn();
        assert_eq!(hero_armor_of(s.state(), P1), 0);
        assert_eq!(wall_armor(&s), 0);
    }

    #[test]
    fn r5865804_radiant_armor_ten_through_the_end_of_your_next_turn() {
        let mut s = set(true);
        eclipse_at_wall(&mut s);
        assert_eq!(hero_armor_of(s.state(), P1), 10);
        assert_eq!(wall_armor(&s), 10);
        s.end_turn();
        assert_eq!(s.state().active, P1);
        assert_eq!(hero_armor_of(s.state(), P1), 10, "through p1's next turn");
        assert_eq!(wall_armor(&s), 10, "the Units too");
        s.end_turn();
        assert_eq!(hero_armor_of(s.state(), P1), 0, "and no further");
        assert_eq!(wall_armor(&s), 0);
    }
}
