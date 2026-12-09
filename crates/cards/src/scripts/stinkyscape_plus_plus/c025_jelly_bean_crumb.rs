//! SPEC §8.15 S++ #25 Jelly Bean Crumb (R65, R81, R5685001).
//! Make a declared hand card of `costLimit` or less Radiant.

use jackioh_engine::prelude::*;

pub const ID: &str = "stinkyscapeplusplus-025";

const WITHIN_LIMIT: &str = "withinCostLimit";

fn within_limit(args: TargetCheckArgs<'_>) -> bool {
    args.candidate
        .is_some_and(|card| effective_cost(args.state, card, Default::default()) <= param(&args, "costLimit"))
}

pub fn script() -> CardScripts {
    let base = Script {
        targets: vec![TargetDecl {
            aim: Some(TargetAim::Help),
            required: Some(true),
            ..TargetDecl::hand(1, 1, json!({ "of": ["hand"], "check": WITHIN_LIMIT }))
        }],
        target_checks: IndexMap::from([(WITHIN_LIMIT, target_check(within_limit))]),
        cry: Some(hook(|_ctx| {
            vec![set_radiant(json_as(json!({ "target": { "of": "chosen" } })))]
        })),
        ..Script::default()
    };
    let radiant = base.clone();
    CardScripts { base, radiant }
}

#[cfg(test)]
mod tests {
    use jackioh_engine::testkit::PlayerId::{P1, P2};
    use jackioh_engine::testkit::*;

    use super::ID;
    use crate::{filler, scenario};

    const ZERO: &str = "stand-in (0) Spell";
    const ONE: &str = "stand-in (1) Spell";
    const TWO: &str = "stand-in (2) Spell";
    const THREE: &str = "stand-in (3) Spell";

    fn crumb(radiant: bool, mine: &[&str], theirs: &[&str]) -> Scenario {
        let mut hand = vec![json!({ "def": ID, "radiant": radiant })];
        hand.extend(mine.iter().map(|def| json!(def)));
        let mut s = scenario(json!({
            "p1": { "hand": hand, "library": filler(4) },
            "p2": { "hand": theirs, "library": filler(4) },
        }));
        for player in [P1, P2] {
            s.state_mut().players[player].auto_end_turn = Some(false);
        }
        s
    }

    fn held(s: &Scenario, player: PlayerId, def_id: &str) -> String {
        must(
            s.hand(player).into_iter().find(|card| card.def_id == def_id),
            "the hand card",
        )
        .id
    }

    fn declarable(s: &Scenario) -> Vec<String> {
        pick::instance_ids(&s.play_targets(ID))
    }

    #[test]
    fn it_is_a_jelly_bean_spell() {
        let def = crate::card_def(ID);
        assert_eq!(def.type_, CardType::Spell);
        assert!(def.tags.contains(&Tag::JellyBean));
    }

    mod base {
        use super::*;

        #[test]
        fn r65_it_makes_a_declared_1_cost_card_in_your_hand_radiant() {
            let mut s = crumb(false, &[ONE, TWO], &[]);
            let one = held(&s, P1, ONE);
            assert!(declarable(&s).contains(&one));
            s.play(ID, json!({ "targets": pick::id(&one) }));
            assert!(s.card(one.as_str()).radiant);
            s.expect_in_zone(ID, "graveyard");
        }

        #[test]
        fn r65_a_0_cost_card_too() {
            let mut s = crumb(false, &[ZERO], &[]);
            let zero = held(&s, P1, ZERO);
            s.play(ID, json!({ "targets": pick::id(&zero) }));
            assert!(s.card(zero.as_str()).radiant);
        }

        #[test]
        fn the_other_hand_cards_stay_as_they_were() {
            let mut s = crumb(false, &[ONE, ZERO, TWO], &[]);
            let one = held(&s, P1, ONE);
            s.play(ID, json!({ "targets": pick::id(&one) }));
            let radiant: Vec<String> = s
                .hand(P1)
                .into_iter()
                .filter(|card| card.radiant)
                .map(|card| card.id)
                .collect();
            assert_eq!(radiant, [one]);
        }

        #[test]
        fn r81_a_2_cost_card_cannot_be_declared() {
            let mut s = crumb(false, &[ONE, TWO], &[]);
            let two = held(&s, P1, TWO);
            assert!(!declarable(&s).contains(&two));
            s.expect_refused(|s| s.play(ID, json!({ "targets": pick::id(&two) })));
            assert!(!s.card(two.as_str()).radiant);
        }

        #[test]
        fn r81_a_card_in_the_opponents_hand_cannot_be_declared() {
            let mut s = crumb(false, &[ONE], &[ONE]);
            let theirs = held(&s, P2, ONE);
            assert!(!declarable(&s).contains(&theirs));
            s.expect_refused(|s| s.play(ID, json!({ "targets": pick::id(&theirs) })));
            assert!(!s.card(theirs.as_str()).radiant);
        }

        #[test]
        fn r81_with_no_card_at_or_under_its_limit_it_cannot_be_played() {
            let mut s = crumb(false, &[TWO, THREE], &[]);
            assert!(!s.can_play(ID));
            s.expect_refused(|s| s.play(ID, json!({})));
            s.expect_in_zone(ID, "hand");
        }

        #[test]
        fn reads_its_cost_limit_param() {
            let mut s = crumb(false, &[THREE], &[]);
            set_param(s.card_mut(ID), "costLimit", 3);
            let three = held(&s, P1, THREE);
            s.play(ID, json!({ "targets": pick::id(&three) }));
            assert!(s.card(three.as_str()).radiant);
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn r65_it_makes_a_declared_2_cost_card_in_your_hand_radiant() {
            let mut s = crumb(true, &[TWO, THREE], &[]);
            let two = held(&s, P1, TWO);
            assert!(declarable(&s).contains(&two));
            s.play(ID, json!({ "targets": pick::id(&two) }));
            assert!(s.card(two.as_str()).radiant);
        }

        #[test]
        fn r81_a_3_cost_card_cannot_be_declared() {
            let mut s = crumb(true, &[TWO, THREE], &[]);
            let three = held(&s, P1, THREE);
            assert!(!declarable(&s).contains(&three));
            s.expect_refused(|s| s.play(ID, json!({ "targets": pick::id(&three) })));
            assert!(!s.card(three.as_str()).radiant);
        }
    }

    #[test]
    fn r5685001_the_limit_reads_the_cost_in_hand_discounts_and_raises_counted() {
        let s = scenario(json!({
            "p1": {
                "hand": [ID, { "def": TWO, "costMod": -1 }, { "def": ONE, "costMod": 1 }],
                "library": filler(4),
            },
            "p2": { "library": filler(4) },
        }));
        let cheaper = held(&s, P1, TWO);
        let dearer = held(&s, P1, ONE);
        let picks = declarable(&s);
        assert!(picks.contains(&cheaper), "{picks:?}");
        assert!(!picks.contains(&dearer), "{picks:?}");
    }
}
