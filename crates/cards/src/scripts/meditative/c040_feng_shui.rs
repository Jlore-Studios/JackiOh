//! Meditative #40 Feng Shui (SPEC §8.8 row 40, §10.5; R980–R987, R981–R984, R3140000, R986, R70, R2179002,
//! R451, R280, R372, R213, R214, R449, R385, R638, R983, R985, R32). ME-ELEMENT
//! (`engine/src/subsystems/feng_shui.rs`): the card judges every face-up play at §10.5 step 3 by its element
//! against its player's last (R981–R984), shows elements on readable cards while it acts (R980), and shows
//! both records through `preview` (R982). The Cry (a Field Spell's, as Core #73's, run as it is played, R1)
//! and the Activate (R384, once a turn, its controller's alone, no cost) are each one `add_to_hand` of
//! Meditative #39.1 Auspicious Rock, Radiant on the Radiant face as every other Rock source has it (M #39,
//! #43, #44); the Feng Shui stays. The Cry then sets its player's hand in a good order (R10742016;
//! `script_before_10742` keeps the replays of before, R767000). It declares no number. `script_v0_6_5b`, with no Cry, is kept for those
//! replays (R767000). Luck: `script_v0_5_11o` keeps the "You have Luck {luck}" it gave through v0.5.11r
//! (ME-LUCK, R987, R767000); no card gives Luck now (R3140000), the engine keeping `luck_of`, the flag and
//! its fixture.

use jackioh_engine::effects::align_elements;
use jackioh_engine::prelude::*;

pub const ID: &str = "meditative-040";

/// R767000: the declared number `luck` the card read through v0.5.11r (R987).
const LUCK_V0_5_11O: i32 = 1;

/// Meditative #39.1 Auspicious Rock (§7), the card its Cry adds, and its Activate until #9280.
const ROCK: &str = "meditative-039-1";

/// R982: the two "last element" preview labels — exact substrings of its last line (R280).
const YOUR_LAST: &str = "Your last element";
const THEIR_LAST: &str = "your opponent's last element";

/// R982: both records through `preview` (R280), the glyph as their `display` (R372), and "—" before
/// any play. No zone guard: the records read the same wherever the card is read.
fn preview() -> PreviewHook {
    condition_hook(|ctx| {
        vec![
            subsystems::feng_shui::element_preview(
                YOUR_LAST,
                subsystems::feng_shui::last_element(ctx.state, ctx.controller),
            ),
            subsystems::feng_shui::element_preview(
                THEIR_LAST,
                subsystems::feng_shui::last_element(ctx.state, opponent_of(ctx.controller)),
            ),
        ]
    })
}

fn judge() -> Script {
    Script {
        static_flags: Some(StaticFlags {
            feng_shui: Some(true),
            ..StaticFlags::default()
        }),
        preview: Some(preview()),
        ..Script::default()
    }
}

/// "Activate: Add an Auspicious Rock to your hand." (R384, R3140000): once a turn, free.
fn rock(radiant: bool) -> ActivationDecl {
    ActivationDecl {
        id: "rock".to_string(),
        label: if radiant {
            "Add a Radiant Auspicious Rock to your hand".to_string()
        } else {
            "Add an Auspicious Rock to your hand".to_string()
        },
        uses: ActivationUses::Count(1),
        cost: None,
        targets: Vec::new(),
        modes: Vec::new(),
        can_activate: None,
        has: None,
        run: hook(move |_ctx| vec![add_rock(radiant)]),
    }
}

fn add_rock(radiant: bool) -> Effect {
    add_to_hand(json_as(json!({ "defId": ROCK, "radiant": radiant })))
}

fn face_v0_6_5b(radiant: bool) -> Script {
    Script {
        activations: vec![rock(radiant)],
        ..judge()
    }
}

fn with_cry(script: Script, radiant: bool) -> Script {
    Script {
        cry: Some(hook(move |_ctx| vec![add_rock(radiant)])),
        ..script
    }
}

/// R10742016: the Rock first, so it is aligned with the rest.
fn aligning(radiant: bool) -> Script {
    Script {
        cry: Some(hook(move |_ctx| vec![add_rock(radiant), align_elements()])),
        ..judge()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: aligning(false),
        radiant: aligning(true),
    }
}

/// R767000: before #10742 every card kept its index's element.
pub fn script_before_10742() -> CardScripts {
    CardScripts {
        base: with_cry(judge(), false),
        radiant: with_cry(judge(), true),
    }
}

pub fn script_before_9280() -> CardScripts {
    CardScripts {
        base: with_cry(face_v0_6_5b(false), false),
        radiant: with_cry(face_v0_6_5b(true), true),
    }
}

/// R767000: the scripts v0.5.12 to v0.6.5b ran, the Activate with no Cry.
pub fn script_v0_6_5b() -> CardScripts {
    CardScripts {
        base: face_v0_6_5b(false),
        radiant: face_v0_6_5b(true),
    }
}

/// R767000: the judge with the Luck it gave through v0.5.11r and no Activate, `luck` read through the
/// declared number (R386).
fn judge_v0_5_11o() -> Script {
    Script {
        static_flags: Some(StaticFlags {
            feng_shui: Some(true),
            luck: Some(LUCK_V0_5_11O),
            ..StaticFlags::default()
        }),
        ..judge()
    }
}

/// R767000: the scripts v0.5.11r and every version before it ran.
pub fn script_v0_5_11o() -> CardScripts {
    CardScripts {
        base: judge_v0_5_11o(),
        radiant: judge_v0_5_11o(),
    }
}

// The Meditative set ships: the record is written only while it is open (R982).
#[cfg(test)]
mod tests {
    use super::{ID, THEIR_LAST, YOUR_LAST, script_before_10742};
    use jackioh_engine::effects::cast_new;
    use jackioh_engine::subsystems::activate::why_cannot_activate_ability;
    use crate::testing::*;

    use jackioh_engine::wire::PlayerId::{P1, P2};

    /// (1) Unit, index 3: 木.
    const WOOD: &str = "core-003";
    /// (1) Unit, index 11: 水.
    const WATER: &str = "core-011";
    /// (2) Unit, index 20: 土.
    const EARTH: &str = "core-020";
    /// (2) Unit, index 32: 火.
    const FIRE: &str = "core-032";

    fn feng_shui_in(s: &Scenario, viewer: PlayerId) -> PublicBackrowView {
        let view = s.view(viewer);
        let side = if viewer == P1 { view.you } else { view.opponent };
        match side.backrow.into_iter().next().flatten() {
            Some(BackrowView::Public(public)) if !public.face_down => {
                assert_eq!(public.def_id, ID);
                public
            }
            _ => panic!("Feng Shui must be public in lane 1 (§10.8)"),
        }
    }

    fn hand_element(s: &Scenario, viewer: PlayerId, def_id: &str) -> Option<CardElement> {
        match s.view(viewer).you.hand {
            HandView::Cards(cards) => cards
                .iter()
                .find(|card| card.def_id == def_id)
                .and_then(|card| card.element),
            _ => None,
        }
    }

    fn judged(s: &Scenario) -> usize {
        s.events()
            .iter()
            .filter(|event| event.event_type().as_str() == "fengShui")
            .count()
    }

    #[test]
    fn r985_r986_a_2_cost_legendary_cn_field_spell_that_declares_no_number() {
        crate::register_all();
        let def = crate::card_def(ID);
        assert_eq!(def.cost, CardCost::Fixed(2), "issue #9280");
        assert_eq!(def.type_, CardType::FieldSpell);
        assert_eq!(def.tags, vec![Tag::Cn]);
        assert_eq!(def.rarity, Rarity::Legendary);
        assert!(!def.token);
        // R3140000: its `luck` is gone with the Luck it gave, so nothing is left to tune.
        assert!(def.params.is_none());
        for text in [&def.base.text, &def.radiant.text] {
            assert!(!text.contains("Luck"), "{text}");
        }
    }

    #[test]
    fn r980_a_hand_card_shows_its_element_while_feng_shui_stands() {
        let s = scenario(json!({
            "seed": "meditative-040-r980-judge",
            "p1": { "mana": 10, "backrow": [ID], "hand": [WOOD] },
            "p2": { "hand": ["core-005"] },
        }));
        assert_eq!(hand_element(&s, P1, WOOD), Some(CardElement::Wood));
        let bare = scenario(json!({
            "seed": "meditative-040-r980-bare",
            "p1": { "mana": 10, "hand": [WOOD] },
            "p2": { "hand": ["core-005"] },
        }));
        assert_eq!(hand_element(&bare, P1, WOOD), None);
    }

    #[test]
    fn r981_r983_a_generating_play_resolves_radiant() {
        let mut s = scenario(json!({
            "seed": "meditative-040-generating",
            "p1": { "mana": 10, "backrow": [ID], "hand": [WOOD, FIRE] },
            "p2": { "hand": ["core-005"] },
        }));
        s.play(WOOD, json!({}));
        assert_eq!(judged(&s), 0);
        s.play(FIRE, json!({}));
        assert!(s.card(FIRE).radiant);
        assert_eq!(judged(&s), 1);
    }

    #[test]
    fn r981_r983_an_overcoming_play_gets_brittle_2_and_costs_10() {
        let mut s = scenario(json!({
            "seed": "meditative-040-overcoming",
            "p1": { "mana": 10, "backrow": [ID], "hand": [WOOD, EARTH] },
            "p2": { "hand": ["core-005"] },
        }));
        s.play(WOOD, json!({}));
        s.play(EARTH, json!({}));
        let earth = s.card(EARTH).clone();
        assert!(!earth.radiant);
        assert_eq!(earth.brittle.as_ref().map(|brittle| brittle.count), Some(2));
        s.expect_health(P1, 20);
        assert_eq!(judged(&s), 1);
    }

    #[test]
    fn r981_a_neutral_pair_does_nothing() {
        let mut s = scenario(json!({
            "seed": "meditative-040-neutral",
            "p1": { "mana": 10, "backrow": [ID], "hand": [WOOD, WATER] },
            "p2": { "hand": ["core-005"] },
        }));
        s.play(WOOD, json!({}));
        s.play(WATER, json!({}));
        assert!(!s.card(WATER).radiant);
        assert_eq!(judged(&s), 0);
        s.expect_health(P1, 30);
    }

    /// p1 plays Feng Shui, then its whole hand in order; how many of those plays were rewarded.
    fn rewarded_in_hand_order(radiant: bool) -> (usize, usize) {
        let mut s = scenario(json!({
            "seed": "meditative-040-aligned",
            "p1": { "mana": 10, "hand": [card_spec(ID, radiant), WOOD, EARTH, FIRE] },
            "p2": { "hand": [WATER] },
        }));
        s.state_mut().players[P1].auto_end_turn = Some(false);
        s.play(ID, json!({}));
        let hand: Vec<String> = s.hand(P1).into_iter().map(|card| card.id).collect();
        for id in &hand {
            s.state_mut().players[P1].mana.current = 10;
            s.play(id.as_str(), json!({}));
        }
        let good = s
            .events()
            .iter()
            .filter(|event| matches!(event, GameEvent::FengShui { outcome: FengShuiOutcome::Positive, .. }))
            .count();
        (good, hand.len())
    }

    #[test]
    fn r10742016_every_card_of_the_hand_played_in_order_is_rewarded() {
        for radiant in [false, true] {
            let (good, cards) = rewarded_in_hand_order(radiant);
            assert_eq!((good, cards), (4, 4), "radiant {radiant}: the three and the Rock");
        }
        crate::under_kept(ID, script_before_10742(), || assert!(rewarded_in_hand_order(false).0 < 4));
    }

    #[test]
    fn r10742016_a_later_draw_and_the_enemy_hand_keep_their_index_element() {
        let mut s = scenario(json!({
            "seed": "meditative-040-later",
            "p1": { "mana": 10, "hand": [ID, FIRE], "library": [WOOD, WOOD, WOOD] },
            "p2": { "hand": [WATER], "library": [EARTH, EARTH, EARTH] },
        }));
        s.play(ID, json!({}));
        assert!(s.card(FIRE).element.is_some());
        assert_eq!(s.card(WATER).element, None);
        s.end_turn();
        s.end_turn();
        assert_eq!(hand_element(&s, P1, WOOD), Some(CardElement::Wood));
    }

    #[test]
    fn r983_feng_shui_does_not_judge_its_own_play() {
        let mut s = scenario(json!({
            "seed": "meditative-040-own-play",
            "p1": { "mana": 10, "hand": [WOOD, ID] },
            "p2": { "hand": ["core-005"] },
        }));
        s.play(WOOD, json!({}));
        // Wood is overcome by Earth (Feng Shui itself is 土), which would punish — but the judge is
        // not on the field at step 3 of its own play.
        s.play(ID, json!({}));
        assert_eq!(judged(&s), 0);
        let judge = s.card(ID).clone();
        assert!(!judge.radiant);
        assert_eq!(judge.brittle.as_ref().map(|brittle| brittle.count), None);
        s.expect_health(P1, 30);
    }

    #[test]
    fn r984_the_base_face_judges_the_opponent() {
        let mut s = scenario(json!({
            "seed": "meditative-040-base-opponent",
            "active": "p2",
            "p1": { "backrow": [ID] },
            "p2": { "mana": 10, "hand": [WOOD, EARTH] },
        }));
        s.play(WOOD, json!({}));
        s.play(EARTH, json!({}));
        assert_eq!(judged(&s), 1);
        assert_eq!(
            s.card(EARTH).brittle.as_ref().map(|brittle| brittle.count),
            Some(2)
        );
        s.expect_health(P2, 20);
    }

    #[test]
    fn r984_the_radiant_face_rewards_you_and_punishes_the_opponent_for_20() {
        let mut s = scenario(json!({
            "seed": "meditative-040-radiant-reward",
            "p1": { "mana": 10, "backrow": [card_spec(ID, true)], "hand": [WOOD, FIRE] },
            "p2": { "hand": ["core-005"] },
        }));
        s.play(WOOD, json!({}));
        s.play(FIRE, json!({}));
        assert!(s.card(FIRE).radiant);
        assert_eq!(judged(&s), 1);
        let mut s = scenario(json!({
            "seed": "meditative-040-radiant-punish",
            "active": "p2",
            "p1": { "backrow": [card_spec(ID, true)] },
            "p2": { "mana": 10, "hand": [WOOD, EARTH] },
        }));
        s.play(WOOD, json!({}));
        s.play(EARTH, json!({}));
        assert_eq!(
            s.card(EARTH).brittle.as_ref().map(|brittle| brittle.count),
            Some(2)
        );
        s.expect_health(P2, 10);
        assert_eq!(judged(&s), 1);
    }

    #[test]
    fn r280_r982_the_last_element_lines_show_a_dash_then_the_glyph() {
        crate::register_all();
        for radiant in [false, true] {
            let mut s = scenario(json!({
                "seed": format!("meditative-040-lines-{radiant}"),
                "p1": { "mana": 10, "backrow": [card_spec(ID, radiant)], "hand": [WOOD] },
                "p2": { "hand": ["core-005"] },
            }));
            let def = crate::card_def(ID);
            let text = if radiant {
                &def.radiant.text
            } else {
                &def.base.text
            };
            for viewer in [P1, P2] {
                let preview = feng_shui_in(&s, viewer).preview;
                assert_eq!(
                    js(&preview),
                    json!([
                        { "label": YOUR_LAST, "value": 0, "display": "—" },
                        { "label": THEIR_LAST, "value": 0, "display": "—" },
                    ]),
                    "{viewer} reads two dashes before any play"
                );
                for entry in preview.unwrap_or_default() {
                    assert!(text.contains(&entry.label), "{}", entry.label);
                }
            }
            s.play(WOOD, json!({}));
            assert_eq!(
                js(&feng_shui_in(&s, P1).preview),
                json!([
                    { "label": YOUR_LAST, "value": 3, "display": "木" },
                    { "label": THEIR_LAST, "value": 0, "display": "—" },
                ])
            );
        }
    }

    #[test]
    fn r3140000_it_gives_no_luck_to_either_player() {
        for radiant in [false, true] {
            let s = scenario(json!({
                "seed": "meditative-040-no-luck",
                "p1": { "mana": 10, "backrow": [card_spec(ID, radiant)] },
                "p2": { "hand": ["core-005"] },
            }));
            assert_eq!(luck_of(s.state(), P1), 0, "radiant {radiant}");
            assert_eq!(luck_of(s.state(), P2), 0, "radiant {radiant}");
        }
    }

    fn as_printed_through_v0_5_11o(def: &mut CardDef) {
        def.cost = CardCost::Fixed(2);
        def.params = Some(vec![json_as(json!({
            "key": "luck", "base": 1, "radiant": 1, "better": "up", "step": 1, "min": 1,
        }))]);
    }

    #[test]
    fn r767000_r987_a_game_on_v0_5_11o_keeps_luck_1_for_its_controller_alone_tuned_by_its_param() {
        crate::under_kept_as(ID, super::script_v0_5_11o(), as_printed_through_v0_5_11o, || {
            let mut s = scenario(json!({
                "seed": "meditative-040-luck",
                "p1": { "mana": 10, "backrow": [ID] },
                "p2": { "hand": ["core-005"] },
            }));
            assert_eq!(luck_of(s.state(), P1), 1);
            assert_eq!(luck_of(s.state(), P2), 0);
            step_param(s.card_mut(ID), "luck", 1);
            assert_eq!(luck_of(s.state(), P1), 2);
        });
    }

    fn apply_for_p1(s: &mut Scenario, effects: &[Effect]) -> Vec<GameEvent> {
        let mut rng = create_rng(&s.state().seed, s.state().rng_cursor);
        let mut events: Vec<GameEvent> = Vec::new();
        {
            let mut sink = EngineSink::new(s.state_mut(), &mut events, &mut rng);
            {
                let mut ctx = make_context(
                    &mut sink,
                    None,
                    HookOptions {
                        controller: Some(P1),
                        ..HookOptions::default()
                    },
                );
                apply_effects(effects, &mut ctx);
            }
            settle(&mut sink, SettleOptions::default());
        }
        s.state_mut().rng_cursor = rng.cursor();
        events
    }

    fn last(s: &Scenario, player: PlayerId) -> Option<CardElement> {
        jackioh_engine::subsystems::feng_shui::last_element(s.state(), player)
    }

    fn judged_game(seed: &str, hand: Value) -> Scenario {
        scenario(json!({
            "seed": seed,
            "p1": { "mana": 10, "backrow": [ID], "hand": hand, "library": ["core-005", "core-005"] },
            "p2": { "hand": ["core-005"], "library": ["core-005", "core-005"] },
        }))
    }

    #[test]
    fn r980_elements_follow_the_hetu_rule_on_the_index_s_last_digit() {
        use jackioh_engine::subsystems::feng_shui::{element_of, element_of_index};
        crate::register_all();
        // 1 and 6 水, 2 and 7 火, 3 and 8 木, 4 and 9 金, 5 and 0 土.
        let hetu = [
            ("1", CardElement::Water),
            ("6", CardElement::Water),
            ("2", CardElement::Fire),
            ("17", CardElement::Fire),
            ("3", CardElement::Wood),
            ("28", CardElement::Wood),
            ("4", CardElement::Metal),
            ("39", CardElement::Metal),
            ("5", CardElement::Earth),
            ("40", CardElement::Earth),
            ("39.2", CardElement::Fire),
        ];
        for (index, element) in hetu {
            assert_eq!(element_of_index(index), element, "index {index}");
        }
        let s = judged_game("meditative-040-hetu", json!([WOOD]));
        for (def_id, element) in [
            (WOOD, CardElement::Wood),
            (WATER, CardElement::Water),
            (EARTH, CardElement::Earth),
            (FIRE, CardElement::Fire),
            (ID, CardElement::Earth),
        ] {
            assert_eq!(element_of(s.state(), def_id), element, "{def_id}");
        }
    }

    #[test]
    fn r981_r982_a_cast_is_judged_and_recorded() {
        // Wood is recorded; a cast Conjure KY (index 57: 火) is judged against it and rewarded.
        const CONJURE_KY: &str = "core-057";
        let mut s = judged_game("meditative-040-cast", json!([WOOD, "core-005"]));
        s.play(WOOD, json!({}));
        let events = apply_for_p1(&mut s, &[cast_new(json_as(json!({ "def": CONJURE_KY })))]);
        let verdicts: Vec<FengShuiOutcome> = events
            .iter()
            .filter_map(|event| match event {
                GameEvent::FengShui {
                    outcome, player: P1, ..
                } => Some(*outcome),
                _ => None,
            })
            .collect();
        assert_eq!(verdicts, vec![FengShuiOutcome::Positive]);
        assert_eq!(last(&s, P1), Some(CardElement::Fire), "the cast is recorded");
    }

    #[test]
    fn r982_the_record_is_written_with_nothing_previewed_since_the_set_shipped() {
        assert!(set_ships(SetName::Meditative));
        let mut s = judged_game("meditative-040-shipped", json!([WOOD, FIRE]));
        assert_eq!(last(&s, P1), None);
        s.play(WOOD, json!({}));
        assert_eq!(last(&s, P1), Some(CardElement::Wood));
        s.play(FIRE, json!({}));
        assert_eq!(last(&s, P1), Some(CardElement::Fire));
        assert_eq!(judged(&s), 1);
    }

    #[test]
    fn r981_a_first_play_does_nothing() {
        let mut s = judged_game("meditative-040-first", json!([EARTH, "core-005"]));
        s.play(EARTH, json!({}));
        assert_eq!(judged(&s), 0);
        let earth = s.card(EARTH).clone();
        assert!(!earth.radiant);
        assert_eq!(earth.brittle.as_ref().map(|brittle| brittle.count), None);
        s.expect_health(P1, 30);
        assert_eq!(last(&s, P1), Some(CardElement::Earth), "but it is recorded");
    }

    #[test]
    fn r983_the_hit_lands_at_step_7_after_card_resolved() {
        let mut s = judged_game("meditative-040-order", json!([WOOD, EARTH]));
        s.play(WOOD, json!({}));
        let mark = s.events().len();
        s.play(EARTH, json!({}));
        let events = &s.events()[mark..];
        let resolved = events
            .iter()
            .rposition(|event| matches!(event, GameEvent::CardResolved { .. }))
            .expect("the play resolved");
        let hit = events
            .iter()
            .position(|event| matches!(event, GameEvent::Damage { .. }))
            .expect("the hit");
        assert!(resolved < hit, "{events:?}");
        s.expect_health(P1, 20);
    }

    #[test]
    fn r982_a_face_down_trap_play_is_neither_judged_nor_recorded() {
        // Sheepish, index 41 (水), would be generated by nothing and overcome nothing from 木 — but
        // it is set face-down, so it is not judged at all and the record stays 木.
        const SHEEPISH: &str = "core-041";
        let mut s = judged_game("meditative-040-trap", json!([WOOD, SHEEPISH]));
        s.play(WOOD, json!({}));
        s.play(SHEEPISH, json!({ "zone": 2, "row": "backrow" }));
        assert_eq!(judged(&s), 0);
        assert_eq!(last(&s, P1), Some(CardElement::Wood));
    }

    #[test]
    fn r983_a_countered_play_keeps_step_3_but_is_not_recorded_and_takes_no_damage() {
        const COUNTERSPELL: &str = "classic-017";
        const CONJURE_KY: &str = "core-057"; // Conjure KY: index 57: 火, generated by 木
        // Stockpile: index 5: 土, overcome by 木.
        for (spell, rewarded) in [(CONJURE_KY, true), (STOCKPILE, false)] {
            let mut s = scenario(json!({
                "seed": format!("meditative-040-countered-{spell}"),
                "p1": { "mana": 10, "backrow": [ID], "hand": [WOOD, spell, "core-008"], "library": ["core-008"] },
                "p2": {
                    "hand": ["core-008"],
                    "backrow": [{ "def": COUNTERSPELL, "lane": 1 }],
                    "library": ["core-008"],
                },
            }));
            s.play(WOOD, json!({}));
            let played = s
                .hand(P1)
                .into_iter()
                .find(|card| card.def_id == spell)
                .expect("the Spell")
                .id;
            s.play(&played, json!({}));
            assert!(
                s.events()
                    .iter()
                    .any(|event| matches!(event, GameEvent::Countered { .. })),
                "{spell} is countered"
            );
            let card = s.card(&played).clone();
            if rewarded {
                assert!(card.radiant, "the reward stays on the countered card");
            } else {
                assert_eq!(card.brittle.as_ref().map(|brittle| brittle.count), Some(2));
            }
            assert_eq!(last(&s, P1), Some(CardElement::Wood), "not recorded");
            s.expect_health(P1, 30);
        }
    }

    #[test]
    fn r984_two_feng_shuis_punish_twice() {
        let mut s = scenario(json!({
            "seed": "meditative-040-twice",
            "p1": { "mana": 10, "backrow": [ID, ID], "hand": [WOOD, EARTH] },
            "p2": { "hand": ["core-005"] },
        }));
        s.play(WOOD, json!({}));
        s.play(EARTH, json!({}));
        assert_eq!(judged(&s), 2);
        s.expect_health(P1, 10);
    }

    #[test]
    fn r982_the_feng_shui_event_is_public() {
        let mut s = judged_game("meditative-040-public", json!([WOOD, FIRE]));
        let judge = s.backrow(P1, 1).expect("the judge").id;
        s.play(WOOD, json!({}));
        s.play(FIRE, json!({}));
        let fire = s.card(FIRE).id.clone();
        let wanted = GameEvent::FengShui {
            instance_id: fire,
            source_id: judge,
            player: P1,
            outcome: FengShuiOutcome::Positive,
        };
        for viewer in [P1, P2] {
            assert!(
                s.view(viewer).events.contains(&wanted),
                "{viewer} reads the judgement whole"
            );
        }
    }

    #[test]
    fn r985_the_hidden_numbers_are_engine_config() {
        assert_eq!((FENG_SHUI_DAMAGE.base, FENG_SHUI_DAMAGE.radiant), (10, 20));
        assert_eq!(FENG_SHUI_BRITTLE, 2);
        assert_eq!(HETU_ELEMENTS.len(), 10);
        crate::register_all();
        let def = crate::card_def(ID);
        for text in [&def.base.text, &def.radiant.text] {
            assert!(
                !text.contains("10") && !text.contains("20") && !text.contains("Brittle"),
                "{text}"
            );
        }
    }

    #[test]
    fn r986_elements_match_no_tag_filter() {
        for glyph in [
            "水", "火", "木", "金", "土", "Water", "Fire", "Wood", "Metal", "Earth",
        ] {
            assert!(glyph.parse::<Tag>().is_err(), "{glyph} is no tag");
        }
        // While it stands, a card's tags are its printed ones.
        let s = judged_game("meditative-040-tags", json!([WOOD]));
        let wood = s.card(WOOD).clone();
        assert_eq!(tags_of(s.state(), &wood), crate::card_def(WOOD).tags);
    }

    #[test]
    fn r984_the_radiant_face_never_punishes_you_nor_rewards_the_opponent() {
        let mut s = scenario(json!({
            "seed": "meditative-040-radiant-only-mine",
            "p1": { "mana": 10, "backrow": [card_spec(ID, true)], "hand": [WOOD, EARTH] },
            "p2": { "hand": ["core-005"] },
        }));
        s.play(WOOD, json!({}));
        s.play(EARTH, json!({}));
        assert_eq!(judged(&s), 0, "your overcoming play goes unpunished");
        assert_eq!(s.card(EARTH).brittle.as_ref().map(|brittle| brittle.count), None);
        s.expect_health(P1, 30);
        let mut s = scenario(json!({
            "seed": "meditative-040-radiant-only-theirs",
            "active": "p2",
            "p1": { "backrow": [card_spec(ID, true)] },
            "p2": { "mana": 10, "hand": [WOOD, FIRE] },
        }));
        s.play(WOOD, json!({}));
        s.play(FIRE, json!({}));
        assert_eq!(judged(&s), 0, "the opponent's generating play goes unrewarded");
        assert!(!s.card(FIRE).radiant);
    }
    const ROCK_ID: &str = "meditative-039-1";

    fn standing(seed: &str, radiant: bool, hand: Value) -> Scenario {
        scenario(json!({
            "seed": seed,
            "p1": {
                "mana": 10,
                "backrow": [card_spec(ID, radiant)],
                "hand": hand,
                "library": ["core-005", "core-005", "core-005"],
            },
            "p2": { "hand": ["core-005"], "library": ["core-005", "core-005", "core-005"] },
        }))
    }

    fn rocks_of(s: &Scenario, player: PlayerId) -> Vec<CardInstance> {
        s.hand(player).into_iter().filter(|card| card.def_id == ROCK_ID).collect()
    }

    fn listed_for(s: &Scenario, player: PlayerId) -> bool {
        let id = s.card(ID).id.clone();
        legal_actions(s.state(), player)
            .into_iter()
            .any(|body| matches!(body, ActionBody::Activate { instance_id, .. } if instance_id == id))
    }

    /// R767000: `run` under the script kept from before issue #9280, which had the Activate.
    fn with_the_activate(run: impl FnOnce()) {
        crate::under_kept(ID, super::script_before_9280(), run);
    }

    #[test]
    fn issue_9280_neither_face_has_an_activate() {
        for radiant in [false, true] {
            let mut s = standing("meditative-040-no-activate", radiant, json!(["core-005"]));
            assert!(!listed_for(&s, P1), "radiant {radiant}");
            s.expect_refused_with(|s| s.activate(ID, json!({})), "that card has no Activate ability");
            assert!(rocks_of(&s, P1).is_empty(), "radiant {radiant}");
        }
    }

    #[test]
    fn r384_r3140000_activate_adds_an_auspicious_rock_to_your_hand_once_a_turn_and_the_feng_shui_stays() {
        with_the_activate(|| {
            let mut s = standing("meditative-040-activate", false, json!(["core-005"]));
            let id = s.card(ID).id.clone();
            let mana = s.view(P1).you.mana.current;
            let hand = s.hand(P1).len();
            assert!(listed_for(&s, P1));
            s.activate(ID, json!({}));
            let rocks = rocks_of(&s, P1);
            assert_eq!(rocks.len(), 1);
            assert!(!rocks[0].radiant);
            assert_eq!(s.hand(P1).len(), hand + 1);
            assert_eq!(s.view(P1).you.mana.current, mana, "the Activate is free");
            s.expect_in_zone(&id, "field");
            assert!(!listed_for(&s, P1));
            let refused = why_cannot_activate_ability(s.state(), P1, &id, None).err().map(|error| error.message);
            assert_eq!(refused.as_deref(), Some("that ability has already been used this turn"));
            s.end_turn();
            s.end_turn();
            assert!(listed_for(&s, P1));
            s.activate(ID, json!({}));
            assert_eq!(rocks_of(&s, P1).len(), 2);
        });
    }

    #[test]
    fn r384_r3140000_the_radiant_face_adds_a_radiant_rock() {
        with_the_activate(|| {
            let mut s = standing("meditative-040-activate-radiant", true, json!(["core-005"]));
            s.activate(ID, json!({}));
            let rocks = rocks_of(&s, P1);
            assert_eq!(rocks.len(), 1);
            assert!(rocks[0].radiant);
        });
    }

    fn played(seed: &str, radiant: bool) -> Scenario {
        let mut s = scenario(json!({
            "seed": seed,
            "p1": {
                "mana": 10,
                "hand": [card_spec(ID, radiant), "core-005"],
                "library": ["core-005", "core-005", "core-005"],
            },
            "p2": { "hand": ["core-005"], "library": ["core-005", "core-005", "core-005"] },
        }));
        s.play(ID, json!({}));
        s
    }

    #[test]
    fn played_its_cry_adds_an_auspicious_rock() {
        for radiant in [false, true] {
            let mut s = played("meditative-040-cry", radiant);
            s.expect_in_zone(ID, "field");
            let rocks = rocks_of(&s, P1);
            assert_eq!(rocks.len(), 1, "radiant {radiant}");
            assert_eq!(rocks[0].radiant, radiant);
        }
    }

    /// R767000: before issue #9280 the Activate added another the turn it was played.
    #[test]
    fn r767000_the_script_kept_from_before_9280_adds_one_as_it_is_played_and_one_by_its_activate() {
        with_the_activate(|| {
            for radiant in [false, true] {
                let mut s = played("meditative-040-cry", radiant);
                assert_eq!(rocks_of(&s, P1).len(), 1, "radiant {radiant}");
                s.activate(ID, json!({}));
                let rocks = rocks_of(&s, P1);
                assert_eq!(rocks.len(), 2, "radiant {radiant}");
                assert!(rocks.iter().all(|rock| rock.radiant == radiant));
            }
        });
    }

    /// R767000: through v0.6.5b it had no Cry: played, it adds no Rock until it is activated.
    #[test]
    fn r767000_the_script_kept_for_v0_6_5b_adds_no_rock_as_it_is_played() {
        crate::under_kept(ID, super::script_v0_6_5b(), || {
            for radiant in [false, true] {
                let mut s = played("meditative-040-kept", radiant);
                assert!(rocks_of(&s, P1).is_empty(), "radiant {radiant}");
                s.activate(ID, json!({}));
                assert_eq!(rocks_of(&s, P1).len(), 1);
            }
        });
    }

    #[test]
    fn r384_only_its_controller_activates_it() {
        with_the_activate(|| {
            let mut s = standing("meditative-040-theirs-to-use", false, json!(["core-005"]));
            s.end_turn();
            assert_eq!(s.state().active, P2);
            let id = s.card(ID).id.clone();
            let refused =
                why_cannot_activate_ability(s.state(), P2, &id, Some("rock")).err().map(|error| error.message);
            assert_eq!(refused.as_deref(), Some("that card is not yours"));
            assert!(!listed_for(&s, P2));
        });
    }

    #[test]
    fn r3140000_a_full_hand_burns_the_rock() {
        with_the_activate(|| {
            let hand: Vec<Value> = (0..HAND_CAP).map(|_| json!("core-005")).collect();
            let mut s = standing("meditative-040-full", false, json!(hand));
            assert_eq!(s.hand(P1).len() as i32, HAND_CAP);
            s.activate(ID, json!({}));
            assert_eq!(s.hand(P1).len() as i32, HAND_CAP);
            assert!(rocks_of(&s, P1).is_empty());
            let burned = |event: &GameEvent| matches!(event, GameEvent::Burned { def_id, .. } if def_id == ROCK_ID);
            assert!(s.events().iter().any(burned));
            s.expect_in_zone(ID, "field");
            assert!(!listed_for(&s, P1), "the use is spent all the same");
        });
    }

    #[test]
    fn r3140000_the_activate_is_no_play_so_it_is_neither_judged_nor_recorded() {
        with_the_activate(|| {
            let mut s = standing("meditative-040-no-record", false, json!([WOOD]));
            s.activate(ID, json!({}));
            assert_eq!(last(&s, P1), None);
            assert_eq!(judged(&s), 0);
            s.play(WOOD, json!({}));
            assert_eq!(last(&s, P1), Some(CardElement::Wood));
        });
    }

    #[test]
    fn r3140000_a_rock_roll_with_it_standing_is_the_plain_one() {
        crate::register_all();
        const ROLLS: [&str; 3] = ["meditative-039-3", "meditative-039-2", "meditative-039-4"];
        for n in 0..30 {
            let seed = format!("meditative-040-no-luck-roll-{n}");
            let mut ranks = Vec::new();
            for judge in [false, true] {
                let backrow = if judge { json!([ID]) } else { json!([]) };
                let mut s = scenario(json!({
                    "seed": seed,
                    "p1": { "hand": [ROCK_ID, "core-005"], "backrow": backrow },
                    "p2": { "hand": ["core-005"] },
                }));
                s.play(ROCK_ID, json!({}));
                ranks.push(ROLLS.iter().position(|id| s.hand(P1).iter().any(|card| card.def_id == *id)));
            }
            assert_eq!(ranks[0], ranks[1], "{seed}: no Luck, so the same roll");
        }
    }

    #[test]
    fn r767000_r987_a_game_on_v0_5_11o_adds_a_roll_to_best_of_rolls_but_not_to_a_pool_pick() {
        crate::register_all();
        crate::under_kept_as(ID, super::script_v0_5_11o(), as_printed_through_v0_5_11o, || {
            const ROLLS: [&str; 3] = ["meditative-039-3", "meditative-039-2", "meditative-039-4"];
            let rank = |s: &Scenario| -> usize {
                s.hand(P1)
                    .iter()
                    .find_map(|card| ROLLS.iter().position(|id| *id == card.def_id))
                    .expect("a roll")
            };
            let (mut worse_never, mut better_once) = (true, false);
            for n in 0..30 {
                let seed = format!("meditative-040-luck-roll-{n}");
                let mut plain = scenario(
                    json!({ "seed": seed, "p1": { "hand": [ROCK_ID, "core-005"] }, "p2": { "hand": ["core-005"] } }),
                );
                plain.play(ROCK_ID, json!({}));
                let mut lucky = scenario(json!({
                    "seed": seed,
                    "p1": { "hand": [ROCK_ID, "core-005"], "backrow": [ID] },
                    "p2": { "hand": ["core-005"] },
                }));
                lucky.play(ROCK_ID, json!({}));
                worse_never &= rank(&lucky) >= rank(&plain);
                better_once |= rank(&lucky) > rank(&plain);
            }
            assert!(
                worse_never && better_once,
                "Luck 1 is a second roll, the better kept"
            );
            // A pool pick is no roll: H1B Printer prints the same card with Feng Shui standing or not.
            const PRINTER: &str = "meditative-038";
            let printed = |with_judge: bool| -> Vec<String> {
                let mut backrow = vec![json!({ "def": PRINTER, "lane": 1 })];
                if with_judge {
                    backrow.push(json!({ "def": ID, "lane": 2 }));
                }
                let mut s = scenario(json!({
                    "seed": "meditative-040-luck-pool",
                    "p1": { "hand": ["core-005"], "backrow": backrow, "library": ["core-005", "core-005"] },
                    "p2": { "hand": ["core-005"], "library": ["core-005", "core-005"] },
                }));
                s.start_turn();
                collect_events!(s.events(), GameEvent::AddedToHand { def_id, .. } => def_id.clone())
            };
            assert_eq!(printed(true), printed(false));
        });
    }
}
