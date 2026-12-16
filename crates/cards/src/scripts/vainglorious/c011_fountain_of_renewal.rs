//! SPEC §8.16 VG #11 Fountain of Renewal (R5865100, R5865202, R5865801, R5865802).
//! A Field Spell: #10 Lifespring's end of turn, and an Activate, once a turn with an extra turn's cooldown
//! (R1841000), healing its controller's hero and Units 40% of missing health (Radiant: 50% of max), damaged
//! or not, the declared `percent` (R386).

use jackioh_engine::prelude::*;

use super::c010_lifespring::renewal;

pub const ID: &str = "vainglorious-011";

const USES: i32 = 1;

fn fountain(radiant: bool) -> Script {
    let label = if radiant {
        "Heal your hero and Units by a share of their max Health (extra turn cooldown)"
    } else {
        "Heal your hero and Units by a share of their missing Health (extra turn cooldown)"
    };
    Script {
        static_flags: Some(StaticFlags {
            reads_damage_turns: Some(true),
            ..StaticFlags::default()
        }),
        end_of_turn: Some(hook(move |ctx| renewal(ctx, radiant, true))),
        activations: vec![ActivationDecl {
            id: "renew".to_string(),
            label: label.to_string(),
            uses: ActivationUses::Count(USES),
            cost: Some(ActivationCost {
                extra_turn_cooldown: Some(true),
                ..ActivationCost::default()
            }),
            targets: Vec::new(),
            modes: Vec::new(),
            can_activate: None,
            has: None,
            run: hook(move |ctx| renewal(ctx, radiant, false)),
        }],
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: fountain(false),
        radiant: fountain(true),
    }
}

#[cfg(test)]
mod tests {
    use super::ID;
    use crate::testing::*;
    use jackioh_engine::subsystems::activate::activate_actions_for;

    const UNIT: &str = "stand-in (1) 1/20";
    const HURT: i32 = 10;

    /// p1's turn with the Fountain set: the hero at 20 of 30 and a Unit hurt this turn.
    fn fountain(radiant: bool) -> (Scenario, CardInstance) {
        let mut s = crate::scenario(json!({
            "seed": "fountain",
            "p1": {
                "hand": [FILLER],
                "health": HERO_HEALTH - HURT,
                "field": [UNIT],
                "backrow": [{ "def": ID, "radiant": radiant, "faceUp": true }],
                "library": filler(8),
            },
            "p2": { "hand": [FILLER], "library": filler(8) },
        }));
        for player in [P1, P2] {
            s.state_mut().players[player].auto_end_turn = Some(false);
        }
        s.state_mut().damage_turns = Some(true);
        let unit = s.unit_at(P1, 1);
        let turn = s.state().turn;
        s.card_mut(&unit).damage = HURT;
        s.card_mut(&unit).damaged_on_turn = Some(turn);
        (s, unit)
    }

    fn renews(s: &Scenario) -> usize {
        activate_actions_for(s.state(), P1, s.card(ID)).len()
    }

    #[test]
    fn base_the_activate_heals_forty_percent_of_missing_health_and_cools_down() {
        let (mut s, unit) = fountain(false);
        s.activate(ID, json!({ "ability": "renew" }));
        s.expect_health(P1, HERO_HEALTH - HURT + HURT * 40 / 100);
        s.expect_stats(&unit, json!({ "health": 20 - HURT + HURT * 40 / 100 }));
        assert_eq!(renews(&s), 0, "once a turn");
        s.end_turn();
        s.end_turn();
        assert_eq!(renews(&s), 0, "its extra turn cooldown sits out the next turn");
        s.end_turn();
        s.end_turn();
        assert_eq!(renews(&s), 1, "and is back the turn after");
    }

    #[test]
    fn base_the_end_of_turn_passes_over_a_unit_hurt_this_turn() {
        let (mut s, unit) = fountain(false);
        s.end_turn();
        s.expect_health(P1, HERO_HEALTH - HURT + HURT * 40 / 100);
        s.expect_stats(&unit, json!({ "health": 20 - HURT }));
    }

    #[test]
    fn r5865802_radiant_the_activate_heals_half_of_max_health_damaged_or_not() {
        let (mut s, unit) = fountain(true);
        s.activate(ID, json!({ "ability": "renew" }));
        s.expect_health(P1, HERO_HEALTH - HURT + HERO_HEALTH * 50 / 100);
        s.expect_stats(&unit, json!({ "health": 20 }));
        assert_eq!(renews(&s), 0, "once a turn");
        s.end_turn().end_turn();
        assert_eq!(renews(&s), 0, "its extra turn cooldown sits out the next turn");
        s.end_turn().end_turn();
        assert_eq!(renews(&s), 1, "and is back the turn after");
    }

    /// The Radiant end of turn heals half of max health, still passing over a Unit hurt this turn.
    #[test]
    fn radiant_the_end_of_turn_heals_half_of_max_and_passes_over_a_unit_hurt_this_turn() {
        let (mut s, unit) = fountain(true);
        s.end_turn();
        s.expect_health(P1, HERO_HEALTH - HURT + HERO_HEALTH * 50 / 100);
        s.expect_stats(&unit, json!({ "health": 20 - HURT }));
    }
}
