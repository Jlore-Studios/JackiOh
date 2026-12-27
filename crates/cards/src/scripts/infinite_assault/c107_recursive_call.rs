//! SPEC §8.13 IA #107 Recursive Call (R4577000).
//! IA #11 Quickgen Turret's `damage_split`: one hit of `damage` plus one per earlier Recursive Call
//! (R4589002: plays with this id minus this one, off the `played_this_game` log, R4589000), each at
//! a random enemy still standing, hero included, drawn again per hit; then a fresh copy of the face
//! cast is shuffled into the deck (R4577002).
//! R9023000: in hand, the earlier Recursive Calls: every logged one, its own play not yet among them.

use jackioh_engine::prelude::*;

pub const ID: &str = "infiniteassault-107";

fn calls_played(state: &GameState, player: PlayerId) -> usize {
    played_this_game(state, player)
        .iter()
        .filter(|record| identity_of(&record.def_id) == ID)
        .count()
}

fn preview() -> PreviewHook {
    condition_hook(|ctx: ConditionContext<'_>| -> Vec<PreviewValue> {
        if ctx.zone != ConditionZone::Hand {
            return vec![];
        }
        let calls = calls_played(ctx.state, ctx.controller);
        vec![count_preview("for each Recursive Call you've played this game", count_of(calls))]
    })
}

fn recursive_call() -> Script {
    Script {
        cry: Some(hook(|ctx| {
            let view: &EffectContext = ctx;
            let earlier = calls_played(view.state, view.controller).saturating_sub(1);
            let per_hit = param(view, "damage");
            let hits = 1 + count_of(earlier);
            let mut effects = vec![damage_split(json_as(json!({
                "amount": per_hit.saturating_mul(hits),
                "perHit": per_hit,
                "among": "enemies",
            })))];
            let mut copy = json!({
                "defId": ID,
                "count": 1,
                "player": "self",
                "radiant": ctx.radiant,
            });
            if let Some(this) = ctx.self_.as_ref() {
                copy["copyOf"] = json!(this.id);
            }
            effects.push(shuffle_into(json_as(copy)));
            effects
        })),
        preview: Some(preview()),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: recursive_call(),
        radiant: recursive_call(),
    }
}

#[cfg(test)]
mod tests {
    use super::ID;
    use crate::testing::*;

    const FILLER: &str = "stand-in (0) Spell";

    fn cast(radiant: bool, casts: usize) -> Scenario {
        let hand: Vec<Value> =
            (0..casts).map(|_| json!(card_spec(ID, radiant))).collect();
        let mut s = scenario(json!({
            "p1": {
                "hand": hand,
                "library": ["infiniteassault-097", FILLER, FILLER, FILLER],
                "mana": 10,
            },
            "p2": { "hand": [FILLER], "library": crate::filler(3) },
        }));
        for _ in 0..casts {
            s.play(ID, json!({}));
        }
        s
    }

    fn shuffled(s: &Scenario) -> usize {
        s.pile(P1, "library").into_iter().filter(|card| card.def_id == ID).count()
    }

    mod base {
        use super::*;

        #[test]
        fn r4589002_hits_once_more_per_earlier_copy() {
            let mut s = cast(false, 2);
            // One hit of 1, then two hits of 1, all at the enemy hero.
            s.expect_health(P2, HERO_HEALTH - 3);
            assert_eq!(shuffled(&s), 2, "each cast shuffles a copy back");
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn r4589002_radiant_hits_twice_more_per_earlier_copy() {
            let mut s = cast(true, 2);
            // One hit of 2, then two hits of 2.
            s.expect_health(P2, HERO_HEALTH - 6);
            assert_eq!(shuffled(&s), 2, "each cast shuffles a copy back");
        }
    }

    #[test]
    fn r9023000_in_hand_it_counts_the_earlier_calls_its_hits_then_add() {
        for radiant in [false, true] {
            let hand = vec![card_spec(ID, radiant); 3];
            let mut s = scenario(json!({
                "p1": { "hand": hand, "library": vec![FILLER; 3], "mana": 10 },
                "p2": { "hand": [FILLER], "library": crate::filler(3) },
            }));
            let per_hit = if radiant { 2 } else { 1 };
            for earlier in 0..3 {
                let label = "for each Recursive Call you've played this game";
                assert_eq!(braced_in_hand(&s, P1, ID), format!("{label} {{{earlier}}}"));
                let before = s.state().players.p2.hero.health;
                s.play(ID, json!({}));
                assert_eq!(before - s.state().players.p2.hero.health, per_hit * (1 + earlier), "radiant {radiant}");
            }
        }
    }
}
