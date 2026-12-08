//! #22 Carnivorous Cube (SPEC §8.2, R41, R57, R64, R81, R428).
//! The Radiant cell restates the Death clause only (§8). The Cry sacrifices the chosen unit (§6.3, past
//! Indestructible) and remembers it under `EATEN`; Death summons copies of it.

use jackioh_engine::prelude::*;

pub const ID: &str = "core-022";

/// Plain JSON, so it survives a replay round-trip (§9.3, §10.1).
#[derive(Clone, Debug)]
struct Eaten {
    def_id: String,
    /// R41, R57.
    radiant: bool,
    /// R41, R57: a token's §7 stats.
    stats_override: Option<AttackHealth>,
    /// §7: a Bread Token's Armor X, the same X as its X/X.
    armor_override: Option<i32>,
}

impl Eaten {
    /// `{ defId, radiant, statsOverride?, armorOverride? }`.
    fn to_json(&self) -> Value {
        let mut value = json!({ "defId": self.def_id, "radiant": self.radiant });
        if let Some(stats) = self.stats_override {
            value["statsOverride"] = json!({ "attack": stats.attack, "health": stats.health });
        }
        if let Some(armor) = self.armor_override {
            value["armorOverride"] = json!(armor);
        }
        value
    }
}

const EATEN: &str = "eaten";

/// R81: a `tribute` pick in the `play` action; R428: the unit row only. `min: 1` is R41's "must eat if
/// able", R90 the "if able". No `amount`, which `playChoices.tributeCostOf` would read as §6.3's Tribute
/// cost and refuse a play the board cannot pay.
fn targets() -> Vec<TargetDecl> {
    vec![TargetDecl::tribute(
        1,
        1,
        json!({ "side": "ally", "of": ["unit"], "excludeSelf": true }),
    )]
}

/// Read as the engine aims every chosen target (`instanceOf`): on the stay the play chose it on (R174),
/// on the field (§3.2, R13). Cube + Cube naming one Reborn unit eats it once; a buried meal is none (R41).
fn meal_of(ctx: &EffectContext<'_>) -> Option<Eaten> {
    let selection = ctx.targets.first()?;
    if !matches!(selection, Selection::Instance { .. }) {
        return None;
    }

    let card = instance_of(ctx, &TargetSpec::Chosen { index: None })?;
    // R428: a Unit in a unit zone, or standing in the backrow (R1081000); never a backrow card.
    if !in_units_row_or_standing(&*ctx.state, &card) {
        return None;
    }
    // Ally only; R41's "cannot eat itself".
    if card.controller != ctx.controller {
        return None;
    }
    if ctx.self_.as_ref().is_some_and(|self_| card.id == self_.id) {
        return None;
    }

    Some(Eaten {
        def_id: card.def_id.clone(),
        radiant: card.radiant,
        stats_override: card.stats_override,
        armor_override: card.armor_override,
    })
}

fn eaten_of(ctx: &EffectContext<'_>) -> Option<Eaten> {
    // On a fused card, this ingredient's own meal (R102).
    eaten_in(&recalled(ctx, EATEN)?)
}

fn eaten_in(stored: &Value) -> Option<Eaten> {
    let value = stored.as_object()?;
    let def_id = value.get("defId").and_then(Value::as_str)?.to_string();
    Some(Eaten {
        def_id,
        radiant: value.get("radiant").and_then(Value::as_bool) == Some(true),
        stats_override: value
            .get("statsOverride")
            .and_then(|stats| serde_json::from_value::<AttackHealth>(stats.clone()).ok()),
        armor_override: value
            .get("armorOverride")
            .and_then(Value::as_i64)
            .map(|armor| armor as i32),
    })
}

/// R57's flags, §7 stats and Armor.
fn copy_args(eaten: &Eaten) -> Value {
    let mut args = json!({ "defId": eaten.def_id, "radiant": eaten.radiant });
    if let Some(stats) = eaten.stats_override {
        args["statsOverride"] = json!({ "attack": stats.attack, "health": stats.health });
    }
    if let Some(armor) = eaten.armor_override {
        args["armorOverride"] = json!(armor);
    }
    args
}

const REMEMBER_IT: &str = "remember it";

/// R2476000: the meal's name ("Radiant " before a Radiant one), or the dash before it has eaten (R41);
/// on the field only, as a Cube elsewhere remembers nothing (R78). A fused ingredient reads its own
/// (R102). The meal was eaten in public.
fn preview() -> PreviewHook {
    condition_hook(|ctx: ConditionContext<'_>| -> Vec<PreviewValue> {
        if ctx.zone != ConditionZone::Field {
            return vec![];
        }
        let meal = ctx.self_.memory.get(EATEN).and_then(eaten_in);
        vec![card_preview(
            ctx.state,
            REMEMBER_IT,
            meal.as_ref().map(|meal| (meal.def_id.as_str(), meal.radiant)),
        )]
    })
}

/// R64 places it.
fn copy_of(eaten: &Eaten) -> Effect {
    summon(json_as(copy_args(eaten)))
}

/// Remember, then eat: the effects apply in order, so the read happens first.
fn cry() -> Hook {
    hook(|ctx| {
        let Some(meal) = meal_of(ctx) else {
            return vec![]; // R41: the Cry fizzles
        };
        vec![
            remember(json_as(json!({ "key": EATEN, "value": meal.to_json() }))),
            sacrifice(json_as(json!({ "target": { "of": "chosen" } }))),
        ]
    })
}

pub fn script() -> CardScripts {
    let base = Script {
        targets: targets(),
        cry: Some(cry()),
        preview: Some(preview()),
        death: Some(hook(|ctx| {
            let Some(eaten) = eaten_of(ctx) else {
                return vec![]; // R41: nothing eaten
            };
            // R386.
            (0..param(&*ctx, "copies")).map(|_| copy_of(&eaten)).collect()
        })),
        ..Script::default()
    };

    let radiant = Script {
        targets: targets(),
        cry: Some(cry()),
        preview: Some(preview()),
        death: Some(hook(|ctx| {
            let Some(eaten) = eaten_of(ctx) else {
                return vec![];
            };
            // R64: "fill your board" summons into every empty unit zone (R1136000) left to right.
            if def_of(Some(&*ctx.state), &eaten.def_id).type_ == CardType::Unit {
                return vec![fill_board(json_as(copy_args(&eaten)))];
            }
            // A meal that stood in a unit zone without being a Unit card (a Field Spell or Trap animated, B3.1,
            // R383) is copied as its own card: `fillBoard` makes Units only, so one laneless `summon` per unit zone,
            // each placed where its type goes (R64), the rest fizzling.
            (0..UNIT_ZONES).map(|_| copy_of(&eaten)).collect()
        })),
        ..Script::default()
    };

    CardScripts { base, radiant }
}

// HARNESS GAP: `FieldSetup` has no `statsOverride`, so the one fixture that needs it sets it itself.
#[cfg(test)]
mod tests {
    use super::script;
    use crate::def_ids;
    use jackioh_engine::testkit::*;

    use crate::scenario;

    const P1: PlayerId = PlayerId::P1;

    const CUBE: &str = "core-022"; // Carnivorous Cube
    const TIMMY: &str = "core-011"; // Tempo Timmy
    const MANA_WELL: &str = "core-006"; // Mana Well: a backrow permanent
    const HITTER: &str = "stand-in (4) 7/7 Armor 7 R14/14 Armor 7, Reborn";
    const SPECIESIST: &str = "core-002"; // Speciesist: the fixture's second hit on the radiant Cube
    const FILLER: &str = "core-005"; // Stockpile
    const TESLA: &str = "classic-005"; // Tesla: a Field Trap that animates once it fires (R383)
    const SUMMONED: &str = "stand-in (1) 1/1";

    fn row(s: &Scenario, player: PlayerId) -> Vec<Option<String>> {
        (1..=5)
            .map(|lane| s.unit(player, lane).map(|card| card.def_id.clone()))
            .collect()
    }

    fn backrow(s: &Scenario, player: PlayerId) -> Vec<Option<String>> {
        (1..=5)
            .map(|lane| s.backrow(player, lane).map(|card| card.def_id.clone()))
            .collect()
    }

    fn lanes(ids: [Option<&str>; 5]) -> Vec<Option<String>> {
        ids.iter().map(|id| id.map(str::to_string)).collect()
    }

    use crate::matches_object;

    #[test]
    fn issue_3136_costs_2_and_enters_as_a_2_4_radiant_a_4_8() {
        for (radiant, attack, health) in [(false, 2, 4), (true, 4, 8)] {
            let mut s = scenario(json!({
                "p1": { "hand": [{ "def": CUBE, "radiant": radiant }, FILLER], "field": [TIMMY] },
                "p2": { "hand": [FILLER] },
            }));
            let meal = s.card(TIMMY).id.clone();
            let play = json!({ "targets": [{ "pick": "instance", "instanceId": meal }] });
            crate::expect_costs(&mut s, CUBE, 2, play.clone());
            s.state_mut().players.p1.mana.current = 2;
            s.play(CUBE, play);
            s.expect_stats(CUBE, json!({ "attack": attack, "health": health, "maxHealth": health }));
        }
    }

    mod n22_carnivorous_cube {
        use super::*;

        #[test]
        fn r81_the_meal_is_a_declared_play_time_choice_that_excludes_the_cube_itself() {
            let scripts = script();
            let base = &scripts.base;
            assert_eq!(base.targets.len(), 1);
            let decl = &base.targets[0];
            assert_eq!(decl.kind, PromptKind::Tribute);
            assert_eq!(decl.min, 1);
            assert_eq!(decl.max, 1);
            let filter = decl.filter.as_ref().expect("the meal's filter");
            assert_eq!(filter.side, Some(FilterSide::Ally));
            // R41, R428.
            assert_eq!(filter.exclude_self, Some(true));
            assert_eq!(filter.of, Some(vec![FilterOf::Unit]));
            // §6.3: a Sacrifice the script performs, not a Tribute cost (see `targets`).
            assert!(decl.amount.is_none());
            assert_eq!(scripts.radiant.targets, base.targets);
        }

        mod base {
            use super::*;

            #[test]
            fn r81_cry_sacrifices_the_chosen_permanent_with_no_prompt() {
                let mut s = scenario(json!({
                    "seed": "cube-eat",
                    "p1": { "hand": [CUBE, FILLER], "field": [TIMMY] },
                    "p2": { "hand": [FILLER] },
                }));
                let meal = s.card(TIMMY).clone();
                s.play(CUBE, json!({ "targets": [{ "pick": "instance", "instanceId": meal.id }] }));

                // R81: a declared choice never pauses resolution.
                assert!(s.state().pending.is_none());
                assert_eq!(row(&s, P1), lanes([None, Some(CUBE), None, None, None]));
                s.expect_in_zone(&meal, "graveyard");
                s.expect_events(json!(["cardPlayed", "destroyed", "enteredGraveyard"]));
            }

            #[test]
            fn r41_r57_r64_death_summons_2_copies_of_the_remembered_card() {
                let mut s = scenario(json!({
                    "seed": "cube-death",
                    "p1": { "hand": [CUBE, FILLER], "field": [TIMMY] },
                    "p2": { "hand": [FILLER], "field": [HITTER] },
                }));
                let timmy = s.card(TIMMY).id.clone();
                s.play(CUBE, json!({ "targets": [{ "pick": "instance", "instanceId": timmy }] }));
                let cube = s.card(CUBE).clone();

                s.end_turn();
                s.attack(HITTER, &cube); // 7 through a 2/4.

                s.expect_in_zone(&cube, "graveyard");
                // R64: laneless summons take the leftmost free zones.
                assert_eq!(row(&s, P1), lanes([Some(TIMMY), Some(TIMMY), None, None, None]));
                let copy = s.unit(P1, 1).expect("expected a copy in lane 1");
                // R57: a copy is a fresh card at full health, not the corpse.
                s.expect_stats(&copy, json!({ "attack": 3, "maxHealth": 3, "health": 3 }));
                assert!(!copy.radiant);
            }

            #[test]
            fn r386_an_upgrade_summons_3_copies_and_a_degrade_1() {
                for (upgrade, copies) in [(true, 3), (false, 1)] {
                    let mut s = scenario(json!({
                        "seed": "cube-death",
                        "p1": { "hand": [CUBE, FILLER], "field": [TIMMY] },
                        "p2": { "hand": [FILLER], "field": [HITTER] },
                    }));
                    let timmy = s.card(TIMMY).id.clone();
                    s.play(CUBE, json!({ "targets": [{ "pick": "instance", "instanceId": timmy }] }));
                    let cube = s.card(CUBE).clone();
                    let moved = if upgrade {
                        crate::upgrade_number(&mut s, CUBE, "copies")
                    } else {
                        crate::degrade_number(&mut s, CUBE, "copies")
                    };
                    assert_eq!(moved, copies);

                    s.end_turn();
                    s.attack(HITTER, &cube);

                    let made = row(&s, P1).iter().filter(|lane| lane.as_deref() == Some(TIMMY)).count();
                    assert_eq!(made, copies as usize);
                }
            }

            #[test]
            fn r428_a_backrow_permanent_is_no_meal_naming_one_refuses_the_play() {
                let mut s = scenario(json!({
                    "seed": "cube-backrow",
                    "p1": { "hand": [CUBE, FILLER], "backrow": [MANA_WELL], "field": [TIMMY] },
                    "p2": { "hand": [FILLER] },
                }));

                let well = s.card(MANA_WELL).id.clone();
                s.expect_refused(|s| s.play(CUBE, json!({ "targets": [{ "pick": "instance", "instanceId": well }] })));
                s.expect_in_zone(CUBE, "hand");
                assert_eq!(backrow(&s, P1), lanes([Some(MANA_WELL), None, None, None, None]));
            }

            #[test]
            fn r428_with_only_a_backrow_permanent_beside_it_the_cube_has_nothing_to_eat_the_cry_fizzles_and_death_does_nothing() {
                let mut s = scenario(json!({
                    "seed": "cube-backrow-only",
                    "p1": { "hand": [CUBE, FILLER], "backrow": [MANA_WELL] },
                    "p2": { "hand": [FILLER], "field": [HITTER] },
                }));
                s.play(CUBE, json!({}));
                let cube = s.card(CUBE).clone();

                assert_eq!(backrow(&s, P1), lanes([Some(MANA_WELL), None, None, None, None]));
                assert!(s.card(CUBE).memory.is_empty());

                s.end_turn();
                s.attack(HITTER, &cube);

                s.expect_in_zone(&cube, "graveyard");
                assert_eq!(row(&s, P1), lanes([None, None, None, None, None]));
                assert_eq!(backrow(&s, P1), lanes([Some(MANA_WELL), None, None, None, None]));
            }

            #[test]
            fn r41_r57_copies_keep_the_eaten_card_s_radiant_flag_and_stats_override() {
                let mut s = scenario(json!({
                    "seed": "cube-stats",
                    "p1": { "hand": [CUBE, FILLER], "field": [{ "def": TIMMY, "radiant": true }] },
                    "p2": { "hand": [FILLER], "field": [HITTER] },
                }));
                // HARNESS GAP: §7 stats, which R41 says the copies inherit.
                let timmy = s.card(TIMMY).id.clone();
                find_instance_mut(s.state_mut(), &timmy)
                    .expect("Timmy on the field")
                    .stats_override = Some(AttackHealth { attack: 5, health: 5 });
                s.play(CUBE, json!({ "targets": [{ "pick": "instance", "instanceId": timmy }] }));
                let cube = s.card(CUBE).clone();

                s.end_turn();
                s.attack(HITTER, &cube);

                let copies = [s.unit(P1, 1), s.unit(P1, 2)];
                assert_eq!(
                    copies.iter().map(|copy| copy.as_ref().map(|card| card.def_id.clone())).collect::<Vec<_>>(),
                    vec![Some(TIMMY.to_string()), Some(TIMMY.to_string())]
                );
                for copy in copies {
                    let copy = copy.expect("expected two copies");
                    assert!(copy.radiant);
                    s.expect_stats(&copy, json!({ "attack": 5, "maxHealth": 5 }));
                }
            }

            #[test]
            fn r41_nothing_to_tribute_the_cry_fizzles_and_the_cube_still_enters() {
                let mut s = scenario(json!({
                    "seed": "cube-hungry",
                    "p1": { "hand": [CUBE, FILLER] },
                    "p2": { "hand": [FILLER] },
                }));
                s.play(CUBE, json!({}));

                assert_eq!(row(&s, P1), lanes([Some(CUBE), None, None, None, None]));
                assert!(def_ids(&s.pile(P1, "graveyard")).is_empty());
                assert!(s.card(CUBE).memory.is_empty());
            }

            #[test]
            fn r41_nothing_eaten_death_does_nothing() {
                let mut s = scenario(json!({
                    "seed": "cube-hungry-death",
                    "p1": { "hand": [CUBE, FILLER] },
                    "p2": { "hand": [FILLER], "field": [HITTER] },
                }));
                s.play(CUBE, json!({}));
                let cube = s.card(CUBE).clone();

                s.end_turn();
                s.attack(HITTER, &cube);

                assert_eq!(row(&s, P1), lanes([None, None, None, None, None]));
                assert_eq!(backrow(&s, P1), lanes([None, None, None, None, None]));
                assert_eq!(def_ids(&s.pile(P1, "graveyard")), vec![CUBE.to_string()]);
            }
        }

        mod radiant {
            use super::*;

            #[test]
            fn r41_r64_death_fills_your_board_with_copies() {
                let mut s = scenario(json!({
                    "seed": "cube-radiant-fill",
                    "p1": { "hand": [{ "def": CUBE, "radiant": true }, FILLER], "field": [TIMMY] },
                    // 7 + 6 = 13 gets through the radiant Cube's 8 health in one turn.
                    "p2": { "hand": [FILLER], "field": [HITTER, { "def": SPECIESIST, "statsOverride": { "attack": 6, "health": 1 } }] },
                }));
                let timmy = s.card(TIMMY).id.clone();
                s.play(CUBE, json!({ "targets": [{ "pick": "instance", "instanceId": timmy }] }));
                let cube = s.card(CUBE).clone();
                s.expect_stats(&cube, json!({ "attack": 4, "maxHealth": 8 }));

                s.end_turn();
                s.attack(HITTER, &cube);
                s.expect_in_zone(&cube, "field"); // 7 of 8.
                s.attack(SPECIESIST, &cube);

                s.expect_in_zone(&cube, "graveyard");
                // R64: "fill your board" takes every empty unit zone (R1136000), the Cube's own included.
                assert_eq!(
                    row(&s, P1),
                    lanes([Some(TIMMY), Some(TIMMY), Some(TIMMY), Some(TIMMY), Some(TIMMY)])
                );
            }

            /// B3.1, R383, R64: an animated Field Trap is a Unit to eat but no Unit card, so its copies go where a
            /// Field Trap goes, the backrow.
            #[test]
            fn r383_r64_an_animated_field_trap_it_ate_fills_the_backrow_with_copies_of_it() {
                let mut s = scenario(json!({
                    "seed": "cube-radiant-animated",
                    "active": "p2",
                    "p1": {
                        "hand": [{ "def": CUBE, "radiant": true }, FILLER],
                        "backrow": [{ "def": TESLA, "faceUp": false, "lane": 3 }],
                        "library": [FILLER, FILLER],
                    },
                    "p2": {
                        "hand": [SUMMONED, FILLER],
                        "field": [HITTER, { "def": SPECIESIST, "statsOverride": { "attack": 6, "health": 1 } }],
                        "library": [FILLER, FILLER],
                    },
                }));
                // p2's summon reveals Tesla, which animates into p1's unit zone in its lane (R383).
                s.play(SUMMONED, json!({}));
                let tesla = s.card(TESLA).clone();
                assert_eq!(s.unit(P1, 3).map(|card| card.id), Some(tesla.id.clone()));
                s.end_turn();
                s.play(CUBE, json!({ "targets": [{ "pick": "instance", "instanceId": tesla.id }] }));
                s.expect_in_zone(&tesla, "graveyard");
                let cube = s.card(CUBE).clone();

                s.end_turn();
                s.attack(HITTER, &cube);
                s.attack(SPECIESIST, &cube);

                s.expect_in_zone(&cube, "graveyard");
                assert_eq!(row(&s, P1), lanes([None; 5]));
                assert_eq!(backrow(&s, P1), lanes([Some(TESLA); 5]));
            }

            #[test]
            fn r428_the_radiant_cube_cannot_eat_a_backrow_permanent_either() {
                let mut s = scenario(json!({
                    "seed": "cube-radiant-backrow",
                    "p1": { "hand": [{ "def": CUBE, "radiant": true }, FILLER], "backrow": [MANA_WELL], "field": [TIMMY] },
                    "p2": { "hand": [FILLER] },
                }));

                let well = s.card(MANA_WELL).id.clone();
                s.expect_refused(|s| s.play(CUBE, json!({ "targets": [{ "pick": "instance", "instanceId": well }] })));
                let scripts = script();
                assert_eq!(
                    scripts.radiant.targets.first().and_then(|decl| decl.filter.as_ref()).and_then(|filter| filter.of.clone()),
                    Some(vec![FilterOf::Unit])
                );
            }

            #[test]
            fn r41_nothing_eaten_death_does_nothing() {
                let mut s = scenario(json!({
                    "seed": "cube-radiant-hungry",
                    "p1": { "hand": [{ "def": CUBE, "radiant": true }, FILLER] },
                    "p2": { "hand": [FILLER], "field": [HITTER, { "def": SPECIESIST, "statsOverride": { "attack": 6, "health": 1 } }] },
                }));
                s.play(CUBE, json!({}));
                let cube = s.card(CUBE).clone();

                s.end_turn();
                s.attack(HITTER, &cube);
                s.attack(SPECIESIST, &cube);

                s.expect_in_zone(&cube, "graveyard");
                assert_eq!(row(&s, P1), lanes([None, None, None, None, None]));
                assert_eq!(def_ids(&s.pile(P1, "graveyard")), vec![CUBE.to_string()]);
            }

            #[test]
            fn the_cry_is_kept_the_radiant_face_still_eats_and_remembers_s8_conventions() {
                let mut s = scenario(json!({
                    "seed": "cube-radiant-eat",
                    "p1": { "hand": [{ "def": CUBE, "radiant": true }, FILLER], "field": [TIMMY] },
                    "p2": { "hand": [FILLER] },
                }));
                let meal = s.card(TIMMY).clone();
                s.play(CUBE, json!({ "targets": [{ "pick": "instance", "instanceId": meal.id }] }));

                s.expect_in_zone(&meal, "graveyard");
                assert!(matches_object(
                    &json!(s.card(CUBE).memory),
                    &json!({ "eaten": { "defId": TIMMY, "radiant": false } })
                ));
            }
        }
    }

    /// R2476000: on the field and to both seats, a Radiant meal as Radiant; in hand it shows nothing.
    #[test]
    fn r2476000_the_cube_names_the_meal_it_remembers_on_the_field_to_both_seats() {
        crate::register_all();
        for radiant in [false, true] {
            let mut s = scenario(json!({
                "seed": "cube-preview",
                "p1": { "hand": [{ "def": CUBE, "radiant": radiant }, FILLER], "field": [{ "def": TIMMY, "radiant": true }] },
                "p2": { "hand": [FILLER] },
            }));
            let cube = s.card(CUBE).id.clone();
            assert!(crate::preview_seen(&s, P1, &cube).is_empty(), "radiant {radiant}: nothing in hand");
            let timmy = s.card(TIMMY).id.clone();
            s.play(CUBE, json!({ "targets": [{ "pick": "instance", "instanceId": timmy }] }));
            let named = vec![("remember it".to_string(), 1, Some("Radiant Tempo Timmy".to_string()))];
            assert_eq!(crate::preview_seen(&s, P1, &cube), named, "radiant {radiant}");
            assert_eq!(crate::preview_seen(&s, PlayerId::P2, &cube), named, "radiant {radiant}");
        }
    }

    /// R41: and its Death copies nothing.
    #[test]
    fn r2476000_a_cube_that_ate_nothing_shows_the_dash() {
        let mut s = scenario(json!({
            "seed": "cube-preview-hungry",
            "p1": { "hand": [CUBE, FILLER] },
            "p2": { "hand": [FILLER] },
        }));
        s.play(CUBE, json!({}));
        let cube = s.card(CUBE).id.clone();
        assert_eq!(
            crate::preview_seen(&s, P1, &cube),
            vec![("remember it".to_string(), 0, Some("—".to_string()))]
        );
    }

    #[test]
    fn r1081000_it_eats_a_unit_standing_in_the_backrow() {
        let mut s = scenario(json!({
            "seed": "cube-eat-standing",
            "p1": { "hand": [CUBE, FILLER], "field": [TIMMY] },
            "p2": { "hand": [FILLER] },
        }));
        let meal = s.card(TIMMY).clone();
        crate::stand_in_backrow(&mut s, &meal.id, 2);

        s.play(CUBE, json!({ "targets": [{ "pick": "instance", "instanceId": meal.id }] }));

        s.expect_in_zone(&meal, "graveyard");
        assert_eq!(backrow(&s, P1), lanes([None, None, None, None, None]));
        let cube = s.card(CUBE).clone();
        assert!(cube.memory.contains_key("eaten"));
    }
}
