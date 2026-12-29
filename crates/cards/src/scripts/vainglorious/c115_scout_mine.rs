//! SPEC §8.16 VG #115 Scout Mine (R5865100, R7774010, R1125, R427, R385, R61, R227).
//! Also R8566011, R9131001, R9305000, R1081000, R9994007, R767000.
//! `scoutsPlays` as VG #114 Scout Trap (R7774010). It answers §10.5 step 7's `cardResolved` (R427) of an
//! opponent's backrow card (a Field Spell, Trap or Field Trap) the Pareto judge called optimal, still on
//! the field: it is Bounced and costs `theirCost` in the hand (R9994007); the Radiant face does so to every
//! backrow card of theirs, a Unit standing there being none (R1081000, R9305000; `history.rs`'s
//! `scout_mine_before_9305` reached it). `script_before_9994` Freezes (R9131001) and gives Brittle 1 (R385)
//! instead, and `script_before_9131` Freezes none.
//! After its answer it casts each Spell fused into it (VG #116, R10232003), none in `script_before_10232`.
//! Every other play leaves it armed (R61).

use jackioh_engine::effects::{FreezeArgs, bounce_costing, freeze, give_brittle};
use jackioh_engine::prelude::*;
use jackioh_engine::zones::{card_at, is_standing_unit, slots_of};

use crate::query::BACKROW_TYPES;
use crate::scripts::vainglorious::c114_scout_trap::{cast_fused_spells, scouted_play};

pub const ID: &str = "vainglorious-115";

const BRITTLE: i32 = 1;

fn brittle(id: &str, n: i32) -> Effect {
    give_brittle(json_as(json!({ "instanceId": id, "n": n })))
}

/// R9131001: the Freeze that reaches a backrow card.
fn chill(id: &str) -> Effect {
    freeze(FreezeArgs {
        target: TargetSpec::Instance { instance_id: id.to_string() },
        forever: None,
        backrow: Some(true),
    })
}

/// The cards the Mine takes: the one played, or `every` backrow card of `player`'s.
fn taken(ctx: &EffectContext<'_>, played: &str, player: PlayerId, every: bool, standing_too: bool) -> Vec<String> {
    if !every {
        return vec![played.to_string()];
    }
    slots_of(player, Row::Backrow)
        .into_iter()
        .filter_map(|slot| card_at(ctx.state, slot))
        .filter(|card| standing_too || !is_standing_unit(ctx.state, card))
        .map(|card| card.id.clone())
        .collect()
}

fn mine(
    every: bool,
    standing_too: bool,
    casts: bool,
    answer: impl Fn(&EffectContext<'_>, &str) -> Vec<Effect> + Send + Sync + 'static,
) -> Script {
    let trigger = TriggerDef::new("scout-mine", &[GameEventType::CardResolved], move |ctx, event| {
        let GameEvent::CardResolved { instance_id, player, .. } = event else {
            return Vec::new();
        };
        let mut effects: Vec<Effect> = taken(&*ctx, instance_id, *player, every, standing_too)
            .iter()
            .flat_map(|id| answer(&*ctx, id))
            .collect();
        if casts {
            effects.extend(cast_fused_spells(&*ctx));
        }
        effects
    })
    .with_when(|ctx, event| scouted_play(ctx, event, BACKROW_TYPES));
    Script {
        static_flags: Some(StaticFlags {
            scouts_plays: Some(true),
            ..StaticFlags::default()
        }),
        triggers: vec![trigger],
        ..Script::default()
    }
}

/// `standing_too`: before #9305, a Unit standing in their backrow was taken as a backrow card (R9305000).
pub(crate) fn scout_mine(every: bool, freezes: bool, standing_too: bool) -> Script {
    mine(every, standing_too, false, move |ctx, id| {
        let n = param_or(ctx, "brittle", BRITTLE);
        freezes.then(|| chill(id)).into_iter().chain([brittle(id, n)]).collect()
    })
}

fn bounces(every: bool, casts: bool) -> Script {
    mine(every, false, casts, |ctx, id| vec![bounce_costing(id, param(ctx, "theirCost"))])
}

pub fn script() -> CardScripts {
    CardScripts { base: bounces(false, true), radiant: bounces(true, true) }
}

/// R767000: before #10232 a Spell fused into it was not cast.
pub fn script_before_10232() -> CardScripts {
    CardScripts { base: bounces(false, false), radiant: bounces(true, false) }
}

pub fn script_before_9994() -> CardScripts {
    CardScripts {
        base: scout_mine(false, true, false),
        radiant: scout_mine(true, true, false),
    }
}

pub fn script_before_9131() -> CardScripts {
    CardScripts {
        base: scout_mine(false, false, true),
        radiant: scout_mine(true, false, true),
    }
}

#[cfg(test)]
mod tests {
    use super::{ID, script_before_9131, script_before_9994};
    use crate::testing::*;
    use jackioh_engine::brittle_count::active_brittle_count;
    use jackioh_engine::subsystems::pareto::scouted_ids;

    const FIELD_SPELL: &str = "stand-in (1) Field Spell";
    const STANDING: &str = "stand-in (1) Trap";

    fn mined(radiant: bool, hand: Value) -> Scenario {
        let mut s = scenario(json!({
            "active": "p2",
            "p1": {
                "hand": [FILLER],
                "backrow": [{ "def": ID, "radiant": radiant, "faceUp": false }],
                "library": filler(6),
            },
            "p2": {
                "hand": hand,
                "backrow": [{ "def": STANDING, "faceUp": false, "lane": 1 }],
                "library": filler(6),
            },
        }));
        s.state_mut().players[P2].auto_end_turn = Some(false);
        s
    }

    fn set(s: &Scenario) -> bool {
        s.backrow(P1, 1).is_some_and(|card| card.def_id == ID && card.face_up != Some(true))
    }

    fn frozen_at(s: &Scenario, lane: i32) -> bool {
        s.backrow(P2, lane).is_some_and(|card| card.frozen.is_some())
    }

    fn brittle_at(s: &Scenario, lane: i32) -> Option<i32> {
        s.backrow(P2, lane).and_then(|card| active_brittle_count(&card))
    }

    /// R9994007: each of `player`'s hand cards of `def`, and the cost each holds.
    fn sent_back(s: &Scenario, def: &str) -> Vec<Option<i32>> {
        s.hand(P2).iter().filter(|card| card.def_id == def).map(|card| card.cost_override).collect()
    }

    mod base {
        use super::*;

        #[test]
        fn r9994007_the_optimal_backrow_card_played_is_bounced_and_costs_5() {
            for (card, zone) in [(FIELD_SPELL, 2), (STANDING, 3)] {
                let mut s = mined(false, json!([card]));
                s.play(card, json!({ "zone": zone }));
                assert!(!set(&s), "it fired");
                assert!(s.backrow(P2, zone).is_none(), "{card} left its zone");
                assert_eq!(sent_back(&s, card), vec![Some(5)], "{card}");
                assert!(s.backrow(P2, 1).is_some(), "only the card played");
                assert!(!frozen_at(&s, 1) && brittle_at(&s, 1).is_none());
            }
        }

        /// VG #114 Scout Trap's reveal test, with a Scout Mine set: its 9/20 is the judge's pick over its 1/1.
        #[test]
        fn r7774010_after_their_action_its_controller_sees_their_optimal_card() {
            const BIG: &str = "stand-in (1) 9/20";
            const SMALL: &str = "stand-in (1) 1/1";
            let mut s = mined(false, json!([BIG, SMALL]));
            let big = s.hand(P2).iter().find(|card| card.def_id == BIG).expect("Big").id.clone();
            assert_eq!(scouted_ids(s.state(), P1), vec![big.clone()]);
            assert!(scouted_ids(s.state(), P2).is_empty(), "the opponent scouts nothing");
            let small = s.hand(P2).iter().find(|card| card.def_id == SMALL).expect("Small").id.clone();
            s.play(&small, json!({ "zone": 1 }));
            let shown: Vec<String> = s
                .view(P1)
                .opponent
                .revealed_hand
                .unwrap_or_default()
                .into_iter()
                .map(|card| card.card.instance_id)
                .collect();
            assert_eq!(shown, vec![big]);
            assert!(set(&s), "a Unit played leaves it armed");
        }

        #[test]
        fn r7774010_r385_the_optimal_backrow_card_played_is_given_brittle_1() {
            crate::under_kept(ID, script_before_9994(), || {
                let mut s = mined(false, json!([FIELD_SPELL]));
                s.play(FIELD_SPELL, json!({ "zone": 2 }));
                assert!(!set(&s), "it fired");
                assert_eq!(brittle_at(&s, 2), Some(super::super::BRITTLE));
                assert_eq!(brittle_at(&s, 1), None, "only the card played");
            });
        }

        #[test]
        fn r7774010_r227_the_optimal_trap_set_face_down_is_given_brittle_1() {
            crate::under_kept(ID, script_before_9994(), || {
                let mut s = mined(false, json!([STANDING]));
                s.play(STANDING, json!({ "zone": 3 }));
                assert!(!set(&s), "it fired");
                assert_eq!(brittle_at(&s, 3), Some(super::super::BRITTLE));
            });
        }

        /// R9131001: Frozen where it lies until its controller's next turn has ended, for both seats to see.
        #[test]
        fn r9131001_the_optimal_backrow_card_played_is_frozen() {
            crate::under_kept(ID, script_before_9994(), || {
                let mut s = mined(false, json!([STANDING]));
                s.play(STANDING, json!({ "zone": 3 }));
                assert!(frozen_at(&s, 3));
                assert!(!frozen_at(&s, 1), "only the card played");
                s.end_turn();
                assert!(frozen_at(&s, 3), "through the turn it was played on");
            });
        }

        #[test]
        fn r767000_the_kept_script_freezes_nothing() {
            crate::under_kept(ID, script_before_9131(), || {
                for radiant in [false, true] {
                    let mut s = mined(radiant, json!([FIELD_SPELL]));
                    s.play(FIELD_SPELL, json!({ "zone": 2 }));
                    assert_eq!(brittle_at(&s, 2), Some(super::super::BRITTLE));
                    assert!((1..=BACKROW_ZONES).all(|lane| !frozen_at(&s, lane)));
                }
            });
        }

        #[test]
        fn r61_a_unit_played_leaves_it_armed() {
            let mut s = mined(false, json!([VANILLA]));
            s.play(VANILLA, json!({ "zone": 1 }));
            assert!(set(&s));
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn r9994007_every_backrow_card_of_theirs_is_bounced_and_costs_5() {
            let mut s = mined(true, json!([FIELD_SPELL]));
            s.play(FIELD_SPELL, json!({ "zone": 2 }));
            assert!(!set(&s), "it fired");
            assert!((1..=BACKROW_ZONES).all(|lane| s.backrow(P2, lane).is_none()));
            assert_eq!(sent_back(&s, FIELD_SPELL), vec![Some(5)]);
            assert_eq!(sent_back(&s, STANDING), vec![Some(5)]);
        }

        #[test]
        fn r9131001_every_backrow_card_of_theirs_is_frozen() {
            crate::under_kept(ID, script_before_9994(), || {
                let mut s = mined(true, json!([FIELD_SPELL]));
                s.play(FIELD_SPELL, json!({ "zone": 2 }));
                assert!(frozen_at(&s, 1) && frozen_at(&s, 2));
            });
        }

        #[test]
        fn r7774010_r385_every_backrow_card_of_theirs_is_given_brittle_1() {
            crate::under_kept(ID, script_before_9994(), || {
                let mut s = mined(true, json!([FIELD_SPELL]));
                s.play(FIELD_SPELL, json!({ "zone": 2 }));
                assert!(!set(&s), "it fired");
                assert_eq!(brittle_at(&s, 1), Some(super::super::BRITTLE));
                assert_eq!(brittle_at(&s, 2), Some(super::super::BRITTLE));
            });
        }

        const TURRET: &str = "vainglorious-132";

        /// A Scout Mine set, their Turret standing in lane 2 beside the Trap in lane 1.
        fn mined_beside_a_turret() -> Scenario {
            let mut s = crate::scenario(json!({
                "seed": "scout-mine-turret",
                "active": "p2",
                "p1": {
                    "hand": [FILLER],
                    "backrow": [{ "def": ID, "radiant": true, "faceUp": false }],
                    "library": filler(6),
                },
                "p2": {
                    "hand": [FIELD_SPELL, FILLER],
                    "field": [{ "def": TURRET, "lane": 2 }],
                    "backrow": [{ "def": STANDING, "faceUp": false, "lane": 1 }],
                    "library": filler(6),
                },
            }));
            for player in [P1, P2] {
                s.state_mut().players[player].auto_end_turn = Some(false);
            }
            let turret = s.unit_at(P2, 2).id;
            crate::stand_in_backrow(&mut s, &turret, 2);
            let turret = s.backrow(P2, 2).expect("the Turret");
            assert!(
                jackioh_engine::zones::is_standing_unit(s.state(), &turret),
                "PREMISE: a Unit stands in their backrow"
            );
            s
        }

        #[test]
        fn r9305000_radiant_passes_a_unit_standing_in_the_backrow_by() {
            let mut s = mined_beside_a_turret();
            s.play(FIELD_SPELL, json!({ "zone": 4 }));
            assert!(!set(&s), "it fired");
            assert!(s.backrow(P2, 1).is_none() && s.backrow(P2, 4).is_none());
            s.end_turn();
            s.end_turn();
            assert!(s.backrow(P2, 2).is_some_and(|card| card.def_id == TURRET), "it still stands");
        }

        #[test]
        fn r9305000_the_kept_script_still_reaches_it() {
            for (kept, freezes) in [(crate::history::scout_mine_before_9305(), true), (script_before_9131(), false)] {
                crate::under_kept(ID, kept, || {
                    let mut s = mined_beside_a_turret();
                    s.play(FIELD_SPELL, json!({ "zone": 4 }));
                    assert_eq!(brittle_at(&s, 2), Some(super::super::BRITTLE));
                    assert_eq!(frozen_at(&s, 2), freezes);
                });
            }
        }
    }
}
