//! SPEC §8.16 VG #152 Lorelai (R5865100, R7774000, R384, R5236000, R5236001, R747).
//! Two Activates, each once a turn (R384), sharing her Durability (R5236000): Bounce a declared Unit, either
//! side (R747), spending 2 Durability (R7774000), or give one Divine Shield, spending 1. At 0 she stays,
//! her Activates barred (R5236001). The Radiant face's Durability 4 is catalog data.

use jackioh_engine::effects::{bounce, grant_keyword};
use jackioh_engine::prelude::*;

pub const ID: &str = "vainglorious-152";

const USES: i32 = 1;
/// R7774000: "Activate (2 Durability)".
const BOUNCE_DURABILITY: i32 = 2;

fn activation(id: &str, label: &str, cost: Option<ActivationCost>, run: Hook) -> ActivationDecl {
    ActivationDecl {
        id: id.to_string(),
        label: label.to_string(),
        uses: ActivationUses::Count(USES),
        cost,
        targets: vec![TargetDecl::target(1, 1, json!({ "side": "any", "of": ["unit"] }))],
        modes: Vec::new(),
        can_activate: None,
        has: None,
        run,
    }
}

fn lorelai() -> Script {
    let send_off = activation(
        "bounce",
        "Bounce a Unit (2 Durability)",
        Some(ActivationCost {
            durability: Some(BOUNCE_DURABILITY),
            ..ActivationCost::default()
        }),
        hook(|_ctx| vec![bounce(json_as(json!({ "target": { "of": "chosen" } })))]),
    );
    let shield = activation(
        "shield",
        "Give a Unit Divine Shield",
        None,
        hook(|_ctx| {
            vec![grant_keyword(json_as(
                json!({ "target": { "of": "chosen" }, "keyword": { "kind": "Divine Shield" } }),
            ))]
        }),
    );
    Script {
        activations: vec![send_off, shield],
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: lorelai(),
        radiant: lorelai(),
    }
}

#[cfg(test)]
mod tests {
    use crate::testing::*;
    use jackioh_engine::prelude::durability_left;

    const BODY: &str = "stand-in (1) 4/4";

    fn lorelai(radiant: bool) -> Scenario {
        let mut s = scenario(json!({
            "p1": {
                "hand": [FILLER],
                "field": [{ "def": super::ID, "radiant": radiant }, BODY],
                "library": filler(8),
            },
            "p2": { "hand": [FILLER], "field": [BODY, BODY], "library": filler(8) },
        }));
        s.state_mut().players[P1].auto_end_turn = Some(false);
        s
    }

    fn use_on<'a>(s: &'a mut Scenario, ability: &str, id: &str) -> &'a mut Scenario {
        s.activate(super::ID, json!({ "ability": ability, "targets": [{ "pick": "instance", "instanceId": id }] }))
    }

    fn left(s: &Scenario) -> Option<i32> {
        durability_left(s.state(), s.card(super::ID))
    }

    fn shielded(s: &Scenario, id: &str) -> bool {
        s.stats(id).keywords.iter().any(|keyword| keyword.kind() == KeywordKind::DivineShield)
    }

    mod base {
        use super::*;

        #[test]
        fn r7774000_r747_bounce_sends_an_enemy_unit_home_and_spends_2_durability() {
            let mut s = lorelai(false);
            let theirs = s.unit_at(P2, 1).id;
            use_on(&mut s, "bounce", &theirs);
            s.expect_in_zone(&theirs, "hand");
            assert_eq!(s.card(&theirs).controller, P2);
            assert_eq!(left(&s), Some(0));
        }

        #[test]
        fn r5236001_spent_out_she_stays_on_the_field_her_activates_barred() {
            let mut s = lorelai(false);
            let theirs = s.unit_at(P2, 1).id;
            use_on(&mut s, "bounce", &theirs);
            s.end_turn();
            s.end_turn();
            s.expect_in_zone(super::super::ID, "field");
            let mine = s.unit_at(P1, 2).id;
            s.expect_refused(|s| use_on(s, "shield", &mine));
        }

        #[test]
        fn r7774000_bounce_is_refused_with_1_durability_left() {
            let mut s = lorelai(false);
            let mine = s.unit_at(P1, 2).id;
            use_on(&mut s, "shield", &mine);
            assert!(shielded(&s, &mine));
            assert_eq!(left(&s), Some(1));
            let theirs = s.unit_at(P2, 1).id;
            s.expect_refused(|s| use_on(s, "bounce", &theirs));
            s.expect_in_zone(&theirs, "field");
        }

        #[test]
        fn r384_divine_shield_once_a_turn() {
            let mut s = lorelai(false);
            let mine = s.unit_at(P1, 2).id;
            use_on(&mut s, "shield", &mine);
            let theirs = s.unit_at(P2, 1).id;
            s.expect_refused(|s| use_on(s, "shield", &theirs));
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn r7774000_durability_4_pays_a_bounce_and_a_shield_in_one_turn() {
            let mut s = lorelai(true);
            let theirs = s.unit_at(P2, 1).id;
            let mine = s.unit_at(P1, 2).id;
            use_on(&mut s, "bounce", &theirs);
            use_on(&mut s, "shield", &mine);
            s.expect_in_zone(&theirs, "hand");
            assert!(shielded(&s, &mine));
            assert_eq!(left(&s), Some(1));
        }
    }
}
