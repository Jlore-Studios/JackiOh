//! FvH #95 Platebreaker (SPEC §8.14 row 95; R346, R5237008, R1).
//! "Your cards" is every card its controller controls on the field, either row, and every card it has
//! resolving; heroes and held cards are not. Pierce is read off the source through the layers
//! (`damage::pierces`, R346). Base: the aura `cards_have_aura(Keyword::Pierce)` (R5237008, M+ #7's shape).
//! Radiant: the Cry (R1) `give_cards_keyword` Pierce, a never-expiring lend to every card they control,
//! later arrivals too, outlasting the Platebreaker (R5237008).

use jackioh_engine::prelude::*;

pub const ID: &str = "felinorsvshumans-095";

pub fn script() -> CardScripts {
    CardScripts {
        base: Script {
            aura: Some(cards_have_aura(Keyword::Pierce)),
            ..Script::default()
        },
        radiant: Script {
            cry: Some(hook(|_ctx| {
                vec![give_cards_keyword(GiveUnitsKeywordArgs {
                    keyword: Keyword::Pierce,
                })]
            })),
            ..Script::default()
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::*;

    const ALLY: &str = "stand-in (1) 3/3";
    const FIELD_SPELL: &str = "stand-in (1) Field Spell";
    const KILL: &str = "core-016";

    fn pierces(s: &Scenario, card: &str) -> bool {
        s.stats(card)
            .keywords
            .iter()
            .any(|keyword| keyword.kind() == KeywordKind::Pierce)
    }

    fn board(radiant: bool) -> Scenario {
        scenario(json!({
            "p1": {
                "hand": [{ "def": ID, "radiant": radiant }, ALLY, KILL, FILLER],
                "field": [ALLY],
                "backrow": [FIELD_SPELL],
                "mana": 10,
            },
            "p2": { "hand": [FILLER], "field": [ALLY], "armor": 5 },
        }))
    }

    fn strike_the_hero(s: &mut Scenario) -> (i32, i32) {
        let ally = s.unit_at(P1, 1).id;
        let before = hero_of(s.state(), P2);
        s.attack(ally.as_str(), "hero");
        let after = hero_of(s.state(), P2);
        (before.health - after.health, before.armor - after.armor)
    }

    const ARMORED: &str = "stand-in (4) 7/7 Armor 7";
    /// KY's Math Equation: 1 damage to a target at its first play.
    const MATH: &str = "core-031";
    /// Explosive Runes: 3 damage to all enemies when an enemy Unit attacks your hero.
    const RUNES: &str = "traininggrounds-013";

    /// R346: a resolving Spell and a springing Trap of yours pierce, so an Armor 7 Unit takes every point.
    fn your_spell_and_trap_pierce(radiant: bool) {
        let mut s = scenario(json!({
            "p1": {
                "hand": [{ "def": ID, "radiant": radiant }, MATH, FILLER],
                "backrow": [{ "def": RUNES, "faceUp": false, "lane": 2 }],
                "mana": 10,
                "library": filler(4),
            },
            "p2": { "hand": [FILLER], "field": [ALLY, ARMORED], "library": filler(4) },
        }));
        s.play(ID, json!({}));
        let armored = s.unit_at(P2, 2).id;
        s.play(MATH, pick::targets(pick::id(&armored)));
        s.expect_stats(armored.as_str(), json!({ "health": 7 - 1 }));
        s.end_turn();
        let attacker = s.unit_at(P2, 1).id;
        s.attack(attacker.as_str(), "hero");
        s.expect_in_zone(RUNES, "graveyard");
        s.expect_stats(armored.as_str(), json!({ "health": 7 - 1 - 3 }));
    }

    fn kill_platebreaker(s: &mut Scenario) {
        let platebreaker = s.card(ID).id.clone();
        s.play(KILL, pick::targets(pick::id(&platebreaker)));
        s.expect_in_zone(platebreaker.as_str(), "graveyard");
    }

    mod base {
        use super::*;

        #[test]
        fn your_cards_have_pierce_itself_and_a_field_spell_included_and_the_opponents_do_not() {
            let mut s = board(false);
            s.play(ID, json!({}));
            let ally = s.unit_at(P1, 1).id;
            let spell = must(s.backrow(P1, 1), "p1's Field Spell").id;
            let theirs = s.unit_at(P2, 1).id;
            assert!(pierces(&s, ID));
            assert!(pierces(&s, &ally));
            assert!(pierces(&s, &spell));
            assert!(!pierces(&s, &theirs));
        }

        #[test]
        fn your_units_strike_through_armor() {
            let mut s = board(false);
            s.play(ID, json!({}));
            let shown = s.stats(s.unit_at(P1, 1).id.as_str()).attack;
            assert_eq!(strike_the_hero(&mut s), (shown, 0));
        }

        #[test]
        fn r346_your_spell_and_your_trap_pierce() {
            your_spell_and_trap_pierce(false);
        }

        #[test]
        fn the_aura_ends_when_it_leaves_the_field() {
            let mut s = board(false);
            s.play(ID, json!({}));
            kill_platebreaker(&mut s);
            let ally = s.unit_at(P1, 1).id;
            assert!(!pierces(&s, &ally));
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn its_cry_gives_your_cards_pierce_for_the_rest_of_the_game() {
            let mut s = board(true);
            s.play(ID, json!({}));
            let ally = s.unit_at(P1, 1).id;
            let spell = must(s.backrow(P1, 1), "p1's Field Spell").id;
            let theirs = s.unit_at(P2, 1).id;
            assert!(pierces(&s, &ally));
            assert!(pierces(&s, &spell));
            assert!(pierces(&s, ID));
            assert!(!pierces(&s, &theirs));
        }

        #[test]
        fn the_lend_outlasts_it_and_reaches_a_unit_played_later() {
            let mut s = board(true);
            s.play(ID, json!({}));
            kill_platebreaker(&mut s);
            let ally = s.unit_at(P1, 1).id;
            assert!(pierces(&s, &ally));
            s.play(ALLY, json!({}));
            let later = must(
                active_units_of(s.state(), P1)
                    .into_iter()
                    .find(|unit| unit.id != ally)
                    .map(|unit| unit.id.clone()),
                "the ally played later",
            );
            assert!(pierces(&s, &later));
            let shown = s.stats(ally.as_str()).attack;
            assert_eq!(strike_the_hero(&mut s), (shown, 0));
        }

        #[test]
        fn r346_your_spell_and_your_trap_pierce() {
            your_spell_and_trap_pierce(true);
        }

        #[test]
        fn one_that_enters_without_its_cry_lends_nothing() {
            let s = scenario(json!({
                "p1": { "field": [{ "def": ID, "radiant": true }, ALLY], "hand": [FILLER] },
                "p2": { "hand": [FILLER] },
            }));
            let ally = s.unit_at(P1, 2).id;
            assert!(!pierces(&s, &ally), "the Radiant face prints no Aura");
        }
    }
}
