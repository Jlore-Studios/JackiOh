//! SPEC §8.16 VG #215.1 The First Winter (R7781004).
//! Each card in its caster's hand as it resolves is `transform`ed into VG #215.5 Permafrost, in hand order;
//! the Radiant face's are Radiant. It has left the hand by then (§10.5), so it is never one of them.

use jackioh_engine::prelude::*;

pub const ID: &str = "vainglorious-215-1";
const PERMAFROST: &str = "vainglorious-215-5";

fn face(radiant: bool) -> Script {
    Script {
        cry: Some(hook(move |ctx| {
            let own = ctx.self_.as_ref().map(|me| me.id.clone());
            ctx.state.players[ctx.controller]
                .hand
                .iter()
                .filter(|card| Some(&card.id) != own.as_ref())
                .map(|card| {
                    transform(TransformArgs {
                        target: TransformTarget {
                            target: None,
                            instance_id: Some(card.id.clone()),
                        },
                        def_id: PERMAFROST.to_string(),
                        radiant: Some(radiant),
                        cost_override: None,
                        chinese: None,
                    })
                })
                .collect()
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

    fn winter(radiant: bool) -> Scenario {
        let mut s = scenario(json!({
            "p1": { "hand": [{ "def": ID, "radiant": radiant }, FILLER, HIT_JOB], "library": filler(4) },
            "p2": { "hand": [FILLER], "library": filler(4) },
        }));
        s.play(ID, json!({}));
        s
    }

    #[test]
    fn r7781004_base_every_card_in_its_casters_hand_becomes_permafrost() {
        let s = winter(false);
        let hand = s.hand(P1);
        assert_eq!(def_ids(&hand), vec![PERMAFROST, PERMAFROST]);
        assert!(hand.iter().all(|card| !card.radiant));
        assert!(s.hand(P2).iter().all(|card| card.def_id != PERMAFROST), "the opponent's hand is untouched");
    }

    #[test]
    fn r7781004_radiant_the_permafrost_is_radiant() {
        let s = winter(true);
        let hand = s.hand(P1);
        assert_eq!(def_ids(&hand), vec![PERMAFROST, PERMAFROST]);
        assert!(hand.iter().all(|card| card.radiant));
    }
}
