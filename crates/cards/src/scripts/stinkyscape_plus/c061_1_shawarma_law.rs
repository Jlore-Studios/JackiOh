//! SPEC §8.12 S+ #61.1 Shawarma Law (R1420, R3535000; R3566006, R62, R78, R386, R4154302, R5347003, R638,
//! R384, R403, R767000, R385, R5691005, R1352, R7778000). At its controller's end of turn (R62) every
//! non-Dormant Unit of both sides eats a Shawarma. The count lives in the Unit's `memory` (`shawarmasEaten`,
//! `remember_onto`), shared by every Law and VG #113 (`eat_next`); R78 clears it when the Unit leaves. Counts are read before the first effect. Radiant:
//! the controller's Units that ate one eat no more. R4154302: a Unit that ate three eats no more;
//! `script_v0_6_6h` (R767000) froze it on every one after. R5347003: both faces print Brittle 4 (R638,
//! catalog); the Radiant "Activate: Tribute this." (R384, no cost) sacrifices it from its zone (R403);
//! `script_kept_5347` keeps the Radiant face without it.

use jackioh_engine::effects::sacrifice;
use jackioh_engine::prelude::*;

pub const ID: &str = "stinkyscapeplus-061-1";

const EATEN: &str = "shawarmasEaten";

/// The Shawarma a Unit eats as its first, second and third. R4154302: the third is the last.
const FIRST: i64 = 1;
const SECOND: i64 = 2;
const THIRD: i64 = 3;

struct Eater {
    id: String,
    controller: PlayerId,
    eaten: i64,
}

fn eaters(ctx: &EffectContext<'_>) -> Vec<Eater> {
    [ctx.controller, opponent_of(ctx.controller)]
        .into_iter()
        .flat_map(|player| active_units_of(ctx.state, player))
        .map(|unit| Eater {
            id: unit.id.clone(),
            controller: unit.controller,
            eaten: unit.memory.get(EATEN).and_then(Value::as_i64).unwrap_or(0),
        })
        .collect()
}

/// The Law's two numbers a Shawarma serves: the first's Health and the third's Brittle.
struct Menu {
    health: i32,
    brittle2: i32,
}

/// The `n`th Shawarma's effect; past the third, which only the v0.6.6h face serves, Freeze.
fn serving(menu: &Menu, id: &str, n: i64) -> Vec<Effect> {
    let at = json!({ "of": "instance", "instanceId": id });
    match n {
        FIRST => vec![buff(json_as(
            json!({ "target": at, "health": menu.health }),
        ))],
        SECOND => vec![grant_keyword(json_as(
            json!({ "target": at, "keyword": { "kind": "Can't attack" } }),
        ))],
        THIRD => vec![
            grant_keyword(json_as(
                json!({ "target": at, "keyword": { "kind": "Can't Defend" } }),
            )),
            give_brittle(json_as(json!({ "instanceId": id, "n": menu.brittle2 }))),
        ],
        _ => vec![freeze(json_as(json!({ "target": at })))],
    }
}

/// The count's step and the `n`th Shawarma, served to one Unit.
fn eat(menu: &Menu, id: &str, n: i64) -> Vec<Effect> {
    let mut effects = vec![remember_onto(json_as(json!({
        "target": { "of": "instance", "instanceId": id },
        "key": EATEN,
        "value": n,
    })))];
    effects.extend(serving(menu, id, n));
    effects
}

/// R7778000 (VG #113 Pound Packer): the next Shawarma `unit` eats outside a Law, on the count every Law shares
/// and by the Law's printed numbers (its base face); R4154302: none past the third.
pub fn eat_next(state: &GameState, unit: &CardInstance) -> Vec<Effect> {
    let eaten = unit.memory.get(EATEN).and_then(Value::as_i64).unwrap_or(0);
    if eaten >= THIRD {
        return Vec::new();
    }
    let printed = |key: &str| {
        param_value(
            state,
            None,
            key,
            ParamValueOptions {
                def_id: Some(ID.to_string()),
                radiant: Some(false),
            },
        )
    };
    let menu = Menu {
        health: printed("health"),
        brittle2: printed("brittle2"),
    };
    eat(&menu, &unit.id, eaten + 1)
}

const TRIBUTE: &str = "tribute";

/// R5347003: the Radiant face's "Activate: Tribute this.", once a turn.
fn tribute_this() -> ActivationDecl {
    ActivationDecl {
        id: TRIBUTE.to_string(),
        label: "Tribute this".to_string(),
        uses: ActivationUses::Count(1),
        cost: None,
        targets: vec![],
        modes: vec![],
        can_activate: None,
        has: None,
        run: hook(|_ctx| vec![sacrifice(json_as(json!({ "target": { "of": "self" } })))]),
    }
}

/// Today's face when `through_v0_6_6h` is false, else v0.6.6h's; `tributes` adds the Radiant Activate (R5347003).
fn law(radiant: bool, through_v0_6_6h: bool, tributes: bool) -> Script {
    Script {
        activations: if radiant && tributes {
            vec![tribute_this()]
        } else {
            Vec::new()
        },
        end_of_turn: Some(hook(move |ctx| {
            let menu = Menu {
                health: param(ctx, "health"),
                brittle2: param(ctx, "brittle2"),
            };
            let mut effects = Vec::new();
            for unit in eaters(ctx) {
                if radiant && unit.controller == ctx.controller && unit.eaten >= FIRST {
                    continue;
                }
                if !through_v0_6_6h && unit.eaten >= THIRD {
                    continue;
                }
                effects.extend(eat(&menu, &unit.id, unit.eaten + 1));
            }
            effects
        })),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: law(false, false, true),
        radiant: law(true, false, true),
    }
}

/// R767000: before #5347 the Radiant face had no Activate. Its Brittle 4 is catalog data the replays'
/// catalogs lack.
pub fn script_kept_5347() -> CardScripts {
    CardScripts {
        base: law(false, false, false),
        radiant: law(true, false, false),
    }
}

/// R767000: through v0.6.6h, before #4154: every Shawarma after the third froze the Unit.
pub fn script_v0_6_6h() -> CardScripts {
    CardScripts {
        base: law(false, true, false),
        radiant: law(true, true, false),
    }
}

#[cfg(test)]
mod tests {
    use jackioh_engine::subsystems::activate::activate_actions_for;
    use crate::testing::*;

    use super::{EATEN, ID, script_v0_6_6h};

    const UNIT: &str = "stand-in (1) 4/4";

    fn board(radiant: bool, laws: usize) -> Scenario {
        let backrow: Vec<Value> = (0..laws)
            .map(|_| json!(card_spec(ID, radiant)))
            .collect();
        scenario(json!({
            "p1": { "hand": [FILLER], "field": [UNIT], "backrow": backrow, "library": filler(12) },
            "p2": { "hand": [FILLER], "field": [UNIT], "library": filler(12) },
        }))
    }

    fn round(s: &mut Scenario) {
        s.end_turn().end_turn();
    }

    fn eaten(s: &Scenario, unit: &CardInstance) -> i64 {
        s.card(unit)
            .memory
            .get(EATEN)
            .and_then(Value::as_i64)
            .unwrap_or(0)
    }

    fn has(s: &Scenario, unit: &CardInstance, kind: KeywordKind) -> bool {
        has_keyword(&s.stats(unit).keywords, kind)
    }

    /// R5347003, R638: both faces print Brittle 4, so the Law crumbles at the fourth tick of its count.
    #[test]
    fn r5347003_both_faces_crumble_at_their_brittle_4() {
        for radiant in [false, true] {
            let mut s = board(radiant, 1);
            let law = s.backrow(P1, 1).expect("the Law").id;
            assert!(s.stats(law.as_str()).keywords.contains(&Keyword::Brittle { n: 4 }), "radiant {radiant}");
            let mut rounds = 0;
            while s.backrow(P1, 1).is_some_and(|card| card.id == law) {
                round(&mut s);
                rounds += 1;
                assert!(rounds <= 5, "radiant {radiant}: Brittle 4 crumbles it");
            }
            assert_eq!(rounds, 4, "radiant {radiant}");
        }
    }

    /// R5347003: the Radiant "Activate: Tribute this." sacrifices it from its zone; base has no Activate.
    #[test]
    fn r5347003_the_radiant_face_tributes_itself_and_the_base_face_cannot() {
        let mut s = board(true, 1);
        let law = s.backrow(P1, 1).expect("the Law");
        s.activate(law.id.as_str(), json!({ "ability": super::TRIBUTE }));
        assert!(s.backrow(P1, 1).is_none(), "tributed");
        let s = board(false, 1);
        let law = s.backrow(P1, 1).expect("the Law");
        assert!(activate_actions_for(s.state(), P1, &law).is_empty());
    }

    #[test]
    fn r767000_the_kept_script_has_no_activate_on_the_radiant_face() {
        crate::under_kept(ID, super::script_kept_5347(), || {
            let s = board(true, 1);
            let law = s.backrow(P1, 1).expect("the Law");
            assert!(activate_actions_for(s.state(), P1, &law).is_empty());
        });
    }

    #[test]
    fn r3566006_the_first_shawarma_gives_3_health_on_both_sides() {
        let mut s = board(false, 1);
        let (mine, theirs) = (s.unit_at(P1, 1), s.unit_at(P2, 1));
        round(&mut s);
        for unit in [&mine, &theirs] {
            s.expect_stats(unit, json!({ "attack": 4, "health": 7 }));
            assert_eq!(eaten(&s, unit), 1);
        }
    }

    #[test]
    fn r3566006_r4154302_the_ladder_runs_cant_attack_then_cant_defend_and_brittle_2_then_stops() {
        let mut s = board(false, 1);
        let unit = s.unit_at(P2, 1);
        round(&mut s);
        assert!(!has(&s, &unit, KeywordKind::CantAttack));
        round(&mut s);
        assert!(
            has(&s, &unit, KeywordKind::CantAttack),
            "the second: Can't attack"
        );
        assert!(!has(&s, &unit, KeywordKind::CantDefend));
        round(&mut s);
        assert!(has(&s, &unit, KeywordKind::CantDefend), "the third: Can't defend");
        assert_eq!(active_brittle_count(s.card(&unit)), Some(2), "and Brittle 2");
        assert_eq!(eaten(&s, &unit), 3);
        // R4154302: no fourth. Look before p2's turn, when a Freeze would still hold.
        s.end_turn();
        assert!(s.card(&unit).frozen.is_none(), "no Freeze");
        assert_eq!(eaten(&s, &unit), 3, "it eats at most three");
    }

    #[test]
    fn r4154302_radiant_enemies_stop_at_three_too() {
        let mut s = board(true, 1);
        let (mine, theirs) = (s.unit_at(P1, 1), s.unit_at(P2, 1));
        for _ in 0..3 {
            round(&mut s);
        }
        // The fourth end of turn serves the enemy nothing either, and the ally stopped at one.
        s.end_turn();
        assert_eq!(eaten(&s, &theirs), 3);
        assert!(s.card(&theirs).frozen.is_none());
        assert_eq!(eaten(&s, &mine), 1);
    }

    /// R767000: through v0.6.6h every Shawarma after the third froze the Unit.
    #[test]
    fn r767000_the_script_kept_for_v0_6_6h_freezes_from_the_fourth() {
        crate::under_kept(ID, script_v0_6_6h(), || {
            let mut s = board(false, 1);
            let unit = s.unit_at(P2, 1);
            for _ in 0..3 {
                round(&mut s);
            }
            assert!(s.card(&unit).frozen.is_none());
            // The fourth: Freeze, which thaws at the end of the Unit's own turn, so look before p2's.
            s.end_turn();
            assert!(s.card(&unit).frozen.is_some(), "the fourth: Freeze");
            assert_eq!(eaten(&s, &unit), 4);
        });
    }

    #[test]
    fn r3566006_the_opponents_end_of_turn_serves_nothing() {
        let mut s = board(false, 1);
        let unit = s.unit_at(P1, 1);
        s.end_turn();
        assert_eq!(eaten(&s, &unit), 1, "p1's own end of turn served");
        s.end_turn();
        assert_eq!(eaten(&s, &unit), 1, "p2's end of turn served nothing");
    }

    #[test]
    fn r3566006_radiant_allies_stop_at_one_enemies_go_on() {
        let mut s = board(true, 1);
        let (mine, theirs) = (s.unit_at(P1, 1), s.unit_at(P2, 1));
        round(&mut s);
        round(&mut s);
        assert_eq!(eaten(&s, &mine), 1, "the ally ate one and stopped");
        assert_eq!(eaten(&s, &theirs), 2, "the enemy goes on");
        s.expect_stats(&mine, json!({ "health": 7 }));
        assert!(!has(&s, &mine, KeywordKind::CantAttack));
        assert!(has(&s, &theirs, KeywordKind::CantAttack));
    }

    #[test]
    fn r3566006_two_laws_share_the_count() {
        let mut s = board(false, 2);
        let unit = s.unit_at(P2, 1);
        round(&mut s);
        // Two Laws, one count: the first serves the first Shawarma, the second the second.
        assert_eq!(eaten(&s, &unit), 2);
        assert_eq!(s.stats(&unit).health, 7, "the first: +3 health");
        assert!(has(&s, &unit, KeywordKind::CantAttack), "the second: Can't attack");
        round(&mut s);
        assert_eq!(eaten(&s, &unit), 3, "the cap of three, shared");
        assert!(has(&s, &unit, KeywordKind::CantDefend), "the third: Can't Defend");
    }
}
