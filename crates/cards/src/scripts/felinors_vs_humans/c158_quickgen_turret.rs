//! SPEC §8.14 FvH #158 Plagiarized: Quickgen Turret, a frozen copy of IA #11 (R2195003, R4577000, FV4; §8.13,
//! R5235001, R68, R6510000).
//! A copy, not a re-export, so later IA patches do not move it.
//! C+ #3's `damageSplit`: one hit per Created card (R943) in hand as its turn starts, each at a random
//! enemy still standing, hero included, drawn again per hit.

use jackioh_engine::prelude::*;

pub const ID: &str = "felinorsvshumans-158";

fn created_in_hand(ctx: &EffectContext<'_>) -> i32 {
    let count = zone_cards(ctx.state, ctx.controller, OffFieldZone::Hand)
        .iter()
        .filter(|card| is_created(card))
        .count();
    i32::try_from(count).unwrap_or(i32::MAX)
}

pub fn script() -> CardScripts {
    let base = Script {
        start_of_turn: Some(hook(|ctx| {
            let hits = created_in_hand(ctx);
            if hits == 0 {
                return vec![];
            }
            let per_hit = param(&*ctx, "damage");
            vec![damage_split(json_as(json!({
                "amount": hits * per_hit,
                "perHit": per_hit,
                "among": "enemies",
            })))]
        })),
        preview: Some(crate::live_counts::created_in_hand()),
        preview_private: true,
        ..Script::default()
    };
    // The same script: the Radiant face's 2 is its declared `damage`.
    let radiant = base.clone();
    CardScripts { base, radiant }
}

// IA #11's tests, on this card.
#[cfg(test)]
mod tests {
    use super::ID;
    use crate::testing::*;

    const SPELL: &str = "stand-in (0) Spell";

    /// Turret on p1's field, `created` Created cards in hand, empty enemy board: every hit lands on the hero.
    fn turn_starts(radiant: bool, created: usize) -> Scenario {
        let mut hand = vec![json!(SPELL)];
        hand.extend((0..created).map(|_| json!({ "def": SPELL, "created": true })));
        let mut s = scenario(json!({
            "p1": { "hand": hand, "field": [card_spec(ID, radiant)], "library": crate::filler(2) },
            "p2": { "library": crate::filler(2) },
        }));
        s.start_turn();
        s
    }

    mod base {
        use super::*;

        #[test]
        fn one_damage_for_each_created_card_in_hand() {
            let mut s = turn_starts(false, 2);
            s.expect_health(P2, HERO_HEALTH - 2);
            let turret = s.unit_at(P1, 1);
            assert!(has_keyword(&s.stats(&turret).keywords, KeywordKind::Ranged));
        }

        #[test]
        fn no_created_card_no_hit() {
            let mut s = turn_starts(false, 0);
            s.expect_health(P2, HERO_HEALTH);
        }

        #[test]
        fn r68_none_at_the_opponents_start_of_turn() {
            let mut s = scenario(json!({
                "active": "p2",
                "p1": { "hand": [{ "def": SPELL, "created": true }], "field": [ID] },
                "p2": { "library": crate::filler(2) },
            }));
            s.start_turn();
            s.expect_health(P2, HERO_HEALTH);
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn two_damage_for_each_created_card_in_hand() {
            let mut s = turn_starts(true, 3);
            s.expect_health(P2, HERO_HEALTH - 6);
        }
    }
}
