//! SPEC §8.10 Stinkyscape 116 Megabase (§4.1, §6.2, R81, R384, R386, R640, R1220, R1840005, R1853000,
//! R2657000, R767000, R5113000). Quickdraw (`StaticFlags.quickdraw`): it starts in the opening hand.
//! Immutable, so nothing tunes it and its numbers are printed constants here (R386); Untributable (R1220).
//! Can't Defend keeps it out of Defense Position. Activate, once a turn (R9131015): `gain_market_credits`
//! of 16 (Radiant 32) for its controller and 8 for the opponent, the first gain opening the Marketplace. Death:
//! each gains 100 (Radiant 200). `script_before_10232` keeps 20 (40), 10 and 10000 on both faces,
//! `script_before_9686` its 15 (30), and `script_before_9131` the three modes and the Death's 100 (200).

use jackioh_engine::effects::gain_market_credits;
use jackioh_engine::prelude::*;

pub const ID: &str = "stinkyscape-116";

const CREDITS: &str = "credits";
const OWN_CREDITS: i32 = 16;
const RADIANT_OWN_CREDITS: i32 = 32;
const OPPONENT_CREDITS: i32 = 8;
const DEATH_CREDITS: i32 = 100;
const RADIANT_DEATH_CREDITS: i32 = 200;
const OWN_CREDITS_BEFORE_10232: i32 = 20;
const RADIANT_OWN_CREDITS_BEFORE_10232: i32 = 40;
const OPPONENT_CREDITS_BEFORE_10232: i32 = 10;
const DEATH_CREDITS_BEFORE_10232: i32 = 10_000;
const OWN_CREDITS_BEFORE_9686: i32 = 15;
const RADIANT_OWN_CREDITS_BEFORE_9686: i32 = 30;
const CREDIT_MODES: [(&str, i32); 3] = [("5 Credits", 5), ("10 Credits", 10), ("15 Credits", 15)];
const OPPONENT_SHORTFALL: i32 = 5;
const DEATH_CREDITS_BEFORE_9131: i32 = 100;
const RADIANT_DEATH_CREDITS_BEFORE_9131: i32 = 200;

fn both_gain(own: i32, theirs: i32) -> Vec<Effect> {
    vec![
        gain_market_credits(json_as(json!({ "amount": own }))),
        gain_market_credits(json_as(json!({ "amount": theirs, "player": "enemy" }))),
    ]
}

fn credits(own: i32, theirs: i32) -> ActivationDecl {
    ActivationDecl {
        id: CREDITS.to_string(),
        label: format!("Give your opponent {theirs} Credits and gain {own}"),
        uses: ActivationUses::Count(1),
        cost: None,
        targets: vec![],
        modes: vec![],
        can_activate: None,
        has: None,
        run: hook(move |_ctx| both_gain(own, theirs)),
    }
}

fn credits_before_9131(radiant: bool) -> ActivationDecl {
    ActivationDecl {
        id: CREDITS.to_string(),
        label: "Both players gain Credits".to_string(),
        uses: ActivationUses::Count(1),
        cost: None,
        targets: vec![],
        modes: vec![ModeDecl {
            kind: PromptKind::Mode,
            options: CREDIT_MODES.iter().map(|(mode, _)| mode.to_string()).collect(),
        }],
        can_activate: None,
        has: None,
        run: hook(move |ctx| {
            let Some(amount) = ctx
                .modes
                .first()
                .and_then(|chosen| CREDIT_MODES.iter().find(|(mode, _)| mode == chosen))
                .map(|(_, amount)| *amount)
            else {
                return vec![];
            };
            let theirs = if radiant {
                amount - OPPONENT_SHORTFALL
            } else {
                amount
            };
            both_gain(amount, theirs)
        }),
    }
}

fn face(activation: ActivationDecl, on_death: i32) -> Script {
    Script {
        static_flags: Some(StaticFlags {
            quickdraw: Some(true),
            ..StaticFlags::default()
        }),
        activations: vec![activation],
        death: Some(hook(move |_ctx| both_gain(on_death, on_death))),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: face(credits(OWN_CREDITS, OPPONENT_CREDITS), DEATH_CREDITS),
        radiant: face(credits(RADIANT_OWN_CREDITS, OPPONENT_CREDITS), RADIANT_DEATH_CREDITS),
    }
}

fn faces_before_10232(own: i32, radiant_own: i32) -> CardScripts {
    let kept = |own| face(credits(own, OPPONENT_CREDITS_BEFORE_10232), DEATH_CREDITS_BEFORE_10232);
    CardScripts {
        base: kept(own),
        radiant: kept(radiant_own),
    }
}

pub fn script_before_10232() -> CardScripts {
    faces_before_10232(OWN_CREDITS_BEFORE_10232, RADIANT_OWN_CREDITS_BEFORE_10232)
}

pub fn script_before_9686() -> CardScripts {
    faces_before_10232(OWN_CREDITS_BEFORE_9686, RADIANT_OWN_CREDITS_BEFORE_9686)
}

pub fn script_before_9131() -> CardScripts {
    CardScripts {
        base: face(credits_before_9131(false), DEATH_CREDITS_BEFORE_9131),
        radiant: face(credits_before_9131(true), RADIANT_DEATH_CREDITS_BEFORE_9131),
    }
}

/// R767000: through v0.5.9f "Can't be in Defense Position" was the static flag `never_defense`, before
/// R2657000's keyword Can't Defend.
pub fn script_v0_5_9f() -> CardScripts {
    crate::never_defense_kept(script_before_9131(), true, true)
}

#[cfg(test)]
mod tests {
    use jackioh_engine::effects::{destroy, summon};
    use crate::testing::*;

    use super::{CREDITS, ID, script, script_before_10232, script_before_9131, script_before_9686};

    const TURTINATOR: &str = "classic-021"; // Turtinator: Tribute another Unit; deal damage equal to its attack.

    fn landed(radiant: bool, p1: Value) -> Scenario {
        let mut side = json!({ "hand": [card_spec(ID, radiant), FILLER], "library": filler(4) });
        if let (Some(into), Value::Object(extra)) = (side.as_object_mut(), p1) {
            into.extend(extra);
        }
        let mut s = scenario(json!({ "p1": side, "p2": idle() }));
        s.play(ID, json!({ "zone": 2 }));
        s
    }

    fn credits(s: &Scenario) -> (i32, i32) {
        (market_credits_of(s.state(), P1), market_credits_of(s.state(), P2))
    }

    fn activate(s: &mut Scenario) {
        s.activate(ID, json!({ "ability": CREDITS }));
    }

    /// The Activate of before #9131, with its choice.
    fn activate_for(s: &mut Scenario, mode: &str) {
        s.activate(ID, json!({ "ability": CREDITS, "modes": [mode] }));
    }

    #[test]
    fn enters_as_a_unit_in_an_open_unit_zone() {
        let s = landed(false, json!({}));
        let base = s.unit_at(P1, 2);
        assert_eq!(base.def_id, ID, "in the unit zone of its lane");
        assert!(s.backrow(P1, 2).is_none());
        let stats = s.stats(&base);
        assert_eq!((stats.attack, stats.health), (0, 10));
        assert_eq!(stats.armor, 10);
        assert!(
            !has_keyword(&stats.keywords, KeywordKind::Animated),
            "no Animated on the base face"
        );
        let def = crate::card_def(ID);
        assert!(
            !def.base.text.contains("Animated") && !def.radiant.text.contains("Animated"),
            "neither face prints Animated"
        );
    }

    /// R5113000: S #15 Arg Arg Defender's Cry gives its neighbours +1/+1 and Taunt; Megabase, Immutable,
    /// takes neither on either face, while the Defender's other neighbour takes both.
    #[test]
    fn r5113000_arg_arg_defender_gives_it_no_buff_and_no_taunt() {
        const ARG_ARG: &str = "stinkyscape-015"; // Arg Arg Defender: buffs its neighbours and gives them Taunt
        const VANILLA: &str = "core-008";
        for radiant in [false, true] {
            let mut s = scenario(json!({
                "p1": {
                    "hand": [ARG_ARG, FILLER],
                    "field": [{ "def": ID, "radiant": radiant, "lane": 2 }, { "def": VANILLA, "lane": 4 }],
                },
                "p2": { "hand": [FILLER] },
            }));
            s.play(ARG_ARG, json!({ "zone": 3 }));
            let base = s.unit_at(P1, 2);
            let health = if radiant { 20 } else { 10 };
            s.expect_stats(&base, json!({ "attack": 0, "health": health }));
            assert!(!has_keyword(&s.stats(&base).keywords, KeywordKind::Taunt), "radiant {radiant}");
            let vanilla = s.unit_at(P1, 4);
            s.expect_stats(&vanilla, json!({ "attack": 5, "health": 5 }));
            assert!(has_keyword(&s.stats(&vanilla).keywords, KeywordKind::Taunt), "radiant {radiant}");
        }
    }

    #[test]
    fn never_attacks_or_defends() {
        let mut s = landed(false, json!({}));
        s.end_turn().end_turn();
        s.expect_refused(|s| s.attack(ID, "hero"));
        s.expect_refused(|s| s.switch_position(ID));
    }

    #[test]
    fn r1220_turtinator_cannot_tribute_it() {
        let mut s = landed(false, json!({ "field": [TURTINATOR] }));
        let base = s.unit_at(P1, 2);
        s.expect_refused(|s| {
            s.activate(
                TURTINATOR,
                json!({ "tributes": [base.id.clone()], "targets": [{ "pick": "hero", "player": "p2" }] }),
            )
        });
        s.expect_in_zone(&base, "field");
    }

    #[test]
    fn true_strike_cannot_target_it() {
        let mut s = scenario(json!({
            "active": "p2",
            "p1": idle(),
            "p2": { "hand": [TRUE_STRIKE, FILLER], "library": filler(4) },
        }));
        run_as(&mut s, summon(json_as(json!({ "defId": ID }))), P1);
        let base = s.unit_at(P1, 1);
        assert_eq!(base.def_id, ID);
        s.expect_refused(|s| s.play(TRUE_STRIKE, json!({ "targets": pick::instance(&base) })));
        s.expect_stats(&base, json!({ "health": 10 }));
    }

    #[test]
    fn r9131015_its_activate_gives_you_16_and_radiant_32_and_your_opponent_8_once_a_turn() {
        gives(16, 32, 8);
        crate::under_kept(ID, script_before_10232(), || gives(20, 40, 10));
        crate::under_kept(ID, script_before_9686(), || gives(15, 30, 10));
    }

    fn gives(base: i32, radiant: i32, theirs: i32) {
        for (radiant, own) in [(false, base), (true, radiant)] {
            let mut s = landed(radiant, json!({}));
            activate(&mut s);
            assert_eq!(credits(&s), (own, theirs), "radiant {radiant}");
            assert!(s.view(P1).marketplace.is_some(), "the first gain opens the Marketplace");
            s.expect_refused(|s| s.activate(ID, json!({ "ability": CREDITS })));
            s.end_turn().end_turn();
            activate(&mut s);
            assert_eq!(credits(&s), (2 * own, 2 * theirs), "radiant {radiant}");
        }
    }

    #[test]
    fn r767000_the_kept_script_gives_both_the_chosen_credits_once_a_turn() {
        crate::under_kept(ID, script_before_9131(), || {
            let mut s = landed(false, json!({}));
            activate_for(&mut s, "10 Credits");
            assert_eq!(credits(&s), (10, 10));
            s.expect_refused(|s| s.activate(ID, json!({ "ability": CREDITS, "modes": ["5 Credits"] })));
            s.end_turn().end_turn();
            activate_for(&mut s, "15 Credits");
            assert_eq!(credits(&s), (25, 25));
            s.end_turn().end_turn();
            activate_for(&mut s, "5 Credits");
            assert_eq!(credits(&s), (30, 30));
            // The Radiant face's opponent gains 5 fewer.
            let mut s = landed(true, json!({}));
            activate_for(&mut s, "5 Credits");
            assert_eq!(credits(&s), (5, 0));
            s.end_turn().end_turn();
            activate_for(&mut s, "15 Credits");
            assert_eq!(credits(&s), (20, 10));
            assert_eq!([false, true].map(death_credits), [(100, 100), (200, 200)]);
        });
    }

    /// R767000, R2657000: the kept v0.5.9f script is today's with the `never_defense` flag for its Can't Defend:
    /// its Activate still gives both the chosen Credits.
    #[test]
    fn r767000_the_kept_v0_5_9f_script_keeps_its_activate_and_never_defends() {
        let kept = super::script_v0_5_9f();
        for face in [&kept.base, &kept.radiant] {
            assert_eq!(face.static_flags.as_ref().and_then(|flags| flags.never_defense), Some(true));
        }
        crate::under_kept(ID, kept, || {
            let mut s = landed(false, json!({}));
            activate_for(&mut s, "10 Credits");
            assert_eq!(credits(&s), (10, 10));
        });
    }

    fn death_credits(radiant: bool) -> (i32, i32) {
        let mut s = landed(radiant, json!({}));
        let base = s.unit_at(P1, 2);
        run_as(
            &mut s,
            destroy(json_as(
                json!({ "target": { "of": "instance", "instanceId": base.id } }),
            )),
            P2,
        );
        s.play(FILLER, json!({}));
        s.expect_in_zone(&base, "graveyard");
        credits(&s)
    }

    #[test]
    fn r9131015_its_death_gives_both_100_and_radiant_200() {
        assert_eq!([false, true].map(death_credits), [(100, 100), (200, 200)]);
        crate::under_kept(ID, script_before_10232(), || {
            assert_eq!([false, true].map(death_credits), [(10_000, 10_000); 2]);
        });
    }

    #[test]
    fn r640_quickdraw_on_both_faces() {
        crate::register_all();
        let scripts = script();
        for face in [&scripts.base, &scripts.radiant] {
            let flags = face.static_flags.as_ref();
            assert_eq!(flags.and_then(|flags| flags.quickdraw), Some(true));
        }
        for face in [&crate::card_def(ID).base, &crate::card_def(ID).radiant] {
            assert!(has_keyword(&face.keywords, KeywordKind::CantDefend));
        }
        assert!(crate::card_def(ID).tags.contains(&Tag::Quickdraw));

        let rest = [
            "core-001", "core-002", "core-003", "core-004", "core-005", "core-006", "core-007", "core-008",
            "core-009", "core-010", "core-011", "core-012", "core-013", "core-014", "core-016", "core-017",
            "core-019", "core-020", "core-025", "core-032", "core-036", "core-043", "core-044", "core-053",
        ];
        let mut mine = vec![ID.to_string()];
        mine.extend(rest.iter().map(|id| id.to_string()));
        let mut theirs = vec!["core-026".to_string()];
        theirs.extend(rest.iter().map(|id| id.to_string()));
        for n in 0..20 {
            let options: CreateGameOptions = json_as(json!({
                "seed": format!("megabase-deal-{n}"),
                "decks": [mine, theirs],
            }));
            let begun = begin_game(&create_game(&options));
            assert!(
                begun.state.players.p1.hand.iter().any(|card| card.def_id == ID),
                "{n}: in the opening hand"
            );
        }
    }

    #[test]
    fn radiant_has_armor_20() {
        let s = landed(true, json!({}));
        let base = s.unit_at(P1, 2);
        let stats = s.stats(&base);
        assert_eq!((stats.attack, stats.health, stats.armor), (0, 20, 20));
    }
}
