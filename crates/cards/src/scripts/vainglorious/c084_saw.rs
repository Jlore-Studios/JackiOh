//! SPEC §8.16 VG #84 SAW (R5865100, R384, R3567004, R4587000, R5865606).
//! Activate once a turn (R384): it loses Ranged and Windfury (R3567004) and gains Rush and Pierce, for good
//! (R78); Radiant: this turn (R4587000), with Ranged and Windfury back at its controller's end of turn
//! (R5865606).

use jackioh_engine::prelude::*;

pub const ID: &str = "vainglorious-084";

const USES: i32 = 1;
const STEP: &str = "back";

fn lose_ranged_and_windfury() -> Vec<Effect> {
    [KeywordKind::Ranged, KeywordKind::Windfury]
        .into_iter()
        .map(|kind| {
            lose_keyword(LoseKeywordArgs {
                target: TargetSpec::SelfCard,
                kind,
            })
        })
        .collect()
}

fn grant_self(kind: &str) -> Effect {
    grant_keyword(json_as(
        json!({ "target": { "of": "self" }, "keyword": { "kind": kind } }),
    ))
}

fn face(radiant: bool) -> Script {
    let swap = ActivationDecl {
        id: "saw".to_string(),
        label: if radiant {
            "Lose Ranged and Windfury and gain Rush and Pierce until end of turn".to_string()
        } else {
            "Lose Ranged and Windfury and gain Rush and Pierce".to_string()
        },
        uses: ActivationUses::Count(USES),
        cost: None,
        targets: Vec::new(),
        modes: Vec::new(),
        can_activate: None,
        has: None,
        run: hook(move |ctx| {
            let mut effects = lose_ranged_and_windfury();
            if radiant {
                let Some(me) = ctx.self_.as_ref().map(|card| card.id.clone()) else {
                    return effects;
                };
                effects.push(buff_this_turn(json_as(json!({
                    "target": { "of": "self" },
                    "keywords": [{ "kind": "Rush" }, { "kind": "Pierce" }],
                }))));
                effects.push(delay(json_as(json!({
                    "at": { "phase": "end", "player": "self" },
                    "step": STEP,
                    "watch": me,
                }))));
            } else {
                effects.push(grant_self("Rush"));
                effects.push(grant_self("Pierce"));
            }
            effects
        }),
    };
    Script {
        activations: vec![swap],
        delayed: radiant.then(|| hook(|_ctx| vec![grant_self("Ranged"), grant_self("Windfury")])),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: face(false),
        radiant: face(true),
    }
}

#[cfg(test)]
mod tests {
    use super::ID;
    use crate::testing::*;

    fn board(radiant: bool) -> Scenario {
        scenario(json!({
            "p1": { "field": [{ "def": ID, "radiant": radiant, "lane": 1 }], "hand": [FILLER], "library": filler(6) },
            "p2": { "hand": [FILLER], "library": filler(6) },
        }))
    }

    fn has(s: &Scenario, kind: KeywordKind) -> bool {
        has_keyword(&s.stats(ID).keywords, kind)
    }

    fn swapped(s: &Scenario) -> bool {
        !has(s, KeywordKind::Ranged)
            && !has(s, KeywordKind::Windfury)
            && has(s, KeywordKind::Rush)
            && has(s, KeywordKind::Pierce)
    }

    #[test]
    fn base_its_activate_swaps_ranged_and_windfury_for_rush_and_pierce_for_good() {
        let mut s = board(false);
        assert!(has(&s, KeywordKind::Ranged) && has(&s, KeywordKind::Windfury));
        s.activate(ID, json!({}));
        assert!(swapped(&s));
        s.expect_refused(|s| s.activate(ID, json!({})));
        s.end_turn();
        s.end_turn();
        assert!(swapped(&s), "for good");
    }

    #[test]
    fn r5865606_radiant_swaps_until_end_of_turn_and_gets_them_back() {
        let mut s = board(true);
        s.activate(ID, json!({}));
        assert!(swapped(&s));
        s.end_turn();
        assert!(
            has(&s, KeywordKind::Ranged) && has(&s, KeywordKind::Windfury),
            "back at end of turn"
        );
        assert!(
            !has(&s, KeywordKind::Rush) && !has(&s, KeywordKind::Pierce),
            "this turn's only"
        );
    }

    const WALL: &str = "stand-in (1) 0/40";

    fn facing_a_wall(radiant: bool) -> Scenario {
        let mut s = scenario(json!({
            "p1": { "field": [{ "def": ID, "radiant": radiant, "lane": 1 }], "hand": [FILLER], "library": filler(6) },
            "p2": { "field": [{ "def": WALL, "lane": 1 }], "hand": [FILLER], "library": filler(6) },
        }));
        for player in [P1, P2] {
            s.state_mut().players[player].auto_end_turn = Some(false);
        }
        s
    }

    /// The ids SAW may attack now.
    fn targets(s: &Scenario) -> Vec<String> {
        s.attacks_of(ID)
            .into_iter()
            .filter_map(|action| match action {
                ActionBody::Attack { target_id, .. } => Some(target_id),
                _ => None,
            })
            .collect()
    }

    fn one_attack_then_no_second(radiant: bool) {
        let mut s = facing_a_wall(radiant);
        let wall = s.unit_at(P2, 1).id;
        s.attack(ID, wall.as_str());
        assert!(!targets(&s).is_empty(), "Windfury leaves a second attack");
        s.activate(ID, json!({}));
        assert!(
            targets(&s).is_empty(),
            "without Windfury the one attack spent is its last this turn"
        );
    }

    #[test]
    fn r5865606_base_losing_windfury_after_one_attack_leaves_no_second() {
        one_attack_then_no_second(false);
    }

    #[test]
    fn r5865606_radiant_losing_windfury_after_one_attack_leaves_no_second() {
        one_attack_then_no_second(true);
    }

    fn rush_on_arrival(radiant: bool) {
        let mut s = facing_a_wall(radiant);
        let wall = s.unit_at(P2, 1).id;
        let turn = s.state().turn;
        let saw = s.unit_at(P1, 1).id;
        s.card_mut(saw.as_str()).summoned_turn = Some(turn);
        assert!(targets(&s).is_empty(), "summoning sick with no Rush");
        s.activate(ID, json!({}));
        assert_eq!(
            targets(&s),
            vec![wall],
            "Rush: Units, not the hero, the turn it arrives"
        );
    }

    #[test]
    fn r5865606_base_rush_lets_it_attack_units_the_turn_it_arrives() {
        rush_on_arrival(false);
    }

    #[test]
    fn r5865606_radiant_rush_lets_it_attack_units_the_turn_it_arrives() {
        rush_on_arrival(true);
    }
}
