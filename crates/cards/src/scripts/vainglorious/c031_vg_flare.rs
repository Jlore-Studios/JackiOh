//! SPEC §8.16 VG #31 VG Flare (R68, R364, R4586004, R5865300, R5865931, R824000).
//! `destroy` of each face-down backrow card, both sides on the base face (R5865931, R68), the enemy's on
//! the Radiant; then `reveal_hand` (R5865300), `draw`, and the Radiant face's Refresh (R364). Wards hold (R4586004).

use jackioh_engine::prelude::*;

pub const ID: &str = "vainglorious-031";

fn face(radiant: bool) -> Script {
    Script {
        cry: Some(hook(move |ctx| {
            let sides = if radiant {
                vec![opponent_of(ctx.controller)]
            } else {
                vec![ctx.controller, opponent_of(ctx.controller)]
            };
            let mut effects: Vec<Effect> = sides
                .into_iter()
                .flat_map(|side| face_down_cards(ctx.state, side))
                .map(|card| destroy(json_as(json!({ "target": { "of": "instance", "instanceId": card.id } }))))
                .collect();
            effects.push(reveal_hand(json_as(json!({ "player": "enemy" }))));
            effects.push(draw(json_as(json!({ "count": param(&*ctx, "draw") }))));
            if radiant {
                effects.push(refresh_mana(json_as(json!({ "amount": param(&*ctx, "refresh") }))));
            }
            effects
        })),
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

    const SPELL: &str = "stand-in (1) Spell";
    const TRAP: &str = "stand-in (1) Trap";
    const FIELD_SPELL: &str = "stand-in (1) Field Spell";

    fn set_up(radiant: bool) -> Scenario {
        scenario(json!({
            "p1": {
                "hand": [{ "def": ID, "radiant": radiant }, SPELL],
                "backrow": [{ "def": TRAP, "faceUp": false }, { "def": FIELD_SPELL, "faceUp": true }],
                "library": filler(6),
            },
            "p2": {
                "hand": [SPELL, SPELL],
                "backrow": [{ "def": TRAP, "faceUp": false }, { "def": TRAP, "faceUp": false }],
                "library": filler(6),
            },
        }))
    }

    fn flare(radiant: bool) -> Scenario {
        let mut s = set_up(radiant);
        s.play(ID, json!({}));
        s
    }

    fn face_down(s: &Scenario, player: PlayerId) -> usize {
        face_down_cards(s.state(), player).len()
    }

    #[test]
    fn declares_draw_and_refresh() {
        let def = crate::card_def(ID);
        let params = def.params.as_ref().expect("params");
        let drawn = params.iter().find(|p| p.key == "draw").expect("draw");
        assert_eq!((drawn.base, drawn.radiant), (1, 2));
        assert!(params.iter().any(|p| p.key == "refresh"));
    }

    #[test]
    fn r824000_refresh_is_a_number_of_the_radiant_face_alone() {
        let s = scenario(json!({ "p1": { "hand": [{ "def": ID, "radiant": true }, { "def": ID }] } }));
        let hand = s.hand(P1);
        let has = |card: &CardInstance| numbers_on(s.state(), card).iter().any(|entry| entry.id == "param:refresh");
        assert!(has(&hand[0]), "the Radiant face prints it");
        assert!(!has(&hand[1]), "the base face does not");
    }

    #[test]
    fn r5865931_base_destroys_every_face_down_card_on_both_sides_and_spares_face_up_ones() {
        let mut s = flare(false);
        assert_eq!(face_down(&s, P1), 0);
        assert_eq!(face_down(&s, P2), 0);
        assert_eq!(s.pile(P2, "graveyard").iter().filter(|card| card.def_id == TRAP).count(), 2);
        assert_eq!(s.pile(P1, "graveyard").iter().filter(|card| card.def_id == TRAP).count(), 1);
        s.expect_in_zone(FIELD_SPELL, "field");
    }

    #[test]
    fn r5865300_base_reveals_the_opponents_hand_and_draws_one() {
        let s = flare(false);
        let revealed = revealed_hand_of(s.state(), P2);
        assert_eq!(revealed.len(), 2, "both cards the opponent holds");
        assert_eq!(s.hand(P1).len(), 2);
    }

    #[test]
    fn r364_radiant_spares_its_own_face_down_cards_draws_two_and_refreshes_one() {
        let mut s = set_up(true);
        let before = unspent_mana_of(s.state(), P1);
        s.play(ID, json!({}));
        assert_eq!(face_down(&s, P1), 1, "its own Trap stays");
        assert_eq!(face_down(&s, P2), 0);
        assert_eq!(revealed_hand_of(s.state(), P2).len(), 2);
        assert_eq!(s.hand(P1).len(), 3, "the Spell and two draws");
        assert_eq!(unspent_mana_of(s.state(), P1), before, "its (1) is refreshed");
    }

    #[test]
    fn with_nothing_face_down_it_still_reveals_and_draws() {
        let mut s = scenario(json!({
            "p1": { "hand": [ID, SPELL], "library": filler(6) },
            "p2": { "hand": [SPELL], "library": filler(6) },
        }));
        s.play(ID, json!({}));
        assert_eq!(revealed_hand_of(s.state(), P2).len(), 1);
        assert_eq!(s.hand(P1).len(), 2);
    }

    #[test]
    fn r5865931_its_casters_side_goes_first_each_side_in_lane_order() {
        let mut s = scenario(json!({
            "p1": {
                "hand": [ID, SPELL],
                "backrow": [{ "def": TRAP, "faceUp": false, "lane": 3 }, { "def": TRAP, "faceUp": false, "lane": 1 }],
                "library": filler(6),
            },
            "p2": {
                "hand": [SPELL],
                "backrow": [{ "def": TRAP, "faceUp": false, "lane": 4 }, { "def": TRAP, "faceUp": false, "lane": 2 }],
                "library": filler(6),
            },
        }));
        let at = |s: &Scenario, player: PlayerId, lane: usize| {
            s.state().players[player].backrow[lane - 1].clone().expect("a Trap").id
        };
        let expected = vec![at(&s, P1, 1), at(&s, P1, 3), at(&s, P2, 2), at(&s, P2, 4)];
        s.play(ID, json!({}));
        let destroyed: Vec<String> = s
            .events()
            .iter()
            .filter_map(|event| match event {
                GameEvent::Destroyed { instance_id, .. } => Some(instance_id.clone()),
                _ => None,
            })
            .collect();
        assert_eq!(destroyed, expected);
    }

    #[test]
    fn r4586004_a_ward_spares_the_opponents_face_down_cards_from_either_face() {
        const PARANOIA_ENGINE: &str = "infiniteassault-042";
        for radiant in [false, true] {
            let mut s = scenario(json!({
                "p1": {
                    "hand": [{ "def": ID, "radiant": radiant }, SPELL],
                    "backrow": [{ "def": TRAP, "faceUp": false }],
                    "library": filler(6),
                },
                "p2": {
                    "hand": [SPELL],
                    "field": [PARANOIA_ENGINE],
                    "backrow": [{ "def": TRAP, "faceUp": false }],
                    "library": filler(6),
                },
            }));
            s.play(ID, json!({}));
            assert_eq!(face_down(&s, P2), 1, "warded (radiant={radiant})");
            assert_eq!(face_down(&s, P1), usize::from(radiant), "its caster's own is no ward's (radiant={radiant})");
        }
    }
}
