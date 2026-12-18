//! SPEC §8.16 VG #202 Paper Weights (R5865100, R7758000, R7783008, R7783000, R7768001, R384, R74).
//! Aura: a `destroyed` trigger counts each Unit that dies its controller's opponent's, by any cause
//! (R7783008), on the Field Spell's own memory (R78: a returned card starts again). Each `kills` (R386)
//! counted give its controller a `PlayerLucky` +`LUCKY` that never expires (R7783000), so it outlasts the
//! Field Spell. Activate (once a turn, R384): `add_random_from_catalog` of a luck-based card (E19,
//! R7768001); Radiant, made Radiant (R74).

use jackioh_engine::effects::{AddRandomFromCatalogArgs, RememberArgs, add_random_from_catalog, remember};
use jackioh_engine::prelude::*;

pub const ID: &str = "vainglorious-202";

/// The memory key of the kills counted toward the next gain.
const KILLS: &str = "kills";
/// "Your team gains Lucky +1".
const LUCKY: i32 = 1;

/// R7783008: whether `event` is the death of a Unit `player`'s opponent controlled.
fn enemy_unit_died(state: &GameState, event: &GameEvent, player: PlayerId) -> bool {
    matches!(event, GameEvent::Destroyed { controller, .. } if *controller == opponent_of(player))
        && is_unit_death(state, event)
}

fn count() -> TriggerDef {
    TriggerDef::new("vg-202-kills", &[GameEventType::Destroyed], |ctx, _event| {
        let kills = recalled(ctx, KILLS).and_then(|value| value.as_i64()).unwrap_or(0) + 1;
        let needed = i64::from(param(&*ctx, "kills").max(1));
        let mut effects = vec![remember(RememberArgs {
            key: KILLS.to_string(),
            value: json!(kills % needed),
        })];
        if kills >= needed {
            effects.push(add_player_modifier(json_as(json!({
                "mod": { "expiry": { "until": "never" }, "kind": "playerLucky", "amount": LUCKY },
            }))));
        }
        effects
    })
    .with_when(|ctx, event| enemy_unit_died(&*ctx.state, event, ctx.controller))
}

fn face(radiant: bool) -> Script {
    Script {
        triggers: vec![count()],
        activations: vec![ActivationDecl {
            id: "luck".to_string(),
            label: "Add a random luck-based card to your hand".to_string(),
            uses: ActivationUses::Count(1),
            cost: None,
            targets: Vec::new(),
            modes: Vec::new(),
            can_activate: None,
            has: None,
            run: hook(move |_ctx| {
                vec![add_random_from_catalog(AddRandomFromCatalogArgs {
                    query: Some(crate::query::benefit_from_luck()),
                    radiant: radiant.then_some(true),
                    ..AddRandomFromCatalogArgs::default()
                })]
            }),
        }],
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
    use jackioh_engine::SetName;

    /// Classic+ #21: (0), damage to every Unit.
    const SWEEP: &str = "classicplus-021";
    /// Dies to a sweep.
    const FRAIL: &str = "stand-in (1) 1/1";

    fn board(radiant: bool, enemies: usize, own: usize) -> Scenario {
        let mut s = scenario(json!({
            "seed": "vg-202",
            "p1": {
                "backrow": [card_spec(ID, radiant)],
                "field": (0..own).map(|_| json!(FRAIL)).collect::<Vec<_>>(),
                "hand": [SWEEP, FILLER],
                "library": filler(4),
            },
            "p2": { "field": (0..enemies).map(|_| json!(FRAIL)).collect::<Vec<_>>(), "hand": [FILLER], "library": filler(4) },
        }));
        for player in [P1, P2] {
            s.state_mut().players[player].auto_end_turn = Some(false);
        }
        s
    }

    fn luck(s: &Scenario) -> i32 {
        player_lucky_of(s.state(), P1)
    }

    fn activated(radiant: bool) -> Vec<CardInstance> {
        let _held = preview_sets(&[SetName::Vainglorious]);
        let mut s = board(radiant, 0, 0);
        s.activate(ID, json!({}));
        s.hand(P1).into_iter().skip(2).collect()
    }

    mod base {
        use super::*;

        #[test]
        fn r7783008_three_enemy_units_destroyed_give_lucky_1_for_good() {
            let mut s = board(false, 2, 3);
            s.play(SWEEP, json!({}));
            assert_eq!(luck(&s), 0, "two enemies; its own Units count nothing");
            let mut s = board(false, 3, 0);
            s.play(SWEEP, json!({}));
            assert_eq!(luck(&s), 1);
            s.end_turn();
            s.end_turn();
            assert_eq!(luck(&s), 1, "for the rest of the game");
        }

        #[test]
        fn r7768001_its_activate_adds_a_luck_based_card() {
            let added = activated(false);
            assert_eq!(added.len(), 1);
            assert!(crate::query::benefits_from_luck(&card_def(&added[0].def_id)));
            assert!(!added[0].radiant);
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn r7783008_two_enemy_units_destroyed_give_lucky_1() {
            let mut s = board(true, 4, 0);
            s.play(SWEEP, json!({}));
            assert_eq!(luck(&s), 2);
        }

        #[test]
        fn r7768001_its_activate_adds_a_radiant_luck_based_card() {
            let added = activated(true);
            assert_eq!(added.len(), 1);
            assert!(crate::query::benefits_from_luck(&card_def(&added[0].def_id)));
            assert!(added[0].radiant);
        }
    }
}
