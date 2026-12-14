//! FvH #67 Big Game Hunter (SPEC §8.14 row 67; R81, R90, R1839000, R59, R46, §10.4, R1).
//! Base: one declared enemy Unit with Attack (§10.4) `attack` or more as chosen (R81), `destroy`ed; with
//! none to choose the Unit still enters and the Cry does nothing (R90). Radiant: no target; every enemy
//! Unit at `attack` or more as the Cry runs (Dormant not reached, R1839000) is marked, collected at one
//! state check (R59). Indestructible stays (R46).

use jackioh_engine::prelude::*;

pub const ID: &str = "felinorsvshumans-067";

const THRESHOLD: &str = "attackAtLeast";

fn meets_threshold(args: TargetCheckArgs<'_>) -> bool {
    let Some(candidate) = args.candidate else {
        return false;
    };
    unit_view(args.state, candidate).attack >= param(&args, "attack")
}

pub fn script() -> CardScripts {
    let base = Script {
        targets: vec![TargetDecl::target(
            1,
            1,
            json!({ "side": "enemy", "of": ["unit"], "check": THRESHOLD }),
        )],
        target_checks: IndexMap::from([(THRESHOLD, target_check(meets_threshold))]),
        cry: Some(hook(|_ctx| vec![destroy(json_as(json!({ "target": { "of": "chosen" } })))])),
        ..Script::default()
    };
    let radiant = Script {
        cry: Some(hook(|ctx| {
            let at_least = param(ctx, "attack");
            let state: &GameState = &*ctx.state;
            active_units_of(state, opponent_of(ctx.controller))
                .into_iter()
                .filter(|unit| unit_view(state, unit).attack >= at_least)
                .map(|unit| {
                    destroy(json_as(json!({ "target": { "of": "instance", "instanceId": unit.id } })))
                })
                .collect()
        })),
        ..Script::default()
    };
    CardScripts { base, radiant }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::*;

    const BIG: &str = "stand-in (1) 7/7";
    const SMALL: &str = "stand-in (1) 6/6";
    const HUGE: &str = "stand-in (1) 9/1";

    fn hunt(radiant: bool, mine: Value, theirs: Value) -> Scenario {
        scenario(json!({
            "p1": { "hand": [{ "def": ID, "radiant": radiant }, FILLER], "field": mine },
            "p2": { "hand": [FILLER], "field": theirs },
        }))
    }

    const STURDY: &str = "stand-in (1) 7/7 Indestructible";

    /// §10.4: p2's lane 1 a 6/6 buffed to 7 Attack, lane 2 a 7/7 debuffed to 6; Attack read through the
    /// layers.
    fn hunt_through_the_layers(radiant: bool) -> (Scenario, String, String) {
        let mut s = hunt(radiant, json!([]), json!([SMALL, BIG]));
        let (grown, shrunk) = (s.unit_at(P2, 1).id, s.unit_at(P2, 2).id);
        s.card_mut(&grown).buffs.attack = 1;
        s.card_mut(&shrunk).buffs.attack = -1;
        assert_eq!(
            (s.stats(grown.as_str()).attack, s.stats(shrunk.as_str()).attack),
            (7, 6)
        );
        (s, grown, shrunk)
    }

    mod base {
        use super::*;

        #[test]
        fn its_attack_is_read_through_the_layers() {
            let (mut s, grown, shrunk) = hunt_through_the_layers(false);
            s.expect_refused(|s| s.play(ID, pick::targets(pick::id(&shrunk))));
            s.play(ID, pick::targets(pick::id(&grown)));
            s.expect_in_zone(grown.as_str(), "graveyard");
            s.expect_in_zone(shrunk.as_str(), "field");
        }

        #[test]
        fn an_indestructible_unit_stays() {
            let mut s = hunt(false, json!([]), json!([STURDY]));
            let sturdy = s.unit_at(P2, 1).id;
            s.play(ID, pick::targets(pick::id(&sturdy)));
            s.expect_in_zone(sturdy.as_str(), "field");
            s.expect_in_zone(ID, "field");
        }

        #[test]
        fn destroys_the_chosen_enemy_unit_with_7_or_more_attack() {
            let mut s = hunt(false, json!([]), json!([BIG, SMALL]));
            let big = s.unit_at(P2, 1).id;
            let small = s.unit_at(P2, 2).id;
            s.play(ID, pick::targets(pick::id(&big)));
            s.expect_in_zone(big.as_str(), "graveyard");
            s.expect_in_zone(small.as_str(), "field");
            s.expect_in_zone(ID, "field");
        }

        #[test]
        fn a_unit_under_7_attack_cannot_be_chosen() {
            let mut s = hunt(false, json!([]), json!([SMALL]));
            let small = s.unit_at(P2, 1).id;
            s.expect_refused(|s| s.play(ID, pick::targets(pick::id(&small))));
            s.expect_in_zone(small.as_str(), "field");
            s.expect_in_zone(ID, "hand");
        }

        #[test]
        fn with_no_unit_to_choose_it_still_enters() {
            let mut s = hunt(false, json!([]), json!([SMALL]));
            let small = s.unit_at(P2, 1).id;
            s.play(ID, json!({}));
            s.expect_in_zone(ID, "field");
            s.expect_in_zone(small.as_str(), "field");
        }

        #[test]
        fn the_threshold_tunes() {
            let mut s = hunt(false, json!([]), json!([SMALL]));
            let small = s.unit_at(P2, 1).id;
            set_param(s.card_mut(ID), "attack", 6);
            s.play(ID, pick::targets(pick::id(&small)));
            s.expect_in_zone(small.as_str(), "graveyard");
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn destroys_every_enemy_unit_with_7_or_more_attack() {
            let mut s = hunt(true, json!([BIG]), json!([BIG, SMALL, HUGE]));
            let mine = s.unit_at(P1, 1).id;
            let (big, small, huge) = (s.unit_at(P2, 1).id, s.unit_at(P2, 2).id, s.unit_at(P2, 3).id);
            s.play(ID, json!({}));
            s.expect_in_zone(big.as_str(), "graveyard");
            s.expect_in_zone(huge.as_str(), "graveyard");
            s.expect_in_zone(small.as_str(), "field");
            s.expect_in_zone(mine.as_str(), "field");
        }

        #[test]
        fn the_threshold_tunes() {
            let mut s = hunt(true, json!([]), json!([SMALL]));
            let small = s.unit_at(P2, 1).id;
            set_param(s.card_mut(ID), "attack", 6);
            s.play(ID, json!({}));
            s.expect_in_zone(small.as_str(), "graveyard");
        }

        #[test]
        fn its_attack_is_read_through_the_layers() {
            let (mut s, grown, shrunk) = hunt_through_the_layers(true);
            s.play(ID, json!({}));
            s.expect_in_zone(grown.as_str(), "graveyard");
            s.expect_in_zone(shrunk.as_str(), "field");
        }

        #[test]
        fn an_indestructible_unit_stays() {
            let mut s = hunt(true, json!([]), json!([STURDY, BIG]));
            let (sturdy, big) = (s.unit_at(P2, 1).id, s.unit_at(P2, 2).id);
            s.play(ID, json!({}));
            s.expect_in_zone(sturdy.as_str(), "field");
            s.expect_in_zone(big.as_str(), "graveyard");
        }
    }
}
