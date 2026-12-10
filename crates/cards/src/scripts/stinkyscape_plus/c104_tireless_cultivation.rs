//! SPEC §8.12 S+ #104 Tireless Cultivation (R1420, R3535000).
//! A Spell (SP5, R3557004) aimed at one permanent of either side (R81); `transform_cost_step` replaces it
//! in place. The Radiant face's Temporary 2 is granted as the card returns (`RADIANT_TEMPORARY`). At end of
//! turn it goes graveyard to hand, a full hand burning it (§2.4, R4), as Core #23; the cleanup then counts
//! it down (R637): base Temporary 1 discards it at once, Radiant's 2 keeps it a turn more.

use jackioh_engine::effects::{bounce, grant_keyword, transform_cost_step};
use jackioh_engine::prelude::*;

pub const ID: &str = "stinkyscapeplus-104";

const BASE_STEP: i32 = 1;
const RADIANT_STEP: i32 = 2;
/// The Radiant face's "Temporary 2": a printed Temporary carries no count, so the card grants it (R2179001).
const RADIANT_TEMPORARY: i32 = 2;

/// §5.1 and R68: it returns when it was played, or returned, this turn.
fn returns_to_hand(ctx: &EffectContext<'_>) -> bool {
    let Some(self_) = ctx.live_self() else {
        return false;
    };
    self_.return_to_hand_at_end_of_turn == Some(true) || was_played_this_turn(ctx.state, self_.controller, self_)
}

fn cultivation(step: i32, burned_keeps_count: bool) -> Script {
    Script {
        targets: vec![TargetDecl::target(1, 1, json!({ "side": "any", "of": ["unit", "backrow"] }))],
        cry: Some(hook(move |_ctx| {
            vec![transform_cost_step(json_as(json!({ "target": { "of": "chosen" }, "step": step })))]
        })),
        end_of_turn: Some(hook(move |ctx| {
            if !returns_to_hand(ctx) {
                return vec![];
            }
            let mut effects = vec![bounce(json_as(json!({ "target": { "of": "self" } })))];
            // A full hand burns it (§2.4, R4): the graveyard keeps no granted keyword (R78).
            if step == RADIANT_STEP
                && let Some(this) = ctx.live_self()
                && (burned_keeps_count || room_in(ctx.state, this.owner, OffFieldZone::Hand) > 0)
            {
                effects.push(grant_keyword(json_as(json!({
                    "target": { "of": "instance", "instanceId": this.id },
                    "keyword": { "kind": "Temporary", "n": RADIANT_TEMPORARY },
                }))));
            }
            effects
        })),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: cultivation(BASE_STEP, false),
        radiant: cultivation(RADIANT_STEP, false),
    }
}

/// R767000: through v0.6.3 the Radiant face gave the count to a card a full hand had burned;
/// `KEPT_SCRIPTS` folds those replays under it.
pub fn script_v0_6_3() -> CardScripts {
    CardScripts {
        base: cultivation(BASE_STEP, true),
        radiant: cultivation(RADIANT_STEP, true),
    }
}

#[cfg(test)]
mod tests {
    use crate::testing::*;

    use super::ID;

    /// A card's printed price, the one a cost-step Transform's pool reads (R3557004).
    fn printed(def_id: &str) -> i32 {
        jackioh_engine::catalog::query_cost(catalog::def_of(None, def_id))
    }

    fn board(radiant: bool) -> Scenario {
        scenario(json!({
            "seed": "tireless",
            "p1": { "hand": [{ "def": ID, "radiant": radiant }, FILLER], "field": ["core-008"], "library": filler(4), "mana": 10 },
            "p2": { "hand": [FILLER], "field": ["core-008"], "library": filler(4) },
        }))
    }

    fn cost_of(s: &Scenario, id: &str) -> i32 {
        printed(&s.card(id).def_id)
    }

    #[test]
    fn r3557004_one_permanent_of_either_side_becomes_one_that_costs_one_more() {
        crate::register_all();
        for side in [P1, P2] {
            let mut s = board(false);
            let old = s.unit_at(side, 1).id;
            let cost = cost_of(&s, &old);
            s.play(ID, pick::targets(pick::id(&old)));
            let new = s.unit(side, 1).expect("a Unit stands there");
            assert_ne!(new.id, old);
            assert_eq!(printed(&new.def_id), cost + 1);
        }
    }

    #[test]
    fn r3557004_radiant_costs_two_more() {
        crate::register_all();
        let mut s = board(true);
        let old = s.unit_at(P2, 1).id;
        let cost = cost_of(&s, &old);
        s.play(ID, pick::targets(pick::id(&old)));
        let new = s.unit(P2, 1).expect("a Unit stands there");
        assert_eq!(printed(&new.def_id), cost + 2);
    }

    #[test]
    fn r3557004_a_backrow_target_of_either_side_is_the_only_card_changed() {
        crate::register_all();
        for radiant in [false, true] {
            for side in [P1, P2] {
                let mut s = scenario(json!({
                    "seed": "tireless-backrow",
                    "p1": {
                        "hand": [{ "def": ID, "radiant": radiant }, FILLER],
                        "field": ["core-008"],
                        "backrow": [MANA_WELL],
                        "library": filler(4),
                        "mana": 10,
                    },
                    "p2": {
                        "hand": [FILLER],
                        "field": ["core-008"],
                        "backrow": [MANA_WELL],
                        "library": filler(4),
                    },
                }));
                let other = if side == P1 { P2 } else { P1 };
                let old = s.backrow(side, 1).expect("setup: a Mana Well").id;
                let cost = cost_of(&s, &old);
                let untouched = [
                    s.unit_at(P1, 1).id,
                    s.unit_at(P2, 1).id,
                    s.backrow(other, 1).expect("setup: a Mana Well").id,
                ];
                s.play(ID, pick::targets(pick::id(&old)));
                let step = if radiant { 2 } else { 1 };
                let new = s.backrow(side, 1).expect("a card stands in the backrow");
                assert_ne!(new.id, old, "radiant {radiant}, {side}: replaced in place");
                assert_eq!(printed(&new.def_id), cost + step, "radiant {radiant}, {side}");
                assert_eq!(card_type_of(s.state(), &new), CardType::FieldSpell);
                let after = [
                    s.unit_at(P1, 1).id,
                    s.unit_at(P2, 1).id,
                    s.backrow(other, 1).expect("the other Mana Well stays").id,
                ];
                assert_eq!(after, untouched, "radiant {radiant}, {side}: nothing else");
            }
        }
    }

    #[test]
    fn r3557004_base_returns_at_the_end_of_the_turn_and_its_temporary_1_discards_it_at_once() {
        crate::register_all();
        let mut s = board(false);
        let old = s.unit_at(P2, 1).id;
        s.play(ID, pick::targets(pick::id(&old)));
        s.expect_in_zone(ID, "graveyard");
        s.end_turn();
        let kinds: Vec<&str> = s.last_events().iter().map(|event| event.event_type().as_str()).collect();
        let bounced = kinds.iter().position(|kind| *kind == "bounced");
        let discarded = kinds.iter().position(|kind| *kind == "discarded");
        assert!(bounced.is_some() && discarded.is_some() && bounced < discarded, "{kinds:?}");
        s.expect_in_zone(ID, "graveyard");
    }

    #[test]
    fn r3557004_radiant_returns_and_stays_in_the_hand_with_one_turn_of_its_temporary_2_left() {
        crate::register_all();
        let mut s = board(true);
        let old = s.unit_at(P2, 1).id;
        s.play(ID, pick::targets(pick::id(&old)));
        s.end_turn();
        s.expect_in_zone(ID, "hand");
        assert_eq!(s.card(ID).temporary, Some(1));
    }

    /// Fuzz seed 8687: a full hand burns the returning card (§2.4, R4); the graveyard keeps no keyword
    /// granted to it (R78, R215), Radiant's Temporary 2 among them.
    #[test]
    fn r4_r78_radiant_burned_by_a_full_hand_on_its_return_keeps_no_temporary_in_the_graveyard() {
        crate::register_all();
        // With it played, the hand left is full.
        let mut hand = vec![json!({ "def": ID, "radiant": true })];
        hand.extend((0..jackioh_engine::config::HAND_CAP).map(|_| json!(FILLER)));
        let mut s = scenario(json!({
            "seed": "tireless",
            "p1": { "hand": hand, "field": ["core-008"], "library": filler(4), "mana": 10 },
            "p2": { "hand": [FILLER], "field": ["core-008"], "library": filler(4) },
        }));
        let old = s.unit_at(P2, 1).id;
        s.play(ID, pick::targets(pick::id(&old)));
        s.expect_in_zone(ID, "graveyard");
        s.end_turn();
        let kinds: Vec<&str> = s.last_events().iter().map(|event| event.event_type().as_str()).collect();
        assert!(kinds.contains(&"burned"), "{kinds:?}");
        s.expect_in_zone(ID, "graveyard");
        assert!(s.card(ID).granted_keywords.is_empty(), "{:?}", s.card(ID).granted_keywords);
    }

    #[test]
    fn r4353001_r23_an_immutable_permanent_may_be_its_target_and_is_left_as_it_is() {
        let mut s = scenario(json!({
            "p1": { "hand": [ID, FILLER], "mana": 10, "library": filler(4) },
            "p2": { "hand": [FILLER], "field": [{ "def": "core-066", "radiant": true }], "library": filler(4) },
        }));
        let rock = s.unit_at(P2, 1).id;
        // Immutable bars no aim (R4353001), and it still refuses the Transform (R23).
        s.play(ID, pick::targets(pick::id(&rock)));
        assert_eq!(s.unit(P2, 1).map(|unit| (unit.id, unit.def_id)), Some((rock, "core-066".to_string())));
    }
}
