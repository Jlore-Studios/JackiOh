//! SPEC §8.13 IA #180 Scraped Profile (R4577000, R4592000, R4592002, R783005).

use jackioh_engine::catalog::def_of;
use jackioh_engine::effects::add_to_hand;
use jackioh_engine::prelude::*;

pub const ID: &str = "infiniteassault-180";

fn profile(copies: usize) -> Script {
    Script {
        triggers: vec![
            TriggerDef::new("scraped-profile", &[GameEventType::CardPlayed], move |_ctx, event| {
                let GameEvent::CardPlayed { instance_id, .. } = event else {
                    return vec![];
                };
                let mut effects = Vec::new();
                for _ in 0..copies {
                    effects.push(add_to_hand(json_as(json!({ "copyOf": instance_id }))));
                }
                effects
            })
            .with_when(move |ctx, event| match event {
                GameEvent::CardPlayed { player, .. } => {
                    if *player == ctx.controller {
                        return false;
                    }
                    // R783005: the play as it counts, so a set card is the Trap it was set as.
                    !matches!(
                        played_type_of(&*ctx.state, event),
                        Some(CardType::Trap | CardType::FieldTrap)
                    )
                }
                _ => false,
            }),
        ],
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: profile(1),
        radiant: profile(2),
    }
}

/// R767000: `KEPT_SCRIPTS` folds replays from before #7249 under it, reading the printed type.
pub fn script_kept_7249() -> CardScripts {
    let kept = |copies: usize| Script {
        triggers: vec![
            TriggerDef::new("scraped-profile", &[GameEventType::CardPlayed], move |_ctx, event| {
                let GameEvent::CardPlayed { instance_id, .. } = event else {
                    return vec![];
                };
                let mut effects = Vec::new();
                for _ in 0..copies {
                    effects.push(add_to_hand(json_as(json!({ "copyOf": instance_id }))));
                }
                effects
            })
            .with_when(move |ctx, event| match event {
                GameEvent::CardPlayed { player, def_id, .. } => {
                    if *player == ctx.controller {
                        return false;
                    }
                    let def = def_of(Some(&*ctx.state), def_id);
                    def.type_ != CardType::Trap && def.type_ != CardType::FieldTrap
                }
                _ => false,
            }),
        ],
        ..Script::default()
    };
    CardScripts {
        base: kept(1),
        radiant: kept(2),
    }
}

#[cfg(test)]
mod tests {
    use super::ID;
    use crate::testing::*;

    const SPELL: &str = "core-016";
    const UNIT: &str = "stand-in (1) 2/2";

    fn board(radiant: bool) -> Scenario {
        scenario(json!({
            "active": "p2",
            "p1": {
                "backrow": [{ "def": ID, "radiant": radiant, "faceUp": false, "lane": 1 }],
                "mana": 10,
            },
            "p2": { "hand": [SPELL], "mana": 10 },
        }))
    }

    /// R783005: a Unit set face-down is its Trap play, so the Profile stays set.
    fn cloaked_set_leaves_it_set(radiant: bool) {
        let mut s = scenario(json!({
            "active": "p2",
            "p1": {
                "backrow": [{ "def": ID, "radiant": radiant, "faceUp": false, "lane": 1 }],
                "mana": 10,
            },
            "p2": { "hand": [crate::CLOAKED_UNIT], "mana": 10 },
        }));
        crate::set_cloaked(&mut s, P2, crate::CLOAKED_UNIT, 1);
        assert_eq!(s.card(ID).face_up, Some(false), "the Profile stays set");
        assert!(s.hand(P1).is_empty(), "a face-down set is no card played");
    }

    mod base {
        use super::*;

        #[test]
        fn r4592000_reveals_and_adds_one_copy() {
            let mut s = board(false);
            s.play(SPELL, json!({}));
            s.expect_in_zone(ID, "graveyard");
            let hand = s.hand(P1);
            assert_eq!(hand.len(), 1);
            assert_eq!(hand[0].def_id, SPELL);
        }

        #[test]
        fn an_opponents_face_up_unit_play_reveals_it() {
            let mut s = scenario(json!({
                "active": "p2",
                "p1": {
                    "backrow": [{ "def": ID, "faceUp": false, "lane": 1 }],
                    "mana": 10,
                },
                "p2": { "hand": [UNIT], "mana": 10 },
            }));
            s.play(UNIT, json!({ "zone": 1 }));
            s.expect_in_zone(ID, "graveyard");
            let hand = s.hand(P1);
            assert_eq!(hand.len(), 1);
            assert_eq!(hand[0].def_id, UNIT);
        }

        #[test]
        fn r783005_a_unit_set_face_down_by_its_cloaked_leaves_it_set() {
            cloaked_set_leaves_it_set(false);
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn r4592000_reveals_and_adds_two_copies() {
            let mut s = board(true);
            s.play(SPELL, json!({}));
            s.expect_in_zone(ID, "graveyard");
            let hand = s.hand(P1);
            assert_eq!(hand.len(), 2);
            assert_eq!(hand[0].def_id, SPELL);
            assert_eq!(hand[1].def_id, SPELL);
        }

        #[test]
        fn r783005_a_unit_set_face_down_by_its_cloaked_leaves_it_set() {
            cloaked_set_leaves_it_set(true);
        }
    }
}
