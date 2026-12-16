//! SPEC §8.16 VG #215.6 Hrimthurr (R7781000, R7781001, R7781003, R1174000).
//! "Can't be Frozen" is `cantBeFrozen` (R7781000). Its Armor is a conditional Armor {armor} for each Frozen
//! Unit on the board, both sides, read in the layers (§10.4). At its controller's end of turn a Freeze lands
//! on one Unit drawn from those a Freeze would reach (either side; the Radiant face's the enemy's), none
//! Frozen already or unable to be (R7781003): with none, nothing (R129).

use jackioh_engine::prelude::*;

pub const ID: &str = "vainglorious-215-6";

/// R7781003: the Units a Freeze would change, on `sides`.
fn freezable_units<'a>(state: &'a GameState, sides: &[PlayerId]) -> Vec<&'a CardInstance> {
    sides
        .iter()
        .flat_map(|side| active_units_of(state, *side))
        .filter(|unit| unit.frozen.is_none() && !jackioh_engine::freeze::cant_be_frozen(state, unit))
        .collect()
}

/// R7781001: every Frozen Unit on the board; a PURE READ (no `unit_view`, §10.4).
fn frozen_count(state: &GameState) -> i32 {
    [PlayerId::P1, PlayerId::P2]
        .iter()
        .flat_map(|side| active_units_of(state, *side))
        .filter(|unit| unit.frozen.is_some())
        .count() as i32
}

fn face(enemy_only: bool) -> Script {
    Script {
        static_flags: Some(StaticFlags {
            cant_be_frozen: Some(true),
            ..StaticFlags::default()
        }),
        conditional_keywords: Some(Arc::new(|args: HookArgs<'_>| {
            let n = param(&args, "armor") * frozen_count(args.state);
            if n > 0 { vec![Keyword::Armor { n }] } else { vec![] }
        })),
        end_of_turn: Some(hook(move |ctx| {
            let sides = if enemy_only {
                vec![opponent_of(ctx.controller)]
            } else {
                vec![ctx.controller, opponent_of(ctx.controller)]
            };
            let ids: Vec<String> =
                freezable_units(&*ctx.state, &sides).into_iter().map(|unit| unit.id.clone()).collect();
            let Some(id) = ctx.rng.pick(&ids).cloned() else {
                return vec![];
            };
            vec![freeze(json_as(json!({ "target": { "of": "instance", "instanceId": id } })))]
        })),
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
    use super::*;
    use crate::testing::*;

    const BODY: &str = "stand-in (1) 3/3";
    const ABSOLUTE_ZERO: &str = "stinkyscape-002"; // Absolute Zero: the Freeze

    fn armor_of(s: &Scenario, card: &str) -> i32 {
        unit_view(s.state(), s.card(card))
            .keywords
            .iter()
            .map(|keyword| match keyword {
                Keyword::Armor { n } => *n,
                _ => 0,
            })
            .sum()
    }

    fn giant(radiant: bool, enemies: Value) -> Scenario {
        scenario(json!({
            "p1": {
                "field": [{ "def": ID, "radiant": radiant }, BODY],
                "hand": [ABSOLUTE_ZERO, FILLER],
                "library": filler(6),
            },
            "p2": { "field": enemies, "library": filler(6) },
        }))
    }

    #[test]
    fn r7781000_a_freeze_of_it_changes_nothing() {
        let mut s = giant(false, json!([]));
        let me = s.card(ID).id.clone();
        s.play(ABSOLUTE_ZERO, pick::targets(pick::id(&me)));
        assert!(s.card(ID).frozen.is_none());
    }

    #[test]
    fn r7781001_base_armor_2_for_each_frozen_unit() {
        let mut s = giant(false, json!([BODY]));
        assert_eq!(armor_of(&s, ID), 0);
        let enemy = s.unit(P2, 1).expect("p2's unit").id;
        s.play(ABSOLUTE_ZERO, pick::targets(pick::id(&enemy)));
        assert_eq!(armor_of(&s, ID), 2);
    }

    #[test]
    fn r7781001_radiant_armor_4_for_each_frozen_unit() {
        let mut s = giant(true, json!([BODY]));
        let enemy = s.unit(P2, 1).expect("p2's unit").id;
        s.play(ABSOLUTE_ZERO, pick::targets(pick::id(&enemy)));
        assert_eq!(armor_of(&s, ID), 4);
    }

    #[test]
    fn r7781003_base_its_end_of_turn_freezes_a_unit_on_either_side_never_itself() {
        let mut s = giant(false, json!([BODY]));
        s.end_turn();
        let frozen: Vec<bool> = [s.unit(P1, 2), s.unit(P2, 1)]
            .into_iter()
            .map(|unit| unit.expect("a unit").frozen.is_some())
            .collect();
        assert_eq!(frozen.iter().filter(|is| **is).count(), 1, "one Unit Frozen: {frozen:?}");
        assert!(s.card(ID).frozen.is_none());
    }

    #[test]
    fn r7781003_radiant_its_end_of_turn_freezes_an_enemy() {
        let mut s = giant(true, json!([BODY]));
        s.end_turn();
        assert!(s.unit(P2, 1).expect("p2's unit").frozen.is_some());
        assert!(s.unit(P1, 2).expect("p1's body").frozen.is_none());
    }

    #[test]
    fn r129_with_nothing_to_freeze_nothing_happens() {
        let mut s = scenario(json!({
            "p1": { "field": [ID], "hand": [FILLER], "library": filler(6) },
            "p2": { "library": filler(6) },
        }));
        s.end_turn();
        assert!(s.card(ID).frozen.is_none());
    }
}
