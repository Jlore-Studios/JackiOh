//! IA #240 Unpatched (SPEC §8.13 row 240, R4577000, R448, R57, R4594015).
//! Any opponent's announced Spell springs it, its controller's never (R448). The counter takes
//! the Spell to the thief's hand (as Wormhole's, stinkyscape #139) and the cast aims it freely at
//! once, with no `friendsOnly` fence, drawn in the thief's favor (R5710000). A full hand burns the
//! countered card; the cast still resolves from the graveyard. Radiant reads a copy off the countered card before the counter
//! moves it, keeping its face (R57).
//! R8973000: the Radiant copy keeps the Spell's printed numbers.
//! R10123000 (REVIEW A3.6): kept by a Fuse (C+ #74), its text answers a card once a turn; `script_before_10123`
//! is for replays (R767000).

use jackioh_engine::prelude::*;

use crate::scripts::stinkyscape::c023_warp_disruptor::{remember_answered, unanswered};

pub const ID: &str = "infiniteassault-240";

fn opponents_spell(ctx: &EffectContext<'_>, event: &GameEvent, once: bool) -> Option<Announced> {
    let GameEvent::CardAnnounced { player, instance_id, card_type, .. } = event else {
        return None;
    };
    if *player == ctx.controller || *card_type != CardType::Spell {
        return None;
    }
    if once {
        unanswered(ctx, Some(instance_id.clone()))?;
    }
    let card = find_instance(&*ctx.state, instance_id)?;
    Some(Announced { instance_id: instance_id.clone(), def_id: card.def_id.clone(), radiant: card.radiant })
}

struct Announced {
    instance_id: String,
    def_id: String,
    radiant: bool,
}

fn unpatched(radiant: bool, once: bool) -> Script {
    Script {
        triggers: vec![TriggerDef::new(
            "unpatched",
            &[GameEventType::CardAnnounced],
            move |ctx, event| {
                let Some(announced) = opponents_spell(ctx, event, once) else {
                    return vec![];
                };
                let card = json!({ "of": "instance", "instanceId": announced.instance_id });
                let mut effects = Vec::new();
                if once {
                    effects.push(remember_answered(ctx, &announced.instance_id));
                }
                effects.push(counter_play(json_as(json!({
                    "to": "thief",
                    "target": card.clone(),
                }))));
                if radiant {
                    effects.push(add_to_hand(json_as(json!({
                        "defId": announced.def_id,
                        "radiant": announced.radiant,
                        "copiedStamp": copied_numbers(ctx.state, &announced.instance_id, &announced.def_id),
                    }))));
                }
                effects.push(cast(json_as(json!({ "target": card }))));
                effects
            },
        )
        .with_when(move |ctx, event| opponents_spell(ctx, event, once).is_some())],
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts { base: unpatched(false, true), radiant: unpatched(true, true) }
}

/// R767000, R10123000: it answered every announce of a card.
pub fn script_before_10123() -> CardScripts {
    CardScripts { base: unpatched(false, false), radiant: unpatched(true, false) }
}

#[cfg(test)]
mod tests {
    use crate::testing::*;

    use super::ID;

    const STATS: &str = "classicplus-057"; // Book of Stats: the Spell it counters
    const VANILLA: &str = "core-008";

    fn trapped(radiant: bool, seed: &str, p1_extra: Value, p2_extra: Value) -> Scenario {
        scenario(json!({
            "seed": seed,
            "active": "p2",
            "p1": {
                "field": [VANILLA],
                "backrow": [card_spec(ID, radiant)],
                "hand": p1_extra,
                "library": crate::filler(6),
                "health": 20,
            },
            "p2": { "field": [VANILLA], "hand": p2_extra, "library": crate::filler(6) },
        }))
    }

    mod base {
        use super::*;

        #[test]
        fn r4594015_an_enemy_stockpile_draws_for_p1() {
            let mut s = trapped(false, "unpatched-stockpile", json!([SPELL]), json!([STOCKPILE]));
            let hand = s.hand(P1).len();
            s.play(STOCKPILE, json!({}));
            assert_eq!(s.hand(P1).len(), hand + 2, "the cast draws for the thief");
            s.expect_health(P1, 20 + 5);
        }

        #[test]
        /// R5710000, R656: the recast's aim is drawn in p1's favor: a helping buff lands on p1's Unit.
        fn r4594015_r5710000_the_recast_aims_freely_for_p1_drawn_at_random_in_its_favor() {
            let mut s = trapped(false, "unpatched-stats", json!([SPELL]), json!([STATS]));
            let theirs = s.unit_at(P2, 1);
            s.play(STATS, json!({ "targets": pick::instance(&theirs) }));
            assert!(s.state().pending.is_none(), "p1 is not asked on p2's turn");
            let mine = s.unit_at(P1, 1);
            s.expect_stats(&mine, json!({ "attack": 4 + 5, "health": 4 + 5 }));
            s.expect_stats(&theirs, json!({ "attack": 4, "health": 4 }));
        }

        #[test]
        fn r4594015_a_full_hand_still_casts() {
            let mut hand = vec![json!(SPELL)];
            hand.extend((0..9).map(|_| json!(SPELL)));
            let mut s = trapped(false, "unpatched-full", json!(hand), json!([STOCKPILE]));
            assert_eq!(s.hand(P1).len(), 10);
            s.play(STOCKPILE, json!({}));
            s.expect_health(P1, 20 + 5);
        }

        #[test]
        fn r4594015_own_spells_do_nothing() {
            let mut s = trapped(false, "unpatched-own", json!([STOCKPILE]), json!([SPELL]));
            s.end_turn();
            let hand = s.hand(P1).len();
            s.play(STOCKPILE, json!({}));
            assert_eq!(s.hand(P1).len(), hand - 1 + 2, "resolves for its caster");
            assert!(s.backrow(P1, 1).is_some(), "still set");
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn r4594015_the_radiant_copy_keeps_the_face() {
            let mut s = trapped(
                true,
                "unpatched-radiant",
                json!([SPELL]),
                json!([card_spec(STOCKPILE, true)]),
            );
            s.play(STOCKPILE, json!({}));
            // The countered card is cast (a Radiant Stockpile draws four), and the Radiant face
            // adds one Radiant copy: 1 kept + 1 countered - 1 cast + 4 drawn + 1 copy.
            assert_eq!(s.hand(P1).len(), 1 + 1 - 1 + 4 + 1);
            let radiant: Vec<CardInstance> =
                s.hand(P1).into_iter().filter(|card| card.def_id == STOCKPILE && card.radiant).collect();
            assert_eq!(radiant.len(), 1, "the copy keeps the face");
        }
    }

    #[test]
    fn r8973000_the_radiant_copy_keeps_the_numbers() {
        let mut s = trapped(true, "unpatched-numbers", json!([]), json!([crate::JOLT, SPELL]));
        s.state_mut().players[P2].mana.current = 10;
        let jolt = crate::numbered_jolt(&mut s, crate::JOLT);
        s.play(&jolt, pick::targets(pick::hero(P1)));
        let copy = s
            .hand(P1)
            .into_iter()
            .find(|card| card.def_id == crate::JOLT && card.id != jolt)
            .expect("the copy");
        crate::expect_numbers(&copy, Some(4));
    }
}
