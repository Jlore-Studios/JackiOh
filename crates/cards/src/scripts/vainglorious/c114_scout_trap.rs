//! SPEC §8.16 VG #114 Scout Trap (R5865100, R7774010, R1125, R427, R2198003, R61, R8566011, R9994007).
//! `scoutsPlays` (R7774010): while it stands face-down, after each action the opponent's hand cards the
//! Pareto judge (R1125) calls optimal in their main phase are revealed to its controller (R5865300), and
//! each opponent play is judged as it is made.
//! It answers §10.5 step 7's `cardResolved` (R427) of an opponent's Unit the judge called optimal, still on
//! the field: `damage` to it; the Radiant face's hits the permanents beside it too, as a Spell's Cleave
//! (R2198003). Then each Spell fused into it (VG #116) is cast (`cast_fused_spells`, R10232003; none in
//! `script_before_10232`). Since #9994 the hits Trample, the Radiant face's with Pierce too (R9994007);
//! `script_before_9994` keeps plain ones (R767000). Every other play leaves it armed (R61).

use jackioh_engine::effects::{TargetSpec, adjacent_permanents_to_aimed, cast_new, damage};
use jackioh_engine::prelude::*;
use jackioh_engine::query::played_type_of;
use jackioh_engine::subsystems::fuse::fused_ingredient_specs;
use jackioh_engine::subsystems::pareto::judged_optimal;

pub const ID: &str = "vainglorious-114";

/// R7774010: an opponent's Unit, still in play, judged optimal as it was played.
pub(crate) fn scouted_play(ctx: &EffectContext<'_>, event: &GameEvent, types: &[CardType]) -> bool {
    let GameEvent::CardResolved {
        player,
        instance_id,
        permanent,
        ..
    } = event
    else {
        return false;
    };
    *player != ctx.controller
        && *permanent
        && played_type_of(ctx.state, event).is_some_and(|played| types.contains(&played))
        && judged_optimal(ctx.state, instance_id)
}

/// `trample` and `pierce`: R9994007's.
#[derive(Clone, Copy)]
struct Hit {
    trample: bool,
    pierce: bool,
}

const PLAIN: Hit = Hit { trample: false, pierce: false };
const TRAMPLES: Hit = Hit { trample: true, pierce: false };
const TRAMPLES_AND_PIERCES: Hit = Hit { trample: true, pierce: true };

fn hit(id: &str, amount: i32, how: Hit) -> Effect {
    damage(json_as(json!({
        "to": { "of": "instance", "instanceId": id },
        "amount": amount,
        "trample": how.trample,
        "ignoreArmor": how.pierce,
    })))
}

/// R10232003: a cast of each Spell fused into this scout, in the fusion's order, Radiant where that Spell or the
/// card holding it is; a fusion within is read through.
pub(crate) fn cast_fused_spells(ctx: &EffectContext<'_>) -> Vec<Effect> {
    let Some(me) = ctx.self_.as_ref() else {
        return vec![];
    };
    fused_spells(ctx.state, &me.def_id, me.radiant)
        .into_iter()
        .map(|(def_id, radiant)| cast_new(json_as(json!({ "def": { "defId": def_id, "radiant": radiant } }))))
        .collect()
}

fn fused_spells(state: &GameState, def_id: &str, radiant: bool) -> Vec<(String, bool)> {
    fused_ingredient_specs(state, def_id)
        .unwrap_or_default()
        .into_iter()
        .flat_map(|part| {
            let radiant = radiant || part.radiant == Some(true);
            if fused_ingredient_specs(state, &part.def_id).is_some() {
                return fused_spells(state, &part.def_id, radiant);
            }
            let spell = find_def(Some(state), &part.def_id).is_some_and(|def| def.type_ == CardType::Spell);
            spell.then_some((part.def_id, radiant)).into_iter().collect()
        })
        .collect()
}

fn scout_trap(cleave: bool, how: Hit, casts: bool) -> Script {
    let trigger = TriggerDef::new("scout-trap", &[GameEventType::CardResolved], move |ctx, event| {
        let GameEvent::CardResolved { instance_id, .. } = event else {
            return Vec::new();
        };
        let amount = param(&*ctx, "damage");
        let mut effects = vec![hit(instance_id, amount, how)];
        if cleave {
            let spec: TargetSpec = json_as(json!({ "of": "instance", "instanceId": instance_id }));
            effects.extend(
                adjacent_permanents_to_aimed(&*ctx, &spec, &BoardScope::default(), TargetAim::Harm)
                    .iter()
                    .map(|beside| hit(&beside.id, amount, how)),
            );
        }
        if casts {
            effects.extend(cast_fused_spells(&*ctx));
        }
        effects
    })
    .with_when(|ctx, event| scouted_play(ctx, event, &[CardType::Unit]));
    Script {
        static_flags: Some(StaticFlags {
            scouts_plays: Some(true),
            ..StaticFlags::default()
        }),
        triggers: vec![trigger],
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: scout_trap(false, TRAMPLES, true),
        radiant: scout_trap(true, TRAMPLES_AND_PIERCES, true),
    }
}

/// R767000: before #10232 a Spell fused into it was not cast.
pub fn script_before_10232() -> CardScripts {
    CardScripts {
        base: scout_trap(false, TRAMPLES, false),
        radiant: scout_trap(true, TRAMPLES_AND_PIERCES, false),
    }
}

pub fn script_before_9994() -> CardScripts {
    CardScripts {
        base: scout_trap(false, PLAIN, false),
        radiant: scout_trap(true, PLAIN, false),
    }
}

#[cfg(test)]
mod tests {
    use super::{ID, script_before_9994};
    use crate::testing::*;
    use jackioh_engine::subsystems::pareto::scouted_ids;

    const BIG: &str = "stand-in (1) 9/20";
    const SMALL: &str = "stand-in (1) 1/1";
    const SIDE: &str = "stand-in (1) 2/20";
    const FLASHBACK_BIG: &str = "stand-in (1) 9/20 Flashback";

    const FRAIL: &str = "stand-in (1) 9/1";
    const ARMORED: &str = "stand-in (1) 9/20 Armor 5";

    /// `scouted`, p2 holding `hand` and an empty field.
    fn scouting(radiant: bool, hand: Value) -> Scenario {
        let mut s = scenario(json!({
            "active": "p2",
            "p1": {
                "hand": [FILLER],
                "backrow": [{ "def": ID, "radiant": radiant, "faceUp": false }],
                "library": filler(6),
            },
            "p2": { "hand": hand, "library": filler(6) },
        }));
        s.state_mut().players[P2].auto_end_turn = Some(false);
        s
    }

    fn scouted(radiant: bool, p2_field: Value) -> Scenario {
        let mut s = scenario(json!({
            "active": "p2",
            "p1": {
                "hand": [FILLER],
                "backrow": [{ "def": ID, "radiant": radiant, "faceUp": false }],
                "library": filler(6),
            },
            "p2": { "hand": [BIG, SMALL], "field": p2_field, "library": filler(6) },
        }));
        s.state_mut().players[P2].auto_end_turn = Some(false);
        s
    }

    fn play(s: &mut Scenario, def: &str, zone: i32) -> String {
        let id = s.hand(P2).iter().find(|card| card.def_id == def).expect("in hand").id.clone();
        s.play(&id, json!({ "zone": zone }));
        id
    }

    fn set(s: &Scenario) -> bool {
        s.backrow(P1, 1).is_some_and(|card| card.def_id == ID && card.face_up != Some(true))
    }

    mod base {
        use super::*;

        #[test]
        fn r7774010_r5865300_after_their_action_its_controller_sees_their_optimal_card() {
            let mut s = scouted(false, json!([]));
            let big = s.hand(P2).iter().find(|card| card.def_id == BIG).expect("Big").id.clone();
            assert_eq!(scouted_ids(s.state(), P1), vec![big.clone()]);
            assert!(scouted_ids(s.state(), P2).is_empty(), "the opponent scouts nothing");
            play(&mut s, SMALL, 1);
            let shown: Vec<String> = s
                .view(P1)
                .opponent
                .revealed_hand
                .unwrap_or_default()
                .into_iter()
                .map(|card| card.card.instance_id)
                .collect();
            assert_eq!(shown, vec![big]);
        }

        #[test]
        fn r8566011_on_its_controllers_turn_it_reveals_the_card_the_opponent_would_play_best() {
            let mut s = scenario(json!({
                "p1": {
                    "hand": [FILLER, FILLER],
                    "backrow": [{ "def": ID, "faceUp": false }],
                    "library": filler(6),
                },
                "p2": { "hand": [BIG, SMALL], "library": filler(6) },
            }));
            s.state_mut().players[P1].auto_end_turn = Some(false);
            assert_eq!(s.state().active, P1);
            let big = s.hand(P2).iter().find(|card| card.def_id == BIG).expect("Big").id.clone();
            assert_eq!(scouted_ids(s.state(), P1), vec![big.clone()]);
            let filler = s.hand(P1)[0].id.clone();
            s.play(&filler, json!({}));
            let shown: Vec<String> = s
                .view(P1)
                .opponent
                .revealed_hand
                .unwrap_or_default()
                .into_iter()
                .map(|card| card.card.instance_id)
                .collect();
            assert_eq!(shown, vec![big]);
            assert!(
                s.view(P2).opponent.revealed_hand.unwrap_or_default().is_empty(),
                "p2 scouts nothing"
            );
        }

        #[test]
        fn r7774010_a_weaker_play_leaves_it_armed() {
            let mut s = scouted(false, json!([]));
            let small = play(&mut s, SMALL, 1);
            assert!(set(&s));
            s.expect_in_zone(&small, "field");
        }

        #[test]
        fn r7774010_the_optimal_unit_played_takes_7() {
            let mut s = scouted(false, json!([]));
            let big = play(&mut s, BIG, 2);
            assert!(!set(&s), "it fired");
            assert_eq!(s.card(&big).damage, 7);
        }

        /// The optimal Unit is 1 Health short of the hit, so 6 Trample past it.
        #[test]
        fn r9994007_its_damage_tramples_onto_the_hero() {
            let hit = |mut s: Scenario| {
                let health = s.state().players[P2].hero.health;
                play(&mut s, FRAIL, 2);
                health - s.state().players[P2].hero.health
            };
            for (radiant, damage) in [(false, 7), (true, 14)] {
                assert_eq!(hit(scouting(radiant, json!([FRAIL]))), damage - 1, "radiant {radiant}");
                crate::under_kept(ID, script_before_9994(), || {
                    assert_eq!(hit(scouting(radiant, json!([FRAIL]))), 0, "R767000: radiant {radiant}");
                });
            }
        }

        /// R5865300's list holds hand cards only, so an optimal play from the graveyard is never revealed.
        #[test]
        fn r7774010_r5865300_an_optimal_play_from_the_graveyard_is_revealed_nowhere() {
            let mut s = scenario(json!({
                "active": "p2",
                "p1": {
                    "hand": [FILLER],
                    "backrow": [{ "def": ID, "faceUp": false }],
                    "library": filler(6),
                },
                "p2": { "hand": [SMALL], "graveyard": [FLASHBACK_BIG], "library": filler(6) },
            }));
            s.state_mut().players[P2].auto_end_turn = Some(false);
            let big = s.state().players[P2].graveyard[0].id.clone();
            assert_eq!(
                jackioh_engine::subsystems::pareto::optimal_play_ids(s.state(), P2),
                vec![big.clone()],
                "PREMISE: its Flashback play from the graveyard is the optimal one"
            );
            assert!(scouted_ids(s.state(), P1).is_empty());
            play(&mut s, SMALL, 1);
            assert_eq!(s.state().players[P2].revealed_hand_cards, None);
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn r9994007_only_the_radiant_damage_pierces_armor() {
            for (radiant, taken) in [(false, 2), (true, 14)] {
                let mut s = scouting(radiant, json!([ARMORED]));
                let armored = play(&mut s, ARMORED, 2);
                assert_eq!(s.card(&armored).damage, taken, "radiant {radiant}");
            }
        }

        #[test]
        fn r2198003_the_optimal_unit_and_the_permanents_beside_it_take_14() {
            let mut s = scouted(true, json!([{ "def": SIDE, "lane": 1 }, { "def": SIDE, "lane": 3 }]));
            let big = play(&mut s, BIG, 2);
            assert!(!set(&s), "it fired");
            assert_eq!(s.card(&big).damage, 14);
            for lane in [1, 3] {
                let side = s.unit_at(P2, lane).id;
                assert_eq!(s.card(&side).damage, 14);
            }
        }
    }
}
