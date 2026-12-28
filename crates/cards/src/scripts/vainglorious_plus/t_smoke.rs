//! SPEC §8.19 VG+ T-smoke Smoke (R9663034, R9663035, R9663036, R638, R1829000), with what #7 and #8 place Smokes
//! with and #8's reading of the Smokes on a side.

use jackioh_engine::prelude::*;
use jackioh_engine::zones::{BOTH_ROWS, zone_contents};

pub const ID: &str = "vaingloriousplus-t-smoke";

const BASE_USES: i32 = 1;
const RADIANT_USES: i32 = 2;

pub(crate) const PLACE_STEP: &str = "smokeZone";
const PLACE_PROMPT: &str = "Choose a backrow zone for a Smoke";

fn ask(left: i32) -> Effect {
    ask_stack_zone(AskStackZoneArgs {
        step: PLACE_STEP.to_string(),
        prompt: PLACE_PROMPT.to_string(),
        left,
    })
}

/// "Place `count` Smokes on either side": the first of its prompts; `place_step` answers each.
pub(crate) fn place_smokes(count: i32) -> Vec<Effect> {
    vec![ask(count)]
}

/// The step that places the Smoke asked for, then asks for the next.
pub(crate) fn place_step(radiant: bool) -> Hook {
    hook(move |ctx| {
        vec![
            place_on_chosen_zone(PlaceOnChosenZoneArgs {
                def_id: ID.to_string(),
                radiant,
            }),
            ask(left_to_place(ctx) - 1),
        ]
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

fn smoke(uses: i32) -> Script {
    Script {
        activations: vec![pile_move_decl(uses)],
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: smoke(BASE_USES),
        radiant: smoke(RADIANT_USES),
    }
}

#[cfg(test)]
mod tests {
    use super::ID;
    use crate::testing::*;
    use jackioh_engine::effects::{PILE_MOVE_ABILITY, RAISE_FROM_PILE_ABILITY};
    use jackioh_engine::zones::zone_contents;

    /// VG+ #6: a Trap that waits for a death on the enemy's turn.
    const TRAP: &str = "vaingloriousplus-006";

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

    fn raise() -> Value {
        json!({ "ability": RAISE_FROM_PILE_ABILITY })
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
    }

    #[test]
    fn r9663035_radiant_goes_down_and_back_in_one_turn() {
        let mut s = covered(card_spec(MANA_WELL, false), true);
        s.activate(ID, json!({}));
        let well = s.backrow(P1, 1).expect("the card above");
        s.activate(&well, raise());
        assert_eq!(pile(&s, P1, 1), vec![ID, MANA_WELL]);
        s.expect_refused(|s| s.activate(ID, json!({})));
    }

    #[test]
    fn r9663035_alone_in_its_zone_it_has_nowhere_to_move() {
        let mut s = weapon_board(
            "vgp-smoke-alone",
            json!({ "backrow": [{ "def": ID, "lane": 1 }], "hand": [FILLER] }),
            json!({}),
        );
        s.expect_refused(|s| s.activate(ID, json!({})));
    }

    #[test]
    fn r9663035_from_the_middle_of_a_pile_it_goes_under_all_of_it() {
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
    }

    #[test]
    fn r9663035_a_face_down_trap_above_it_holds_no_activate() {
        let mut s = covered(card_spec(TRAP, false), true);
        s.activate(ID, json!({}));
        let trap = s.backrow(P1, 1).expect("the Trap");
        assert_eq!(trap.def_id, TRAP);
        assert!(s.activations_of(&trap).is_empty());
        s.expect_refused(|s| s.activate(&trap, raise()));
    }

    #[test]
    fn r9663035_i4_reads_a_smoke_uncovered_in_the_step_that_moved_it_down() {
        const MAGIC_JAMMED: &str = "core-036";
        let mut s = weapon_board(
            "vgp-smoke-uncovered",
            json!({
                "backrow": [{ "def": MANA_WELL, "lane": 1 }, { "def": ID, "lane": 1, "stack": true }],
                "hand": [MAGIC_JAMMED, FILLER],
                "mana": 10,
            }),
            json!({ "hand": [FILLER] }),
        );
        let smoke = s.card(ID).id.clone();
        let mut monitor = create_invariant_monitor(s.state());
        let entered = [ID, MANA_WELL].map(|def| GameEvent::Awakened {
            player: P1,
            instance_id: s.card(def).id.clone(),
            def_id: def.to_string(),
        });
        monitor.after(&entered, s.state());
        let seen = s.events().len();
        s.activate(ID, json!({}));
        s.end_turn();
        s.end_turn();
        let well = s.backrow(P1, 1).expect("the card above");
        s.play(MAGIC_JAMMED, pick::targets(pick::instance(&well)));
        let now = s.state().turn;
        assert_eq!(s.card(&smoke).summoned_turn, Some(now));
        let found = monitor.after(&s.events()[seen..], s.state());
        assert!(found.iter().all(|problem| !problem.contains("I4")), "{found:?}");
    }
}
