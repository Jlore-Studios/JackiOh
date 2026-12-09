//! SPEC §8.16 VS #A11.1 Handlock, an Artifact (R6063405, R6063206, R384, R752).
//! Core #98's (0) Life Tap as the artifact's own Activate (R6063206): once a turn, its seat's alone, costing
//! nothing, its run Heroic Power's own `HeroPowerName::Draw` builder (`subsystems::HERO_POWERS`), which reads the
//! artifact's declared `tapDraw` and `tapDamage` (R6063405): base, draw 1 and take 2 damage; Radiant, draw 1 from
//! each player's deck and take none, as Life Tap's Radiant face.

use jackioh_engine::prelude::*;

pub const ID: &str = "vainglorioussovereigns-a11-1";

/// Heroic Power's Life Tap, run on this face.
fn life_tap(ctx: &mut EffectContext<'_>, radiant: bool) -> Vec<Effect> {
    subsystems::HERO_POWERS
        .iter()
        .find(|power| power.name == subsystems::HeroPowerName::Draw)
        .map_or_else(Vec::new, |power| (power.build)(ctx, radiant))
}

fn handlock(radiant: bool) -> Script {
    Script {
        activations: vec![ActivationDecl {
            id: "lifeTap".to_string(),
            label: "Life Tap".to_string(),
            uses: ActivationUses::Count(1),
            cost: None,
            targets: vec![],
            modes: vec![],
            can_activate: None,
            has: None,
            run: hook(move |ctx| life_tap(ctx, radiant)),
        }],
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: handlock(false),
        radiant: handlock(true),
    }
}

#[cfg(test)]
mod tests {
    use jackioh_engine::testkit::PlayerId::{P1, P2};
    use jackioh_engine::testkit::*;

    use super::ID;
    use crate::scenario;

    fn held(radiant: bool) -> (Scenario, String) {
        let mut s = scenario(json!({
            "seed": "handlock",
            "p1": {
                "library": crate::filler(4),
                "artifacts": [{ "def": ID, "radiant": radiant }],
                "mana": 0,
                "health": 30,
            },
            "p2": { "library": crate::filler(4) },
        }));
        // With no mana left after the Activate, p1's turn would end by itself (R82) and p2 would draw.
        s.state_mut().players.p1.auto_end_turn = Some(false);
        let handlock = artifacts_of(s.state(), P1)[0].id.clone();
        (s, handlock)
    }

    mod base {
        use super::*;

        #[test]
        fn r6063405_life_tap_draws_1_and_deals_2_to_its_hero_for_0_mana() {
            let (mut s, handlock) = held(false);
            assert_eq!(s.activations_of(handlock.as_str()).len(), 1);
            let theirs = s.state().players.p2.library.len();
            s.activate(handlock.as_str(), json!({}));
            assert_eq!(s.hand(P1).len(), 1);
            assert_eq!(s.state().players.p1.hero.health, 28);
            assert_eq!(s.state().players.p2.library.len(), theirs, "the opponent's deck is untouched");
        }

        #[test]
        fn r6063405_once_a_turn() {
            let (mut s, handlock) = held(false);
            s.activate(handlock.as_str(), json!({}));
            assert!(s.activations_of(handlock.as_str()).is_empty(), "spent this turn");
            crate::next_turn_of(&mut s, P1);
            assert_eq!(s.activations_of(handlock.as_str()).len(), 1, "back next turn");
        }

        #[test]
        fn r6063206_the_opponent_cannot_activate_it() {
            let (s, handlock) = held(false);
            assert!(subsystems::activate::why_cannot_activate_ability(s.state(), P2, &handlock, None).is_err());
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn r6063405_life_tap_draws_from_each_deck_and_deals_nothing() {
            let (mut s, handlock) = held(true);
            let theirs = s.state().players.p2.library.len();
            s.activate(handlock.as_str(), json!({}));
            assert_eq!(s.hand(P1).len(), 2, "one from each deck");
            assert_eq!(s.state().players.p2.library.len(), theirs - 1);
            assert_eq!(s.state().players.p1.hero.health, 30);
        }
    }
}
