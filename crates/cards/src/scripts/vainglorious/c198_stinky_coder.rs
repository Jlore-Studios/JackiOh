//! SPEC §8.16 VG #198 Stinky Coder (R7778001, R396, R16).
//! The Cry discards the hand card whose cost now is highest (R396), the leftmost of a tie, and remembers its
//! definition and face on this Unit; its Death adds that many copies, each Radiant when the discarded card was
//! or on the Radiant face. An empty hand discards nothing, and its Death adds nothing.

use jackioh_engine::prelude::*;

pub const ID: &str = "vainglorious-198";

/// Where the Cry writes the card it discarded.
const CODED: &str = "coded";

/// "Add 3 copies of it to your hand."
const COPIES: usize = 3;

/// R7778001: the leftmost of the hand cards whose cost now (R396) is highest.
fn highest(ctx: &EffectContext<'_>) -> Option<CardInstance> {
    let mut best: Option<(i32, &CardInstance)> = None;
    for card in &ctx.state.players[ctx.controller].hand {
        let cost = cost_now(ctx.state, card);
        if best.is_none_or(|(top, _)| cost > top) {
            best = Some((cost, card));
        }
    }
    best.map(|(_, card)| card.clone())
}

fn coder(radiant: bool) -> Script {
    Script {
        cry: Some(hook(|ctx| {
            let Some(card) = highest(ctx) else {
                return Vec::new();
            };
            vec![
                discard(json_as(json!({ "target": { "of": "instance", "instanceId": card.id } }))),
                remember(json_as(json!({
                    "key": CODED,
                    "value": { "defId": card.def_id, "radiant": card.radiant },
                }))),
            ]
        })),
        death: Some(hook(move |ctx| {
            let Some(coded) = ctx.self_.as_ref().and_then(|me| me.memory.get(CODED)) else {
                return Vec::new();
            };
            let Some(def_id) = coded.get("defId").and_then(Value::as_str) else {
                return Vec::new();
            };
            let copy_radiant = radiant || coded.get("radiant").and_then(Value::as_bool) == Some(true);
            (0..COPIES)
                .map(|_| add_to_hand(json_as(json!({ "defId": def_id, "radiant": copy_radiant }))))
                .collect()
        })),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: coder(false),
        radiant: coder(true),
    }
}

#[cfg(test)]
mod tests {
    use super::ID;
    use crate::testing::*;

    /// Core #6 Mana Well, a (3) Spell.
    const DEAR: &str = MANA_WELL;
    const CHEAP: &str = "stand-in (1) Spell";
    const FREE: &str = "stand-in (0) Spell";

    fn coder(radiant: bool, hand: Value) -> Scenario {
        let mut hand = hand.as_array().cloned().unwrap_or_default();
        hand.insert(0, card_spec(ID, radiant));
        let mut s = scenario(json!({
            "p1": { "hand": hand, "library": filler(6) },
            "p2": { "hand": [HIT_JOB, FILLER], "library": filler(6), "mana": 10 },
        }));
        s.play(ID, json!({ "zone": 1 }));
        s
    }

    /// p2's Hit Job destroys it on p2's turn, before p1 draws again.
    fn kill(s: &mut Scenario) {
        let me = s.unit_at(P1, 1).id;
        s.end_turn();
        s.play(HIT_JOB, pick::targets(pick::id(&me)));
        s.expect_in_zone(me.as_str(), "graveyard");
    }

    fn hand_defs(s: &Scenario) -> Vec<(String, bool)> {
        s.hand(P1).iter().map(|card| (card.def_id.clone(), card.radiant)).collect()
    }

    mod base {
        use super::*;

        /// R7778001: the highest cost goes, the leftmost of a tie, and the Death adds 3 copies of it.
        #[test]
        fn r7778001_the_leftmost_highest_cost_card_goes_and_returns_three_times_at_its_death() {
            let mut s = coder(false, json!([CHEAP, { "def": DEAR, "radiant": true }, DEAR]));
            let gone = s.pile(P1, "graveyard");
            assert_eq!(gone.len(), 1);
            assert_eq!((gone[0].def_id.as_str(), gone[0].radiant), (DEAR, true), "the leftmost (3)");
            assert_eq!(hand_defs(&s), vec![(CHEAP.to_string(), false), (DEAR.to_string(), false)]);
            kill(&mut s);
            let added: Vec<_> = hand_defs(&s).into_iter().skip(2).collect();
            assert_eq!(added, vec![(DEAR.to_string(), true); 3], "copies of it, Radiant as it was");
        }

        /// R7778001: an empty hand discards nothing, and its Death adds nothing.
        #[test]
        fn r7778001_an_empty_hand_gives_nothing_to_copy() {
            let mut s = coder(false, json!([]));
            assert!(s.pile(P1, "graveyard").is_empty());
            kill(&mut s);
            assert!(s.hand(P1).is_empty());
        }

        #[test]
        fn r7778001_a_plain_copy_stays_plain() {
            let mut s = coder(false, json!([FREE]));
            kill(&mut s);
            assert_eq!(hand_defs(&s), vec![(FREE.to_string(), false); 3]);
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn r7778001_the_radiant_face_adds_three_radiant_copies() {
            let mut s = coder(true, json!([CHEAP]));
            assert!(s.hand(P1).is_empty());
            kill(&mut s);
            assert_eq!(hand_defs(&s), vec![(CHEAP.to_string(), true); 3]);
        }
    }
}
