//! S #121 System Schematic (SPEC §8.10 row S 121; §2.4, R81, R783012, R783013, R1838000, R3039001, R5355001,
//! R5382004, R8688001).
//! Tradable is a catalog keyword the engine plays, on both faces: one Trade a turn from the hand. Four
//! modes, one per System (S #117 to #120), chosen with the play (R81), not at random (ST-S14-10); the Cry
//! is one `add_to_hand` of the chosen System, a full hand burning it. Radiant: the one added is Radiant
//! (R5355001). Since #8566 it costs (0) and its Cry pays Overload (`overload`, 2; 1 before #9131) as `next_turn_mana`
//! (R5382004's shape), and it lost Flashback (card data); `script_before_balance_vg_ii` keeps the Cry
//! without Overload (R767000), `script_before_9131` the added System's own cost before `setCost` (2, Radiant 0). Each mode is drawn as the System it adds (`mode_cards`, R8688001).

use jackioh_engine::play_choices::overload_waived_on;
use jackioh_engine::prelude::*;

pub const ID: &str = "stinkyscape-121";

/// Each mode's word and the System it adds.
const SYSTEMS: [(&str, &str); 4] = [
    ("Core System", "stinkyscape-117"),
    ("Secure System", "stinkyscape-118"),
    ("Unsecure System", "stinkyscape-119"),
    ("Wild System", "stinkyscape-120"),
];

fn schematic(radiant: bool, overload: bool, priced: bool) -> Script {
    Script {
        modes: vec![ModeDecl {
            kind: PromptKind::Mode,
            options: SYSTEMS.iter().map(|(mode, _)| mode.to_string()).collect(),
        }],
        mode_cards: SYSTEMS.iter().map(|(mode, system)| ModeCard::new(mode, system)).collect(),
        cry: Some(hook(move |ctx| {
            let chosen = chosen_options(ctx);
            let mut effects = Vec::new();
            if overload && !ctx.self_.as_ref().is_some_and(overload_waived_on) {
                effects.push(next_turn_mana(json_as(json!({ "amount": -param(&*ctx, "overload") }))));
            }
            effects.extend(
                SYSTEMS
                    .iter()
                    .filter(|(mode, _)| chosen.first().is_some_and(|option| option == mode))
                    .map(|(_, def_id)| {
                        let mut added = json!({ "defId": def_id, "radiant": radiant });
                        if priced {
                            added["costOverride"] = json!(param(&*ctx, "setCost"));
                        }
                        add_to_hand(json_as(added))
                    }),
            );
            effects
        })),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: schematic(false, true, true),
        radiant: schematic(true, true, true),
    }
}

/// R767000: before #9131 the System kept its own cost.
pub fn script_before_9131() -> CardScripts {
    CardScripts {
        base: schematic(false, true, false),
        radiant: schematic(true, true, false),
    }
}

/// R767000: through #8566 its Cry paid no Overload.
pub fn script_before_balance_vg_ii() -> CardScripts {
    CardScripts {
        base: schematic(false, false, false),
        radiant: schematic(true, false, false),
    }
}

#[cfg(test)]
mod tests {
    use super::script_before_balance_vg_ii;
    use crate::testing::*;
    use jackioh_engine::{is_tradable, trades_left};

    const SCHEMATIC: &str = "stinkyscape-121";

    const SYSTEMS: [(&str, &str); 4] = [
        ("Core System", "stinkyscape-117"),
        ("Secure System", "stinkyscape-118"),
        ("Unsecure System", "stinkyscape-119"),
        ("Wild System", "stinkyscape-120"),
    ];

    fn schematic_board(radiant: bool, hand: Value) -> Scenario {
        crate::register_all();
        let mut held = vec![json!(card_spec(SCHEMATIC, radiant))];
        held.extend(hand.as_array().cloned().unwrap_or_default());
        scenario(json!({
            "p1": { "hand": held },
            "p2": { "hand": [FILLER] },
        }))
    }

    fn drawn(id: &str, radiant: bool) -> Value {
        if radiant { json!({ "defId": id, "radiant": true }) } else { json!({ "defId": id }) }
    }

    /// R8688001: its holder sees each mode as the System it adds, Radiant on a Radiant Schematic.
    fn each_mode_is_drawn_as_its_system(radiant: bool) {
        let s = schematic_board(radiant, json!([]));
        let view = serde_json::to_value(s.view(P1)).expect("a view serializes");
        let held = view["you"]["hand"]
            .as_array()
            .and_then(|hand| hand.iter().find(|card| card["defId"] == SCHEMATIC))
            .cloned()
            .expect("the Schematic in hand");
        let expected: serde_json::Map<String, Value> =
            SYSTEMS.iter().map(|(mode, id)| ((*mode).to_string(), drawn(id, radiant))).collect();
        assert_eq!(held["modeCards"], Value::Object(expected));
    }

    #[test]
    fn r8688001_each_mode_is_drawn_as_its_system() {
        each_mode_is_drawn_as_its_system(false);
    }

    #[test]
    fn r8688001_each_mode_is_drawn_as_its_radiant_system() {
        each_mode_is_drawn_as_its_system(true);
    }

    fn systems_in_hand(s: &Scenario) -> Vec<CardInstance> {
        s.hand(P1)
            .into_iter()
            .filter(|card| SYSTEMS.iter().any(|(_, id)| card.def_id == *id))
            .collect()
    }

    /// The graveyard Schematic's plays `legalActions` offers, each with its modes.
    fn offered_from_the_graveyard(s: &Scenario, id: &str) -> Vec<Vec<String>> {
        plays_in(s.state(), P1, id)
            .iter()
            .filter_map(|action| match action {
                ActionBody::Play { modes, .. } => modes.clone(),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn it_prints_tradable_and_no_flashback_on_both_faces() {
        for radiant in [false, true] {
            let s = schematic_board(radiant, json!([FILLER]));
            let keywords = s.stats(s.card(SCHEMATIC).clone()).keywords;
            assert!(has_keyword(&keywords, KeywordKind::Tradable), "radiant {radiant}");
            assert!(!has_keyword(&keywords, KeywordKind::Flashback), "radiant {radiant}");
            assert!(is_tradable(s.state(), s.card(SCHEMATIC)), "radiant {radiant}");
        }
    }

    #[test]
    fn it_costs_0_and_overloads_2_on_both_faces() {
        for radiant in [false, true] {
            let mut s = scenario(json!({
                "p1": { "hand": [card_spec(SCHEMATIC, radiant), FILLER], "mana": 3, "library": filler(4) },
                "p2": { "hand": [FILLER], "library": filler(4) },
            }));
            let mana = s.state().players[P1].mana.current;
            s.play(SCHEMATIC, json!({ "modes": ["Core System"] }));
            assert_eq!(s.state().players[P1].mana.current, mana, "it costs (0), radiant {radiant}");
            crate::next_turn_of(&mut s, P1);
            let p1 = &s.state().players.p1;
            assert_eq!(p1.mana.current, p1.mana.max - 2, "radiant {radiant}");
        }
    }

    #[test]
    fn r767000_kept_before_balance_vg_ii_it_paid_no_overload() {
        crate::under_kept(SCHEMATIC, script_before_balance_vg_ii(), || {
            let mut s = scenario(json!({
                "p1": { "hand": [SCHEMATIC, FILLER], "mana": 3, "library": filler(4) },
                "p2": { "hand": [FILLER], "library": filler(4) },
            }));
            s.play(SCHEMATIC, json!({ "modes": ["Core System"] }));
            crate::next_turn_of(&mut s, P1);
            let p1 = &s.state().players.p1;
            assert_eq!(p1.mana.current, p1.mana.max);
        });
    }

    /// R1838000: it is traded from the hand, once a turn: it goes into the library for a draw.
    #[test]
    fn r1838000_it_is_traded_from_the_hand_for_a_draw_once_a_turn() {
        for radiant in [false, true] {
            let mut s = scenario(json!({
                "p1": { "hand": [card_spec(SCHEMATIC, radiant), FILLER], "library": filler(4) },
                "p2": idle(),
            }));
            let card = s.card(SCHEMATIC).clone();
            let (hand, deck) = (s.hand(P1).len(), s.pile(P1, "library").len());
            s.trade(&card.id);
            s.expect_events(json!(["traded", "shuffledIn", "drawn"]));
            assert_eq!(s.hand(P1).len(), hand);
            assert_eq!(s.pile(P1, "library").len(), deck);
            assert_eq!(trades_left(s.state(), P1), 0, "the turn's one Trade is made, radiant {radiant}");
        }
    }

    #[test]
    fn played_it_is_not_offered_from_the_graveyard() {
        for radiant in [false, true] {
            let mut s = scenario(json!({
                "p1": { "hand": [card_spec(SCHEMATIC, radiant), FILLER], "mana": 10, "library": filler(4) },
                "p2": { "hand": [FILLER] },
            }));
            let id = s.card(SCHEMATIC).id.clone();
            s.play(SCHEMATIC, json!({ "modes": ["Core System"] }));
            s.expect_in_zone(&id, "graveyard");
            assert!(offered_from_the_graveyard(&s, &id).is_empty(), "radiant {radiant}");
        }
    }

    mod base {
        use super::*;

        #[test]
        fn each_of_the_four_modes_adds_its_system() {
            let s = schematic_board(false, json!([FILLER]));
            let offered: Vec<Vec<String>> = s
                .plays_of(SCHEMATIC)
                .iter()
                .filter_map(|action| match action {
                    ActionBody::Play { modes, .. } => modes.clone(),
                    _ => None,
                })
                .collect();
            let words: Vec<Vec<String>> = SYSTEMS.iter().map(|(mode, _)| vec![mode.to_string()]).collect();
            assert_eq!(offered, words);

            for (mode, id) in SYSTEMS {
                let mut s = schematic_board(false, json!([FILLER]));
                s.play(SCHEMATIC, json!({ "modes": [mode] }));
                let made = systems_in_hand(&s);
                assert_eq!(made.len(), 1, "{mode}");
                assert_eq!(made[0].def_id, id);
                assert!(!made[0].radiant);
            }
        }

        #[test]
        fn a_full_hand_burns_it() {
            let mut s = schematic_board(false, filler(HAND_CAP as usize));
            assert_eq!(s.hand(P1).len(), HAND_CAP as usize + 1);

            s.play(SCHEMATIC, json!({ "modes": ["Wild System"] }));

            assert!(systems_in_hand(&s).is_empty());
            assert!(
                s.state().players[P1]
                    .graveyard
                    .iter()
                    .any(|card| card.def_id == "stinkyscape-120")
            );
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn the_chosen_one_is_radiant() {
            let mut s = schematic_board(true, json!([FILLER]));

            s.play(SCHEMATIC, json!({ "modes": ["Secure System"] }));

            let made = systems_in_hand(&s);
            assert_eq!(made.len(), 1);
            assert_eq!(made[0].def_id, "stinkyscape-118");
            assert!(made[0].radiant);
        }
    }
}
