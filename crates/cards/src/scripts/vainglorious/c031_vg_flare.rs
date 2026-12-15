//! SPEC §8.16 VG #31 VG Flare (R68, R364, R4586004, R5865300, R5865931, R824000).
//! Base: `destroy` of every face-down backrow card (`face_down_cards`, a Trap or Field Trap neither flipped
//! nor revealed), its caster's side first, then the opponent's, each in lane order (R68), read once as it
//! resolves; then `reveal_hand` of the opponent's hand (R5865300: each card it holds now, until it leaves);
//! then `draw` of the declared `draw`. Radiant: the opponent's face-down cards alone, then the reveal, the
//! draws and a Refresh of the declared `refresh` (R364). A ward (Paranoia Engine) still spares what it
//! wards (R4586004). R5865931: "all face-down cards" is both sides', its caster's own Traps included.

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
        // The Flare left, the Spell stays, one card drawn.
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
}
