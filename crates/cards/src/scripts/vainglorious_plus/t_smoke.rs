//! SPEC §8.19 VG+ T-smoke Smoke (R9663034, R10014001, R10343020, R10343023), with what #7 and #8 place Smokes
//! with. Stack, Flexible, Brittle and Two-Man-L are catalog data: on a zone where a Unit acts it stands in front
//! of that Unit, which acts still and which nothing can attack or damage (R10343023), unless its player stacks it
//! there (R10742011; `EARLIER_WAY_IN`'s replays are never asked). Radiant, Brittle 5 (R276).
//! `script_before_10343` keeps its Activate, up and down its pile, for replays (R9663035, R638, R1829000,
//! R767000), and `smoke_lanes` #8's older reading of a side's Smokes (R9663036).

use jackioh_engine::prelude::*;
use jackioh_engine::zones::{BOTH_ROWS, zone_contents};

pub const ID: &str = "vaingloriousplus-t-smoke";

const EARLIER_USES: i32 = 1;
const EARLIER_RADIANT_USES: i32 = 2;

pub(crate) const PLACE_STEP: &str = "smokeZone";
const PLACE_PROMPT: &str = "Choose a zone for a Smoke";
/// The words while Smoke was not Flexible, in an older game's state (R767000).
const BACKROW_PROMPT: &str = "Choose a backrow zone for a Smoke";

fn ask(left: i32) -> Effect {
    Effect::new("askSmokeZone", move |ctx| {
        let prompt = [BACKROW_PROMPT, PLACE_PROMPT][usize::from(takes_unit_zones(ctx, ID))];
        let asked = ask_stack_zone(AskStackZoneArgs {
            step: PLACE_STEP.to_string(),
            def_id: ID.to_string(),
            prompt: prompt.to_string(),
            left,
            keywords: Vec::new(),
            own_side: false,
        });
        (asked.apply)(ctx);
    })
}

/// "Place `count` Smokes on either side": the first of its prompts; `place_step` answers each.
pub(crate) fn place_smokes(count: i32) -> Vec<Effect> {
    vec![ask(count)]
}

/// Whether a Smoke's placer is asked how it enters a Unit's zone (R10742011).
pub(crate) const ASKS_WAY_IN: bool = true;
/// R767000: before #10742 it always took its Two-Man side.
pub(crate) const EARLIER_WAY_IN: bool = false;

/// The step that places the Smoke asked for, then asks for the next.
pub(crate) fn place_step(radiant: bool, asks_way_in: bool) -> Hook {
    hook(move |ctx| {
        let smoke = PlaceOnChosenZoneArgs {
            def_id: ID.to_string(),
            radiant,
            keywords: Vec::new(),
            own_side: false,
        };
        if asks_way_in && way_in_unasked(ctx, &smoke) {
            return vec![ask_way_in(PLACE_STEP, smoke)];
        }
        vec![place_on_chosen_zone(smoke), ask(left_to_place(ctx) - 1)]
    })
}

/// R9663036: the lane of each Smoke on `side`, one entry a Smoke, wherever in its pile it lies.
pub(crate) fn smoke_lanes(state: &GameState, side: PlayerId) -> Vec<i32> {
    let mut lanes: Vec<i32> = BOTH_ROWS
        .into_iter()
        .flat_map(|row| slots_of(side, row))
        .flat_map(|slot| {
            zone_contents(state, slot)
                .into_iter()
                .filter(|card| identity_of(&card.def_id) == ID)
                .map(move |_| slot.lane)
        })
        .collect();
    lanes.sort_unstable();
    lanes
}

pub fn script() -> CardScripts {
    CardScripts {
        base: Script::default(),
        radiant: Script::default(),
    }
}

fn moving_smoke(uses: i32) -> Script {
    Script {
        activations: vec![pile_move_decl(uses)],
        ..Script::default()
    }
}

/// R767000: before #10343.
pub fn script_before_10343() -> CardScripts {
    CardScripts {
        base: moving_smoke(EARLIER_USES),
        radiant: moving_smoke(EARLIER_RADIANT_USES),
    }
}

#[cfg(test)]
mod tests {
    use super::{ID, script_before_10343};
    use crate::testing::*;
    use crate::under_kept_as;
    use jackioh_engine::effects::{PILE_MOVE_ABILITY, RAISE_FROM_PILE_ABILITY};
    use jackioh_engine::zones::zone_contents;

    /// VG+ #6: a Trap that waits for a death on the enemy's turn.
    const TRAP: &str = "vaingloriousplus-006";

    /// Smoke as it was before Two-Man-L.
    fn before(run: impl FnOnce()) {
        let old = |def: &mut CardDef| {
            for face in [&mut def.base, &mut def.radiant] {
                face.keywords.retain(|keyword| *keyword != Keyword::TwoManL);
            }
        };
        under_kept_as(ID, script_before_10343(), old, run);
    }

    /// p1 holds `under` in backrow lane 1 with a Smoke on top.
    fn covered(under: Value, radiant: bool) -> Scenario {
        let mut under = under;
        under["lane"] = json!(1);
        weapon_board(
            "vgp-smoke",
            json!({ "backrow": [under, { "def": ID, "lane": 1, "radiant": radiant, "stack": true }], "hand": [FILLER], "mana": 10 }),
            json!({ "hand": [FILLER] }),
        )
    }

    fn pile(s: &Scenario, player: PlayerId, lane: i32) -> Vec<String> {
        let slot = ZoneSlot {
            player,
            row: Row::Backrow,
            lane,
        };
        zone_contents(s.state(), slot).into_iter().map(|card| card.def_id).collect()
    }

    /// p1 plays a Smoke onto its Unit in lane 1; the Unit's id.
    fn unit_covered() -> (Scenario, String) {
        let mut s = weapon_board(
            "vgp-smoke-unit",
            json!({ "field": [{ "def": VANILLA, "lane": 1 }], "hand": [ID, FILLER], "mana": 10 }),
            json!({ "field": [{ "def": VANILLA, "lane": 1 }] }),
        );
        let unit = s.unit_at(P1, 1).id;
        s.play(ID, json!({ "zone": 1, "row": "units" }));
        (s, unit)
    }

    #[test]
    fn r10014001_on_a_unit_zone_it_covers_the_unit_there_and_is_no_unit() {
        before(|| {
            let (mut s, unit) = unit_covered();
            let smoke = s.unit(P1, 1).expect("the Smoke");
            assert_eq!(smoke.def_id, ID);
            assert!(zones::lies_on_unit_zone(s.state(), &smoke));
            assert!(active_units_of(s.state(), P1).is_empty(), "the Unit lies under it");
            s.expect_in_zone(unit.as_str(), "field");
        });
    }

    #[test]
    fn r10014001_it_moves_under_the_unit_and_lies_there_again_once_the_unit_is_gone() {
        before(|| {
            let (mut s, unit) = unit_covered();
            s.activate(ID, json!({}));
            let top = s.unit_at(P1, 1);
            assert_eq!(top.id, unit, "the Unit is back on top");
            assert_eq!(active_units_of(s.state(), P1).len(), 1);
            s.end_turn();
            s.end_turn();
            s.activate(unit.as_str(), raise());
            let smoke = s.unit(P1, 1).expect("the Smoke is back on top");
            assert_eq!(smoke.def_id, ID);
            assert!(zones::lies_on_unit_zone(s.state(), &smoke));
        });
    }

    fn raise() -> Value {
        json!({ "ability": RAISE_FROM_PILE_ABILITY })
    }

    #[test]
    fn r10343023_it_stands_in_front_of_the_unit_which_still_attacks_and_which_nothing_reaches() {
        let (mut s, unit) = unit_covered();
        let slot = ZoneSlot { player: P1, row: Row::Units, lane: 1 };
        assert_eq!(s.unit(P1, 1).map(|front| front.def_id), Some(ID.to_string()));
        assert_eq!(zones::rears_at(s.state(), slot).iter().map(|card| card.id.as_str()).collect::<Vec<_>>(), [unit.as_str()]);
        assert!(s.activations_of(ID).is_empty());
        let enemy = s.unit_at(P2, 1);
        s.attack(unit.as_str(), &enemy);
        assert_eq!(s.card(unit.as_str()).damage, 0, "what strikes back finds only the Smoke");
        s.end_turn();
        let aims: Vec<String> = s
            .attacks_of(enemy.id.as_str())
            .into_iter()
            .filter_map(|action| match action {
                ActionBody::Attack { target_id, .. } => Some(target_id),
                _ => None,
            })
            .collect();
        assert!(!aims.contains(&unit) && !aims.contains(&s.card(ID).id), "{aims:?}");
    }

    #[test]
    fn it_stacks_on_an_occupied_zone_and_covers_it() {
        let mut s = weapon_board(
            "vgp-smoke-play",
            json!({ "backrow": [{ "def": MANA_WELL, "lane": 1 }], "hand": [ID, FILLER], "mana": 10 }),
            json!({}),
        );
        s.play(ID, json!({ "zone": 1 }));
        assert_eq!(pile(&s, P1, 1), vec![ID, MANA_WELL]);
    }

    #[test]
    fn r9663035_base_moves_once_a_turn_and_the_card_above_brings_it_back() {
        before(|| {
            let mut s = covered(card_spec(MANA_WELL, false), false);
            s.activate(ID, json!({}));
            assert_eq!(pile(&s, P1, 1), vec![MANA_WELL, ID]);
            assert!(s.activations_of(ID).is_empty(), "under a pile it does not act");
            let well = s.backrow(P1, 1).expect("the card above");
            assert!(
                s.activations_of(&well).iter().all(|action| !matches!(
                    action,
                    ActionBody::Activate { ability: Some(id), .. } if id == RAISE_FROM_PILE_ABILITY
                )),
                "its one use is spent"
            );
            s.end_turn();
            s.end_turn();
            s.activate(&well, raise());
            assert_eq!(pile(&s, P1, 1), vec![ID, MANA_WELL]);
            s.expect_refused(|s| s.activate(ID, json!({})));
        });
    }

    #[test]
    fn r9663035_radiant_goes_down_and_back_in_one_turn() {
        before(|| {
            let mut s = covered(card_spec(MANA_WELL, false), true);
            s.activate(ID, json!({}));
            let well = s.backrow(P1, 1).expect("the card above");
            s.activate(&well, raise());
            assert_eq!(pile(&s, P1, 1), vec![ID, MANA_WELL]);
            s.expect_refused(|s| s.activate(ID, json!({})));
        });
    }

    #[test]
    fn r9663035_alone_in_its_zone_it_has_nowhere_to_move() {
        before(|| {
            let mut s = weapon_board(
                "vgp-smoke-alone",
                json!({ "backrow": [{ "def": ID, "lane": 1 }], "hand": [FILLER] }),
                json!({}),
            );
            s.expect_refused(|s| s.activate(ID, json!({})));
        });
    }

    #[test]
    fn r9663035_from_the_middle_of_a_pile_it_goes_under_all_of_it() {
        before(|| {
            let mut s = weapon_board(
                "vgp-smoke-deep",
                json!({
                    "backrow": [{ "def": MANA_WELL, "lane": 1 }, { "def": ID, "lane": 1, "stack": true }, { "def": ID, "lane": 1, "stack": true }],
                    "hand": [FILLER],
                }),
                json!({}),
            );
            let first = s.backrow(P1, 1).expect("the top Smoke");
            s.activate(&first, json!({ "ability": PILE_MOVE_ABILITY }));
            assert_eq!(pile(&s, P1, 1), vec![ID, MANA_WELL, ID]);
            let second = s.backrow(P1, 1).expect("the Smoke now on top");
            assert_ne!(second.id, first.id);
            s.activate(&second, json!({ "ability": PILE_MOVE_ABILITY }));
            assert_eq!(pile(&s, P1, 1), vec![MANA_WELL, ID, ID]);
        });
    }

    #[test]
    fn r9663035_a_face_down_trap_above_it_holds_no_activate() {
        before(|| {
            let mut s = covered(card_spec(TRAP, false), true);
            s.activate(ID, json!({}));
            let trap = s.backrow(P1, 1).expect("the Trap");
            assert_eq!(trap.def_id, TRAP);
            assert!(s.activations_of(&trap).is_empty());
            s.expect_refused(|s| s.activate(&trap, raise()));
        });
    }
}
