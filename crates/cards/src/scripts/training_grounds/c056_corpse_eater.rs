//! SPEC §8.11 Training Grounds #56 Legacy: Corpse Eater (R1420, R2194000, R2195003, R2511000, R2511001, R767000, R4423000, R4423001).
//! A copy of Core #89's code (SPEC §8.5, §8 Conventions) with its own data; #4423 patched both (R2195003): a
//! death is read by what the card was on the field as it died (R4423000, `is_unit_death`) and the gain stops
//! at `MULTIPLIED_STAT_CAP` (R4423001); `script_v0_6_9i` keeps the definition's type and no cap (R767000).
//! A hand-zone trigger (§10.3, R68, §6.2, §10.4): it reads the `destroyed` event, not the instance (R78 resets
//! one leaving the field; R89 carries the attack and max health the layers computed at death, R38). A death is
//! field to graveyard (§4.5 step 1); units only, tokens excluded (R11); `def_of` reads transient Fuse defs (R77).
//! Keywords are printed in the catalog, so only the gain doubles.

use jackioh_engine::prelude::*;

pub const ID: &str = "traininggrounds-056";

/// `factor` 1 or 2 is the radiant text (§8 Conventions); `kept` is the v0.6.9l script (R767000, R4423001).
fn feed(factor: i32, kept: bool) -> TriggerDef {
    TriggerDef::new(
        "corpse-eater-feed",
        &[GameEventType::Destroyed],
        move |ctx, event| {
            // `on` already narrows this; the check types the payload.
            let GameEvent::Destroyed {
                def_id,
                attack,
                max_health,
                ..
            } = event
            else {
                return vec![];
            };

            let dead = def_of(Some(&*ctx.state), def_id);
            // A destroyed Field Spell or Trap emits the same event; only units feed it (R4423000).
            let unit = if kept {
                dead.type_ == CardType::Unit
            } else {
                is_unit_death(&*ctx.state, event)
            };
            if !unit {
                return vec![];
            }
            // R11: a unit token never reaches a graveyard.
            if dead.token {
                return vec![];
            }

            // R38, R89: the layers' attack and max health at death. R219: a gain is never a loss, so a unit #46 starved below 0 gives nothing.
            let mut gained_attack = (*attack).max(0) * factor;
            let mut gained_health = (*max_health).max(0) * factor;
            // R4423001: capped at `MULTIPLIED_STAT_CAP`, so an Eater eating another (the doubling R4079000 bounds) stops there; at the cap, no buff.
            if !kept && let Some(eater) = ctx.live_self() {
                let now = unit_view(&*ctx.state, eater);
                let attack = gained_attack.min(MULTIPLIED_STAT_CAP - now.attack).max(0);
                let health = gained_health.min(MULTIPLIED_STAT_CAP - now.max_health).max(0);
                if (attack, health) == (0, 0) && (gained_attack, gained_health) != (0, 0) {
                    return vec![];
                }
                (gained_attack, gained_health) = (attack, health);
            }
            vec![buff(json_as(json!({
                "target": { "of": "self" },
                "attack": gained_attack,
                "health": gained_health,
            })))]
        },
    )
}

pub fn script() -> CardScripts {
    eater(false)
}

/// R767000: v0.6.9i and before, reading a death by the definition (R4423000); `KEPT_SCRIPTS` folds those replays under it.
pub fn script_v0_6_9i() -> CardScripts {
    eater(true)
}

fn eater(kept: bool) -> CardScripts {
    let base = Script {
        hand_triggers: vec![feed(1, kept)],
        ..Script::default()
    };
    let radiant = Script {
        hand_triggers: vec![feed(2, kept)],
        ..Script::default()
    };
    CardScripts { base, radiant }
}

#[cfg(test)]
mod tests {
    use super::*;
    use jackioh_engine::testkit::*;

    use crate::scenario;

    const P1: PlayerId = PlayerId::P1;
    const P2: PlayerId = PlayerId::P2;

    const EATER: &str = "traininggrounds-056"; // Legacy: Corpse Eater: changed in issue #3136

    // Inert fixtures: each unit has a Cry and nothing else, and `field` setup never fires one.
    const GARY: &str = "core-004"; // Gary the Gambler
    const FELINORS: &str = "core-012"; // Duplicating Felinors
    const RENO: &str = "core-053"; // Reno
    const STRAAZA: &str = "core-054"; // Straaza
    const FELINOR_TOKEN: &str = "core-t-felinor"; // Felinor Token: unit token (§7)
    const SUPPRESSIVE_AURA: &str = "core-046"; // Suppressive Aura: shrinks enemy units

    // §2.5: one always-playable card per hand keeps a scenario on the turn it started on.
    const FILLER: &str = "core-005";

    const SEED: &str = "eater-89";

    use crate::js;

    use crate::matches_object;

    fn count_of(s: &Scenario, type_: GameEventType) -> usize {
        s.events()
            .iter()
            .filter(|event| event.event_type() == type_)
            .count()
    }

    fn kinds(keywords: &[Keyword]) -> Vec<KeywordKind> {
        keywords.iter().map(|keyword| keyword.kind()).collect()
    }

    mod n89_corpse_eater_base {
        use super::*;

        #[test]
        fn r89_in_hand_it_gains_an_ally_unit_s_attack_and_max_health_when_it_dies() {
            let mut s = scenario(json!({
                "seed": SEED,
                "active": "p2",
                "p1": { "hand": [EATER, FILLER], "field": [{ "def": GARY, "lane": 1 }] },
                "p2": { "hand": [FILLER], "field": [{ "def": FELINORS, "lane": 1 }] },
            }));

            s.expect_stats(EATER, json!({ "attack": 5, "maxHealth": 5 }));
            s.attack(FELINORS, GARY);

            s.expect_stats(EATER, json!({ "attack": 6, "maxHealth": 6 }));
            assert_eq!(s.card(EATER).zone.z(), ZoneName::Hand);
            s.expect_events(json!(["destroyed", "buffed"]));
        }

        #[test]
        fn on_either_side_an_enemy_unit_dying_feeds_it_too() {
            let mut s = scenario(json!({
                "seed": SEED,
                "p1": { "hand": [EATER, FILLER], "field": [{ "def": FELINORS, "lane": 1 }] },
                "p2": { "hand": [FILLER], "field": [{ "def": GARY, "lane": 1 }] },
            }));

            s.attack(FELINORS, GARY);

            s.expect_stats(EATER, json!({ "attack": 6, "maxHealth": 6 }));
        }

        #[test]
        fn r38_counts_the_dying_unit_s_current_attack_and_max_health_not_its_remaining_health() {
            let mut s = scenario(json!({
                "seed": SEED,
                "active": "p2",
                // Reno is 4/6 on 5 damage: health 1, max health 6.
                "p1": { "hand": [EATER, FILLER], "field": [{ "def": RENO, "damage": 5, "lane": 1 }] },
                "p2": { "hand": [FILLER], "field": [{ "def": STRAAZA, "lane": 1 }] },
            }));
            s.expect_stats(RENO, json!({ "attack": 4, "health": 1, "maxHealth": 6 }));

            s.attack(STRAAZA, RENO);

            // 5/5 + 4/6; current health would make 9/6.
            s.expect_stats(EATER, json!({ "attack": 9, "maxHealth": 11 }));
        }

        #[test]
        fn r89_counts_the_layers_numbers_two_deaths_in_one_state_check_both_feed_it() {
            let mut s = scenario(json!({
                "seed": SEED,
                "active": "p2",
                "p1": { "hand": [EATER, FILLER], "field": [{ "def": GARY, "lane": 1 }] },
                "p2": { "hand": [FILLER], "field": [{ "def": GARY, "lane": 1 }] },
            }));

            let attacker = s.unit(P2, 1).expect("p2's Gary");
            let defender = s.unit(P1, 1).expect("p1's Gary");
            s.attack(&attacker, &defender);

            s.expect_stats(EATER, json!({ "attack": 7, "maxHealth": 7 }));
        }

        #[test]
        fn r11_a_unit_token_never_reaches_a_graveyard_so_it_never_feeds_the_eater() {
            let mut s = scenario(json!({
                "seed": SEED,
                "active": "p2",
                "p1": { "hand": [EATER, FILLER], "field": [{ "def": FELINOR_TOKEN, "lane": 1 }] },
                "p2": { "hand": [FILLER], "field": [{ "def": FELINORS, "lane": 1 }] },
            }));
            let token = s.card(FELINOR_TOKEN).clone();

            s.attack(FELINORS, &token);

            s.expect_in_zone(&token, "gone");
            s.expect_stats(EATER, json!({ "attack": 5, "maxHealth": 5 }));
            assert_eq!(count_of(&s, GameEventType::Buffed), 0);
        }

        #[test]
        fn s8_5_a_card_reaching_a_graveyard_from_a_hand_never_died_so_a_burn_does_not_count_r4() {
            let mut s = scenario(json!({
                "seed": SEED,
                // HAND_CAP is 10: the hand is already full, so the draw below is burned (§2.4, R4).
                "p1": {
                    "hand": [EATER, FILLER, FILLER, FILLER, FILLER, FILLER, FILLER, FILLER, FILLER, FILLER],
                    "library": [GARY],
                },
                "p2": { "hand": [FILLER] },
            }));

            s.start_turn();

            s.expect_events(json!(["drawn", "burned"]));
            assert_eq!(count_of(&s, GameEventType::Destroyed), 0);
            s.expect_stats(EATER, json!({ "attack": 5, "maxHealth": 5 }));
        }

        #[test]
        fn stops_once_it_is_on_the_field_the_hand_trigger_is_not_registered_from_a_unit_zone_s10_3() {
            let mut s = scenario(json!({
                "seed": SEED,
                "p1": { "hand": [EATER, FILLER], "field": [{ "def": STRAAZA, "lane": 2 }] },
                "p2": { "hand": [FILLER], "field": [{ "def": GARY, "lane": 1 }] },
            }));

            s.play(EATER, json!({}));
            s.expect_in_zone(EATER, "field");

            s.attack(STRAAZA, GARY);

            s.expect_stats(EATER, json!({ "attack": 5, "maxHealth": 5 }));
        }

        #[test]
        fn r78_the_gain_travels_from_hand_onto_the_field_buffs_are_layer_4_on_the_instance() {
            let mut s = scenario(json!({
                "seed": SEED,
                "active": "p2",
                "p1": { "hand": [EATER, FILLER], "field": [{ "def": GARY, "lane": 1 }] },
                "p2": { "hand": [FILLER], "field": [{ "def": FELINORS, "lane": 2 }] },
            }));

            s.attack(FELINORS, GARY);
            s.expect_stats(EATER, json!({ "attack": 6, "maxHealth": 6 }));

            // Entering the field resets nothing (R78 resets leaving), so it arrives fattened.
            s.end_turn();
            s.play(EATER, json!({}));

            s.expect_in_zone(EATER, "field");
            s.expect_stats(EATER, json!({ "attack": 6, "maxHealth": 6 }));
        }

        #[test]
        fn issue_3136_it_is_a_5_5_with_no_keyword_so_it_cannot_attack_the_turn_it_enters() {
            let mut s = scenario(json!({
                "seed": SEED,
                "p1": { "hand": [EATER, FILLER] },
                "p2": { "hand": [FILLER], "field": [{ "def": GARY, "lane": 1 }] },
            }));

            s.play(EATER, json!({}));

            s.expect_stats(EATER, json!({ "attack": 5, "health": 5, "maxHealth": 5 }));
            assert!(kinds(&s.stats(EATER).keywords).is_empty());
            s.expect_refused(|s| s.attack(EATER, GARY));
            s.expect_refused(|s| s.attack(EATER, "hero"));
        }
    }

    mod n89_corpse_eater_radiant {
        use super::*;

        #[test]
        fn gains_double_the_radiant_10_10_takes_twice_the_dying_unit_s_attack_and_max_health() {
            let mut s = scenario(json!({
                "seed": SEED,
                "active": "p2",
                "p1": { "hand": [{ "def": EATER, "radiant": true }, FILLER], "field": [{ "def": GARY, "lane": 1 }] },
                "p2": { "hand": [FILLER], "field": [{ "def": FELINORS, "lane": 1 }] },
            }));

            s.expect_stats(EATER, json!({ "attack": 10, "maxHealth": 10 }));
            s.attack(FELINORS, GARY);

            // 10/10 + 2 × 1/1.
            s.expect_stats(EATER, json!({ "attack": 12, "maxHealth": 12 }));
        }

        #[test]
        fn r38_doubles_the_current_attack_and_max_health_from_either_side() {
            let mut s = scenario(json!({
                "seed": SEED,
                "active": "p2",
                "p1": {
                    "hand": [{ "def": EATER, "radiant": true }, FILLER],
                    "field": [{ "def": RENO, "damage": 5, "lane": 1 }],
                },
                "p2": { "hand": [FILLER], "field": [{ "def": STRAAZA, "lane": 1 }] },
            }));

            s.attack(STRAAZA, RENO);

            // 10/10 + 2 × 4/6.
            s.expect_stats(EATER, json!({ "attack": 18, "maxHealth": 22 }));
        }

        #[test]
        fn r11_the_radiant_face_excludes_tokens_too() {
            let mut s = scenario(json!({
                "seed": SEED,
                "active": "p2",
                "p1": {
                    "hand": [{ "def": EATER, "radiant": true }, FILLER],
                    "field": [{ "def": FELINOR_TOKEN, "lane": 1 }],
                },
                "p2": { "hand": [FILLER], "field": [{ "def": FELINORS, "lane": 1 }] },
            }));
            let token = s.card(FELINOR_TOKEN).clone();

            s.attack(FELINORS, &token);

            s.expect_in_zone(&token, "gone");
            s.expect_stats(EATER, json!({ "attack": 10, "maxHealth": 10 }));
        }

        #[test]
        fn issue_3136_it_is_a_10_10_with_rush_so_it_attacks_a_unit_the_turn_it_enters_never_the_hero() {
            let mut s = scenario(json!({
                "seed": SEED,
                "p1": { "hand": [{ "def": EATER, "radiant": true }, FILLER] },
                "p2": { "hand": [FILLER], "field": [{ "def": GARY, "lane": 1 }] },
            }));

            s.play(EATER, json!({}));

            s.expect_stats(EATER, json!({ "attack": 10, "health": 10, "maxHealth": 10 }));
            assert_eq!(kinds(&s.stats(EATER).keywords), vec![KeywordKind::Rush]);
            s.expect_refused(|s| s.attack(EATER, "hero"));
            s.attack(EATER, GARY);
            s.expect_in_zone(GARY, "graveyard");
        }

        #[test]
        fn stops_once_on_the_field_and_its_printed_rush_is_the_catalog_s_not_a_grant() {
            let mut s = scenario(json!({
                "seed": SEED,
                "p1": { "hand": [{ "def": EATER, "radiant": true }, FILLER], "field": [{ "def": STRAAZA, "lane": 2 }] },
                "p2": { "hand": [FILLER], "field": [{ "def": GARY, "lane": 1 }] },
            }));

            s.play(EATER, json!({}));
            assert_eq!(kinds(&s.stats(EATER).keywords), vec![KeywordKind::Rush]);
            assert!(s.card(EATER).granted_keywords.is_empty());

            s.attack(STRAAZA, GARY);

            s.expect_stats(EATER, json!({ "attack": 10, "maxHealth": 10 }));
        }
    }

    /// R4423000: a death feeds it by what the card was on the field as it died.
    mod n56_corpse_eater_r4423000 {
        use super::*;

        const MAGIC_JAMMED: &str = "core-036";
        const HIT_JOB: &str = "core-016";

        /// p1 sets a Cloaked Toe Cracker face-down and Magic Jammed destroys it before it reveals; the set card's id.
        fn jammed(radiant: bool) -> (Scenario, String) {
            let mut s = scenario(json!({
                "seed": SEED,
                "p1": {
                    "hand": [{ "def": EATER, "radiant": radiant }, crate::CLOAKED_UNIT, MAGIC_JAMMED, FILLER],
                    "mana": 10,
                },
                "p2": { "hand": [FILLER] },
            }));
            let set = crate::set_cloaked(&mut s, P1, crate::CLOAKED_UNIT, 2);
            s.play(MAGIC_JAMMED, json!({ "targets": pick::id(&set) }));
            (s, set)
        }

        /// p1's set Catnip (a 5/5 Animated Field Trap) animates and p2's Hit Job kills it in its unit zone; Catnip's id.
        fn hit(radiant: bool) -> (Scenario, String) {
            let mut s = scenario(json!({
                "seed": SEED,
                "active": "p2",
                "p1": {
                    "hand": [{ "def": EATER, "radiant": radiant }, FILLER],
                    "backrow": [{ "def": crate::ANIMATED_TRAP, "faceUp": false, "lane": 2 }],
                },
                "p2": { "hand": [FILLER, HIT_JOB, FILLER], "mana": 10 },
            }));
            s.play(FILLER, json!({}));
            let catnip = s.card(crate::ANIMATED_TRAP).id.clone();
            assert!(s.unit(P1, 2).is_some_and(|unit| unit.id == catnip), "Catnip animated");
            s.play(HIT_JOB, json!({ "targets": pick::id(&catnip) }));
            (s, catnip)
        }

        #[test]
        fn r4423000_a_set_cloaked_unit_destroyed_before_it_reveals_is_no_unit_death_for_it() {
            for (radiant, printed) in [(false, 5), (true, 10)] {
                let (mut s, set) = jammed(radiant);
                assert_eq!(crate::died_as_of(&s, &set), Some(CardType::FieldTrap));
                s.expect_stats(EATER, json!({ "attack": printed, "maxHealth": printed }));
                assert_eq!(count_of(&s, GameEventType::Buffed), 0);
            }
        }

        #[test]
        fn r4423000_an_animated_field_trap_killed_in_a_unit_zone_is_a_unit_death_for_it() {
            for (radiant, printed, factor) in [(false, 5, 1), (true, 10, 2)] {
                let (mut s, catnip) = hit(radiant);
                assert_eq!(crate::died_as_of(&s, &catnip), Some(CardType::Unit));
                // Catnip died a 5/5.
                let fed = printed + 5 * factor;
                s.expect_stats(EATER, json!({ "attack": fed, "maxHealth": fed }));
            }
        }

        /// R767000: v0.6.9l and before fed it on the set card's death, by the definition's type.
        #[test]
        fn r767000_the_script_kept_for_v0_6_9i_counts_a_set_cloaked_unit_s_death() {
            crate::under_kept(ID, script_v0_6_9i(), || {
                let (mut s, set) = jammed(false);
                let (attack, max_health) = s
                    .events()
                    .iter()
                    .find_map(|event| match event {
                        GameEvent::Destroyed {
                            instance_id,
                            attack,
                            max_health,
                            ..
                        } if *instance_id == set => Some((*attack, *max_health)),
                        _ => None,
                    })
                    .expect("the set card's destroyed");
                assert!(attack > 0 && max_health > 0, "{attack}/{max_health}");
                s.expect_stats(EATER, json!({ "attack": 5 + attack, "maxHealth": 5 + max_health }));
            });
        }
    }

    /// R4423001: capped at `MULTIPLIED_STAT_CAP`, as the Core card (R2195003).
    mod n56_corpse_eater_r4423001 {
        use super::*;

        const HIT_JOB: &str = "core-016";
        const BIG: &str = "stand-in (1) 600/600";

        /// p2's two Hit Jobs kill p1's two 600/600 Units; the Buffs of each death.
        fn two_deaths(radiant: bool) -> (Scenario, [usize; 2]) {
            let mut s = scenario(json!({
                "seed": SEED,
                "active": "p2",
                "p1": {
                    "hand": [{ "def": EATER, "radiant": radiant }, FILLER],
                    "field": [{ "def": BIG, "lane": 1 }, { "def": BIG, "lane": 2 }],
                },
                "p2": { "hand": [HIT_JOB, HIT_JOB, FILLER], "mana": 10 },
            }));
            let mut buffs = [0; 2];
            for (lane, buffed) in [1, 2].into_iter().zip(&mut buffs) {
                let big = s.unit_at(P1, lane).id.clone();
                s.play(HIT_JOB, json!({ "targets": pick::id(&big) }));
                *buffed = s.last_events_of(GameEventType::Buffed).len();
            }
            (s, buffs)
        }

        #[test]
        fn r4423001_legacy_corpse_eater_s_gain_stops_at_the_multiplied_stat_cap() {
            // Base 5/5 takes 600/600 then the 394/394 below the cap; Radiant 10/10 takes the 989/989 left of 1200/1200, then nothing.
            for (radiant, buffs) in [(false, [1, 1]), (true, [1, 0])] {
                let (mut s, buffed) = two_deaths(radiant);
                assert_eq!(buffed, buffs, "radiant {radiant}");
                s.expect_stats(
                    EATER,
                    json!({ "attack": MULTIPLIED_STAT_CAP, "maxHealth": MULTIPLIED_STAT_CAP }),
                );
            }
        }

        /// R767000: v0.6.9l and before had no cap.
        #[test]
        fn r767000_the_script_kept_for_v0_6_9i_gains_past_the_cap() {
            crate::under_kept(ID, script_v0_6_9i(), || {
                let (mut s, _) = two_deaths(true);
                s.expect_stats(EATER, json!({ "attack": 2410, "maxHealth": 2410 }));
            });
        }
    }

    mod n89_corpse_eater_r219 {
        use super::*;

        #[test]
        fn r219_corpse_eater_gains_nothing_from_a_unit_suppressive_aura_starved_below_0_max_health_r38_s10_4()
        {
            let mut g = scenario(json!({
                "p1": { "hand": [EATER, SUPPRESSIVE_AURA, FILLER] },
                "p2": { "hand": [FILLER], "field": [{ "def": GARY, "lane": 1 }] }, // 1/1
            }));
            let eater = g
                .hand(Some(P1))
                .into_iter()
                .find(|card| card.def_id == EATER)
                .expect("Corpse Eater in hand");

            g.play(SUPPRESSIVE_AURA, json!({ "embiggen": true })); // paid 4, −2/−2: Gary is −1/−1 and dies at the state check (§4.5)
            g.expect_in_zone(GARY, "graveyard");
            let died = g
                .events()
                .iter()
                .find(|event| matches!(event, GameEvent::Destroyed { .. }))
                .cloned();
            assert!(matches_object(
                &js(&died),
                &json!({ "attack": 0, "maxHealth": -1 })
            ));

            // No attack or max health to give: no shrink by the aura's -1.
            assert_eq!(js(&g.card(&eater).buffs), json!({ "attack": 0, "health": 0 }));
        }
    }

    /// R2195003, R3139004: its own copy: core-089 has Brittle since #3139, this card none.
    #[test]
    fn r2195003_the_legacy_card_is_its_own_copy_and_no_longer_plays_as_core_089() {
        crate::register_all();
        for radiant in [false, true] {
            let keywords = |id: &str| {
                let mut s = scenario(json!({ "p1": { "hand": [{ "def": id, "radiant": radiant }] } }));
                s.play(id, json!({ "zone": 1 }));
                s.stats(id)
                    .keywords
                    .iter()
                    .map(|keyword| keyword.kind())
                    .collect::<Vec<_>>()
            };
            assert!(
                keywords("core-089").contains(&KeywordKind::Brittle),
                "radiant {radiant}"
            );
            assert!(
                !keywords(super::ID).contains(&KeywordKind::Brittle),
                "radiant {radiant}"
            );
        }
    }
}
