//! SPEC §8.16 VG #4.4 Support Mobile Loser (R5865100, R5865208, R80).
//! Activate Attack (A9): used in place of one of its attacks, it shuffles a new Meditative #30.1 Love Bomb (Radiant:
//! a Radiant one) into its controller's library at a random place (R80's cap).

use jackioh_engine::prelude::*;

pub const ID: &str = "vainglorious-004-4";

const LOVE_BOMB: &str = "meditative-030-1";

fn face(radiant: bool) -> Script {
    let label = if radiant {
        "Activate Attack: Shuffle a Radiant Love Bomb into your deck"
    } else {
        "Activate Attack: Shuffle a Love Bomb into your deck"
    };
    Script {
        activations: vec![ActivationDecl {
            id: "love-bomb".to_string(),
            label: label.to_string(),
            uses: ActivationUses::Count(1),
            cost: Some(json_as(json!({ "attack": true }))),
            targets: vec![],
            modes: vec![],
            can_activate: None,
            has: None,
            run: hook(move |_ctx| {
                vec![shuffle_into(json_as(json!({ "defId": LOVE_BOMB, "count": 1, "radiant": radiant })))]
            }),
        }],
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: face(false),
        radiant: face(true),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::*;

    fn seated(radiant_face: bool, sick: bool) -> Scenario {
        crate::register_all();
        let mut s = scenario(json!({
            "p1": { "field": [{ "def": ID, "radiant": radiant_face, "position": "ATK" }],
                    "hand": [FILLER], "library": filler(4) },
            "p2": { "hand": [FILLER], "library": filler(4) },
        }));
        if sick {
            let turn = s.state().turn;
            let id = unit_or_blank(&s, P1, 1);
            s.card_mut(&id).summoned_turn = Some(turn);
        }
        s
    }

    fn love_bombs(s: &Scenario) -> Vec<bool> {
        s.state().players[P1]
            .library
            .iter()
            .filter(|card| card.def_id == LOVE_BOMB)
            .map(|card| card.radiant)
            .collect()
    }

    #[test]
    fn r5865208_the_activate_shuffles_a_love_bomb_of_its_face_into_the_deck() {
        for radiant_face in [false, true] {
            let mut s = seated(radiant_face, false);
            let me = unit_or_blank(&s, P1, 1);
            s.activate(me.as_str(), json!({}));
            assert_eq!(love_bombs(&s), vec![radiant_face]);
            assert_eq!(s.state().players[P1].library.len(), 5);
        }
    }

    #[test]
    fn r5865208_it_spends_the_attack_so_it_cannot_attack_after() {
        let mut s = seated(false, false);
        let me = unit_or_blank(&s, P1, 1);
        s.activate(me.as_str(), json!({}));
        assert!(!s.offered(P1).iter().any(|action| matches!(action, ActionBody::Attack { attacker_id, .. } if *attacker_id == me)));
    }

    #[test]
    fn r5865208_a_summoning_sick_one_is_offered_no_activate() {
        let s = seated(false, true);
        let me = unit_or_blank(&s, P1, 1);
        assert!(!s.offered(P1).iter().any(|action| matches!(action, ActionBody::Activate { instance_id, .. } if *instance_id == me)));
    }
}
