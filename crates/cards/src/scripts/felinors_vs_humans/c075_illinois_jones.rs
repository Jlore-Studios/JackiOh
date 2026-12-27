//! SPEC §8.14 FvH #75 Illinois Jones (R1, R65, R66, R81, R90, R15, R4, R4205000, R9456000).
//! Cry (R1): one declared enemy Field Spell in the backrow (R81), so a face-down card is never offered. Its
//! cost is read as the Cry resolves, before it moves (R66; R396's cost, never the price paid,
//! R9456000); then `destroy` it (Radiant: `steal` it into the stealer's backrow, destroyed with no room, R15, R4205000) and `draw` that many, the hand cap
//! burning the rest (R4). A pick gone by then takes and draws nothing. No legal target: nothing (R90).

use jackioh_engine::prelude::*;

pub const ID: &str = "felinorsvshumans-075";

/// R81: one enemy Field Spell, picked with the play.
fn enemy_field_spell() -> Vec<TargetDecl> {
    vec![TargetDecl::target(
        1,
        1,
        json!({ "side": "enemy", "of": ["backrow"], "type": "Field Spell" }),
    )]
}

/// The chosen Field Spell, still on the field, and its cost by `cost` (R66).
fn the_pick(ctx: &EffectContext<'_>, cost: CostReader) -> Option<i32> {
    let card = instance_of(ctx, &TargetSpec::Chosen { index: None })?;
    if card.zone.z() != ZoneName::Field {
        return None;
    }
    Some(cost(ctx.state, &card).max(0))
}

/// One face: the pick destroyed (Radiant: stolen), then the draws its cost names.
pub(crate) fn jones(steals: bool, cost: CostReader) -> Script {
    Script {
        targets: enemy_field_spell(),
        cry: Some(hook(move |ctx| {
            let Some(cost) = the_pick(ctx, cost) else {
                return vec![];
            };
            let chosen = json!({ "target": { "of": "chosen" } });
            let mut effects = vec![if steals { steal(json_as(chosen)) } else { destroy(json_as(chosen)) }];
            if cost > 0 {
                effects.push(draw(json_as(json!({ "count": cost }))));
            }
            effects
        })),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: jones(false, cost_now),
        radiant: jones(true, cost_now),
    }
}

#[cfg(test)]
mod tests {
    use super::ID;
    use crate::testing::*;

    const FIELD: &str = "stand-in (3) Field Spell";
    const ITS_COST: usize = 3;
    const TRAP: &str = "stand-in (2) Trap";

    fn jones_board(radiant: bool, backrow: Value) -> Scenario {
        weapon_board(
            "fvh075",
            json!({ "hand": [card_spec(ID, radiant)], "library": filler(8), "mana": 10 }),
            json!({ "backrow": backrow }),
        )
    }

    fn drawn_by(s: &Scenario, player: PlayerId) -> usize {
        s.last_events()
            .iter()
            .filter(|event| matches!(event, GameEvent::Drawn { player: drawer, .. } if *drawer == player))
            .count()
    }

    #[test]
    fn r81_only_an_enemy_field_spell_is_offered_never_a_face_down_card() {
        let s = jones_board(false, json!([FIELD, TRAP]));
        let field = must(s.backrow(P2, 1), "p2's Field Spell");
        for offered in nonempty(pick::instance_ids(&s.play_targets(ID)), "the offered targets") {
            assert_eq!(offered, field.id);
        }
    }

    mod base {
        use super::*;

        #[test]
        fn destroys_the_enemy_field_spell_and_draws_cards_equal_to_its_cost() {
            let mut s = jones_board(false, json!([FIELD]));
            let field = must(s.backrow(P2, 1), "p2's Field Spell");
            s.play(ID, pick::targets(pick::instance(&field)));
            s.expect_in_zone(&field, "graveyard");
            assert_eq!(drawn_by(&s, P1), ITS_COST);
        }

        #[test]
        fn r90_with_no_enemy_field_spell_it_enters_and_draws_nothing() {
            let mut s = jones_board(false, json!([]));
            s.play(ID, json!({}));
            s.expect_in_zone(ID, "field");
            assert_eq!(drawn_by(&s, P1), 0);
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn r15_steals_the_enemy_field_spell_and_draws_cards_equal_to_its_cost() {
            let mut s = jones_board(true, json!([FIELD]));
            let field = must(s.backrow(P2, 1), "p2's Field Spell");
            s.play(ID, pick::targets(pick::instance(&field)));
            assert_eq!(s.card(&field).controller, P1);
            s.expect_in_zone(&field, "field");
            assert!(s.backrow(P2, 1).is_none());
            assert_eq!(drawn_by(&s, P1), ITS_COST);
        }

        #[test]
        fn r90_with_no_enemy_field_spell_it_enters_and_draws_nothing() {
            let mut s = jones_board(true, json!([]));
            s.play(ID, json!({}));
            s.expect_in_zone(ID, "field");
            assert_eq!(drawn_by(&s, P1), 0);
        }
    }

    /// `field` played by p2 with `options`, then Jones on it: the cards drawn.
    fn drawn_for(radiant: bool, field: &str, options: Value) -> usize {
        let mut s = against_played(json!({ "hand": [card_spec(ID, radiant)] }), &[(field, options)]);
        let card = must(s.backrow(P2, 1), "p2's Field Spell");
        s.play(ID, pick::targets(pick::instance(&card)));
        assert_eq!(s.backrow(P1, 1).is_some(), radiant, "the Radiant face steals it");
        assert!(s.backrow(P2, 1).is_none());
        drawn_by(&s, P1)
    }

    #[test]
    fn r9456000_an_embiggened_unbiased_immigration_draws_3_on_both_faces() {
        for radiant in [false, true] {
            for embiggen in [false, true] {
                let drawn = drawn_for(radiant, UNBIASED_IMMIGRATION, json!({ "embiggen": embiggen }));
                assert_eq!(drawn, 3, "radiant {radiant}, embiggened {embiggen}");
            }
        }
    }

    #[test]
    fn r9456000_an_x_field_spell_draws_its_x() {
        const PLAGUE_CHALICE: &str = "classic-087";
        for radiant in [false, true] {
            for options in [json!({ "x": 3 }), json!({ "x": 3, "free": true })] {
                assert_eq!(drawn_for(radiant, PLAGUE_CHALICE, options), 3, "radiant {radiant}");
            }
        }
    }
}
