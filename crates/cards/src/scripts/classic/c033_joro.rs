//! C #33 Joro (SPEC §8.6 row 33, §6.2 Replacement, §6.3 Redirect; R64, R97, R121,
//! R177, R275, R347, R394, R450, R651).
//! One replacement declared as data (B5 E5, `Script.replacements`) at "a friendly unit is targeted":
//! from its controller's hand only (`where: "hand"`, a Yu-Gi-Oh hand trap, R394), for an enemy Spell's
//! declared target (§10.5 step 1) or prompt answer (`by: "spell"`, R651), the engine summons it into
//! the leftmost open unit zone (R64; made GIGA, the leftmost anchor whose four zones are free,
//! R4990000), no Cry, summoning sick, and moves the pick to it (`redirected`). Attacks (§4.2 step 2),
//! Cry picks, activations, Trap picks, random picks, "all" effects and forced attacks (R121) draw none;
//! with no open zone it stays in hand; one Joro answers one targeting, the first unit a Spell names.
//! Nothing shows while it waits (R97, R177): the engine decides a replacement, never offers it, so the
//! opponent's view and `legalActions` don't change. The Radiant face's Indestructible is catalog data
//! (R275's doubling), so the script is the same; R347 keeps Taunt off it.

use jackioh_engine::prelude::*;

pub const ID: &str = "classic-033";

pub fn script() -> CardScripts {
    let base = Script {
        replacements: vec![ReplacementDef {
            id: "joro".into(),
            on: ReplacementMoment::Targeted,
            where_: Some(ReplacementWhere::Hand),
            when: None,
            instead: ReplacementInstead { interpose: Some(true), ..ReplacementInstead::default() },
            then: None,
            by: Some(ReplacementBy::Spell),
        }],
        ..Script::default()
    };

    CardScripts { radiant: base.clone(), base }
}

#[cfg(test)]
mod tests {
    use jackioh_engine::testkit::*;

    use crate::scenario;

    const JORO: &str = "classic-033";
    const MENACE: &str = "core-019"; // Midrange Menace
    const SEVEN: &str = "stand-in (4) 7/7 Armor 7 R14/14 Armor 7, Reborn";
    const VANILLA: &str = "core-008"; // Mr. Vanilla
    const TIMMY: &str = "core-011"; // Tempo Timmy
    const ECLIPSE: &str = "core-035"; // Lunar Eclipse
    const STAB: &str = "core-070"; // Spiteful Stab
    const HIT_JOB: &str = "core-016"; // Hit Job
    const BIG_FELINOR: &str = "core-043"; // Big Felinor
    const MOTHS: &str = "core-009"; // Moths to the Flame
    const TWINSPELL: &str = "core-079"; // Twinspell
    const TOXINS: &str = "classic-042"; // Transmutable Toxins
    const STOCKPILE: &str = "core-005"; // Stockpile: a spare card (§2.5)
    const SPECIESIST: &str = "core-002"; // Speciesist: a declared target
    const BRINGER: &str = "classic-076"; // Plague Bringer
    const BOOK: &str = "classic-070"; // Book of Plague
    const PUNISH: &str = "classic-020"; // The Power to Punish
    const TESLA: &str = "classic-005"; // Tesla

    use crate::js;

    fn redirects(s: &Scenario) -> Vec<Value> {
        s.events().iter().map(js).filter(|event| event["type"] == "redirected").collect()
    }

    fn or(opts: &Value, key: &str, fallback: Value) -> Value {
        if opts[key].is_null() { fallback } else { opts[key].clone() }
    }

    fn under_attack(opts: Value) -> Scenario {
        let radiant_face = opts["radiantFace"] == true;
        scenario(json!({
            "active": "p2",
            "p1": {
                "hand": or(&opts, "myHand", json!([{ "def": JORO, "radiant": radiant_face }, STOCKPILE])),
                "field": or(&opts, "myField", json!([VANILLA])),
                "library": or(&opts, "myLibrary", json!([])),
            },
            "p2": { "hand": [STOCKPILE, HIT_JOB, ECLIPSE], "field": [SEVEN], "library": [STOCKPILE] },
        }))
    }

    mod c_33_joro {
        use super::*;

        #[test]
        fn declares_no_tuned_numbers() {
            crate::register_all();
            assert!(crate::card_def(JORO).params.is_none());
        }

        mod base {
            use super::*;

            #[test]
            fn r651_a_spells_declared_pick_of_your_unit_summons_joro_into_your_leftmost_open_zone_and_moves_to_it() {
                crate::register_all();
                let mut s = under_attack(json!({}));
                let joro = s.card(JORO).id.clone();
                let vanilla = s.card(VANILLA).id.clone();
                s.play(HIT_JOB, json!({ "targets": [{ "pick": "instance", "instanceId": vanilla }] }));
                let seen: Vec<Value> =
                    redirects(&s).iter().map(|event| json!([event["what"], event["fromId"], event["toId"]])).collect();
                assert_eq!(seen, vec![json!(["target", vanilla, joro])]);
                s.expect_in_zone(&joro, "graveyard");
                s.expect_in_zone(&vanilla, "field");
            }

            #[test]
            fn r651_an_attack_declared_at_one_of_your_units_summons_nothing() {
                crate::register_all();
                let mut s = under_attack(json!({}));
                let vanilla = s.card(VANILLA).id.clone();
                s.attack(SEVEN, &vanilla);
                assert!(redirects(&s).is_empty());
                s.expect_in_zone(JORO, "hand");
                s.expect_in_zone(&vanilla, "graveyard");
            }

            #[test]
            fn r64_the_leftmost_open_zone() {
                crate::register_all();
                let mut s = under_attack(json!({ "myField": [VANILLA, TIMMY] }));
                let joro = s.card(JORO).id.clone();
                let timmy = s.card(TIMMY).id.clone();
                s.play(HIT_JOB, json!({ "targets": [{ "pick": "instance", "instanceId": timmy }] }));
                assert_eq!(redirects(&s).len(), 1);
                let summoned = s
                    .events()
                    .iter()
                    .map(js)
                    .find(|event| event["type"] == "summoned" && event["instanceId"] == joro)
                    .expect("Joro's summoned event");
                assert_eq!(summoned["row"], "units");
                assert_eq!(summoned["lane"], 3);
            }

            #[test]
            fn no_open_unit_zone_nothing_happens_and_joro_stays_in_hand() {
                crate::register_all();
                let mut s = under_attack(json!({ "myField": [VANILLA, TIMMY, VANILLA, TIMMY, MENACE] }));
                let joro = s.card(JORO).id.clone();
                let menace = s.card(MENACE).id.clone();
                s.play(HIT_JOB, json!({ "targets": [{ "pick": "instance", "instanceId": menace }] }));
                assert!(redirects(&s).is_empty());
                s.expect_in_zone(&joro, "hand");
            }

            #[test]
            fn an_attack_on_your_hero_targets_no_unit() {
                crate::register_all();
                let mut s = under_attack(json!({ "myField": [] }));
                s.attack(SEVEN, "hero");
                assert!(redirects(&s).is_empty());
                s.expect_in_zone(JORO, "hand");
            }

            #[test]
            fn one_joro_answers_one_targeting_with_two_in_hand_one_spell_summons_one() {
                crate::register_all();
                let mut s = under_attack(json!({ "myHand": [JORO, JORO, STOCKPILE] }));
                let vanilla = s.card(VANILLA).id.clone();
                s.play(HIT_JOB, json!({ "targets": [{ "pick": "instance", "instanceId": vanilla }] }));
                assert_eq!(redirects(&s).len(), 1);
                assert_eq!(s.hand(PlayerId::P1).iter().filter(|card| card.def_id == JORO).count(), 1);
            }

            #[test]
            fn r394_it_never_answers_from_the_deck() {
                crate::register_all();
                let mut s = under_attack(json!({ "myHand": [STOCKPILE], "myLibrary": [JORO] }));
                let vanilla = s.card(VANILLA).id.clone();
                s.play(HIT_JOB, json!({ "targets": [{ "pick": "instance", "instanceId": vanilla }] }));
                assert!(redirects(&s).is_empty());
                s.expect_in_zone(JORO, "library");
            }

            #[test]
            fn r394_it_never_answers_from_the_field() {
                crate::register_all();
                let mut s = under_attack(json!({ "myHand": [STOCKPILE], "myField": [VANILLA, JORO] }));
                let vanilla = s.card(VANILLA).id.clone();
                s.play(HIT_JOB, json!({ "targets": [{ "pick": "instance", "instanceId": vanilla }] }));
                assert!(redirects(&s).is_empty());
                s.expect_in_zone(&vanilla, "graveyard");
            }

            #[test]
            fn r121_a_forced_attack_is_the_effects_not_a_targeting_moths_to_the_flame_draws_no_joro() {
                let mut s = scenario(json!({
                    "active": "p2",
                    "p1": { "hand": [JORO, STOCKPILE], "field": [MOTHS], "library": [STOCKPILE] },
                    "p2": { "hand": [STOCKPILE], "field": [VANILLA], "library": [STOCKPILE] },
                }));
                s.end_turn(); // p1's start: Moths forces p2's Vanilla to attack
                assert!(s.events().iter().map(js).any(|event| event["type"] == "attackDeclared"));
                assert!(redirects(&s).is_empty());
                s.expect_in_zone(JORO, "hand");
            }

            #[test]
            fn an_all_effect_targets_nothing_big_felinors_sweep_draws_no_joro() {
                let mut s = scenario(json!({
                    "active": "p2",
                    "p1": { "hand": [JORO, STOCKPILE], "field": [VANILLA] },
                    "p2": { "hand": [BIG_FELINOR, STOCKPILE] },
                }));
                s.play(BIG_FELINOR, json!({}));
                assert!(redirects(&s).is_empty());
                s.expect_in_zone(JORO, "hand");
                s.expect_in_zone(VANILLA, "graveyard");
            }

            #[test]
            fn your_own_spells_never_set_it_off() {
                let mut s = scenario(json!({
                    "p1": { "hand": [JORO, ECLIPSE, STOCKPILE], "field": [MENACE] },
                    "p2": { "hand": [STOCKPILE] },
                }));
                let menace = s.card(MENACE).id.clone();
                s.play(ECLIPSE, json!({ "targets": [{ "pick": "instance", "instanceId": menace }] }));
                assert!(redirects(&s).is_empty());
                s.expect_in_zone(JORO, "hand");
                s.expect_stats(MENACE, json!({ "health": 6 }));
            }

            #[test]
            fn r97_r177_the_opponents_view_and_legal_actions_carry_no_sign_of_joro_in_your_hand() {
                crate::register_all();
                let with_joro = under_attack(json!({ "myHand": [JORO, STOCKPILE] }));
                let with_vanilla = under_attack(json!({ "myHand": [VANILLA, STOCKPILE] }));
                assert_eq!(with_joro.view(PlayerId::P2), with_vanilla.view(PlayerId::P2));
                assert_eq!(
                    legal_actions(with_joro.state(), PlayerId::P2),
                    legal_actions(with_vanilla.state(), PlayerId::P2),
                );
            }

            #[test]
            fn r651_a_spells_prompt_answer_pick_of_your_unit_moves_to_joro_an_echo_repeats_fresh_target() {
                let mut s = scenario(json!({
                    "active": "p2",
                    "p1": { "hand": [JORO, STOCKPILE], "field": [MENACE] },
                    "p2": { "hand": [TWINSPELL, ECLIPSE, STOCKPILE] },
                }));
                let joro = s.card(JORO).id.clone();
                let menace = s.card(MENACE).id.clone();
                s.play(TWINSPELL, json!({}));
                s.activate(TWINSPELL, json!({}));
                s.play(ECLIPSE, json!({ "targets": [{ "pick": "hero", "player": "p1" }] }));
                assert_eq!(js(&s.state().pending)["kind"], "target");
                s.answer(json!([{ "pick": "instance", "instanceId": menace }]));
                let seen: Vec<Value> = redirects(&s).iter().map(|event| json!([event["what"], event["toId"]])).collect();
                assert_eq!(seen, vec![json!(["target", joro])]);
                s.expect_stats(&menace, json!({ "health": 9 }));
            }

            #[test]
            fn a_spell_naming_several_of_your_units_moves_the_first_only() {
                let mut s = scenario(json!({
                    "active": "p2",
                    "p1": { "hand": [JORO, STOCKPILE], "field": [MENACE, SEVEN] },
                    "p2": { "hand": [ECLIPSE, STAB, STOCKPILE], "mana": 10 },
                }));
                let ingredients = json!([js(s.card(ECLIPSE)), js(s.card(STAB))]);
                let mut rng = Rng::new(&s.state().seed, s.state().rng_cursor);
                let mut events = Vec::new();
                let fused = {
                    let mut sink = EngineSink::new(s.state_mut(), &mut events, &mut rng);
                    subsystems::fuse(&mut sink, json_as(json!({ "ingredients": ingredients, "toHand": "p2" })))
                };
                let fused = fused.expect("the crafted two-target Spell").id;
                let menace = s.card(MENACE).id.clone();
                let seven = s.card(SEVEN).id.clone();
                let joro = s.card(JORO).id.clone();
                s.play(
                    &fused,
                    json!({
                        "targets": [
                            { "pick": "instance", "instanceId": menace },
                            { "pick": "instance", "instanceId": seven },
                        ],
                    }),
                );
                let seen: Vec<Value> = redirects(&s).iter().map(|event| json!([event["fromId"], event["toId"]])).collect();
                assert_eq!(seen, vec![json!([menace, joro])]);
            }

            #[test]
            fn r651_a_units_declared_cry_pick_draws_no_joro_speciesists_destroy() {
                let mut s = scenario(json!({
                    "active": "p2",
                    "p1": { "hand": [JORO, STOCKPILE], "field": [MENACE] },
                    "p2": { "hand": [SPECIESIST, STOCKPILE] },
                }));
                let menace = s.card(MENACE).id.clone();
                s.play(SPECIESIST, json!({ "targets": [{ "pick": "instance", "instanceId": menace }] }));
                assert!(redirects(&s).is_empty());
                s.expect_in_zone(JORO, "hand");
                s.expect_in_zone(&menace, "graveyard");
            }

            #[test]
            fn r651_a_units_prompt_pick_draws_no_joro_plague_bringers_placements() {
                let mut s = scenario(json!({
                    "active": "p2",
                    "p1": { "hand": [JORO, STOCKPILE], "field": [MENACE] },
                    "p2": { "hand": [BRINGER, STOCKPILE] },
                }));
                let menace = s.card(MENACE).id.clone();
                s.play(BRINGER, json!({}));
                // R689: one `target` prompt for both placements.
                assert_eq!(js(&s.state().pending)["kind"], "target");
                s.answer(json!([{ "pick": "instance", "instanceId": menace }]));
                assert!(redirects(&s).is_empty());
                s.expect_in_zone(JORO, "hand");
                assert_eq!(s.unit(PlayerId::P1, 1).and_then(|unit| unit.counters.plague), Some(2));
            }

            #[test]
            fn r651_a_spells_placement_prompt_answer_naming_your_unit_moves_to_joro_book_of_plagues_counters() {
                // R689's placement prompt is a Spell's prompt answer: the targeting point (R450).
                let mut s = scenario(json!({
                    "active": "p2",
                    "p1": { "hand": [JORO, STOCKPILE], "field": [MENACE] },
                    "p2": { "hand": [BOOK, STOCKPILE] },
                }));
                let joro = s.card(JORO).id.clone();
                let menace = s.card(MENACE).id.clone();
                s.play(BOOK, json!({ "modes": ["counters"] }));
                assert_eq!(js(&s.state().pending)["kind"], "target");
                s.answer(json!([{ "pick": "instance", "instanceId": menace }]));
                let seen: Vec<Value> = redirects(&s)
                    .iter()
                    .map(|event| json!([event["what"], event["fromId"], event["toId"]]))
                    .collect();
                assert_eq!(seen, vec![json!(["target", menace, joro])]);
                s.expect_in_zone(&joro, "field");
                assert_eq!(s.card(&joro).counters.plague, Some(5));
                assert_eq!(s.card(&menace).counters.plague.unwrap_or(0), 0);
            }

            #[test]
            fn r651_an_activations_pick_draws_no_joro_the_power_to_punishs_damage() {
                let mut s = scenario(json!({
                    "active": "p2",
                    "p1": { "hand": [JORO, STOCKPILE], "field": [MENACE] },
                    "p2": { "hand": [STOCKPILE], "backrow": [PUNISH] },
                }));
                let menace = s.card(MENACE).id.clone();
                s.activate(
                    PUNISH,
                    json!({
                        "modes": ["deal damage"],
                        "targets": [{ "pick": "instance", "instanceId": menace }],
                    }),
                );
                assert!(redirects(&s).is_empty());
                s.expect_in_zone(JORO, "hand");
                assert_eq!(s.stats(&menace).health, 7);
            }

            #[test]
            fn r651_a_traps_firing_draws_no_joro_tesla_answers_the_summon_itself() {
                let mut s = scenario(json!({
                    "active": "p1",
                    "p1": { "hand": [JORO, VANILLA, STOCKPILE] },
                    "p2": { "hand": [STOCKPILE], "backrow": [{ "def": TESLA, "faceUp": false, "lane": 3 }] },
                }));
                let vanilla = s.card(VANILLA).id.clone();
                s.play(VANILLA, json!({}));
                assert!(redirects(&s).is_empty());
                s.expect_in_zone(JORO, "hand");
                s.expect_in_zone(&vanilla, "graveyard");
            }

            #[test]
            fn a_random_pick_targets_nothing_c_42s_random_plague_counters_draw_no_joro() {
                let mut s = scenario(json!({
                    "active": "p2",
                    "p1": { "hand": [JORO, STOCKPILE], "field": [MENACE] },
                    "p2": { "hand": [STOCKPILE], "backrow": [TOXINS] },
                }));
                s.activate(TOXINS, json!({}));
                assert!(redirects(&s).is_empty());
                s.expect_in_zone(JORO, "hand");
                assert_eq!(s.unit(PlayerId::P1, 1).and_then(|unit| unit.counters.plague), Some(1));
            }
        }

        mod radiant {
            use super::*;

            #[test]
            fn r275_indestructible_2_2_it_survives_the_redirected_spell() {
                crate::register_all();
                let mut s = under_attack(json!({ "radiantFace": true }));
                let joro = s.card(JORO).id.clone();
                let vanilla = s.card(VANILLA).id.clone();
                s.play(HIT_JOB, json!({ "targets": [{ "pick": "instance", "instanceId": vanilla }] }));
                assert_eq!(redirects(&s).len(), 1);
                s.expect_in_zone(&joro, "field");
                s.expect_stats(&joro, json!({ "attack": 2, "health": 2, "maxHealth": 2 }));
                assert!(s.stats(&joro).keywords.iter().any(|keyword| js(keyword)["kind"] == "Indestructible"));
                assert_eq!(s.card(&joro).summoned_turn, Some(s.state().turn));
            }

            #[test]
            fn r347_no_taunt_even_in_defense_position() {
                crate::register_all();
                let mut s = under_attack(json!({ "radiantFace": true }));
                let joro = s.card(JORO).id.clone();
                let vanilla = s.card(VANILLA).id.clone();
                s.play(HIT_JOB, json!({ "targets": [{ "pick": "instance", "instanceId": vanilla }] }));
                assert!(!s.stats(&joro).keywords.iter().any(|keyword| js(keyword)["kind"] == "Taunt"));
            }

            #[test]
            fn an_endless_decoy_it_answers_from_the_hand_only_and_once_on_the_field_it_answers_nothing() {
                let mut s = scenario(json!({
                    "active": "p2",
                    "p1": { "hand": [STOCKPILE], "field": [VANILLA, { "def": JORO, "radiant": true }] },
                    "p2": { "hand": [HIT_JOB, STOCKPILE], "field": [SEVEN], "library": [STOCKPILE] },
                }));
                let vanilla = s.card(VANILLA).id.clone();
                s.play(HIT_JOB, json!({ "targets": [{ "pick": "instance", "instanceId": vanilla }] }));
                assert!(redirects(&s).is_empty());
                s.expect_in_zone(&vanilla, "graveyard");
            }
        }
    }

    /// R1081000: a Unit standing in the backrow acts on the field.
    #[test]
    fn r1081000_a_spells_pick_of_your_unit_standing_in_the_backrow_summons_joro() {
        crate::register_all();
        let mut s = under_attack(json!({}));
        let joro = s.card(JORO).id.clone();
        let vanilla = s.card(VANILLA).id.clone();
        crate::stand_in_backrow(&mut s, &vanilla, 1);
        s.play(HIT_JOB, json!({ "targets": [{ "pick": "instance", "instanceId": vanilla }] }));
        let seen: Vec<Value> =
            redirects(&s).iter().map(|event| json!([event["what"], event["fromId"], event["toId"]])).collect();
        assert_eq!(seen, vec![json!(["target", vanilla, joro])]);
        s.expect_in_zone(vanilla.as_str(), "field");
    }

    /// R4990000: a Joro made GIGA in the hand (S+ #100 Plesiosize, S+ #23 GIGA-ify) needs four free
    /// zones; with none, the next interposer with room answers instead.
    mod r4990000_giga {
        use super::*;

        /// Only lane 5 is free, and no GIGA anchors there.
        fn no_fit() -> Value {
            json!([VANILLA, TIMMY, VANILLA, TIMMY])
        }

        fn joros_in_hand(s: &Scenario) -> Vec<String> {
            s.hand(PlayerId::P1)
                .iter()
                .filter(|card| card.def_id == JORO)
                .map(|card| card.id.clone())
                .collect()
        }

        #[test]
        fn r4990000_a_giga_joro_with_no_fitting_anchor_stays_in_hand_and_the_spell_hits_its_target() {
            crate::register_all();
            let mut s = under_attack(json!({ "myField": no_fit() }));
            let joro = s.card(JORO).id.clone();
            crate::give_giga(&mut s, &joro);
            let target = s.unit_at(PlayerId::P1, 1).id;
            s.play(HIT_JOB, json!({ "targets": [{ "pick": "instance", "instanceId": target }] }));
            assert!(redirects(&s).is_empty());
            s.expect_in_zone(&joro, "hand");
            s.expect_in_zone(&target, "graveyard");
        }

        #[test]
        fn r4990000_a_giga_joro_answers_at_the_leftmost_fitting_anchor() {
            crate::register_all();
            let mut s = under_attack(json!({
                "radiantFace": true,
                "myField": [{ "def": VANILLA, "lane": 1 }, { "def": TIMMY, "lane": 3 }],
            }));
            let joro = s.card(JORO).id.clone();
            crate::give_giga(&mut s, &joro);
            let vanilla = s.card(VANILLA).id.clone();
            s.play(HIT_JOB, json!({ "targets": [{ "pick": "instance", "instanceId": vanilla }] }));
            let seen: Vec<Value> =
                redirects(&s).iter().map(|event| json!([event["what"], event["fromId"], event["toId"]])).collect();
            assert_eq!(seen, vec![json!(["target", vanilla, joro])]);
            // Lane 2 is open but lane 3 is not, so lane 4 is the leftmost anchor that fits.
            let placed = s.unit(PlayerId::P1, 4).expect("Joro anchored in lane 4");
            assert_eq!(placed.id, joro);
            assert_eq!(placed.giga, Some(true));
            let summoned = s
                .events()
                .iter()
                .map(js)
                .find(|event| event["type"] == "summoned" && event["instanceId"] == joro)
                .expect("Joro's summoned event");
            assert_eq!(summoned["lane"], 4);
            s.expect_in_zone(&vanilla, "field");
        }

        #[test]
        fn r4990000_a_giga_joro_with_no_fitting_anchor_leaves_the_answer_to_the_next_joro_in_hand() {
            crate::register_all();
            let mut s = under_attack(json!({ "myHand": [JORO, JORO, STOCKPILE], "myField": no_fit() }));
            let held = joros_in_hand(&s);
            let (giga, plain) = (held[0].clone(), held[1].clone());
            crate::give_giga(&mut s, &giga);
            let target = s.unit_at(PlayerId::P1, 1).id;
            s.play(HIT_JOB, json!({ "targets": [{ "pick": "instance", "instanceId": target }] }));
            let seen: Vec<Value> =
                redirects(&s).iter().map(|event| json!([event["what"], event["fromId"], event["toId"]])).collect();
            assert_eq!(seen, vec![json!(["target", target, plain])]);
            s.expect_in_zone(&giga, "hand");
            s.expect_in_zone(&plain, "graveyard");
            s.expect_in_zone(&target, "field");
        }
    }
}
