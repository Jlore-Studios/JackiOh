//! M #49.1 YileGPT Prime (SPEC §8.8 row 49.1, §6.2, §6.3; R767000, R1848004, R1563000, R464, R766, R2657002, R60, R242,
//! R5700014, R423, R436, R64, R673, R440, R5700001, R749, R1022, R1023, R1025, R386, R1024).
//! - Both the Overload and the Float line are `script_before_9280`'s and older games' (R767000).
//! - Overload (R1848004) is paid as the Cry begins: `next_turn_mana` of minus the declared `mana`, so a Cry that
//!   never runs pays nothing; `script_v0_6_13h` keeps the Cry without it (R767000).
//! - "Float reduces cost" (R1563000) is the engine's `float_reduces_cost`, a hand trigger (R464) on `turnEnded`:
//!   `unspentMana` becomes a `costMod` of minus that (MD-C22), kept until a graveyard or exile (R766), price floored
//!   at 0. `script_v0_5_9f` also had a deck trigger (R2657002).
//! - The Cry is ME-PICK-N (MD-C23) over the five entries: the base face does `picks` different ones by the match
//!   rng, named to both players, resolved in list order; the Radiant face does all five (MD-C24); both summon
//!   Radiant Viruses for the opponent.
//! - `script_v0_5_9f`: start of turn `set_radiant_random` among your non-Radiant permanents (R60, R242).

use jackioh_engine::effects::{
    DoRandomEntriesArgs, RandomEntry, add_to_hand, degrade, do_random_entries, fill_board, set_radiant_random,
    summon,
};
use jackioh_engine::prelude::*;

pub const ID: &str = "meditative-049-1";

/// C+ #78 Claude's Datacenter, summoned twice into your backrow.
const DATACENTERS: &str = "classicplus-078";
/// C #18 Glitch in the System, added Radiant at (0).
const GLITCH: &str = "classic-018";
/// M #49.3 AI Girlfriend, summoned straight into a unit zone (R64).
const GIRLFRIEND: &str = "meditative-049-3";
/// M #49.2 Yile's Virus, summoned Radiant for the opponent.
const VIRUS: &str = "meditative-049-2";

fn plural(count: i32, one: &str, many: &str) -> String {
    format!("{count} {}", if count == 1 { one } else { many })
}

fn entries(ctx: &EffectContext, fill: bool) -> Vec<RandomEntry> {
    let datacenters = param(ctx, "datacenters");
    let glitches = param(ctx, "glitches");
    let set_cost = param(ctx, "setCost");
    let nerfs = param(ctx, "nerfs");
    let viruses = param(ctx, "viruses");
    vec![
        RandomEntry {
            label: format!(
                "Summon {}",
                plural(datacenters, "Claude's Datacenter", "Claude's Datacenters")
            ),
            effects: (0..datacenters)
                .map(|_| summon(json_as(json!({ "defId": DATACENTERS }))))
                .collect(),
        },
        RandomEntry {
            label: format!(
                "Add {} to your hand",
                plural(
                    glitches,
                    "Radiant Glitch in the System card",
                    "Radiant Glitch in the System cards"
                )
            ),
            effects: (0..glitches)
                .map(|_| {
                    add_to_hand(json_as(json!({
                        "defId": GLITCH,
                        "radiant": true,
                        "costOverride": set_cost,
                    })))
                })
                .collect(),
        },
        RandomEntry {
            label: "Summon an AI Girlfriend".to_string(),
            effects: vec![summon(json_as(json!({ "defId": GIRLFRIEND })))],
        },
        if !fill {
            RandomEntry {
                label: format!(
                    "Summon {} for your opponent",
                    plural(viruses, "Radiant Yile's Virus", "Radiant Yile's Viruses")
                ),
                effects: (0..viruses)
                    .map(|_| {
                        summon(json_as(json!({
                            "defId": VIRUS,
                            "player": "enemy",
                            "radiant": true,
                        })))
                    })
                    .collect(),
            }
        } else {
            RandomEntry {
                label: "Fill your opponent's board with Yile's Viruses".to_string(),
                effects: vec![fill_board(json_as(json!({
                    "defId": VIRUS,
                    "player": "enemy",
                })))],
            }
        },
        RandomEntry {
            label: format!(
                "Nerf every card on your opponent's field, in their hand and in their deck {}",
                plural(nerfs, "time", "times")
            ),
            effects: vec![degrade(json_as(json!({
                "scope": { "side": "enemy", "zones": ["field", "hand", "library"] },
                "times": nerfs,
            })))],
        },
    ]
}

/// `v0_5_9f` builds v0.5.9f's face; `overload`: whether the Cry begins with Overload; `float`: whether a Float reduces
/// its cost.
fn unleashed(radiant: bool, v0_5_9f: bool, overload: bool, fill: bool, float: bool) -> Script {
    Script {
        cry: Some(hook(move |ctx| {
            let mut effects = Vec::new();
            if overload {
                effects.push(next_turn_mana(json_as(json!({ "amount": -param(&*ctx, "mana") }))));
            }
            if radiant {
                effects.extend(entries(&*ctx, false).into_iter().flat_map(|entry| entry.effects));
            } else {
                effects.push(do_random_entries(DoRandomEntriesArgs {
                    entries: entries(&*ctx, fill),
                    count: param(&*ctx, "picks"),
                }));
            }
            effects
        })),
        start_of_turn: v0_5_9f.then(|| {
            hook(move |ctx| {
                vec![set_radiant_random(json_as(json!({
                    "zones": "field",
                    "count": param(&*ctx, "radiants"),
                })))]
            })
        }),
        // R1563000, its trigger ids kept from before the keyword; in the hand alone since R2657002.
        hand_triggers: if float {
            vec![float_reduces_cost("unleashed-discount-hand")]
        } else {
            vec![]
        },
        deck_triggers: if v0_5_9f {
            vec![float_reduces_cost("unleashed-discount-deck")]
        } else {
            vec![]
        },
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: unleashed(false, false, false, false, false),
        radiant: unleashed(true, false, false, false, false),
    }
}

pub fn script_before_9280() -> CardScripts {
    CardScripts {
        base: unleashed(false, false, true, false, true),
        radiant: unleashed(true, false, true, false, true),
    }
}

pub fn script_before_5700() -> CardScripts {
    CardScripts {
        base: unleashed(false, false, true, true, true),
        radiant: unleashed(true, false, true, true, true),
    }
}

/// R767000: replays after v0.5.9f through v0.6.13h, no Overload.
pub fn script_v0_6_13h() -> CardScripts {
    CardScripts {
        base: unleashed(false, false, false, true, true),
        radiant: unleashed(true, false, false, true, true),
    }
}

/// R767000: replays through v0.5.9f.
pub fn script_v0_5_9f() -> CardScripts {
    CardScripts {
        base: unleashed(false, true, false, true, true),
        radiant: unleashed(true, true, false, true, true),
    }
}

#[cfg(test)]
mod tests {
    use crate::testing::*;

    const UNLEASHED: &str = "meditative-049-1";
    const DATACENTERS: &str = "classicplus-078";
    const GLITCH: &str = "classic-018";
    const GIRLFRIEND: &str = "meditative-049-3";
    const VIRUS: &str = "meditative-049-2";

    fn as_printed_before_9280(def: &mut CardDef) {
        def.cost = CardCost::Fixed(4);
        def.params.as_mut().expect("its numbers").push(json_as(json!({
            "key": "mana", "base": 2, "radiant": 2, "better": "down", "step": 1, "min": 1, "read": "cry",
        })));
    }

    /// `run` under the card and script kept from before issue #9280: Overload, and "Float reduces cost".
    fn before_9280(run: impl FnOnce()) {
        crate::under_kept_as(
            UNLEASHED,
            crate::scripts::meditative::c049_1_yilegpt_unleashed::script_before_9280(),
            as_printed_before_9280,
            run,
        );
    }

    fn holding(seed: &str, radiant_face: bool) -> Scenario {
        scenario(json!({
            "seed": seed,
            "p1": {
                "hand": [{ "def": UNLEASHED, "radiant": radiant_face }, FILLER],
                "library": [FILLER, FILLER, FILLER, FILLER],
                "mana": 10,
            },
            "p2": { "hand": [FILLER], "library": [FILLER, FILLER] },
        }))
    }

    fn rolled(s: &Scenario) -> Vec<String> {
        s.last_events()
            .iter()
            .filter_map(|event| match event {
                GameEvent::ChaosRolled { effects, .. } => Some(effects.clone()),
                _ => None,
            })
            .flatten()
            .collect()
    }

    /// What playing this copy now costs in its owner's hand (R65).
    fn price_of(s: &Scenario, id: &str) -> i32 {
        jackioh_engine::mana::effective_cost(
            s.state(),
            s.card(id),
            jackioh_engine::mana::CostOptions::default(),
        )
    }

    fn count_def(s: &Scenario, player: PlayerId, zone: &str, def: &str) -> usize {
        s.pile(player, zone)
            .iter()
            .filter(|card| card.def_id == def)
            .count()
    }

    fn field_defs(s: &Scenario, player: PlayerId) -> Vec<String> {
        (1..=5)
            .filter_map(|lane| s.unit(player, lane).map(|unit| unit.def_id))
            .collect()
    }

    fn backrow_defs(s: &Scenario, player: PlayerId) -> Vec<String> {
        (1..=5)
            .filter_map(|lane| s.backrow(player, lane).map(|card| card.def_id))
            .collect()
    }

    fn degraded(s: &Scenario) -> usize {
        s.events()
            .iter()
            .filter(|event| matches!(event, GameEvent::Degraded { .. }))
            .count()
    }

    fn entry_index(label: &str) -> usize {
        ["Datacenter", "Glitch", "AI Girlfriend", "Yile's Vir", "Nerf"]
            .iter()
            .position(|key| label.contains(key))
            .unwrap_or_else(|| panic!("no entry for {label}"))
    }

    /// The base face played from a seed whose roll names the entry holding `key` (and, with `without`, not that
    /// one): the match rng decides, so the test searches a seed.
    fn rolling(key: &str, without: Option<&str>) -> Scenario {
        for n in 0..96 {
            let mut s = holding(&format!("unleashed-{key}-{n}"), false);
            s.play(UNLEASHED, json!({ "zone": 1 }));
            let labels = rolled(&s);
            if labels.iter().any(|label| label.contains(key))
                && without.is_none_or(|other| !labels.iter().any(|label| label.contains(other)))
            {
                return s;
            }
        }
        panic!("no seed rolled {key}");
    }

    fn degraded_of(s: &Scenario, id: &str) -> usize {
        s.events()
            .iter()
            .filter(|event| matches!(event, GameEvent::Degraded { instance_id, .. } if instance_id == id))
            .count()
    }

    mod m49_1_yilegpt_unleashed {
        use super::*;

        #[test]
        fn it_attacks_since_it_lost_cant_attack() {
            let mut s = scenario(json!({
                "seed": "unleashed-cannot-attack",
                "p1": { "field": [{ "def": UNLEASHED, "lane": 1 }], "hand": [FILLER], "library": [FILLER] },
                "p2": { "hand": [FILLER], "library": [FILLER] },
            }));
            let me = s.unit(P1, 1).expect("unleashed");
            s.attack(&me, "hero");
            s.expect_health(P2, jackioh_engine::config::HERO_HEALTH - 8);
        }

        mod discount {
            use super::*;

            #[test]
            fn r1022_r1563000_r2657002_a_float_lowers_its_cost_in_hand_never_in_the_deck_never_below_0() {
                before_9280(|| {
                    let mut s = floating();
                    let hand_id = s.hand(P1)[0].id.clone();
                    let deck_id = s.pile(P1, "library")[0].id.clone();

                    s.end_turn();

                    // The hand copy costs 10 less, a permanent `costMod` (R766); the deck's is untouched (R2657002).
                    assert_eq!(s.card(hand_id.as_str()).cost_mod, -10);
                    assert_eq!(s.card(deck_id.as_str()).cost_mod, 0);
                    assert_eq!(price_of(&s, &hand_id), 0);
                    s.end_turn();
                    s.end_turn();
                    assert!(s.card(hand_id.as_str()).cost_mod < -10);
                    assert_eq!(price_of(&s, &hand_id), 0);
                });
            }

            /// p1 ends its turn with 10 mana floating, a copy in hand and one in the deck.
            fn floating() -> Scenario {
                scenario(json!({
                    "seed": "unleashed-discount",
                    "p1": {
                        "hand": [UNLEASHED, FILLER],
                        "library": [UNLEASHED, FILLER, FILLER],
                        "mana": 10,
                    },
                    "p2": { "hand": [FILLER], "library": [FILLER, FILLER] },
                }))
            }

            #[test]
            fn issue_9280_a_float_lowers_its_cost_no_longer() {
                let mut s = floating();
                let hand_id = s.hand(P1)[0].id.clone();
                s.end_turn();
                assert_eq!(s.card(hand_id.as_str()).cost_mod, 0);
                assert_eq!(price_of(&s, &hand_id), 5);
            }

            #[test]
            fn r1022_r1563000_no_float_changes_nothing() {
                before_9280(|| {
                    let mut s = scenario(json!({
                        "seed": "unleashed-discount-none",
                        "p1": {
                            "hand": [UNLEASHED, FILLER],
                            "library": [FILLER, FILLER],
                            "mana": 0,
                        },
                        "p2": { "hand": [FILLER], "library": [FILLER, FILLER] },
                    }));
                    let hand_id = s.hand(P1)[0].id.clone();

                    s.end_turn();

                    assert_eq!(s.card(hand_id.as_str()).cost_mod, 0);
                });
            }
        }

        mod discount_reset {
            use super::*;

            #[test]
            fn r1022_the_discount_ends_as_the_card_leaves_hand_and_deck() {
                // A Yile's Virus's Death discards it. YileGPT Prime is a token: it ceases to exist (R11), its
                // discount too.
                let mut s = scenario(json!({
                    "seed": "unleashed-discount-graveyard",
                    "p1": {
                        "field": [{ "def": VIRUS, "lane": 1 }],
                        "hand": [{ "def": UNLEASHED, "costMod": -6 }],
                        "library": [FILLER, FILLER],
                    },
                    "p2": { "hand": [FILLER], "library": [FILLER, FILLER] },
                }));
                let id = s.hand(P1)[0].id.clone();
                assert_eq!(s.card(id.as_str()).cost_mod, -6);
                let virus = s.unit(P1, 1).expect("the virus");

                s.activate(&virus, json!({}));

                s.expect_in_zone(id.as_str(), "gone");
                assert!(s.hand(P1).is_empty());
            }
        }

        mod base {
            use super::*;

            #[test]
            fn r1023_the_two_named_entries_resolve_in_list_order_named_to_both_players() {
                for n in 0..16 {
                    let mut s = holding(&format!("unleashed-order-{n}"), false);
                    s.play(UNLEASHED, json!({ "zone": 1 }));
                    let order: Vec<usize> = rolled(&s).iter().map(|label| entry_index(label)).collect();
                    assert_eq!(order.len(), 2, "{n}");
                    assert!(order[0] < order[1], "list order: {order:?}");
                    for seat in [P1, P2] {
                        let seen = s.view(seat).events.iter().any(|event| {
                            matches!(event, GameEvent::ChaosRolled { effects, .. } if effects.len() == 2)
                        });
                        assert!(seen, "{n}: {seat:?} sees the roll");
                    }
                }
            }

            #[test]
            fn r1023_two_claudes_datacenters_into_your_backrow() {
                let s = rolling("Datacenter", None);
                assert_eq!(
                    backrow_defs(&s, P1)
                        .iter()
                        .filter(|def| *def == DATACENTERS)
                        .count(),
                    2
                );
            }

            #[test]
            fn r1023_r5700001_two_radiant_glitch_in_the_system_cards_at_0() {
                let s = rolling("Glitch", None);
                let glitches: Vec<CardInstance> = s
                    .hand(P1)
                    .into_iter()
                    .filter(|card| card.def_id == GLITCH)
                    .collect();
                assert_eq!(glitches.len(), 2);
                for card in &glitches {
                    assert!(card.radiant);
                    assert_eq!(price_of(&s, &card.id), 0);
                }
            }

            #[test]
            fn r1025_an_ai_girlfriend_summoned_straight_into_a_unit_zone() {
                let s = rolling("AI Girlfriend", None);
                assert!(field_defs(&s, P1).contains(&GIRLFRIEND.to_string()));
                assert!(!backrow_defs(&s, P1).contains(&GIRLFRIEND.to_string()));
            }

            #[test]
            fn r1025_with_a_full_board_the_girlfriend_entry_summons_nothing() {
                // Every unit zone full at Cry resolution: the summon fizzles (R64).
                for n in 0..96 {
                    let mut s = scenario(json!({
                        "seed": format!("unleashed-girlfriend-full-{n}"),
                        "p1": {
                            "field": [
                                { "def": "core-012", "lane": 1 },
                                { "def": "core-012", "lane": 2 },
                                { "def": "core-012", "lane": 3 },
                                { "def": "core-012", "lane": 4 },
                            ],
                            "hand": [UNLEASHED, FILLER],
                            "library": [FILLER, FILLER, FILLER, FILLER],
                            "mana": 10,
                        },
                        "p2": { "hand": [FILLER], "library": [FILLER, FILLER] },
                    }));
                    s.play(UNLEASHED, json!({ "zone": 5 }));
                    if !rolled(&s).iter().any(|label| label.contains("AI Girlfriend")) {
                        continue;
                    }
                    assert!(!field_defs(&s, P1).contains(&GIRLFRIEND.to_string()));
                    assert!(!backrow_defs(&s, P1).contains(&GIRLFRIEND.to_string()));
                    return;
                }
                panic!("no seed rolled AI Girlfriend");
            }

            #[test]
            fn r5700014_two_radiant_viruses_summoned_for_the_opponent() {
                let s = rolling("Yile's Vir", None);
                let viruses: Vec<CardInstance> =
                    (1..=5).filter_map(|lane| s.unit(P2, lane)).filter(|unit| unit.def_id == VIRUS).collect();
                assert_eq!(viruses.len(), 2);
                for unit in &viruses {
                    assert!(unit.radiant);
                    assert_eq!(unit.controller, P2);
                }
            }

            #[test]
            fn r1023_r767000_before_5700_the_opponents_board_filled_with_base_viruses() {
                crate::under_kept_as(
                    UNLEASHED,
                    crate::scripts::meditative::c049_1_yilegpt_unleashed::script_before_5700(),
                    as_printed_before_9280,
                    || {
                        let s = rolling("Fill", None);
                        for lane in 1..=5 {
                            let unit = s.unit(P2, lane).expect("a virus");
                            assert_eq!(unit.def_id, VIRUS);
                            assert!(!unit.radiant);
                            assert_eq!(unit.controller, P2);
                        }
                    },
                );
            }

            #[test]
            fn r440_two_nerfs_on_every_enemy_card_hidden_in_hand_and_deck() {
                let s = rolling("Nerf", Some("Yile's Vir"));
                let hidden: Vec<String> = s
                    .hand(P2)
                    .into_iter()
                    .chain(s.pile(P2, "library"))
                    .map(|card| card.id)
                    .collect();
                assert!(!hidden.is_empty());
                for id in &hidden {
                    assert_eq!(degraded_of(&s, id), 2, "{id} Nerfed twice");
                }
                // p1's view of those Nerfs names none of the cards (R440).
                let view = serde_json::to_string(&s.view(P1)).expect("JSON");
                for id in &hidden {
                    assert!(!view.contains(&format!("\"{id}\"")), "{id} leaked to p1");
                }
            }

            #[test]
            fn its_start_of_turn_makes_nothing_radiant_since_2657() {
                let mut s = scenario(json!({
                    "seed": "unleashed-sot-one",
                    "p1": {
                        "field": [
                            { "def": UNLEASHED, "lane": 1 },
                            { "def": "core-012", "lane": 2 },
                            { "def": "core-012", "lane": 3 },
                        ],
                        "hand": [FILLER],
                        "library": [FILLER, FILLER],
                    },
                    "p2": { "hand": [FILLER], "library": [FILLER, FILLER] },
                }));
                s.start_turn();
                let set = s
                    .events()
                    .iter()
                    .filter(|event| matches!(event, GameEvent::RadiantSet { .. }))
                    .count();
                assert_eq!(set, 0);
            }

            #[test]
            fn r386_its_numbers_read_through_param() {
                let mut s = holding("unleashed-param", false);
                let id = s.hand(P1)[0].id.clone();
                step_param(s.card_mut(id.as_str()), "picks", 1);
                s.play(UNLEASHED, json!({ "zone": 1 }));
                let mut order: Vec<usize> = rolled(&s).iter().map(|label| entry_index(label)).collect();
                assert_eq!(order.len(), 3);
                order.dedup();
                assert_eq!(order.len(), 3);
            }

            #[test]
            fn r60_r1023_two_different_entries_named_and_in_order() {
                let mut pairs: Vec<Vec<String>> = Vec::new();
                for n in 0..16 {
                    let mut s = holding(&format!("unleashed-pick-{n}"), false);
                    s.play(UNLEASHED, json!({ "zone": 1 }));
                    let labels = rolled(&s);
                    assert_eq!(labels.len(), 2, "{n}");
                    assert_ne!(labels[0], labels[1], "{n}");
                    pairs.push(labels.clone());
                    if labels.iter().any(|label| label.contains("Datacenter")) {
                        assert_eq!(
                            backrow_defs(&s, P1)
                                .iter()
                                .filter(|def| *def == DATACENTERS)
                                .count(),
                            2,
                            "{n}"
                        );
                    }
                    if labels.iter().any(|label| label.contains("Glitch")) {
                        assert_eq!(count_def(&s, P1, "hand", GLITCH), 2, "{n}");
                    }
                }
                pairs.sort();
                pairs.dedup();
                assert!(pairs.len() > 1, "more than one pair comes up: {pairs:?}");
            }

            /// Overload (2) (R1848004) before issue #9280: its controller's next refresh gives 2 less.
            #[test]
            fn r1848004_its_cry_overloads_its_controller_by_2_before_9280() {
                before_9280(|| {
                    let mut s = holding("unleashed-overload", false);
                    assert_eq!(s.state().players.p1.mana.next_turn_mod, 0);
                    s.play(UNLEASHED, json!({ "zone": 1 }));
                    assert_eq!(s.state().players.p1.mana.next_turn_mod, -2);
                    assert_eq!(s.state().players.p2.mana.next_turn_mod, 0);
                });
            }

            #[test]
            fn issue_9280_neither_face_overloads() {
                for radiant in [false, true] {
                    let mut s = holding("unleashed-overload", radiant);
                    s.play(UNLEASHED, json!({ "zone": 1 }));
                    assert_eq!(s.state().players.p1.mana.next_turn_mod, 0, "radiant {radiant}");
                }
            }

            /// R767000: no Overload on either face.
            #[test]
            fn r767000_the_script_kept_for_v0_6_13h_overloads_nothing() {
                crate::under_kept(
                    UNLEASHED,
                    crate::scripts::meditative::c049_1_yilegpt_unleashed::script_v0_6_13h(),
                    || {
                        for radiant in [false, true] {
                            let mut s = holding("unleashed-overload-kept", radiant);
                            s.play(UNLEASHED, json!({ "zone": 1 }));
                            assert_eq!(s.state().players.p1.mana.next_turn_mod, 0, "radiant {radiant}");
                        }
                    },
                );
            }
        }

        mod radiant {
            use super::*;

            #[test]
            fn radiant_is_16_40_with_no_armor_since_issue_4292() {
                let s = scenario(json!({
                    "seed": "unleashed-radiant-stats",
                    "p1": { "field": [{ "def": UNLEASHED, "radiant": true, "lane": 1 }], "hand": [FILLER], "library": [FILLER] },
                    "p2": { "hand": [FILLER], "library": [FILLER] },
                }));
                let stats = s.stats(s.unit(P1, 1).expect("unleashed"));
                assert_eq!((stats.attack, stats.health, stats.armor), (16, 40, 0));
                assert!(crate::card_def(UNLEASHED).radiant.keywords.is_empty());
            }

            #[test]
            fn radiant_makes_nothing_radiant_at_the_start_of_turn_since_2657() {
                let mut s = scenario(json!({
                    "seed": "unleashed-radiant-sot",
                    "p1": {
                        "field": [
                            { "def": UNLEASHED, "radiant": true, "lane": 1 },
                            { "def": "core-012", "lane": 2 },
                            { "def": "core-012", "lane": 3 },
                            { "def": "core-012", "lane": 4 },
                        ],
                        "hand": [FILLER],
                        "library": [FILLER, FILLER],
                    },
                    "p2": { "hand": [FILLER], "library": [FILLER, FILLER] },
                }));
                s.start_turn();
                let radiant = (2..=4)
                    .filter(|lane| s.unit(P1, *lane).expect("felinors").radiant)
                    .count();
                assert_eq!(radiant, 0);
            }

            #[test]
            fn r1024_radiant_does_all_five_with_two_radiant_viruses_for_the_opponent() {
                let mut s = holding("unleashed-radiant", true);
                s.play(UNLEASHED, json!({ "zone": 1 }));

                assert!(rolled(&s).is_empty());
                assert_eq!(
                    backrow_defs(&s, P1)
                        .iter()
                        .filter(|def| *def == DATACENTERS)
                        .count(),
                    2
                );
                assert_eq!(count_def(&s, P1, "hand", GLITCH), 2);
                for card in s.hand(P1) {
                    if card.def_id == GLITCH {
                        assert!(card.radiant);
                        assert_eq!(card.cost_override, Some(0));
                    }
                }
                assert!(field_defs(&s, P1).contains(&GIRLFRIEND.to_string()));
                let foe = field_defs(&s, P2);
                assert_eq!(foe.iter().filter(|def| *def == VIRUS).count(), 2);
                for lane in 1..=5 {
                    if let Some(unit) = s.unit(P2, lane)
                        && unit.def_id == VIRUS
                    {
                        assert!(unit.radiant);
                    }
                }
                // Every enemy card Nerfed twice: the hand card alone drew two Degrades.
                assert!(degraded(&s) >= 2, "every enemy card Nerfed twice");
            }

            /// The Radiant face's Cry Overloaded the same (R1848004) before issue #9280.
            #[test]
            fn r1848004_radiant_its_cry_overloads_its_controller_by_2_as_well_before_9280() {
                before_9280(|| {
                    let mut s = holding("unleashed-radiant-overload", true);
                    s.play(UNLEASHED, json!({ "zone": 1 }));
                    assert_eq!(s.state().players.p1.mana.next_turn_mod, -2);
                });
            }
        }
    }
}
