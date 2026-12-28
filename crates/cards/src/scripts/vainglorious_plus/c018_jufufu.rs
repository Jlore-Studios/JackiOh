//! SPEC §8.19 VG+ #18 Jufufu (R3535000, R386).
//! First Strike and Deft are catalog keywords. Its own `positionSwitched` into Attack Position, by its
//! controller's switch or an effect's: +`attack` Attack for good, each time. One into Defense, or another Unit's,
//! gives nothing, and arriving in Attack Position is no switch.

use jackioh_engine::prelude::*;

pub const ID: &str = "vaingloriousplus-018";

fn rises(ctx: &mut EffectContext<'_>, event: &GameEvent) -> bool {
    let GameEvent::PositionSwitched {
        instance_id,
        position: Position::Atk,
    } = event
    else {
        return false;
    };
    ctx.self_.as_ref().is_some_and(|me| me.id == *instance_id)
}

fn jufufu() -> Script {
    Script {
        triggers: vec![
            TriggerDef::new("jufufu-rises", &[GameEventType::PositionSwitched], |ctx, _event| {
                vec![buff(json_as(
                    json!({ "target": { "of": "self" }, "attack": param(&*ctx, "attack") }),
                ))]
            })
            .with_when(rises),
        ],
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    // The faces differ in the declared `attack` alone.
    CardScripts {
        base: jufufu(),
        radiant: jufufu(),
    }
}

#[cfg(test)]
mod tests {
    use super::ID;
    use crate::testing::*;

    fn board(radiant: bool) -> Scenario {
        weapon_board(
            "vgp-018",
            json!({
                "field": [{ "def": ID, "lane": 1, "radiant": radiant }, { "def": VANILLA, "lane": 2 }],
                "hand": [FILLER],
            }),
            json!({ "hand": [FILLER] }),
        )
    }

    fn attack(s: &Scenario) -> i32 {
        s.stats(ID).attack
    }

    #[test]
    fn each_switch_into_attack_position_adds_its_attack() {
        for (radiant, printed, gain) in [(false, 4, 4), (true, 8, 8)] {
            let mut s = board(radiant);
            s.switch_position(ID);
            assert_eq!(attack(&s), printed, "into Defense Position");
            s.end_turn();
            s.end_turn();
            s.switch_position(ID);
            assert_eq!(attack(&s), printed + gain);
            s.end_turn();
            s.end_turn();
            s.switch_position(ID);
            s.end_turn();
            s.end_turn();
            s.switch_position(ID);
            assert_eq!(attack(&s), printed + 2 * gain, "each time");
        }
    }

    #[test]
    fn another_units_switch_gives_nothing() {
        let mut s = board(false);
        let other = s.unit_at(P1, 2);
        s.switch_position(&other);
        s.end_turn();
        s.end_turn();
        s.switch_position(&other);
        assert_eq!(attack(&s), 4);
    }
}
