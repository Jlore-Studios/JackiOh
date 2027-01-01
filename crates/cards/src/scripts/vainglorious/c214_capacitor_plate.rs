//! SPEC §8.16 VG #214 Capacitor Plate (R5865100, R5865206, R7758000).
//! A Tradable Field Spell (the list's second #12, v5's #92).  Heals on its controller's side are 50% (Radiant 100%)
//! larger, rounded down (A7, R5865206), the declared `healBonus` (R386); a Unit of theirs healed 1 or more
//! gains Rush this turn (Radiant: and Windfury). Activate, once a turn (Radiant: twice): heal a Unit or hero its
//! controller picks (R10742017), which that Aura reads; `script_before_10742` has none (R767000).

use jackioh_engine::prelude::*;

pub const ID: &str = "vainglorious-214";

fn printed(radiant: bool) -> i32 {
    let def = crate::card_def(ID);
    match def.params.iter().flatten().find(|param| param.key == "healBonus") {
        Some(param) if radiant => param.radiant,
        Some(param) => param.base,
        None => panic!("{ID} declares healBonus"),
    }
}

const USES: i32 = 1;
const RADIANT_USES: i32 = 2;

fn mend(uses: i32) -> ActivationDecl {
    ActivationDecl {
        id: "mend".to_string(),
        label: "Heal a Unit or hero".to_string(),
        uses: ActivationUses::Count(uses),
        cost: None,
        targets: vec![TargetDecl::target(1, 1, json!({ "of": ["unit", "hero"] }))],
        modes: Vec::new(),
        can_activate: None,
        has: None,
        run: hook(|ctx| {
            vec![heal(json_as(json!({ "target": { "of": "chosen" }, "amount": param(&*ctx, "heal") })))]
        }),
    }
}

fn activated(radiant: bool) -> Script {
    Script {
        activations: vec![mend(if radiant { RADIANT_USES } else { USES })],
        ..plate(radiant)
    }
}

fn plate(radiant: bool) -> Script {
    let keywords = if radiant {
        vec![Keyword::Rush, Keyword::Windfury]
    } else {
        vec![Keyword::Rush]
    };
    Script {
        static_flags: Some(StaticFlags {
            heal_bonus_percent: Some(printed(radiant)),
            ..StaticFlags::default()
        }),
        triggers: vec![healed_units_gain(keywords)],
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: activated(false),
        radiant: activated(true),
    }
}

/// R767000: before #10742.
pub fn script_before_10742() -> CardScripts {
    CardScripts {
        base: plate(false),
        radiant: plate(true),
    }
}

#[cfg(test)]
mod tests {
    use super::{ID, script_before_10742};
    use crate::testing::*;

    /// Classic #3: "Heal a target 9".
    const MEND: &str = "classic-003";
    const STATED: i32 = 9;
    const UNIT: &str = "stand-in (1) 2/30";
    const DAMAGE: i32 = 25;

    #[test]
    fn both_faces_print_tradable_and_trade_for_a_draw() {
        for radiant in [false, true] {
            let mut s = scenario(json!({
                "p1": { "hand": [{ "def": ID, "radiant": radiant }, FILLER], "library": filler(2) },
                "p2": { "hand": [FILLER], "library": filler(2) },
            }));
            let card = s.card(ID).clone();
            assert!(jackioh_engine::is_tradable(s.state(), &card), "radiant {radiant}");
            let mana = s.state().players.p1.mana.current;
            s.trade(&card.id);
            s.expect_events(json!(["traded", "shuffledIn", "drawn"]));
            assert_eq!(s.hand(P1).len(), 2, "radiant {radiant}: one card went in and one came out");
            assert_eq!(s.state().players.p1.mana.current, mana, "radiant {radiant}: at no mana");
        }
    }

    fn plated(radiant: bool) -> Scenario {
        let mut s = crate::scenario(json!({
            "p1": {
                "hand": [MEND, MEND, FILLER],
                "mana": 10,
                "health": 10,
                "field": [UNIT],
                "backrow": [{ "def": ID, "radiant": radiant, "faceUp": true }],
                "library": filler(4),
            },
            "p2": { "hand": [FILLER], "library": filler(4) },
        }));
        let unit = s.unit_at(P1, 1);
        s.card_mut(&unit).damage = DAMAGE;
        s
    }

    fn holds(s: &Scenario, unit: &CardInstance, wanted: &Keyword) -> bool {
        s.stats(unit)
            .keywords
            .iter()
            .any(|keyword| keyword.kind() == wanted.kind())
    }

    fn run(radiant: bool, healed: i32) {
        let mut s = plated(radiant);
        let unit = s.unit_at(P1, 1);
        s.play(MEND, json!({ "targets": [{ "pick": "hero", "player": "p1" }] }));
        s.expect_health(P1, 10 + healed);
        assert!(
            !holds(&s, &unit, &Keyword::Rush),
            "a hero heal gives no Unit Rush"
        );
        s.play(
            MEND,
            json!({ "targets": [{ "pick": "instance", "instanceId": unit.id }] }),
        );
        s.expect_stats(&unit, json!({ "health": 30 - DAMAGE + healed }));
        assert!(holds(&s, &unit, &Keyword::Rush));
        assert_eq!(holds(&s, &unit, &Keyword::Windfury), radiant);
    }

    #[test]
    fn base_heals_half_again_and_the_healed_unit_gains_rush() {
        run(false, STATED + STATED / 2);
    }

    #[test]
    fn radiant_heals_double_and_gives_rush_and_windfury() {
        run(true, STATED * 2);
    }

    #[test]
    fn r10742017_its_activate_heals_the_picked_unit_or_hero_through_its_own_aura() {
        const MENDED: i32 = 4;
        for (radiant, healed, uses) in [(false, MENDED + MENDED / 2, 1), (true, MENDED * 2, 2)] {
            let mut s = plated(radiant);
            let unit = s.unit_at(P1, 1);
            s.activate(ID, pick::targets(pick::instance(&unit)));
            s.expect_stats(&unit, json!({ "health": 30 - DAMAGE + healed }));
            assert!(holds(&s, &unit, &Keyword::Rush));
            assert_eq!(holds(&s, &unit, &Keyword::Windfury), radiant);
            if uses > 1 {
                s.activate(ID, pick::targets(pick::hero(P1)));
                s.expect_health(P1, 10 + healed);
            }
            s.expect_refused(|s| s.activate(ID, pick::targets(pick::hero(P1))));
        }
        crate::under_kept(ID, script_before_10742(), || assert!(plated(false).activations_of(ID).is_empty()));
    }

    /// The Rush (Radiant: and Windfury) a heal gives lasts until the end of the turn.
    #[test]
    fn the_granted_keywords_end_with_the_turn() {
        for radiant in [false, true] {
            let mut s = plated(radiant);
            for player in [P1, P2] {
                s.state_mut().players[player].auto_end_turn = Some(false);
            }
            let unit = s.unit_at(P1, 1);
            s.play(MEND, json!({ "targets": [{ "pick": "instance", "instanceId": unit.id }] }));
            assert!(holds(&s, &unit, &Keyword::Rush), "radiant {radiant}: Rush this turn");
            s.end_turn();
            assert!(!holds(&s, &unit, &Keyword::Rush), "radiant {radiant}: gone at the turn's end");
            assert!(!holds(&s, &unit, &Keyword::Windfury), "radiant {radiant}: Windfury too");
        }
    }
}
