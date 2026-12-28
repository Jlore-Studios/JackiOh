//! SPEC §8.12 S+ #T-the-enigmata The Enigmata (§10.6; R1420, R3535000, R3569004, R5183004, R3552001, R1,
//! R5183000). A `forRestOfGame` per player at the start of each of their turns (R458) casts a fresh Classic+
//! #47 Jogg's Box as that player, every choice random (R452), so nothing prompts. Its "End the turn" (R456)
//! ends the turn at once, so the turns play themselves until a hero dies or the turn cap draws the game (R2);
//! not a loop of casts in one turn, which could never end within the action cap (R3569004). The Box is the
//! base card; the Radiant face's Armor is given first (R5183004).

use jackioh_engine::prelude::*;

pub const ID: &str = "stinkyscapeplus-t-the-enigmata";

const JOGGS_BOX: &str = "classicplus-047";
const STEP: &str = "jogg";
const BADGE: &str = "The Enigmata: cast a Jogg's Box at the start of your turn.";

fn enigmata(radiant: bool) -> Script {
    Script {
        cry: Some(hook(move |ctx| {
            let mut effects = Vec::new();
            if radiant {
                effects.push(gain_hero_armor(json_as(json!({ "amount": param(ctx, "count") }))));
            }
            effects.push(for_rest_of_game(json_as(json!({ "step": STEP, "label": BADGE }))));
            effects.push(for_rest_of_game(json_as(json!({
                "step": STEP,
                "label": BADGE,
                "player": "enemy",
            }))));
            effects
        })),
        delayed: Some(hook(|_ctx| {
            vec![cast_new(json_as(json!({ "def": JOGGS_BOX, "random": true })))]
        })),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: enigmata(false),
        radiant: enigmata(true),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::*;

    fn game(seed: &str, radiant: bool) -> Scenario {
        let mut s = scenario(json!({
            "seed": seed,
            "p1": {
                "hand": [card_spec(ID, radiant)],
                "library": filler(40),
                "mana": 5,
                "health": 30,
            },
            "p2": { "library": filler(40), "health": 30 },
        }));
        for player in [P1, P2] {
            s.state_mut().players[player].auto_end_turn = Some(false);
        }
        s
    }

    /// Plays the turns out; a random cast may ask its own question (Meditative+ #20's quiz), answered first.
    fn play_out(s: &mut Scenario) {
        for _ in 0..200 {
            if s.state().result.is_some() {
                return;
            }
            let Some(pending) = s.state().pending.clone() else {
                return;
            };
            s.answer(json!([crate::js(&pending.options[0].selection)]));
        }
        panic!("the game did not end");
    }

    fn boxes(s: &Scenario) -> Vec<PlayerId> {
        collect_events!(s.events(), GameEvent::CardPlayed { player, def_id, .. } if def_id == JOGGS_BOX => *player)
    }

    /// Whether every Jogg's Box of the game was the Enigmata's, one at each turn start: a Spell a Box casts
    /// at random may cast a Box again (FvH #179 Plagiarized: Rerun recasts the last three), a roll the
    /// alternation test must not land on (#848).
    fn only_the_enigmatas_boxes(s: &Scenario) -> bool {
        let starts = s
            .events()
            .iter()
            .filter(|event| matches!(event, GameEvent::TurnStarted { .. }))
            .count();
        boxes(s).len() == starts
    }

    mod base {
        use super::*;

        #[test]
        fn r3569004_each_player_casts_a_joggs_box_at_their_turn_start() {
            let seed = seed_where("enigmata-base", |seed| {
                let mut s = game(seed, false);
                s.play(ID, json!({}));
                s.end_turn();
                play_out(&mut s);
                only_the_enigmatas_boxes(&s)
            });
            let mut s = game(&seed, false);
            s.play(ID, json!({}));
            assert!(boxes(&s).is_empty(), "nothing is cast until a turn starts");
            assert_eq!(
                s.state().players[P1].hero.armor,
                0,
                "the base face gives no Armor"
            );
            s.end_turn();
            play_out(&mut s);
            let casters = boxes(&s);
            assert!(casters.len() >= 2, "{casters:?}");
            assert_eq!(casters[0], P2, "the opponent's turn starts first");
            for pair in casters.windows(2) {
                assert_ne!(pair[0], pair[1], "the players take turns: {casters:?}");
            }
            assert!(
                s.state().result.is_some(),
                "the turns play themselves until the game ends"
            );
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn r3569004_r5183004_radiant_enigmata_gives_armor_8_first() {
            // A Counter a Box set answers the next Box, whose turn its player then keeps.
            let seed = seed_where("enigmata-radiant", |seed| {
                let mut s = game(seed, true);
                s.play(ID, json!({}));
                s.end_turn();
                play_out(&mut s);
                s.state().result.is_some()
            });
            let mut s = game(&seed, true);
            s.play(ID, json!({}));
            assert_eq!(s.state().players[P1].hero.armor, 8);
            assert_eq!(s.state().players[P2].hero.armor, 0, "only the caster's hero");
            assert!(boxes(&s).is_empty());
            s.end_turn();
            play_out(&mut s);
            assert_eq!(boxes(&s).first(), Some(&P2));
            assert!(s.state().result.is_some());
        }
    }
}
