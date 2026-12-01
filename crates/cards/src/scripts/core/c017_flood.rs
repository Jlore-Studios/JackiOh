//! #17 Flood (SPEC §8.1).
//! The Radiant "choose one" is declared modes (§8, R81), read with `chosen_options`. `bounce_all`
//! vanishes tokens (R11) and burns past the hand cap (R4, §2.4, §6.3); `destroy_all` marks matches, an
//! Indestructible one surviving (R59, R46).

use jackioh_engine::effects::{bounce_all, chosen_options, destroy_all, draw};
use jackioh_engine::prelude::*;

pub const ID: &str = "core-017";

/// Word for word from the card: `legal_actions` offers these, the client shows them and the hook
/// matches on them, so one constant serves the declaration and the hook.
const BOUNCE_ALL: &str = "bounce all units";
const BOUNCE_ENEMY: &str = "bounce all enemy units";
const DESTROY_ENEMY: &str = "destroy all enemy units";

fn modes() -> Vec<ModeDecl> {
    vec![ModeDecl {
        kind: PromptKind::Mode,
        options: vec![BOUNCE_ALL.to_string(), BOUNCE_ENEMY.to_string(), DESTROY_ENEMY.to_string()],
    }]
}

/// The base text, and the Radiant face's first option.
fn bounce_both_sides() -> Effect {
    bounce_all(json_as(json!({ "side": "any" })))
}

/// `why_choices_refused` already refuses a play naming no mode, so the fallback is unreachable; it is
/// the first option, not "do nothing", because "choose one" is mandatory.
fn picked_mode(ctx: &mut EffectContext<'_>) -> String {
    chosen_options(ctx)
        .into_iter()
        .next()
        .unwrap_or_else(|| BOUNCE_ALL.to_string())
}

fn chosen_effect(ctx: &mut EffectContext<'_>) -> Effect {
    let picked = picked_mode(ctx);
    if picked == DESTROY_ENEMY {
        return destroy_all(json_as(json!({ "side": "enemy", "rows": ["units"] })));
    }
    if picked == BOUNCE_ENEMY {
        return bounce_all(json_as(json!({ "side": "enemy" })));
    }
    bounce_both_sides()
}

pub fn script() -> CardScripts {
    let base = Script {
        cry: Some(hook(|_ctx| vec![bounce_both_sides()])),
        ..Script::default()
    };
    let radiant = Script {
        modes: modes(),
        // The draw follows whichever mode resolved; its count is the declared `draw` (R386).
        cry: Some(hook(|ctx| {
            let count = param(&*ctx, "draw");
            vec![chosen_effect(ctx), draw(json_as(json!({ "count": count })))]
        })),
        ..Script::default()
    };
    CardScripts { base, radiant }
}

// R81: the Radiant "choose one" is a declared mode in the play action, never a `PendingChoice`, so no
// test calls `answer()`; a drifted string fails `refuse_modes` rather than silently picking the first.
#[cfg(test)]
mod tests {
    use jackioh_engine::testkit::*;

    use crate::scenario;

    const BOUNCE_ALL: &str = "bounce all units";
    const BOUNCE_ENEMY: &str = "bounce all enemy units";
    const DESTROY_ENEMY: &str = "destroy all enemy units";

    /// HARNESS GAP: `SideSetup.hand` takes no `radiant` flag.
    fn make_radiant<'a>(s: &'a mut Scenario, card: &str) -> &'a mut Scenario {
        let id = s.card(card).id.clone();
        match find_instance_mut(s.state_mut(), &id) {
            Some(instance) => instance.radiant = true,
            None => panic!("no instance {id}"),
        }
        s
    }

    /// Sits a hand exactly on HAND_CAP once Flood has left it (R4).
    const TEN_CARDS: [&str; 10] = [
        "core-001", "core-002", "core-005", "core-006", "core-008", "core-010", "core-011", "core-012", "core-015",
        "core-020",
    ];

    mod n17_flood_base {
        use super::*;

        #[test]
        fn bounces_every_unit_on_both_sides_to_its_controller_s_hand_s6_3_bounce_r747() {
            let mut s = scenario(json!({
                "p1": { "hand": ["core-017", "core-010"], "field": ["core-012"], "mana": 4 },
                "p2": { "field": ["core-019", "core-020"] }
            }));
            let mine = s.unit_at(PlayerId::P1, 1);
            let theirs1 = s.unit_at(PlayerId::P2, 1);
            let theirs2 = s.unit_at(PlayerId::P2, 2);

            s.play("core-017", json!({}));

            s.expect_in_zone(&mine, "hand");
            s.expect_in_zone(&theirs1, "hand");
            s.expect_in_zone(&theirs2, "hand");
            for lane in 1..=5 {
                assert!(s.unit(PlayerId::P1, lane).is_none());
                assert!(s.unit(PlayerId::P2, lane).is_none());
            }
            // R747: each card goes to its CONTROLLER's hand, never the caster's.
            assert!(s.pile(PlayerId::P1, "hand").iter().any(|card| card.id == mine.id));
            assert!(
                s.pile(PlayerId::P2, "hand")
                    .iter()
                    .map(|card| card.id.clone())
                    .collect::<Vec<_>>()
                    .contains(&theirs1.id)
            );
        }

        #[test]
        fn r11_a_bounced_unit_token_ceases_to_exist_and_reaches_no_hand() {
            let mut s = scenario(json!({
                "p1": { "hand": ["core-017", "core-010"], "field": ["core-t-rush"], "mana": 4 },
                "p2": { "field": ["core-019"] }
            }));
            let token = s.unit_at(PlayerId::P1, 1);
            let real = s.unit_at(PlayerId::P2, 1);

            s.play("core-017", json!({}));

            s.expect_in_zone(&token, "gone");
            assert!(!s.pile(PlayerId::P1, "hand").iter().any(|card| card.id == token.id));
            assert!(!s.pile(PlayerId::P1, "graveyard").iter().any(|card| card.id == token.id));
            // The real card beside it still bounces.
            s.expect_in_zone(&real, "hand");
        }

        #[test]
        fn r4_a_bounced_unit_is_burned_to_the_graveyard_when_its_controller_s_hand_is_full() {
            crate::register_all();
            let mut hand = vec![json!("core-017")];
            hand.extend(TEN_CARDS.iter().map(|id| json!(id)));
            let mut s = scenario(json!({
                // Playing Flood leaves exactly HAND_CAP (10), so the bounce has no room.
                "p1": { "hand": hand, "field": ["core-012"], "mana": 4 },
                "p2": { "field": ["core-019"] }
            }));
            let mine = s.unit_at(PlayerId::P1, 1);
            let theirs = s.unit_at(PlayerId::P2, 1);

            s.play("core-017", json!({}));

            assert_eq!(s.pile(PlayerId::P1, "hand").len(), 10);
            s.expect_in_zone(&mine, "graveyard");
            s.expect_events(json!(["burned", "enteredGraveyard"]));
            // The opponent's hand is empty, so their unit is not burned: the cap is the entering hand's.
            s.expect_in_zone(&theirs, "hand");
        }

        #[test]
        fn declares_no_mode_the_base_face_bounces_both_sides_unconditionally() {
            let mut s = scenario(json!({ "p1": { "hand": ["core-017", "core-010"], "mana": 4 }, "p2": { "field": ["core-019"] } }));

            s.play("core-017", json!({}));

            s.expect_in_zone("core-019", "hand");
            // R81's declared choices never pause resolution.
            assert!(s.state().pending.is_none());
        }
    }

    mod n17_flood_radiant {
        use super::*;

        #[test]
        fn r81_mode_bounce_all_units_bounces_both_sides_then_draws_1() {
            let mut s = scenario(json!({
                "p1": { "hand": ["core-017"], "field": ["core-012"], "library": ["core-010"], "mana": 4 },
                "p2": { "field": ["core-019", "core-020"] }
            }));
            make_radiant(&mut s, "core-017");
            let mine = s.unit_at(PlayerId::P1, 1);
            let theirs = s.unit_at(PlayerId::P2, 1);

            s.play("core-017", json!({ "modes": [BOUNCE_ALL] }));

            s.expect_in_zone(&mine, "hand");
            s.expect_in_zone(&theirs, "hand");
            s.expect_in_zone("core-010", "hand");
            assert_eq!(s.pile(PlayerId::P1, "library").len(), 0);
            assert!(s.state().pending.is_none());
        }

        #[test]
        fn r81_mode_bounce_all_enemy_units_spares_your_own_units_then_draws_1() {
            let mut s = scenario(json!({
                "p1": { "hand": ["core-017"], "field": ["core-012", "core-025"], "library": ["core-010"], "mana": 4 },
                "p2": { "field": ["core-019", "core-020"] }
            }));
            make_radiant(&mut s, "core-017");
            let mine1 = s.unit_at(PlayerId::P1, 1);
            let mine2 = s.unit_at(PlayerId::P1, 2);
            let theirs1 = s.unit_at(PlayerId::P2, 1);
            let theirs2 = s.unit_at(PlayerId::P2, 2);

            s.play("core-017", json!({ "modes": [BOUNCE_ENEMY] }));

            s.expect_in_zone(&mine1, "field");
            s.expect_in_zone(&mine2, "field");
            s.expect_in_zone(&theirs1, "hand");
            s.expect_in_zone(&theirs2, "hand");
            s.expect_in_zone("core-010", "hand");
        }

        #[test]
        fn r81_mode_destroy_all_enemy_units_destroys_them_instead_of_bouncing_them_then_draws_1() {
            let mut s = scenario(json!({
                "p1": { "hand": ["core-017"], "field": ["core-012"], "library": ["core-010"], "mana": 4 },
                "p2": { "field": ["core-019", "core-020"] }
            }));
            make_radiant(&mut s, "core-017");
            let mine = s.unit_at(PlayerId::P1, 1);
            let theirs1 = s.unit_at(PlayerId::P2, 1);
            let theirs2 = s.unit_at(PlayerId::P2, 2);

            s.play("core-017", json!({ "modes": [DESTROY_ENEMY] }));

            s.expect_in_zone(&theirs1, "graveyard");
            s.expect_in_zone(&theirs2, "graveyard");
            s.expect_in_zone(&mine, "field");
            s.expect_in_zone("core-010", "hand");
            // R59: one effect marks both, so both die in one state check.
            s.expect_events(json!(["destroyed", "destroyed"]));
        }

        #[test]
        fn r46_the_destroy_mode_leaves_an_indestructible_enemy_standing_and_still_draws_1() {
            let mut s = scenario(json!({
                "p1": { "hand": ["core-017"], "library": ["core-010"], "mana": 4 },
                "p2": { "field": [{ "def": "core-025", "radiant": true }, "core-019"] }
            }));
            make_radiant(&mut s, "core-017");
            let indestructible = s.unit_at(PlayerId::P2, 1);
            let mortal = s.unit_at(PlayerId::P2, 2);

            s.play("core-017", json!({ "modes": [DESTROY_ENEMY] }));

            s.expect_in_zone(&indestructible, "field");
            s.expect_in_zone(&mortal, "graveyard");
            s.expect_in_zone("core-010", "hand");
        }

        #[test]
        fn r11_the_bounce_modes_still_make_a_unit_token_cease_to_exist() {
            let mut s = scenario(json!({
                "p1": { "hand": ["core-017"], "library": ["core-010"], "mana": 4 },
                "p2": { "field": ["core-t-rush"] }
            }));
            make_radiant(&mut s, "core-017");
            let token = s.unit_at(PlayerId::P2, 1);

            s.play("core-017", json!({ "modes": [BOUNCE_ENEMY] }));

            s.expect_in_zone(&token, "gone");
        }

        #[test]
        fn r386_an_upgrade_draws_2_and_a_degrade_finds_the_draw_at_its_floor_of_1() {
            let mut s = scenario(json!({
                "p1": { "hand": ["core-017"], "library": ["core-010", "core-011"], "mana": 4 },
                "p2": { "field": ["core-t-rush"] }
            }));
            make_radiant(&mut s, "core-017");
            assert!(!crate::can_degrade_number(&s, "core-017", "draw"));
            assert_eq!(crate::upgrade_number(&mut s, "core-017", "draw"), 2);

            s.play("core-017", json!({ "modes": [BOUNCE_ENEMY] }));

            s.expect_in_zone("core-010", "hand");
            s.expect_in_zone("core-011", "hand");
        }
    }
}
