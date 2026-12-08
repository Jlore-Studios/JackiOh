//! SPEC §8.16 VS #A14.1 The Chosen Tung, an Artifact (R6063410, R6063203, R22, R74, R177).
//! A trigger on its seat's hero losing health (`damage` on it, `healthLost`, `healthSet`): the first time that
//! leaves the hero at `threshold` (10) health or less, every card then in its seat's hand and library becomes
//! Radiant (`set_radiant`, a flag: no Cry, R22, R74; a library card's change hidden from both, R177), and on the
//! Radiant face each also costs (`discount`) (2) less for good (`set_cost_mod`). Once a game: a mark on itself
//! (`chosen`), read again as the trigger resolves, so a hit that reports both `damage` and `healthLost` fires it
//! once (R6063410).

use jackioh_engine::prelude::*;

pub const ID: &str = "vainglorioussovereigns-a14-1";

/// Set once it has fired.
const CHOSEN: &str = "chosen";

fn chosen(ctx: &EffectContext<'_>) -> bool {
    recalled(ctx, CHOSEN).is_some_and(|mark| mark == json!(true))
}

/// Its seat's hero lost health and stands at the threshold or under, and it has not fired.
fn dropped(ctx: &mut EffectContext<'_>, event: &GameEvent) -> bool {
    let seat = ctx.controller;
    let hit = match event {
        GameEvent::Damage {
            target_id, amount, ..
        } => *amount > 0 && hero_seat_of(target_id) == Some(seat),
        GameEvent::HealthLost { player, amount } => *amount > 0 && *player == seat,
        GameEvent::HealthSet { player, .. } => *player == seat,
        _ => false,
    };
    hit && !chosen(ctx) && ctx.state.players[seat].hero.health <= param(&*ctx, "threshold")
}

fn chosen_tung(radiant: bool) -> Script {
    Script {
        triggers: vec![
            TriggerDef::new(
                "chosen",
                &[GameEventType::Damage, GameEventType::HealthLost, GameEventType::HealthSet],
                move |ctx, _event| {
                    if chosen(ctx) {
                        return vec![];
                    }
                    let side = &ctx.state.players[ctx.controller];
                    let cards: Vec<String> = side
                        .hand
                        .iter()
                        .chain(side.library.iter())
                        .map(|card| card.id.clone())
                        .collect();
                    let discount = param(&*ctx, "discount");
                    let mut effects = vec![remember(RememberArgs {
                        key: CHOSEN.to_string(),
                        value: json!(true),
                    })];
                    for id in cards {
                        effects.push(set_radiant(json_as(json!({ "instanceId": id }))));
                        if radiant {
                            effects.push(set_cost_mod(json_as(json!({
                                "target": { "of": "instance", "instanceId": id },
                                "amount": -discount,
                            }))));
                        }
                    }
                    effects
                },
            )
            .with_when(dropped),
        ],
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: chosen_tung(false),
        radiant: chosen_tung(true),
    }
}

#[cfg(test)]
mod tests {
    use jackioh_engine::testkit::PlayerId::P2;
    use jackioh_engine::testkit::*;

    use super::ID;
    use crate::scenario;

    const HITTER: &str = "stand-in (1) 3/3";
    /// Snom Bunny Mind Control, a (6).
    const MIND_CONTROL: &str = "core-049";

    /// p1 at `health` holds the artifact, a hand of Mind Control and a library of Stockpiles; p2's two 3/3s
    /// stand ready on p2's turn.
    fn held(radiant: bool, health: i32) -> Scenario {
        let mut s = scenario(json!({
            "seed": "the-chosen-tung",
            "active": "p2",
            "p1": {
                "hand": [MIND_CONTROL],
                "library": crate::filler(4),
                "artifacts": [{ "def": ID, "radiant": radiant }],
                "health": health,
            },
            "p2": { "hand": ["core-005"], "library": crate::filler(4), "field": [HITTER, HITTER] },
        }));
        s.state_mut().players[P2].auto_end_turn = Some(false);
        s
    }

    fn hit(s: &mut Scenario, lane: i32) {
        let attacker = s.unit_at(P2, lane).id;
        s.attack(attacker.as_str(), "hero");
    }

    /// Whether each card in p1's hand and library is Radiant, and its cost modifier.
    fn p1_cards(s: &Scenario) -> Vec<(bool, i32)> {
        let side = &s.state().players.p1;
        side.hand
            .iter()
            .chain(side.library.iter())
            .map(|card| (card.radiant, card.cost_mod))
            .collect()
    }

    mod base {
        use super::*;

        #[test]
        fn r6063410_dropping_to_10_or_less_makes_hand_and_deck_radiant() {
            let mut s = held(false, 14);
            hit(&mut s, 1);
            assert_eq!(s.state().players.p1.hero.health, 11);
            assert_eq!(p1_cards(&s), vec![(false, 0); 5], "11 is not yet");
            hit(&mut s, 2);
            assert_eq!(s.state().players.p1.hero.health, 8);
            assert_eq!(p1_cards(&s), vec![(true, 0); 5], "the hand and the library");
            assert!(s.state().players.p2.hand.iter().all(|card| !card.radiant), "the opponent's untouched");
        }

        #[test]
        fn r6063410_a_drop_above_the_threshold_does_nothing() {
            let mut s = held(false, 30);
            hit(&mut s, 1);
            assert_eq!(p1_cards(&s), vec![(false, 0); 5]);
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn r6063410_they_also_cost_2_less_once_only() {
            let mut s = held(true, 12);
            hit(&mut s, 1);
            hit(&mut s, 2);
            assert_eq!(s.state().players.p1.hero.health, 6);
            assert_eq!(p1_cards(&s), vec![(true, -2); 5], "the second drop does not fire it again");
            let mind_control = &s.state().players.p1.hand[0];
            assert_eq!(effective_cost(s.state(), mind_control, CostOptions::default()), 4);
        }
    }
}
