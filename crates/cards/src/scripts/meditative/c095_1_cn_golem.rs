//! M #95.1 CN Golem (SPEC §8.8 row 95.1, §6.1, §7; R42, R80, R212, R311, R636, R943, R1245, R2396000).
//! A kill trigger, as C+ #19.5 Bot Loser's: on each `destroyed` whose `killerId` is this (R42),
//! Cleave and Poisonous kills included, even when it has left the field, as the snapshot it killed
//! with and for the player who controlled it ("Whenever", `even_if_gone`, R2396000, R212),
//! `shuffle_into` the opponent's deck `viruses` Super-Viruses, public and listed (R311); a full deck
//! refuses it (R80). Keywords are catalog data (§6.1).

use jackioh_engine::prelude::*;

pub const ID: &str = "meditative-095-1";

const SUPER_VIRUS: &str = "core-090-1";

/// `gone`: it answers the kill even once it has left the field (R2396000); the v0.5.11 script's did not
/// (R1245).
fn on_kill(radiant: bool, gone: bool) -> TriggerDef {
    let trigger = TriggerDef::new("cn-golem-kill", &[GameEventType::Destroyed], move |ctx, event| {
        let killed_by_me = match (event, ctx.self_.as_ref()) {
            (
                GameEvent::Destroyed {
                    killer_id: Some(killer),
                    ..
                },
                Some(me),
            ) => *killer == me.id,
            _ => false,
        };
        if killed_by_me {
            vec![shuffle_into(json_as(json!({
                "defId": SUPER_VIRUS,
                "count": param(&*ctx, "viruses"),
                "player": "enemy",
                "radiant": radiant,
            })))]
        } else {
            Vec::new()
        }
    });
    if gone { trigger.even_if_gone() } else { trigger }
}

fn scripts(gone: bool) -> CardScripts {
    let base = Script {
        triggers: vec![on_kill(false, gone)],
        ..Script::default()
    };
    let radiant = Script {
        triggers: vec![on_kill(true, gone)],
        ..Script::default()
    };
    CardScripts { base, radiant }
}

pub fn script() -> CardScripts {
    scripts(true)
}

/// R767000: the scripts v0.5.11 and before ran: the kill answered only while the Golem still stood.
pub fn script_v0_5_11() -> CardScripts {
    scripts(false)
}

#[cfg(test)]
mod tests {
    use super::{SUPER_VIRUS, ID};
    use jackioh_engine::testkit::*;

    const P1: PlayerId = PlayerId::P1;
    const P2: PlayerId = PlayerId::P2;

    const VANILLA: &str = "stand-in (1) 4/4 R12/12";
    const FILLER: &str = "core-005";

    fn game(golem: Value, enemies: Value, library: usize) -> Scenario {
        let mut golem = golem;
        golem["def"] = json!(ID);
        golem["lane"] = json!(3);
        crate::scenario(json!({
            "seed": "cn-golem",
            "p1": { "field": [golem], "hand": [FILLER], "library": [FILLER, FILLER] },
            "p2": { "field": enemies, "hand": [FILLER], "library": vec![FILLER; library] },
        }))
    }

    fn golem_id(s: &Scenario) -> String {
        s.unit(P1, 3)
            .unwrap_or_else(|| panic!("expected the Golem in p1's lane 3"))
            .id
    }

    fn attack_lane(s: &mut Scenario, golem: &str, lane: i32) {
        let target = crate::unit_or_blank(s, P2, lane);
        s.attack(golem, target);
    }

    fn viruses(s: &Scenario, player: PlayerId) -> Vec<CardInstance> {
        s.pile(player, "library")
            .into_iter()
            .filter(|card| card.def_id == SUPER_VIRUS)
            .collect()
    }

    fn shuffled_in(s: &Scenario) -> Vec<(PlayerId, String)> {
        s.events()
            .iter()
            .filter_map(|event| match event {
                GameEvent::ShuffledIn { player, def_id, .. } => Some((*player, def_id.clone())),
                _ => None,
            })
            .collect()
    }

    fn destroyed(s: &Scenario) -> Vec<(String, Option<String>)> {
        s.events()
            .iter()
            .filter_map(|event| match event {
                GameEvent::Destroyed {
                    instance_id,
                    killer_id,
                    ..
                } => Some((instance_id.clone(), killer_id.clone())),
                _ => None,
            })
            .collect()
    }

    mod m95_1_cn_golem {
        use super::*;

        mod base {
            use super::*;

            #[test]
            fn keywords_and_eight_eight() {
                let def = crate::card_def(ID);
                assert_eq!(def.cost, CardCost::Fixed(4));
                assert!(def.token);
                assert_eq!([def.base.attack, def.base.health], [Some(8), Some(8)]);
                assert_eq!(
                    def.base.keywords,
                    vec![
                        Keyword::Rush,
                        Keyword::Poisonous,
                        Keyword::Cleave,
                        Keyword::Pierce
                    ]
                );
                let params = def.params.unwrap_or_default();
                let viruses = params.iter().find(|param| param.key == "viruses");
                assert_eq!(viruses.map(|param| (param.base, param.radiant)), Some((1, 1)));
                let s = game(json!({}), json!([]), 4);
                let golem = golem_id(&s);
                let view = s.stats(golem.as_str());
                assert_eq!((view.attack, view.max_health), (8, 8));
            }

            #[test]
            fn r1245_a_kill_shuffles_a_super_virus_into_the_opponents_deck() {
                let mut s = game(json!({}), json!([{ "def": VANILLA, "lane": 3 }]), 4);
                let golem = golem_id(&s);
                let target = crate::unit_or_blank(&s, P2, 3);
                attack_lane(&mut s, &golem, 3);
                assert_eq!(destroyed(&s), vec![(target, Some(golem.clone()))]);
                s.expect_in_zone(golem.as_str(), "field");
                assert_eq!(s.pile(P2, "library").len(), 5);
                let added = viruses(&s, P2);
                assert_eq!(added.len(), 1);
                assert_eq!(
                    (added[0].owner, added[0].controller, added[0].radiant),
                    (P2, P2, false)
                );
                assert_eq!(shuffled_in(&s), vec![(P2, SUPER_VIRUS.to_string())]);
                assert_eq!(s.pile(P1, "library").len(), 2);
                assert!(viruses(&s, P1).is_empty());
                // R311: shuffled in openly, so p2's own list names it, marked Created (R943).
                assert_eq!(
                    crate::js(&s.view(Some(P2)).you.own_library),
                    json!({
                        "cards": [
                            { "defId": FILLER, "radiant": false, "count": 4 },
                            { "defId": SUPER_VIRUS, "radiant": false, "created": true, "count": 1 },
                        ],
                        "unknown": 0,
                    })
                );
            }

            #[test]
            fn r1245_a_cleave_kill_counts() {
                let mut s = game(
                    json!({}),
                    json!([{ "def": VANILLA, "lane": 3 }, { "def": VANILLA, "lane": 4 }]),
                    4,
                );
                let golem = golem_id(&s);
                let splashed = crate::unit_or_blank(&s, P2, 4);
                attack_lane(&mut s, &golem, 3);
                assert!(destroyed(&s).contains(&(splashed, Some(golem.clone()))));
                assert_eq!(destroyed(&s).len(), 2);
                assert_eq!(viruses(&s, P2).len(), 2);
                assert_eq!(s.pile(P2, "library").len(), 6);
            }

            #[test]
            fn r2396000_a_golem_dying_in_the_same_combat_shuffles_its_virus() {
                // 7 damage on it already: the Vanilla's 4 back kills it as it kills the Vanilla.
                let mut s = game(json!({ "damage": 7 }), json!([{ "def": VANILLA, "lane": 3 }]), 4);
                let golem = golem_id(&s);
                let target = crate::unit_or_blank(&s, P2, 3);
                attack_lane(&mut s, &golem, 3);
                // It was R42's killer of the Vanilla, and "Whenever" answers the kill though it is gone.
                assert!(destroyed(&s).contains(&(target, Some(golem.clone()))));
                assert!(destroyed(&s).iter().any(|(id, _)| *id == golem));
                s.expect_in_zone(golem.as_str(), "gone");
                let added = viruses(&s, P2);
                assert_eq!(added.len(), 1);
                assert_eq!((added[0].owner, added[0].radiant), (P2, false));
                assert_eq!(shuffled_in(&s), vec![(P2, SUPER_VIRUS.to_string())]);
                assert_eq!(s.pile(P2, "library").len(), 5);
                assert!(viruses(&s, P1).is_empty());
            }

            #[test]
            fn r2396000_a_dying_golem_s_two_cleave_kills_shuffle_two() {
                let mut s = game(
                    json!({ "damage": 7 }),
                    json!([{ "def": VANILLA, "lane": 3 }, { "def": VANILLA, "lane": 4 }]),
                    4,
                );
                let golem = golem_id(&s);
                attack_lane(&mut s, &golem, 3);
                let kills = destroyed(&s)
                    .iter()
                    .filter(|(_, killer)| killer.as_deref() == Some(golem.as_str()))
                    .count();
                assert_eq!(kills, 2);
                s.expect_in_zone(golem.as_str(), "gone");
                assert_eq!(viruses(&s, P2).len(), 2);
                assert_eq!(s.pile(P2, "library").len(), 6);
            }

            #[test]
            fn r80_a_full_deck_refuses_the_virus() {
                let cap = LIBRARY_CAP as usize;
                let mut s = game(json!({}), json!([{ "def": VANILLA, "lane": 3 }]), cap);
                let golem = golem_id(&s);
                attack_lane(&mut s, &golem, 3);
                assert!(s.unit(P2, 3).is_none());
                assert_eq!(s.pile(P2, "library").len(), cap);
                assert!(viruses(&s, P2).is_empty());
                assert!(shuffled_in(&s).is_empty());
            }

            #[test]
            fn viruses_reads_through_param() {
                let mut s = game(json!({}), json!([{ "def": VANILLA, "lane": 3 }]), 4);
                let golem = golem_id(&s);
                assert_eq!(crate::upgrade_number(&mut s, &golem, "viruses"), 2);
                attack_lane(&mut s, &golem, 3);
                assert_eq!(viruses(&s, P2).len(), 2);
                assert_eq!(s.pile(P2, "library").len(), 6);
            }
        }

        mod radiant {
            use super::*;

            #[test]
            fn sixteen_sixteen_with_windfury_attacks_twice() {
                let def = crate::card_def(ID);
                assert_eq!([def.radiant.attack, def.radiant.health], [Some(16), Some(16)]);
                assert_eq!(
                    def.radiant.keywords,
                    vec![
                        Keyword::Rush,
                        Keyword::Poisonous,
                        Keyword::Cleave,
                        Keyword::Pierce,
                        Keyword::Windfury
                    ]
                );
                let mut s = game(
                    json!({ "radiant": true }),
                    json!([
                        { "def": VANILLA, "lane": 1 },
                        { "def": VANILLA, "lane": 3 },
                        { "def": VANILLA, "lane": 5 },
                    ]),
                    4,
                );
                let golem = golem_id(&s);
                s.expect_stats(golem.as_str(), json!({ "attack": 16, "maxHealth": 16 }));
                attack_lane(&mut s, &golem, 1);
                attack_lane(&mut s, &golem, 5);
                assert!(s.unit(P2, 1).is_none());
                assert!(s.unit(P2, 5).is_none());
                // R636: two declared attacks a turn, and no third.
                let third = crate::unit_or_blank(&s, P2, 3);
                s.expect_refused(|s| s.attack(golem.as_str(), third.as_str()));
                assert_eq!(viruses(&s, P2).len(), 2);
            }

            #[test]
            fn r1245_shuffles_radiant_viruses() {
                let mut s = game(
                    json!({ "radiant": true }),
                    json!([{ "def": VANILLA, "lane": 3 }]),
                    4,
                );
                let golem = golem_id(&s);
                attack_lane(&mut s, &golem, 3);
                let added = viruses(&s, P2);
                assert_eq!(added.len(), 1);
                assert!(added[0].radiant);
                assert_eq!(added[0].owner, P2);
            }
        }

        /// R767000: replays of v0.5.11 and before, which answered a kill only while the Golem stood (R1245).
        mod v0_5_11 {
            use super::*;

            #[test]
            fn r767000_a_dying_golem_shuffles_nothing() {
                crate::under_kept(ID, super::super::super::script_v0_5_11(), || {
                    let mut s = game(json!({ "damage": 7 }), json!([{ "def": VANILLA, "lane": 3 }]), 4);
                    let golem = golem_id(&s);
                    attack_lane(&mut s, &golem, 3);
                    s.expect_in_zone(golem.as_str(), "gone");
                    assert!(viruses(&s, P2).is_empty());
                    assert!(shuffled_in(&s).is_empty());
                    assert_eq!(s.pile(P2, "library").len(), 4);
                });
            }
        }
    }
}
