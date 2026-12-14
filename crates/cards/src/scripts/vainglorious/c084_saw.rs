//! SPEC §8.16 VG #84 SAW (R5865100, R384, R3567004, R4587000, R5865606).
//! Activate once a turn (R384): `lose_keyword` of Ranged and Windfury (R3567004) and Rush and Pierce on
//! itself. Base: granted for good, staying while it does (R78). Radiant: for this turn (`buffThisTurn`,
//! R4587000), and a `delay` watching its stay grants Ranged and Windfury back at the end of its
//! controller's turn (R5865606).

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
    grant_keyword(json_as(json!({ "target": { "of": "self" }, "keyword": { "kind": kind } })))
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
        assert!(has(&s, KeywordKind::Ranged) && has(&s, KeywordKind::Windfury), "back at end of turn");
        assert!(!has(&s, KeywordKind::Rush) && !has(&s, KeywordKind::Pierce), "this turn's only");
    }
}
