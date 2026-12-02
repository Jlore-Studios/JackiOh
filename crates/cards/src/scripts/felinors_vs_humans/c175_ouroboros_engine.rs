//! SPEC §8.14 FvH #175 Plagiarized: Ouroboros Engine, a frozen copy of IA #114 (R2195003, R4577000, FV4; §8.13).
//! A copy, not a re-export, so later IA patches do not move it.
//! C #30 Recycle's shape as a Death: the whole graveyard as it runs, this card included (R4589002), shuffled
//! into the deck at random positions up to the library cap (R80, R316). The Radiant face then draws two (§2.4).

use jackioh_engine::effects::{draw, shuffle_card_into};
use jackioh_engine::prelude::*;

pub const ID: &str = "felinorsvshumans-175";

const RADIANT_DRAW: i32 = 2;

fn ouroboros(radiant: bool) -> Script {
    Script {
        death: Some(hook(move |ctx| {
            let view: &EffectContext = ctx;
            let buried: Vec<String> =
                zone_cards(&*view.state, view.controller, OffFieldZone::Graveyard)
                    .iter()
                    .map(|card| card.id.clone())
                    .collect();
            let mut effects = Vec::new();
            {
                let buried = buried.clone();
                effects.push(for_each_card(ForEachCardArgs {
                    cards: Arc::new(move |_ctx| buried.clone()),
                    each: Arc::new(|instance_id| {
                        shuffle_card_into(json_as(json!({ "instanceId": instance_id })))
                    }),
                }));
            }
            if radiant {
                effects.push(draw(json_as(json!({ "count": RADIANT_DRAW }))));
            }
            effects
        })),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: ouroboros(false),
        radiant: ouroboros(true),
    }
}

// IA #114's tests (R4589002), on this card.
#[cfg(test)]
mod tests {
    use super::ID;
    use jackioh_engine::testkit::PlayerId::P1;
    use jackioh_engine::testkit::*;

    use crate::scenario;

    const HIT_JOB: &str = "core-016"; // Hit Job: the kill
    const FILLER: &str = "stand-in (0) Spell";

    /// p1's graveyard holds two Spells; its Engine dies to p2's Hit Job.
    fn ground(radiant: bool) -> Scenario {
        let mut s = scenario(json!({
            "p1": {
                "field": [{ "def": ID, "radiant": radiant }],
                "graveyard": [FILLER, FILLER],
                "library": crate::filler(4),
            },
            "p2": { "hand": [HIT_JOB], "library": crate::filler(3), "mana": 10 },
        }));
        s.end_turn();
        let engine = s.unit_at(P1, 1);
        s.play(HIT_JOB, pick::targets(pick::instance(&engine)));
        s
    }

    fn library_of(s: &Scenario) -> Vec<CardInstance> {
        s.pile(P1, "library")
    }

    mod base {
        use super::*;

        #[test]
        fn r4589002_shuffles_itself_too() {
            let s = ground(false);
            let library = library_of(&s);
            assert!(
                library.iter().any(|card| card.def_id == ID),
                "the Engine shuffles its own grave with the rest"
            );
            assert_eq!(
                s.pile(P1, "graveyard").len(),
                0,
                "the graveyard is empty"
            );
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn r4589002_radiant_shuffles_and_draws_two() {
            let s = ground(true);
            // It went into the deck; the two draws after it may already have taken it.
            let back = library_of(&s).into_iter().chain(s.hand(P1)).filter(|card| card.def_id == ID).count();
            assert_eq!(back, 1, "the Engine shuffles its own grave with the rest");
            assert_eq!(s.hand(P1).len(), 2, "nothing spent, two drawn");
        }
    }
}
