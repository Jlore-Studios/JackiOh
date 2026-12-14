//! FvH #100.2 Human Golem (SPEC §8.14 row 100.2; R386, R923, R5237010, R1081000, R6216000, §10.4).
//! Immune to Felinors is `StaticFlags.immune_to_tag` Felinor (R5237010), as #100.1's: a card whose tags hold
//! Felinor cannot target, affect or damage it, a Felinor attacker's combat damage included; it bars no
//! attack. Aura (§10.4): every other Human Unit its controller has on the field (granted tags read, R923;
//! one in the backrow too, R1081000) has +`buff`/+`buff`, as S #88's aura over Humans with TG #3's "other".

use jackioh_engine::prelude::*;

pub const ID: &str = "felinorsvshumans-100-2";

const BUFF_KEY: &str = "buff";

fn golem() -> Script {
    Script {
        static_flags: Some(StaticFlags {
            immune_to_tag: Some(Tag::Felinor),
            ..StaticFlags::default()
        }),
        aura: Some(aura_hook(|ctx| {
            let amount = param(&ctx, BUFF_KEY);
            vec![AuraEntry {
                applies: Box::new(move |unit: &CardInstance| {
                    unit.controller == ctx.self_.controller
                        && in_units_row_or_standing(ctx.state, unit)
                        && unit.id != ctx.self_.id
                        && tags_of(ctx.state, unit).contains(&Tag::Human)
                }),
                mod_: StatMod {
                    attack: Some(amount),
                    max_health: Some(amount),
                    ..StatMod::default()
                },
            }]
        })),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    // One script: the Radiant face's +8/+8 is its declared `buff`, read off the running face (R6216000).
    let base = golem();
    let radiant = base.clone();
    CardScripts { base, radiant }
}

#[cfg(test)]
mod tests {
    use crate::testing::*;

    use super::ID;

    const ALLY: &str = "stand-in (1) 2/2";
    const OTHER: &str = "stand-in (1) 2/2";
    const WALL: &str = "stand-in (1) 3/9";
    /// R6216000: +4/+4 (Radiant +8/+8) since issue #6216.
    const BUFF: i32 = 4;
    const RADIANT_BUFF: i32 = 8;
    const HEALTH: i32 = 4;

    /// p1: the Golem in lane 1, a Human ALLY in lane 2, an untagged OTHER in lane 3; p2: a Human in lane 1.
    fn board(radiant: bool) -> Scenario {
        let mut s = scenario(json!({
            "p1": {
                "hand": [FILLER],
                "field": [
                    { "def": ID, "lane": 1, "radiant": radiant },
                    { "def": ALLY, "lane": 2 },
                    { "def": OTHER, "lane": 3 },
                ],
                "library": filler(6),
            },
            "p2": { "hand": [FILLER], "field": [{ "def": WALL, "lane": 1 }], "library": filler(6) },
        }));
        for (player, lane) in [(P1, 2), (P2, 1)] {
            let id = s.unit_at(player, lane).id;
            s.card_mut(id.as_str()).granted_tags = Some(vec![Tag::Human]);
        }
        s
    }

    fn stats_at(s: &Scenario, player: PlayerId, lane: i32) -> (i32, i32) {
        let view = s.stats(s.unit_at(player, lane).id.as_str());
        (view.attack, view.health)
    }

    /// Your other Humans have +`buff`/+`buff`; the Golem, a non-Human and an enemy Human do not.
    fn aura_gives(radiant: bool, buff: i32, own: (i32, i32)) {
        let s = board(radiant);
        assert_eq!(stats_at(&s, P1, 2), (2 + buff, 2 + buff), "your other Human");
        assert_eq!(stats_at(&s, P1, 3), (2, 2), "a non-Human");
        assert_eq!(stats_at(&s, P2, 1), (3, 9), "an enemy Human");
        assert_eq!(stats_at(&s, P1, 1), own, "the Golem itself");
    }

    fn felinors_strike_it_for_nothing(radiant: bool, health: i32) {
        let mut s = board(radiant);
        let wall = s.unit_at(P2, 1).id;
        s.card_mut(wall.as_str()).granted_tags = Some(vec![Tag::Felinor]);
        let golem = s.unit_at(P1, 1);
        s.attack(&golem, wall.as_str());
        assert_eq!(s.stats(golem.id.as_str()).health, health, "Immune to Felinors");
    }

    /// p2's Felinor attacks the Golem: it deals the Golem nothing and takes the Golem's strike back.
    fn a_felinor_attacking_it_deals_it_nothing(radiant: bool, health: i32) {
        let mut s = scenario(json!({
            "active": "p2",
            "p1": { "hand": [FILLER], "field": [{ "def": ID, "radiant": radiant }], "library": filler(6) },
            "p2": { "hand": [FILLER], "field": [WALL], "library": filler(6) },
        }));
        let wall = s.unit_at(P2, 1);
        s.card_mut(wall.id.as_str()).granted_tags = Some(vec![Tag::Felinor]);
        let golem = s.unit_at(P1, 1).id;
        s.attack(&wall, golem.as_str());
        assert_eq!(
            s.stats(golem.as_str()).health,
            health,
            "radiant {radiant}: Immune to Felinors"
        );
        assert!(
            s.stats(wall.id.as_str()).health < 9,
            "radiant {radiant}: it strikes back"
        );
    }

    /// R5237010: a card carrying Felinor may not aim at it; a Unit beside it is aimed at still.
    fn a_felinor_card_may_not_aim_at_it(radiant: bool) {
        let mut s = scenario(json!({
            "active": "p2",
            "p1": {
                "hand": [FILLER],
                "field": [{ "def": WALL, "lane": 1 }, { "def": ID, "lane": 2, "radiant": radiant }],
                "library": filler(6),
            },
            "p2": { "hand": [HIT_JOB, FILLER], "mana": 10, "library": filler(6) },
        }));
        s.card_mut(HIT_JOB).granted_tags = Some(vec![Tag::Felinor]);
        let (wall, golem) = (s.unit_at(P1, 1), s.unit_at(P1, 2));
        let targets = s.play_targets(HIT_JOB);
        assert!(
            targets.contains(&Selection::Instance { instance_id: wall.id }),
            "{targets:?}"
        );
        assert!(
            !targets.contains(&Selection::Instance {
                instance_id: golem.id
            }),
            "{targets:?}"
        );
    }

    #[test]
    fn r5237010_a_felinor_attacking_it_deals_it_nothing_on_both_faces() {
        a_felinor_attacking_it_deals_it_nothing(false, HEALTH);
        a_felinor_attacking_it_deals_it_nothing(true, 2 * HEALTH);
    }

    #[test]
    fn r5237010_a_felinor_card_may_not_aim_at_it_on_both_faces() {
        a_felinor_card_may_not_aim_at_it(false);
        a_felinor_card_may_not_aim_at_it(true);
    }

    mod base {
        use super::*;

        #[test]
        fn s10_4_your_other_humans_have_plus_4_plus_4() {
            aura_gives(false, BUFF, (HEALTH, HEALTH));
        }

        #[test]
        fn r5237010_a_felinor_strikes_it_for_nothing() {
            felinors_strike_it_for_nothing(false, HEALTH);
        }

        #[test]
        fn r5237010_a_human_still_hurts_it() {
            let mut s = board(false);
            let wall = s.unit_at(P2, 1).id;
            let golem = s.unit_at(P1, 1);
            s.attack(&golem, wall.as_str());
            assert_eq!(s.stats(golem.id.as_str()).health, HEALTH - 3);
        }

        #[test]
        fn r386_a_buff_of_the_number_raises_the_aura() {
            let mut s = board(false);
            step_param(s.card_mut(ID), "buff", 1);
            assert_eq!(stats_at(&s, P1, 2), (2 + BUFF + 1, 2 + BUFF + 1));
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn s10_4_your_other_humans_have_plus_8_plus_8() {
            aura_gives(true, RADIANT_BUFF, (2 * HEALTH, 2 * HEALTH));
        }

        #[test]
        fn r5237010_a_felinor_strikes_it_for_nothing() {
            felinors_strike_it_for_nothing(true, 2 * HEALTH);
        }
    }
}
