//! SPEC §8.16 VG #113 Pound Packer (R7778000, R4154302, R3566006).
//! S+ #61.1 Shawarma Law's next stage (its `serving`), served to this Unit alone on the count every Law
//! shares, by the Law's printed base numbers: at its controller's turn start, or (Radiant) by an Activate, once
//! a turn. None past the third (R4154302).

use jackioh_engine::prelude::*;

use crate::live_counts::{of_goal, on_field};
use crate::scripts::stinkyscape_plus::c061_1_shawarma_law::{EATEN, ID as LAW, THIRD, eaten_by, serving};

pub const ID: &str = "vainglorious-113";

const EAT: &str = "eat";

/// A number of the Law's printed base face.
fn law_number(state: &GameState, key: &str) -> i32 {
    let face = ParamValueOptions {
        def_id: Some(LAW.to_string()),
        radiant: Some(false),
    };
    param_value(state, None, key, face)
}

/// R7778000: the count's step and the next Shawarma.
fn eat_self(ctx: &mut EffectContext<'_>) -> Vec<Effect> {
    let Some(me) = ctx.live_self() else {
        return Vec::new();
    };
    let eaten = me.memory.get(EATEN).and_then(Value::as_i64).unwrap_or(0);
    if eaten >= THIRD {
        return Vec::new();
    }
    let mut effects = vec![remember(json_as(json!({ "key": EATEN, "value": eaten + 1 })))];
    let (health, brittle2) = (law_number(ctx.state, "health"), law_number(ctx.state, "brittle2"));
    effects.extend(serving(health, brittle2, &me.id, eaten + 1));
    effects
}

/// R8855000: the Shawarmas it has eaten.
fn eaten() -> PreviewHook {
    on_field(|ctx| [of_goal("eats its next Shawarma", eaten_by(ctx.self_), THIRD as i32)])
}

/// R7778000: the Radiant face's "Activate: This eats its next Shawarma of Shawarma Law.", once a turn.
fn eat_now() -> ActivationDecl {
    ActivationDecl {
        id: EAT.to_string(),
        label: "Eat the next Shawarma".to_string(),
        uses: ActivationUses::Count(1),
        cost: None,
        targets: vec![],
        modes: vec![],
        can_activate: None,
        has: None,
        run: hook(eat_self),
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: Script {
            start_of_turn: Some(hook(eat_self)),
            preview: Some(eaten()),
            ..Script::default()
        },
        radiant: Script {
            activations: vec![eat_now()],
            preview: Some(eaten()),
            ..Script::default()
        },
    }
}

#[cfg(test)]
mod tests {
    use jackioh_engine::subsystems::activate::activate_actions_for;

    use super::{EAT, ID};
    use crate::testing::*;

    const LAW: &str = "stinkyscapeplus-061-1"; // Shawarma Law

    fn packer(radiant: bool, law: bool) -> Scenario {
        let backrow = if law { json!([LAW]) } else { json!([]) };
        scenario(json!({
            "p1": { "hand": [FILLER], "field": [card_spec(ID, radiant)], "backrow": backrow, "library": filler(12) },
            "p2": { "hand": [FILLER], "library": filler(12) },
        }))
    }

    fn eaten(s: &Scenario, unit: &CardInstance) -> i64 {
        s.card(unit)
            .memory
            .get("shawarmasEaten")
            .and_then(Value::as_i64)
            .unwrap_or(0)
    }

    fn has(s: &Scenario, unit: &CardInstance, kind: KeywordKind) -> bool {
        has_keyword(&s.stats(unit).keywords, kind)
    }

    fn round(s: &mut Scenario) {
        s.end_turn().end_turn();
    }

    mod base {
        use super::*;

        #[test]
        fn r7778000_each_of_its_turn_starts_serves_its_next_shawarma() {
            let mut s = packer(false, false);
            let me = s.unit_at(P1, 1);
            round(&mut s);
            assert_eq!(eaten(&s, &me), 1);
            s.expect_stats(&me, json!({ "attack": 7, "health": 10 }));
            assert!(!has(&s, &me, KeywordKind::CantAttack));
            round(&mut s);
            assert!(has(&s, &me, KeywordKind::CantAttack), "the second: Can't attack");
            round(&mut s);
            assert!(has(&s, &me, KeywordKind::CantDefend), "the third: Can't Defend");
            assert_eq!(active_brittle_count(s.card(&me)), Some(2), "and Brittle 2");
        }

        #[test]
        fn r7778000_it_stops_at_three_and_eats_only_at_its_own_turn_start() {
            let mut s = packer(false, false);
            let me = s.unit_at(P1, 1);
            s.end_turn();
            assert_eq!(eaten(&s, &me), 0, "p2's turn start served nothing");
            s.end_turn();
            assert_eq!(eaten(&s, &me), 1);
            for _ in 0..3 {
                round(&mut s);
            }
            assert_eq!(eaten(&s, &me), 3, "never a fourth");
            assert!(s.card(&me).frozen.is_none());
        }

        #[test]
        fn r7778000_a_shawarma_law_and_its_turn_start_share_the_count() {
            let mut s = packer(false, true);
            let me = s.unit_at(P1, 1);
            s.end_turn();
            assert_eq!(eaten(&s, &me), 1, "the Law's end of turn: the first");
            s.end_turn();
            assert_eq!(eaten(&s, &me), 2, "its turn start: the second");
            assert!(has(&s, &me, KeywordKind::CantAttack));
        }

        #[test]
        fn r7778000_the_base_face_has_no_activate() {
            let s = packer(false, false);
            let me = s.unit_at(P1, 1);
            assert!(activate_actions_for(s.state(), P1, s.card(&me)).is_empty());
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn r7778000_its_activate_serves_the_next_shawarma_once_a_turn() {
            let mut s = packer(true, false);
            let me = s.unit_at(P1, 1);
            s.activate(me.id.as_str(), json!({ "ability": EAT }));
            assert_eq!(eaten(&s, &me), 1);
            s.expect_stats(&me, json!({ "attack": 14, "health": 17 }));
            assert!(activate_actions_for(s.state(), P1, s.card(&me)).is_empty(), "once a turn");
            round(&mut s);
            assert_eq!(eaten(&s, &me), 1, "no turn-start Shawarma");
            s.activate(me.id.as_str(), json!({ "ability": EAT }));
            assert!(has(&s, &me, KeywordKind::CantAttack), "the second: Can't attack");
        }
    }
}
