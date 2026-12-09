//! SPEC §8.16 VS #A13.2 Bias Immigration, an Artifact (R6063409, R6063203, R386, R1320, R1366, R1854002, §6.3 Buff).
//! A trigger on every steal by its seat, a steal as quests count one (R1854002): `stolen` handing it a card from
//! the other seat's hand, deck or any other zone (`ownership::change_owner`, a draw from their deck included), or a
//! permanent coming under its control on the field by Steal (control is field-only, R12). The loop reads that
//! `controlChanged` without its `how` (R1366), so the trigger reads the steal's own report, made in the same action
//! (`how: steal`): a give, a board swap and a rotation are no steal. The card is Buffed `buffs` times (3, Radiant
//! 6), each an application of the engine's Upgrade (`upgrade`, R386, R1320), wherever it now lies (R6063409).

use jackioh_engine::prelude::*;

pub const ID: &str = "vainglorioussovereigns-a13-2";

/// Whether this action's latest report of `instance_id` coming under `seat`'s control names a Steal.
fn reported_as_steal(ctx: &EffectContext<'_>, instance_id: &str, seat: PlayerId) -> bool {
    ctx.events
        .iter()
        .rev()
        .find_map(|event| match event {
            GameEvent::ControlChanged {
                instance_id: moved,
                controller,
                how,
                ..
            } if moved == instance_id && *controller == seat => Some(*how == Some(ControlHow::Steal)),
            _ => None,
        })
        .unwrap_or(false)
}

/// The card its seat stole, if `event` is a steal by its seat.
fn stolen_by_you(ctx: &EffectContext<'_>, event: &GameEvent) -> Option<String> {
    let seat = ctx.controller;
    match event {
        GameEvent::ControlChanged {
            instance_id,
            controller,
            ..
        } if *controller == seat && reported_as_steal(ctx, instance_id, seat) => Some(instance_id.clone()),
        GameEvent::Stolen {
            instance_id, from, to, ..
        } if *to == seat && *from != seat => Some(instance_id.clone()),
        _ => None,
    }
}

fn bias_immigration() -> Script {
    Script {
        triggers: vec![
            TriggerDef::new(
                "immigration",
                &[GameEventType::ControlChanged, GameEventType::Stolen],
                |ctx, event| {
                    let Some(instance_id) = stolen_by_you(ctx, event) else {
                        return vec![];
                    };
                    vec![upgrade(json_as(json!({
                        "instanceId": instance_id,
                        "times": param(&*ctx, "buffs"),
                    })))]
                },
            )
            .with_when(|ctx, event| stolen_by_you(ctx, event).is_some()),
        ],
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: bias_immigration(),
        radiant: bias_immigration(),
    }
}

#[cfg(test)]
mod tests {
    use jackioh_engine::testkit::PlayerId::{P1, P2};
    use jackioh_engine::testkit::*;

    use super::ID;
    use crate::scenario;

    /// Snom Bunny Mind Control: "Steal an enemy card."
    const MIND_CONTROL: &str = "core-049";
    const PREY: &str = "stand-in (1) 2/2";
    /// A card p2's deck holds, with a price and stats a Buff can change.
    const DRAWN: &str = "stand-in (3) 3/3";

    /// p1 (holding the artifact when `held`) steals p2's Unit; the Buffs it got.
    fn buffs_on_steal(radiant: bool, held: bool) -> usize {
        let artifacts = if held {
            json!([{ "def": ID, "radiant": radiant }])
        } else {
            json!([])
        };
        let mut s = scenario(json!({
            "seed": "bias-immigration",
            "p1": { "hand": [MIND_CONTROL], "library": crate::filler(4), "artifacts": artifacts, "mana": 10 },
            "p2": { "library": crate::filler(4), "field": [PREY] },
        }));
        let prey = s.unit_at(P2, 1).id;
        s.play(MIND_CONTROL, pick::targets(pick::id(&prey)));
        assert_eq!(s.card(prey.as_str()).controller, P1, "stolen");
        s.events()
            .iter()
            .filter(|event| matches!(event, GameEvent::Upgraded { instance_id, .. } if *instance_id == prey))
            .count()
    }

    mod base {
        use super::*;

        #[test]
        fn r6063409_a_card_you_steal_is_buffed_3_times() {
            assert_eq!(buffs_on_steal(false, true), 3);
            assert_eq!(buffs_on_steal(false, false), 0, "without it, none");
        }

        #[test]
        fn r6063409_a_card_stolen_from_you_is_not_buffed() {
            // p2 holds the artifact; p1 steals from p2.
            let mut s = scenario(json!({
                "seed": "bias-immigration-other",
                "p1": { "hand": [MIND_CONTROL], "library": crate::filler(4), "mana": 10 },
                "p2": { "library": crate::filler(4), "field": [PREY], "artifacts": [{ "def": ID }] },
            }));
            let prey = s.unit_at(P2, 1).id;
            s.play(MIND_CONTROL, pick::targets(pick::id(&prey)));
            assert_eq!(s.count("upgraded"), 0);
        }

        #[test]
        fn r6063409_a_board_swap_is_no_steal() {
            // Pocket Chaos swaps the boards: p2's Unit comes to p1's side by no Steal (R1366).
            let chaos = "core-087";
            let mut s = scenario(json!({
                "seed": "bias-immigration-swap",
                "p1": { "hand": [chaos, "core-005"], "library": crate::filler(4), "artifacts": [{ "def": ID }], "mana": 10 },
                "p2": { "library": crate::filler(4), "field": [PREY] },
            }));
            let prey = s.unit_at(P2, 1).id;
            s.play(chaos, json!({ "modes": ["board"] }));
            assert_eq!(s.card(prey.as_str()).controller, P1, "swapped over");
            assert_eq!(s.count("upgraded"), 0);
        }

        #[test]
        fn r6063409_a_card_taken_from_the_opponents_deck_is_stolen_and_buffed() {
            // A Radiant Handlock's Life Tap draws one from each deck: the one from p2's is a steal (`stolen`).
            let handlock = super::super::super::a11_1_handlock::ID;
            let mut s = scenario(json!({
                "seed": "bias-immigration-deck",
                "p1": {
                    "library": crate::filler(4),
                    "artifacts": [{ "def": ID }, { "def": handlock, "radiant": true }],
                },
                "p2": { "library": [DRAWN, DRAWN, DRAWN, DRAWN] },
            }));
            let tap = artifacts_of(s.state(), P1)
                .iter()
                .find(|artifact| artifact.def_id == handlock)
                .map(|artifact| artifact.id.clone())
                .expect("Handlock");
            s.activate(tap.as_str(), json!({}));
            let stolen: Vec<String> = s
                .events()
                .iter()
                .filter_map(|event| match event {
                    GameEvent::Stolen { instance_id, .. } => Some(instance_id.clone()),
                    _ => None,
                })
                .collect();
            assert_eq!(stolen.len(), 1, "one card taken from p2's deck");
            let buffs = s
                .events()
                .iter()
                .filter(|event| matches!(event, GameEvent::Upgraded { instance_id, .. } if *instance_id == stolen[0]))
                .count();
            assert_eq!(buffs, 3);
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn r6063409_a_card_you_steal_is_buffed_6_times() {
            assert_eq!(buffs_on_steal(true, true), 6);
        }
    }
}
