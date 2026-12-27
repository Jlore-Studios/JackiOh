//! SPEC §8.19 VG+ #6 Vamos Machine (R9663030, R9663031, R33, R99, R11).
//! Set face-down, a `wouldDie` replacement (§4.5 step 1) on its opponent's turn, for the first Unit of its
//! controller's in the check's order that can go back to the hand: no Unit token (R11), and a hand with room
//! (R9663031). Its follow-up resolves at once: `return_to_attack` bounces the Unit, made Radiant by the Radiant
//! face, gives it Ranged and one attack from the hand, after which the engine resummons it (R9663030).

use jackioh_engine::prelude::*;
use jackioh_engine::zones::{OffFieldZone, is_unit_token};

pub const ID: &str = "vaingloriousplus-006";

const RETURN_STEP: &str = "returned";

/// R9663031: the first dying Unit of `controller`'s that the hand takes.
fn first_returned(state: &GameState, event: &ReplacedEvent, controller: PlayerId) -> Option<String> {
    let ReplacedEvent::WouldDie { units } = event else {
        return None;
    };
    if room_in(state, controller, OffFieldZone::Hand) <= 0 {
        return None;
    }
    units
        .iter()
        .filter(|unit| unit.controller == controller)
        .filter_map(|unit| find_instance(state, &unit.instance_id))
        .find(|card| card_type_of(state, card) == CardType::Unit && !is_unit_token(state, card))
        .map(|card| card.id.clone())
}

fn vamos_machine(radiant: bool) -> Script {
    Script {
        replacements: vec![ReplacementDef {
            id: "vamos-machine".into(),
            on: ReplacementMoment::WouldDie,
            where_: None,
            when: Some(replacement_when(|rc| {
                rc.state.active != rc.controller && first_returned(rc.state, rc.event, rc.controller).is_some()
            })),
            instead: ReplacementInstead {
                resolve_first: Some(true),
                ..ReplacementInstead::default()
            },
            then: Some(RETURN_STEP.into()),
            by: None,
        }],
        resume: IndexMap::from([(
            RETURN_STEP,
            hook(move |ctx| {
                let unit = replacement_of(ctx)
                    .and_then(|record| first_returned(&*ctx.state, &record.event, ctx.controller));
                unit.map(|id| {
                    return_to_attack(ReturnToAttackArgs {
                        target: TargetSpec::Instance { instance_id: id },
                        radiant: radiant.then_some(true),
                    })
                })
                .into_iter()
                .collect()
            }),
        )]),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: vamos_machine(false),
        radiant: vamos_machine(true),
    }
}

#[cfg(test)]
mod tests {
    use super::ID;
    use crate::testing::*;
    use jackioh_engine::effects::{grant_keyword, summon};

    const KILLER: &str = "stand-in (1) 14/14";
    const HIT: i32 = 4;

    /// p1 to move with a 14/14 in lane 1; p2 holds the set Machine and `field`.
    fn board(radiant: bool, field: Value, over: Value) -> Scenario {
        let own = merged(
            json!({ "field": field, "backrow": [{ "def": ID, "lane": 1, "radiant": radiant }], "hand": [FILLER] }),
            over,
        );
        weapon_board(
            "vgp-006",
            json!({ "field": [{ "def": KILLER, "lane": 1 }], "hand": [FILLER, HIT_JOB], "mana": 10 }),
            own,
        )
    }

    fn vanilla() -> Value {
        json!([{ "def": VANILLA, "lane": 2 }])
    }

    /// The killer attacks p2's Unit in lane 2; its id.
    fn returned(s: &mut Scenario) -> String {
        let victim = s.unit_at(P2, 2);
        s.attack(KILLER, &victim);
        victim.id
    }

    fn strike(s: &mut Scenario, attacker: &str, target: &str) {
        s.act(
            ActionBody::Attack {
                attacker_id: attacker.to_string(),
                target_id: target.to_string(),
            },
            P2,
            "attack from the hand",
        );
    }

    fn offers_attack(s: &Scenario, id: &str, player: PlayerId) -> bool {
        s.offered(player)
            .iter()
            .any(|action| matches!(action, ActionBody::Attack { attacker_id, .. } if attacker_id == id))
    }

    /// The view's flag on p2's own hand card.
    fn glows(s: &Scenario, id: &str) -> bool {
        let view = js(&s.view(P2));
        view["you"]["hand"]
            .as_array()
            .into_iter()
            .flatten()
            .any(|card| card["instanceId"] == id && card["attacksFromHand"] == true)
    }

    #[test]
    fn r9663031_a_dying_unit_goes_to_the_hand_instead() {
        for radiant in [false, true] {
            let mut s = board(radiant, vanilla(), json!({}));
            let id = returned(&mut s);
            let back = s.card(id.as_str()).clone();
            assert_eq!(back.zone, Zone::Hand { player: P2 });
            assert_eq!((back.damage, back.radiant), (0, radiant));
            assert!(has_keyword(&s.stats(id.as_str()).keywords, KeywordKind::Ranged));
            s.expect_in_zone(ID, "graveyard");
            assert_eq!(s.last_events_of("destroyed").len(), 0, "it never died");
            assert!(!offers_attack(&s, &id, P2), "not on the enemy's turn");
        }
    }

    #[test]
    fn r9663030_it_attacks_once_from_the_hand_and_is_resummoned() {
        let mut s = board(false, vanilla(), json!({}));
        let id = returned(&mut s);
        assert!(!glows(&s, &id));
        s.end_turn();
        assert!(offers_attack(&s, &id, P2) && glows(&s, &id));
        let life = s.state().players[P1].hero.health;
        strike(&mut s, &id, "hero-p1");
        s.expect_health(P1, life - HIT);
        let unit = s.unit_at(P2, 1);
        assert_eq!(unit.id, id);
        assert!(!offers_attack(&s, &id, P2), "summoned this turn");
    }

    #[test]
    fn r9663030_nothing_strikes_back_at_it() {
        let mut s = board(false, vanilla(), json!({}));
        let id = returned(&mut s);
        s.end_turn();
        let killer = s.unit_at(P1, 1).id;
        let before = s.stats(killer.as_str()).health;
        strike(&mut s, &id, &killer);
        assert_eq!(s.stats(killer.as_str()).health, before - HIT);
        assert_eq!(s.card(id.as_str()).damage, 0);
        assert_eq!(s.card(id.as_str()).zone.z(), ZoneName::Field);
    }

    #[test]
    fn r9663030_a_taunt_binds_it() {
        let mut s = board(false, vanilla(), json!({}));
        let id = returned(&mut s);
        let taunt = json!({ "target": { "of": "instance", "instanceId": s.unit_at(P1, 1).id }, "keyword": { "kind": "Taunt" } });
        run_as(&mut s, grant_keyword(json_as(taunt)), P1);
        s.end_turn();
        s.expect_refused(|s| {
            s.act(
                ActionBody::Attack {
                    attacker_id: id.clone(),
                    target_id: "hero-p1".to_string(),
                },
                P2,
                "attack past a Taunt",
            )
        });
    }

    #[test]
    fn r9663030_with_no_open_zone_it_stays_its_attack_spent() {
        let field: Vec<Value> = (1..=5).map(|lane| json!({ "def": VANILLA, "lane": lane })).collect();
        let mut s = board(false, json!(field), json!({}));
        let id = returned(&mut s);
        s.end_turn();
        // Fill the lane it left.
        let fill = json!({ "defId": VANILLA });
        run_as(&mut s, summon(json_as(fill)), P2);
        strike(&mut s, &id, "hero-p1");
        assert_eq!(s.card(id.as_str()).zone.z(), ZoneName::Hand);
        assert!(!offers_attack(&s, &id, P2) && !glows(&s, &id));
    }

    #[test]
    fn r9663030_it_may_be_played_as_a_card_instead() {
        let mut s = board(false, vanilla(), json!({ "mana": 10 }));
        let id = returned(&mut s);
        s.end_turn();
        s.play(id.as_str(), json!({ "zone": 4 }));
        assert_eq!(s.unit_at(P2, 4).id, id);
        assert!(!offers_attack(&s, &id, P2), "its hand attack is gone with the hand");
    }

    #[test]
    fn it_answers_a_destroy_too() {
        let mut s = board(false, vanilla(), json!({}));
        let victim = s.unit_at(P2, 2);
        s.play(HIT_JOB, json!({ "targets": pick::instance(&victim) }));
        assert_eq!(s.card(victim.id.as_str()).zone.z(), ZoneName::Hand);
    }

    #[test]
    fn on_its_controllers_own_turn_it_stays_set() {
        let mut s = board(false, vanilla(), json!({}));
        s.end_turn();
        let mine = s.unit_at(P2, 2);
        s.attack(&mine, KILLER);
        s.expect_in_zone(mine.id.as_str(), "graveyard");
        assert_eq!(s.backrow(P2, 1).map(|card| card.def_id), Some(ID.to_string()));
    }

    #[test]
    fn r9663031_a_token_or_a_full_hand_leaves_it_set() {
        let mut s = board(false, json!([{ "def": RUSH_TOKEN, "lane": 2 }]), json!({}));
        let token = s.unit_at(P2, 2);
        s.attack(KILLER, &token);
        assert!(s.unit(P2, 2).is_none());
        assert_eq!(s.backrow(P2, 1).map(|card| card.def_id), Some(ID.to_string()));

        let full = filler(jackioh_engine::config::HAND_CAP as usize);
        let mut s = board(false, vanilla(), json!({ "hand": full }));
        let id = returned(&mut s);
        s.expect_in_zone(id.as_str(), "graveyard");
        assert_eq!(s.backrow(P2, 1).map(|card| card.def_id), Some(ID.to_string()));
    }

    #[test]
    fn r9663030_the_opponent_sees_the_card_it_saw_go_back_until_it_leaves() {
        let mut s = board(false, vanilla(), json!({}));
        let id = returned(&mut s);
        let theirs = js(&s.view(P1)).to_string();
        assert!(theirs.contains(&id));
        assert!(!theirs.contains("attacksFromHand"), "the flag is its owner's alone");
    }
}
