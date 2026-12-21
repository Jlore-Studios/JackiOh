//! SPEC §8.14 FvH #175 Plagiarized: Ouroboros Engine, a frozen copy of IA #114 (R2195003, R4577000, FV4;
//! §8.13, R5235001).
//! A copy, not a re-export, so later IA patches do not move it.
//! C #30 Recycle's shape as a Death: the whole graveyard as it runs, this card included (R4589002), shuffled
//! into the deck at random positions up to the library cap (R80, R316). The Radiant face then draws two (§2.4).
//! Since issue #8566 (R8566006) each card it shuffled in costs `discount` (1) less, a cost mod it keeps from the
//! library into the hand (R65); a card the cap turned away stays in the graveyard at its price.
//! `script_before_balance_vg_ii` keeps the plain shuffle (R767000).

use jackioh_engine::effects::{SetCostModArgs, TargetSpec, draw, set_cost_mod, shuffle_card_into};
use jackioh_engine::prelude::*;

pub const ID: &str = "felinorsvshumans-175";

const RADIANT_DRAW: i32 = 2;

fn ouroboros(radiant: bool, discounts: bool) -> Script {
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
            if discounts {
                let discount = param(view, "discount");
                let buried = buried.clone();
                effects.push(for_each_card(ForEachCardArgs {
                    // R8566006: only the cards that reached the library.
                    cards: Arc::new(move |ctx| {
                        buried
                            .iter()
                            .filter(|id| {
                                find_instance(&*ctx.state, id.as_str())
                                    .is_some_and(|card| matches!(card.zone, Zone::Library { .. }))
                            })
                            .cloned()
                            .collect()
                    }),
                    each: Arc::new(move |instance_id| {
                        set_cost_mod(SetCostModArgs {
                            target: Some(TargetSpec::Instance { instance_id: instance_id.to_string() }),
                            amount: -discount,
                            in_hand_only: None,
                            return_price: None,
                        })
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
        base: ouroboros(false, true),
        radiant: ouroboros(true, true),
    }
}

/// R767000: through issue #8566 the shuffled cards kept their price.
pub fn script_before_balance_vg_ii() -> CardScripts {
    CardScripts {
        base: ouroboros(false, false),
        radiant: ouroboros(true, false),
    }
}

// IA #114's tests (R4589002), on this card.
#[cfg(test)]
mod tests {
    use super::{ID, script_before_balance_vg_ii};
    use crate::testing::*;

    const FILLER: &str = "stand-in (0) Spell";

    /// p1's graveyard holds two Spells; its Engine dies to p2's Hit Job.
    fn ground(radiant: bool) -> Scenario {
        let mut s = scenario(json!({
            "p1": {
                "field": [card_spec(ID, radiant)],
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

    /// R8566006: every card it shuffled in, itself included, costs (1) less, on either face.
    #[test]
    fn r8566006_the_cards_it_shuffles_in_cost_1_less() {
        for radiant in [false, true] {
            let s = ground(radiant);
            let back: Vec<CardInstance> = library_of(&s).into_iter().chain(s.hand(P1)).filter(|card| card.def_id == ID || card.def_id == FILLER).collect();
            assert!(!back.is_empty());
            let shuffled: Vec<&CardInstance> = back.iter().filter(|card| card.cost_mod != 0).collect();
            assert_eq!(shuffled.len(), 3, "radiant {radiant}: the two Spells and the Engine");
            assert!(shuffled.iter().all(|card| card.cost_mod == -1), "radiant {radiant}");
        }
    }

    #[test]
    fn r767000_kept_before_balance_vg_ii_they_keep_their_price() {
        crate::under_kept(ID, script_before_balance_vg_ii(), || {
            let s = ground(false);
            assert!(library_of(&s).iter().all(|card| card.cost_mod == 0));
        });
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
