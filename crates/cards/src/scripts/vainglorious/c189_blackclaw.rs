//! SPEC §8.16 VG #189 Blackclaw (R5865100, R4783001, R7770000, R7770001, R7770005, R53).
//! Static flags: Tribute 3, `playsInLanes`, `damageAlsoBurns`, `endOfEachTurn`; its End of turn is
//! `attack_down_lane` (R7770000), a forced attack (R53) whose hits carry every keyword and rider it has.

use jackioh_engine::effects::{AttackDownLaneArgs, attack_down_lane};
use jackioh_engine::prelude::*;

pub const ID: &str = "vainglorious-189";

/// §6.3 "Tribute 3".
const TRIBUTE_COST: i32 = 3;
const MIDDLE_LANE: i32 = 3;

fn blackclaw() -> Script {
    Script {
        static_flags: Some(StaticFlags {
            tribute: Some(TRIBUTE_COST),
            plays_in_lanes: Some(vec![MIDDLE_LANE]),
            damage_also_burns: Some(true),
            end_of_each_turn: Some(true),
            ..StaticFlags::default()
        }),
        end_of_turn: Some(hook(|_ctx| {
            vec![attack_down_lane(AttackDownLaneArgs {
                attacker: TargetSpec::SelfCard,
            })]
        })),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: blackclaw(),
        radiant: blackclaw(),
    }
}

#[cfg(test)]
mod tests {
    use super::ID;
    use crate::testing::*;
    use jackioh_engine::afflictions::{burn_on, hero_burn_of};

    const WALL: &str = "stand-in (1) 1/60";
    const WALL_HEALTH: i32 = 60;
    const FODDER: &str = "stand-in (1) 1/1";

    /// p1's Blackclaw (`radiant` its face) in lane 3; p2's `theirs` and `backrow`.
    fn board(radiant: bool, theirs: Value, backrow: Value) -> Scenario {
        let mut s = crate::scenario(json!({
            "seed": "blackclaw",
            "p1": {
                "field": [{ "def": ID, "radiant": radiant, "lane": 3 }],
                "hand": [FILLER],
                "library": crate::filler(6),
            },
            "p2": { "field": theirs, "backrow": backrow, "hand": [FILLER], "library": crate::filler(6) },
        }));
        for player in [P1, P2] {
            s.state_mut().players[player].auto_end_turn = Some(false);
        }
        s
    }

    /// What the Wall has lost to Blackclaw: its damage and the Burn still on it.
    fn lost(s: &Scenario, wall: &str) -> i32 {
        WALL_HEALTH - s.stats(wall).health + burn_on(s.card(wall))
    }

    fn attacks_the_unit_across_at_each_turns_end_and_burns_it(radiant: bool) {
        let mut s = board(radiant, json!([{ "def": WALL, "lane": 3 }]), json!([]));
        let attack = s.stats(s.card(ID).id.clone()).attack;
        let wall = s.unit_at(P2, 3).id;
        s.end_turn();
        // Its hit, and a Burn of what it dealt (on the Wall, or already ticked).
        assert_eq!(lost(&s, &wall), 2 * attack, "its own turn's end");
        s.end_turn();
        assert_eq!(lost(&s, &wall), 4 * attack, "the opponent's turn's end too");
    }

    #[test]
    fn base_attacks_down_its_lane_at_the_end_of_each_turn_and_burns() {
        attacks_the_unit_across_at_each_turns_end_and_burns_it(false);
    }

    #[test]
    fn radiant_attacks_down_its_lane_at_the_end_of_each_turn_and_burns() {
        attacks_the_unit_across_at_each_turns_end_and_burns_it(true);
    }

    /// Issue #8846: 6/20 with Armor 4, Radiant 12/40 with Armor 8.
    #[test]
    fn it_is_6_20_with_armor_4_and_radiant_12_40_with_armor_8() {
        for (radiant, attack, health, armor) in [(false, 6, 20, 4), (true, 12, 40, 8)] {
            let s = board(radiant, json!([]), json!([]));
            let card = s.card(ID);
            let stats = s.stats(card.id.clone());
            assert_eq!((stats.attack, stats.health), (attack, health), "radiant {radiant}");
            let keywords = card_keywords(s.state(), card);
            assert_eq!(numbered_sum(&keywords, KeywordKind::Armor), Some(armor), "radiant {radiant}");
        }
    }

    #[test]
    fn with_nothing_in_its_lane_it_hits_the_hero() {
        let mut s = board(false, json!([{ "def": WALL, "lane": 1 }]), json!([]));
        let hero = s.state().players[P2].hero.health;
        s.end_turn();
        assert!(s.state().players[P2].hero.health <= hero - 4);
        assert_eq!(
            s.stats(&s.unit_at(P2, 1).id).health,
            WALL_HEALTH,
            "the Wall beside the lane is passed by"
        );
    }

    const TAUNT: &str = "stand-in (1) 1/9 Taunt";
    const FIELD_SPELL: &str = "stand-in (2) Field Spell";

    fn an_empty_unit_zone_sends_its_hit_to_the_backrow(radiant: bool) {
        let mut s = board(
            radiant,
            json!([{ "def": WALL, "lane": 1 }]),
            json!([{ "def": FIELD_SPELL, "lane": 3, "faceUp": true }]),
        );
        let spell = s.backrow(P2, 3).expect("setup: a Field Spell in lane 3");
        let hero = s.state().players[P2].hero.health;
        s.end_turn();
        s.expect_in_zone(spell.id.as_str(), "graveyard");
        assert!(s.backrow(P2, 3).is_none(), "the backrow card behind the lane took the hit");
        assert_eq!(s.state().players[P2].hero.health, hero, "not the hero");
    }

    #[test]
    fn r7770000_base_an_empty_unit_zone_sends_its_hit_to_the_backrow() {
        an_empty_unit_zone_sends_its_hit_to_the_backrow(false);
    }

    #[test]
    fn r7770000_radiant_an_empty_unit_zone_sends_its_hit_to_the_backrow() {
        an_empty_unit_zone_sends_its_hit_to_the_backrow(true);
    }

    fn it_ignores_taunt(radiant: bool) {
        let mut s = board(radiant, json!([{ "def": TAUNT, "lane": 1 }]), json!([]));
        let attack = s.stats(s.card(ID).id.clone()).attack;
        let taunt = s.unit_at(P2, 1).id;
        let hero = s.state().players[P2].hero.health;
        s.end_turn();
        assert!(s.state().players[P2].hero.health <= hero - attack, "the hero, past the Taunt");
        assert_eq!(s.card(&taunt).damage, 0, "the Taunt is passed over");
    }

    #[test]
    fn r7770000_base_ignores_taunt() {
        it_ignores_taunt(false);
    }

    #[test]
    fn r7770000_radiant_ignores_taunt() {
        it_ignores_taunt(true);
    }

    #[test]
    fn r7770005_radiant_is_played_only_into_lane_3_with_tribute_3() {
        let mut s = crate::scenario(json!({
            "seed": "blackclaw-play",
            "p1": {
                "hand": [{ "def": ID, "radiant": true }, FILLER],
                "field": [{ "def": FODDER, "lane": 1 }, { "def": FODDER, "lane": 2 }, { "def": FODDER, "lane": 4 }],
                "library": crate::filler(4),
                "mana": 10,
            },
            "p2": { "hand": [FILLER], "library": crate::filler(4) },
        }));
        let fodder: Vec<String> = [1, 2, 4].iter().map(|lane| s.unit_at(P1, *lane).id).collect();
        s.expect_refused(|s| s.play(ID, json!({ "zone": 5, "tributes": fodder.clone() })));
        s.play(ID, json!({ "zone": 3, "tributes": fodder }));
        assert_eq!(s.unit_at(P1, 3).def_id, ID);
        assert!(s.card(ID).radiant, "the Radiant face");
        let s = crate::scenario(json!({
            "p1": {
                "hand": [{ "def": ID, "radiant": true }, FILLER],
                "field": [{ "def": FODDER, "lane": 1 }, { "def": FODDER, "lane": 2 }],
                "library": crate::filler(4),
                "mana": 10,
            },
            "p2": { "hand": [FILLER], "library": crate::filler(4) },
        }));
        assert!(!s.can_play(ID), "two Units are too few to Tribute 3");
    }

    #[test]
    fn it_is_played_only_into_lane_3_with_tribute_3() {
        let mut s = crate::scenario(json!({
            "seed": "blackclaw-play",
            "p1": {
                "hand": [ID, FILLER],
                "field": [{ "def": FODDER, "lane": 1 }, { "def": FODDER, "lane": 2 }, { "def": FODDER, "lane": 4 }],
                "library": crate::filler(4),
                "mana": 10,
            },
            "p2": { "hand": [FILLER], "library": crate::filler(4) },
        }));
        let fodder: Vec<String> = [1, 2, 4].iter().map(|lane| s.unit_at(P1, *lane).id).collect();
        s.expect_refused(|s| s.play(ID, json!({ "zone": 5, "tributes": fodder.clone() })));
        s.play(ID, json!({ "zone": 3, "tributes": fodder }));
        assert_eq!(s.unit_at(P1, 3).def_id, ID);
    }

    /// p1's Blackclaw (`radiant` its face) given `keyword` by another card, p1's hero at `HURT`, `theirs`
    /// across it.
    fn granted(radiant: bool, keyword: Keyword, theirs: Value) -> Scenario {
        let mut s = crate::scenario(json!({
            "seed": "blackclaw-granted",
            "p1": {
                "field": [{ "def": ID, "radiant": radiant, "lane": 3 }],
                "hand": [FILLER],
                "library": crate::filler(6),
            },
            "p2": { "field": theirs, "hand": [FILLER], "library": crate::filler(6) },
        }));
        for player in [P1, P2] {
            s.state_mut().players[player].auto_end_turn = Some(false);
        }
        s.state_mut().players[P1].hero.health = HURT;
        s.card_mut(ID).granted_keywords.push(keyword);
        s
    }

    /// p1's hero before Lifesteal heals it, well under its maximum.
    const HURT: i32 = 6;

    /// A granted Lifesteal heals p1 by each hit its turn-end attack deals, at both turns' ends (R53).
    fn lifesteal_heals_at_each_turns_end(radiant: bool) {
        let mut s = granted(radiant, Keyword::Lifesteal, json!([{ "def": WALL, "lane": 3 }]));
        let attack = s.stats(s.card(ID).id.clone()).attack;
        assert!(s.stats(s.card(ID).id.clone()).keywords.contains(&Keyword::Lifesteal), "setup");
        s.end_turn();
        s.expect_health(P1, HURT + attack);
        s.end_turn();
        s.expect_health(P1, HURT + 2 * attack);
    }

    #[test]
    fn r53_base_a_granted_lifesteal_heals_at_each_turns_end() {
        lifesteal_heals_at_each_turns_end(false);
    }

    #[test]
    fn r53_radiant_a_granted_lifesteal_heals_at_each_turns_end() {
        lifesteal_heals_at_each_turns_end(true);
    }

    /// A granted Poisonous destroys the Unit across, which its hit alone would not kill; then its Burn rides
    /// a hit on the hero (R4783001).
    fn poisonous_destroys_the_unit_across_then_the_hero_burns(radiant: bool) {
        let mut s = granted(radiant, Keyword::Poisonous, json!([{ "def": WALL, "lane": 3 }]));
        let attack = s.stats(s.card(ID).id.clone()).attack;
        let wall = s.unit_at(P2, 3).id;
        s.end_turn();
        s.expect_in_zone(wall.as_str(), "graveyard");
        let hero = s.state().players[P2].hero.health;
        s.end_turn();
        // The lane is empty: its hit on the hero, then at the same turn's end the Burn of what it dealt
        // ticks (R7203000) and is gone.
        assert_eq!(s.state().players[P2].hero.health, hero - 2 * attack, "the hit and its Burn");
        assert_eq!(hero_burn_of(s.state(), P2), 0, "the Burn ticked");
    }

    #[test]
    fn r53_base_a_granted_poisonous_destroys_the_unit_across_and_the_hero_burns() {
        poisonous_destroys_the_unit_across_then_the_hero_burns(false);
    }

    #[test]
    fn r53_radiant_a_granted_poisonous_destroys_the_unit_across_and_the_hero_burns() {
        poisonous_destroys_the_unit_across_then_the_hero_burns(true);
    }
}
