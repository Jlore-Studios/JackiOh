//! SPEC §8.19 VG+ #9 DC Kitten (R63, R59, R780, R174).
//! One trigger per `damage` it takes, as M #2 Rampaging Rhino's: each hit that got through shuffles a new Love
//! Bomb (M #30.1), Radiant on the Radiant face, into its controller's deck. A killing hit shuffles none (R780).

use jackioh_engine::prelude::*;

pub const ID: &str = "vaingloriousplus-009";

const LOVE_BOMB: &str = "meditative-030-1";

fn is_hit_on_self(ctx: &mut EffectContext<'_>, event: &GameEvent) -> bool {
    let Some(me) = ctx.self_.as_ref() else {
        return false;
    };
    matches!(event, GameEvent::Damage { target_id, .. } if *target_id == me.id)
}

fn dc_kitten(radiant: bool) -> Script {
    Script {
        triggers: vec![
            TriggerDef::new("dc-kitten", &[GameEventType::Damage], move |_ctx, _event| {
                vec![shuffle_into(json_as(json!({ "defId": LOVE_BOMB, "count": 1, "radiant": radiant })))]
            })
            .with_when(is_hit_on_self),
        ],
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: dc_kitten(false),
        radiant: dc_kitten(true),
    }
}

#[cfg(test)]
mod tests {
    use super::{ID, LOVE_BOMB};
    use crate::testing::*;

    const POKE: &str = "stand-in (1) 1/9";
    const STRIKE: &str = "stand-in (1) 4/9";

    /// p2's Kitten, with a Unit beside it, facing p1's attackers.
    fn board(radiant: bool) -> Scenario {
        weapon_board(
            "vgp-009",
            json!({ "field": [{ "def": POKE, "lane": 1 }, { "def": STRIKE, "lane": 2 }], "hand": [FILLER] }),
            json!({
                "field": [{ "def": ID, "lane": 1, "radiant": radiant }, { "def": VANILLA, "lane": 2 }],
                "hand": [FILLER],
            }),
        )
    }

    fn bombs(s: &Scenario, player: PlayerId) -> Vec<bool> {
        s.pile(player, "library")
            .iter()
            .filter(|card| card.def_id == LOVE_BOMB)
            .map(|card| card.radiant)
            .collect()
    }

    fn attack(s: &mut Scenario, lane: i32, target: i32) {
        let (from, to) = (s.unit_at(P1, lane), s.unit_at(P2, target));
        s.attack(&from, &to);
    }

    #[test]
    fn a_hit_shuffles_a_love_bomb_of_its_face_into_its_controllers_deck() {
        for radiant in [false, true] {
            let mut s = board(radiant);
            attack(&mut s, 1, 1);
            assert_eq!(bombs(&s, P2), vec![radiant]);
            assert!(bombs(&s, P1).is_empty());
        }
    }

    #[test]
    fn each_hit_shuffles_another() {
        let mut s = weapon_board(
            "vgp-009-twice",
            json!({ "field": [{ "def": POKE, "lane": 1 }, { "def": POKE, "lane": 2 }], "hand": [FILLER] }),
            json!({ "field": [{ "def": ID, "lane": 1, "radiant": true }], "hand": [FILLER] }),
        );
        attack(&mut s, 1, 1);
        attack(&mut s, 2, 1);
        assert_eq!(bombs(&s, P2), vec![true, true]);
    }

    #[test]
    fn a_killing_hit_shuffles_none() {
        let mut s = board(false);
        attack(&mut s, 2, 1);
        s.expect_in_zone(ID, "graveyard");
        assert!(bombs(&s, P2).is_empty());
    }

    #[test]
    fn a_hit_on_another_unit_shuffles_none() {
        let mut s = board(false);
        attack(&mut s, 1, 2);
        assert!(bombs(&s, P2).is_empty());
    }
}
