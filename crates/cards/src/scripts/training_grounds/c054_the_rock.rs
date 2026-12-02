//! SPEC §8.11 Training Grounds #54 Legacy: The Rock (R1420, R2194000, R2195003, R2511000, R2511001).
//! A copy of Core #66's code (SPEC §8.3, §8 Conventions, §3.2), not a re-export. Both keyword lists are on the
//! catalog faces (§10.4 layer 1), so this file grants none; it carries only the Tribute cost (§6.3), validated
//! in `play_choices.rs` from the `play` action's `tributes` (R81, R90): no hook. Engine-side: Indestructible
//! takes no damage (§4.4 step 4); R46 and §4.5 step 1 ignore a destroy mark, and the unit switches to Attack
//! Position and loses Taunt for the turn; R69: it dies at max health 0 or less; §6.1: Sacrifice and Exile
//! still remove it. Immutable (R23) blocks Vanilla, Transform and Fuse-onto; #41 Sheepish still fires,
//! consumed for nothing (R17).

use jackioh_engine::prelude::*;

pub const ID: &str = "traininggrounds-054";

const TRIBUTE_COST: i32 = 1;

pub fn script() -> CardScripts {
    let base = Script {
        static_flags: Some(StaticFlags {
            tribute: Some(TRIBUTE_COST),
            ..StaticFlags::default()
        }),
        ..Script::default()
    };
    // The radiant cell adds a keyword only, so the Tribute cost is kept and the script is the same object (§8's Conventions).
    CardScripts {
        radiant: base.clone(),
        base,
    }
}

#[cfg(test)]
mod tests {
    use jackioh_engine::testkit::*;

    const ROCK: &str = "traininggrounds-054"; // Legacy: The Rock: Human. Tribute 1, Indestructible.
    const TIMMY: &str = "core-011"; // Tempo Timmy: a plain unit: a body to tribute or to attack with
    const SHEEP: &str = "core-t-sheep"; // Sheep Token: "worth 2 Tributes while on the field" (§3.2).
    const RUSH: &str = "core-t-rush"; // Rush Token: a second body, so an action can run a state check
    const AURA: &str = "core-046"; // Suppressive Aura: a Field Spell, embiggen price 4 — R69's debuff

    /// R82 auto-ends a turn with no other legal action, so every scenario keeps this free Spell in p1's hand, never played.
    const ANCHOR: &str = "core-010"; // Rapid Replenish: a Spell, always an affordable play

    /// Matches the Tribute refusal's common tail.
    const TRIBUTE_TEXT: &str = "ribute";

    fn board(opts: Value) -> Scenario {
        crate::register_all();
        let mut opts = opts;
        let mut p1 = opts.get("p1").cloned().unwrap_or_else(|| json!({}));
        let mut hand = p1.get("hand").and_then(Value::as_array).cloned().unwrap_or_default();
        hand.push(json!(ANCHOR));
        p1["hand"] = Value::Array(hand);
        opts["p1"] = p1;
        scenario(opts)
    }

    fn keywords_of(s: &Scenario, player: PlayerId, lane: usize) -> Vec<String> {
        let view = s.view(PlayerId::P1);
        let side = if player == PlayerId::P1 { &view.you } else { &view.opponent };
        side.units
            .get(lane - 1)
            .cloned()
            .flatten()
            .map(|unit| unit.keywords.iter().map(|keyword| keyword.kind().as_str().to_string()).collect())
            .unwrap_or_default()
    }

    mod the_rock {
        use super::*;


        #[test]
        fn r81_r90_the_tribute_travels_in_the_play_actions_own_list_so_the_card_declares_no_targets() {
            crate::register_all();
            let scripts = super::super::script();
            assert!(scripts.base.targets.is_empty());
            assert!(scripts.base.modes.is_empty());
        }


        #[test]
        fn build_row_66_refuses_the_play_with_no_unit_on_the_board_to_tribute_s6_3() {
            let mut s = board(json!({ "p1": { "hand": [ROCK] } }));
            s.expect_refused_with(|s| s.play(ROCK, json!({})), TRIBUTE_TEXT);
            s.expect_in_zone(ROCK, "hand").expect_mana(PlayerId::P1, 4);
        }

        #[test]
        fn build_row_66_refuses_the_play_when_a_unit_is_available_but_the_play_names_none() {
            let mut s = board(json!({ "p1": { "hand": [ROCK], "field": [TIMMY] } }));
            s.expect_refused_with(|s| s.play(ROCK, json!({})), TRIBUTE_TEXT);
            s.expect_in_zone(TIMMY, "field");
        }

        #[test]
        fn s6_3_plays_for_the_printed_4_once_a_unit_pays_the_tribute_and_that_unit_dies() {
            let mut s = board(json!({ "p1": { "hand": [ROCK], "field": [TIMMY] } }));
            s.play(ROCK, json!({ "tributes": [TIMMY] }));
            s.expect_in_zone(ROCK, "field")
                .expect_stats(ROCK, json!({ "attack": 10, "health": 10, "maxHealth": 10 }))
                .expect_in_zone(TIMMY, "graveyard")
                .expect_mana(PlayerId::P1, 0)
                .expect_events(json!(["destroyed", "cardPlayed"]));
        }

        #[test]
        fn s3_2_one_sheep_token_pays_tribute_1_on_its_own_because_it_is_worth_2() {
            let mut s = board(json!({ "p1": { "hand": [ROCK], "field": [SHEEP] } }));
            let sheep = s.card(SHEEP).clone();
            s.play(ROCK, json!({ "tributes": [SHEEP] }));
            s.expect_in_zone(ROCK, "field").expect_mana(PlayerId::P1, 0);
            // R11: a unit token that leaves the field ceases to exist rather than entering a graveyard.
            s.expect_in_zone(&sheep, "gone");
            assert!(!s.pile(PlayerId::P1, "graveyard").iter().any(|card| card.def_id == SHEEP));
        }

        #[test]
        fn s6_1_a_tribute_sacrifices_an_indestructible_unit_sacrifice_bypasses_it() {
            // Two copies: each string search is narrowed to its own place (hand for `play`, field for `tributes`).
            let mut s = board(json!({ "p1": { "hand": [ROCK], "field": [ROCK] } }));
            let on_field = s.unit(PlayerId::P1, 1);
            s.play(ROCK, json!({ "tributes": [ROCK] }));
            assert!(on_field.is_some());
            s.expect_in_zone(on_field.as_ref().expect("setup: p1 holds The Rock in lane 1"), "graveyard");
        }


        #[test]
        fn s4_4_step_4_indestructible_takes_no_damage_at_all_and_the_attacker_takes_the_full_10_back() {
            let mut s = board(json!({ "p1": { "field": [TIMMY] }, "p2": { "field": [ROCK] } }));
            s.attack(TIMMY, ROCK);
            s.expect_stats(ROCK, json!({ "health": 10, "maxHealth": 10 }))
                .expect_in_zone(TIMMY, "graveyard");
        }

        #[test]
        fn r46_an_indestructible_unit_ignores_a_destroy_mark_switching_to_attack_position_for_the_turn() {
            let mut s = board(json!({
                "p1": { "field": [{ "def": ROCK, "position": "DEF", "lane": 1 }, { "def": RUSH, "lane": 2 }] }
            }));
            // No reachable verb destroys a chosen unit yet: set the destroy mark (§6.3) via `s.state_mut()`.
            let rock = s.card(ROCK).id.clone();
            find_instance_mut(s.state_mut(), &rock)
                .expect("setup: The Rock is on the field")
                .marked_destroyed = Some(true);
            s.switch_position(RUSH); // Any action runs the state check (R59).

            s.expect_in_zone(ROCK, "field").expect_events(json!(["positionSwitched"]));
            assert_ne!(s.card(ROCK).marked_destroyed, Some(true));
            assert_eq!(s.card(ROCK).position, Some(Position::Atk));
            // R46's other half: Taunt is suppressed this turn; the Rock prints none, so the stamp is what shows.
            assert_eq!(s.card(ROCK).taunt_suppressed_turn, Some(s.state().turn));
        }

        /// R5113000: Immutable (R4353000), so no aura reaches it: #46's Radiant -2/-2 three times and a paid -4/-4 leave its 10 Health.
        #[test]
        fn r5113000_no_other_cards_aura_reaches_it_n46_radiant_3_2_2_then_paid_4_4_4() {
            let radiant_aura = json!({ "def": AURA, "radiant": true });
            let mut s = board(json!({
                "p1": { "hand": [radiant_aura], "backrow": [radiant_aura, radiant_aura, radiant_aura] },
                "p2": { "field": [ROCK] },
            }));
            s.expect_stats(ROCK, json!({ "maxHealth": 10 }));
            s.play(AURA, json!({ "embiggen": true }));
            s.expect_in_zone(ROCK, "field");
            s.expect_stats(ROCK, json!({ "maxHealth": 10 }));
        }


        #[test]
        fn r23_the_radiant_face_computes_as_indestructible_plus_immutable_s8_conventions_plus() {
            let s = board(json!({ "p1": { "field": [{ "def": ROCK, "radiant": true }] } }));
            let kinds = keywords_of(&s, PlayerId::P1, 1);
            assert!(
                ["Indestructible", "Immutable"].iter().all(|wanted| kinds.iter().any(|kind| kind == wanted)),
                "keywords {kinds:?}"
            );
            // R23's blocking lives in `effects/transform.rs` and `traps.rs`; its cross-card cases in #41, #61, #83, #85.
        }

        #[test]
        fn s8_conventions_the_radiant_face_still_costs_tribute_1_a_clause_the_cell_does_not_restate() {
            let mut s = board(json!({ "p1": { "hand": [{ "def": ROCK, "radiant": true }] } }));
            s.expect_refused_with(|s| s.play(ROCK, json!({})), TRIBUTE_TEXT);
        }

        #[test]
        fn s4_4_step_4_the_radiant_face_is_still_indestructible_under_damage() {
            let mut s = board(json!({
                "p1": { "field": [TIMMY] },
                "p2": { "field": [{ "def": ROCK, "radiant": true }] }
            }));
            s.attack(TIMMY, ROCK);
            s.expect_stats(ROCK, json!({ "health": 20, "maxHealth": 20 }))
                .expect_in_zone(TIMMY, "graveyard");
        }
    }

    /// R2195003: plays exactly as core-066 on both faces.
    #[test]
    fn r2195003_plays_exactly_as_core_066() {
        for radiant in [false, true] {
            crate::expect_plays_as(
                "core-066",
                super::ID,
                |id| json!({ "p1": { "hand": [{ "def": id, "radiant": radiant }], "field": ["core-011"] } }),
                |s, id| {
                    s.play(id, json!({ "tributes": ["core-011"] }));
                },
            );
        }
    }
}
