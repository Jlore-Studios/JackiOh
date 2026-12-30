//! SPEC §8.20 JJ #20 Blackout.
//! The base face asks for its pile as it resolves (`choose_pile`); the Radiant one Locks every draft pile. A lock
//! binds its own player too, and two turns after this one is the end of their next.

use jackioh_engine::effects::draw;
use jackioh_engine::prelude::*;

pub const ID: &str = "jlorejlards-020";

const LOCK_STEP: &str = "lock";
/// The enemy's next turn and this player's.
const LOCKED_TURNS: i32 = 2;

fn lock(pile: Option<String>) -> Effect {
    lock_pile(LockPileArgs { pile, turns: LOCKED_TURNS })
}

fn draws(ctx: &EffectContext<'_>) -> Effect {
    draw(DrawArgs {
        count: param(ctx, "draw"),
        player: None,
    })
}

pub fn script() -> CardScripts {
    let base = Script {
        cry: Some(hook(|ctx| {
            let asked = choose_pile(json_as(json!({
                "step": LOCK_STEP,
                "kinds": [PileKind::Draft],
                "prompt": "Lock a draft pile",
            })));
            vec![asked, draws(&*ctx)]
        })),
        resume: IndexMap::from([(LOCK_STEP, hook(|_ctx| vec![lock(None)]))]),
        ..Script::default()
    };
    let radiant = Script {
        cry: Some(hook(|ctx| {
            let mut effects: Vec<Effect> =
                draft_piles_of(ctx.state).into_iter().map(|pile| lock(Some(pile))).collect();
            effects.push(draws(&*ctx));
            effects
        })),
        ..Script::default()
    };
    CardScripts { base, radiant }
}

#[cfg(test)]
mod tests {
    use super::ID;
    use jackioh_engine::jlards::draft_piles_of;
    use jackioh_engine::jlards::shop::{is_locked, pile_by_id};
    use jackioh_engine::testkit::*;

    use crate::scenario;

    const MENACE: &str = "core-019"; // Midrange Menace
    const SPELL: &str = "stand-in (9) Spell";

    fn game(radiant: bool) -> Scenario {
        let mut s = scenario(json!({ "p1": {
            "hand": [{ "def": ID, "radiant": radiant }],
            "library": [SPELL, SPELL, SPELL],
        } }));
        s.jlards().stock(MENACE, 3);
        s
    }

    /// The draft piles that are Locked now.
    fn locked(s: &Scenario) -> Vec<String> {
        let piles = draft_piles_of(s.state());
        nonempty(&piles, "draft piles");
        piles
            .into_iter()
            .filter(|id| pile_by_id(s.state(), id).is_some_and(|pile| is_locked(s.state(), pile)))
            .collect()
    }

    #[test]
    fn base_locks_the_chosen_pile_through_your_next_turn_and_draws() {
        let mut s = game(false);
        s.play(ID, json!({}));
        assert_eq!(s.prompt_modes(), draft_piles_of(s.state()), "every draft pile, and no other");
        s.answer(pick::mode(MENACE));
        assert_eq!(locked(&s), [MENACE]);
        s.expect_in_zone(SPELL, "hand");
        for _ in 0..2 {
            s.end_turn();
            assert_eq!(locked(&s), [MENACE]);
        }
        s.end_turn();
        assert!(locked(&s).is_empty(), "the enemy's turn after yours");
    }

    #[test]
    fn radiant_locks_every_draft_pile_and_draws() {
        let mut s = game(true);
        s.play(ID, json!({}));
        assert_eq!(locked(&s), draft_piles_of(s.state()));
        s.expect_in_zone(SPELL, "hand");
        s.buy("jlorejlards-001", false); // Copper
    }
}
