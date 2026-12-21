//! SPEC §8.12 S+ #63 Overdrive Dome (R3556000, R3556001, R3556008, R4665002, R8566009; R62, R1420, R386,
//! R767000, §6.2).
//! Dormant `dormant` turns (R3556000). Awake (R3556008), every Unit of its controller's gains Charge and
//! Windfury (as S #23's aura), their Spells resolve `spellEcho` more times (R3556001), and each of their
//! numbered Activates may be used `activateUses` more times a turn (R8566009, from #8566). The base
//! face is its controller's alone (R4665002); through v0.6.12c it reached both sides' Units and
//! Spells (`SpellEchoAura.both`), kept as `script_v0_6_12c` (R767000).

use jackioh_engine::prelude::*;

pub const ID: &str = "stinkyscapeplus-063";

/// "Dormant for 2 turns", the printed countdown its declared `dormant` tunes (R386).
const DORMANT_TURNS: i32 = 2;
const RADIANT_DORMANT_TURNS: i32 = 1;
const SPELL_ECHO: i32 = 2;
/// R8566009: "your Activates +1", the extra uses a turn its declared `activateUses` tunes (R386).
const ACTIVATE_USES: i32 = 1;

/// R3556008, R4665002: Charge and Windfury on its controller's Units, every Unit with `everyone` (the
/// v0.6.12c base face), read through the layers while awake.
fn overdrive_aura(everyone: bool) -> AuraHook {
    aura_hook(move |args| {
        let controller = args.self_.controller;
        let state = args.state;
        vec![AuraEntry {
            applies: Box::new(move |unit: &CardInstance| {
                in_units_row_or_standing(state, unit) && (everyone || unit.controller == controller)
            }),
            mod_: StatMod {
                keywords: Some(vec![Keyword::Charge, Keyword::Windfury]),
                ..StatMod::default()
            },
        }]
    })
}

/// R4665002: `everyone`, both sides' Units and Spells (the v0.6.12c base face); `turns`, the countdown;
/// `activates`, #8566's extra Activate uses (R8566009).
fn overdrive(everyone: bool, turns: i32, activates: bool) -> Script {
    Script {
        static_flags: Some(StaticFlags {
            slumber: Some(SlumberText {
                turns: Some(turns),
                wakes_by: None,
            }),
            spell_echo_aura: Some(SpellEchoAura {
                amount: SPELL_ECHO,
                both: everyone.then_some(true),
            }),
            activate_uses_aura: activates.then_some(ACTIVATE_USES),
            ..StaticFlags::default()
        }),
        aura: Some(overdrive_aura(everyone)),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    // R4665002: both faces reach only their controller's, the Radiant face asleep 1 turn.
    CardScripts {
        base: overdrive(false, DORMANT_TURNS, true),
        radiant: overdrive(false, RADIANT_DORMANT_TURNS, true),
    }
}

/// Before Vainglorious Balance Changes II (#8566): no extra Activate uses (R8566009), kept for replays.
pub fn script_before_balance_vg_ii() -> CardScripts {
    CardScripts {
        base: overdrive(false, DORMANT_TURNS, false),
        radiant: overdrive(false, RADIANT_DORMANT_TURNS, false),
    }
}

/// R767000, R4665002: through v0.6.12c the base face reached both sides and the Radiant slept 2 turns.
pub fn script_v0_6_12c() -> CardScripts {
    CardScripts {
        base: overdrive(true, DORMANT_TURNS, false),
        radiant: overdrive(false, DORMANT_TURNS, false),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::*;

    const BODY: &str = "stand-in (1) 4/4 R12/12";
    const ZAP: &str = "core-044";

    fn dome(radiant: bool, seed: &str) -> Scenario {
        let mut s = weapon_board(
            seed,
            json!({
                "mana": 10,
                "hand": [card_spec(ID, radiant)],
                "field": [BODY],
                "library": filler(6),
            }),
            json!({
                "field": [BODY],
                "library": filler(6),
            }),
        );
        s.play(ID, json!({ "zone": 1 }));
        s
    }

    fn has(s: &Scenario, player: PlayerId, lane: i32, kind: KeywordKind) -> bool {
        let id = s.unit(player, lane).expect("a Unit there").id;
        s.stats(id.as_str()).keywords.iter().any(|keyword| keyword.kind() == kind)
    }

    fn zaps(radiant: bool, seed: &str) -> Scenario {
        let mut s = weapon_board(
            seed,
            json!({
                "mana": 10,
                "hand": [card_spec(ID, radiant), ZAP],
                "field": [BODY],
                "library": filler(6),
            }),
            json!({
                "hand": [ZAP],
                "field": [BODY],
                "library": filler(6),
            }),
        );
        s.play(ID, json!({ "zone": 1 }));
        s
    }

    /// R3556001, R4665002: awake, p1's Zap resolves three times and p2's, on p2's turn, once.
    fn only_p1_echoes(s: &mut Scenario) {
        s.play(ZAP, json!({ "targets": [{ "pick": "hero", "player": "p2" }] }));
        s.answer(json!("hero:p2"));
        s.answer(json!("hero:p2"));
        s.expect_health(P2, HERO_HEALTH - 12);
        s.end_turn();
        s.play(ZAP, json!({ "targets": [{ "pick": "hero", "player": "p1" }] }));
        s.expect_health(P1, HERO_HEALTH - 4);
    }

    mod base {
        use super::*;

        #[test]
        fn r3556000_dormant_for_two_turns_nothing_applies() {
            let s = dome(false, "s63-sleep");
            assert_eq!(slumber_turns_of(s.card(ID)), Some(2));
            assert!(!has(&s, P1, 1, KeywordKind::Charge), "Dormant: no Charge yet");
            assert!(!has(&s, P2, 1, KeywordKind::Windfury), "Dormant: no Windfury yet");
        }

        #[test]
        fn r3556000_an_upgrade_of_its_dormant_number_shortens_the_countdown() {
            let mut tuned = weapon_board(
                "s63-tune",
                json!({
                    "mana": 10,
                    "hand": [card_spec(ID, false)],
                    "field": [BODY],
                    "library": filler(6),
                }),
                json!({
                    "field": [BODY],
                    "library": filler(6),
                }),
            );
            // An Upgrade moves the declared dormant down (R386): 2 becomes 1.
            upgrade_number(&mut tuned, ID, "dormant");
            tuned.play(ID, json!({ "zone": 1 }));
            assert_eq!(slumber_turns_of(tuned.card(ID)), Some(1));
        }

        #[test]
        fn r3556008_r4665002_awake_only_its_controllers_units_have_charge_and_windfury() {
            let mut s = dome(false, "s63-awake");
            next_turn_of(&mut s, P1);
            assert_eq!(slumber_turns_of(s.card(ID)), Some(1), "still Dormant after one own turn");
            next_turn_of(&mut s, P1);
            assert_eq!(slumber_turns_of(s.card(ID)), None, "awake on the second own turn");
            assert!(has(&s, P1, 1, KeywordKind::Charge), "its Unit has Charge");
            assert!(has(&s, P1, 1, KeywordKind::Windfury), "its Unit has Windfury");
            assert!(!has(&s, P2, 1, KeywordKind::Charge), "the enemy's has no Charge");
            assert!(
                !has(&s, P2, 1, KeywordKind::Windfury),
                "the enemy's has no Windfury"
            );
        }

        #[test]
        fn r3556001_r4665002_awake_only_its_controllers_spells_echo_twice_more() {
            let mut s = zaps(false, "s63-echo");
            next_turn_of(&mut s, P1);
            next_turn_of(&mut s, P1);
            only_p1_echoes(&mut s);
        }

        /// R767000, R4665002: through v0.6.12c the base face reached both sides' Units and Spells.
        #[test]
        fn r767000_r4665002_the_script_kept_for_v0_6_12c_reaches_both_sides() {
            crate::under_kept(ID, script_v0_6_12c(), || {
                let mut s = zaps(false, "s63-kept");
                next_turn_of(&mut s, P1);
                next_turn_of(&mut s, P1);
                for player in [P1, P2] {
                    assert!(
                        has(&s, player, 1, KeywordKind::Charge),
                        "{player:?}'s Unit has Charge"
                    );
                }
                s.play(ZAP, json!({ "targets": [{ "pick": "hero", "player": "p2" }] }));
                s.answer(json!("hero:p2"));
                s.answer(json!("hero:p2"));
                s.expect_health(P2, HERO_HEALTH - 12);
                s.end_turn();
                s.play(ZAP, json!({ "targets": [{ "pick": "hero", "player": "p1" }] }));
                s.answer(json!("hero:p1"));
                s.answer(json!("hero:p1"));
                s.expect_health(P1, HERO_HEALTH - 12);
            });
        }
    }

    /// R8566009: Jay Sharpshooter's "Activate: Pay (1) to deal 3 Pierce damage" on each side.
    const JAY: &str = "felinorsvshumans-053";

    fn jays() -> Scenario {
        let mut s = weapon_board(
            "s63-activates",
            json!({
                "mana": 10,
                "hand": [card_spec(ID, true)],
                "field": [BODY, { "def": JAY, "lane": 2 }],
                "library": filler(6),
            }),
            json!({
                "mana": 10,
                "field": [BODY, { "def": JAY, "lane": 2 }],
                "library": filler(6),
            }),
        );
        s.play(ID, json!({ "zone": 1 }));
        next_turn_of(&mut s, P1);
        assert_eq!(slumber_turns_of(s.card(ID)), None, "awake");
        s
    }

    fn jay_uses_left(s: &Scenario, player: PlayerId) -> Option<i32> {
        let jay = s.unit(player, 2).expect("Jay").id;
        let card = s.card(jay.as_str());
        jackioh_engine::subsystems::activation_views_for(s.state(), player, &card)
            .and_then(|views| views.first().and_then(|view| view.uses_left))
    }

    mod activates {
        use super::*;

        #[test]
        fn r8566009_awake_its_controllers_once_a_turn_activate_may_be_used_twice() {
            let mut s = jays();
            assert_eq!(jay_uses_left(&s, P1), Some(2));
            let jay = s.unit(P1, 2).expect("Jay").id;
            s.activate(jay.as_str(), json!({ "targets": pick::hero(P2) }));
            s.activate(jay.as_str(), json!({ "targets": pick::hero(P2) }));
            s.expect_health(P2, HERO_HEALTH - 6);
            s.expect_refused(|s| s.activate(jay.as_str(), json!({ "targets": pick::hero(P2) })));
        }

        #[test]
        fn r8566009_the_enemys_activates_keep_their_printed_uses() {
            let mut s = jays();
            s.end_turn();
            assert_eq!(jay_uses_left(&s, P2), Some(1));
        }

        #[test]
        fn r8566009_dormant_it_grants_nothing() {
            let mut s = weapon_board(
                "s63-activates-dormant",
                json!({
                    "mana": 10,
                    "hand": [card_spec(ID, false)],
                    "field": [BODY, { "def": JAY, "lane": 2 }],
                    "library": filler(6),
                }),
                json!({ "field": [BODY], "library": filler(6) }),
            );
            s.play(ID, json!({ "zone": 1 }));
            assert_eq!(jay_uses_left(&s, P1), Some(1));
        }

        #[test]
        fn r8566009_the_script_kept_from_before_balance_vg_ii_grants_no_extra_use() {
            crate::under_kept(ID, script_before_balance_vg_ii(), || {
                let s = jays();
                assert_eq!(jay_uses_left(&s, P1), Some(1));
            });
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn r3556008_r3556001_r4665002_radiant_dormant_for_one_turn_then_only_its_controllers() {
            let mut s = zaps(true, "s63-radiant");
            assert_eq!(slumber_turns_of(s.card(ID)), Some(1));
            next_turn_of(&mut s, P1);
            assert_eq!(slumber_turns_of(s.card(ID)), None, "awake on the next own turn");
            assert!(has(&s, P1, 1, KeywordKind::Charge), "its Unit has Charge");
            assert!(!has(&s, P2, 1, KeywordKind::Charge), "the enemy's has none");
            only_p1_echoes(&mut s);
        }
    }
}
