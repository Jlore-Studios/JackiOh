//! SPEC §8.12 S+ #3 High Evolutionary (R1420, R3535000, R1, R81, R3555000, R7619002; R3542001 for `script_before_7619`).
//! Cry (R1): a declared hand pick of one Unit (R81, R3555000), which gains +N/+N (`buff`, carried onto the
//! field), the declared `buff`; with no Unit in hand nothing is offered and the Cry does nothing. The Aura
//! (`Script.hand_buff_extra`, R7619002) lands each stat gain on a card in its controller's hand 1 more time
//! (doubled) or 2 more (tripled, Radiant) while this acts on the field: the highest holds, never the sum,
//! and its own Cry lands under its Aura. `script_before_7619` keeps the Evolve (R767000).

use jackioh_engine::prelude::*;

pub const ID: &str = "stinkyscapeplus-003";

const DOUBLED_EXTRA: i32 = 1;
const TRIPLED_EXTRA: i32 = 2;

fn evolutionary(extra: i32) -> Script {
    Script {
        targets: vec![TargetDecl::hand(1, 1, json!({ "of": ["hand"], "type": "Unit" }))],
        cry: Some(hook(|ctx| {
            let n = param(&*ctx, "buff");
            vec![buff(json_as(json!({
                "target": { "of": "chosen" },
                "attack": n,
                "health": n,
            })))]
        })),
        hand_buff_extra: Some(read_hook(move |_args| extra)),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: evolutionary(DOUBLED_EXTRA),
        radiant: evolutionary(TRIPLED_EXTRA),
    }
}

/// R767000: replays before issue #7619, whose script ran an Evolve text.
pub fn script_before_7619() -> CardScripts {
    before_7619::script()
}

mod before_7619 {
    use jackioh_engine::prelude::*;


    /// R3542001: so only a permanent that can evolve now is offered.
    const CAN_EVOLVE: &str = "highEvolutionaryCanEvolve";

    const TWICE_EXTRA_RUNS: i32 = 1;
    const THRICE_EXTRA_RUNS: i32 = 2;

    fn evolutionary(extra: i32) -> Script {
        Script {
            targets: vec![TargetDecl::target(
                1,
                1,
                json!({ "side": "ally", "of": ["unit", "backrow"], "check": CAN_EVOLVE }),
            )],
            target_checks: IndexMap::from([(
                CAN_EVOLVE,
                target_check(|args| {
                    args.candidate.is_some_and(|card| {
                        acts_on_field(args.state, card)
                            && !jackioh_engine::preview::lasting_text_off(args.state, card)
                            && jackioh_engine::evolution::can_evolve(args.state, card)
                    })
                }),
            )]),
            cry: Some(hook(|_ctx| {
                vec![evolve(json_as(json!({ "target": { "of": "chosen" } })))]
            })),
            evolve_extra: Some(read_hook(move |_args| extra)),
            ..Script::default()
        }
    }

    pub fn script() -> CardScripts {
        CardScripts {
            base: evolutionary(TWICE_EXTRA_RUNS),
            radiant: evolutionary(THRICE_EXTRA_RUNS),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::ID;
    use jackioh_engine::prelude::buff;
    use crate::testing::*;

    const PLESIOSIZE: &str = "stinkyscapeplus-100"; // Give a Unit in your hand +{buff}/+{buff} and make it GIGA.
    const TARGET: &str = "stand-in (2) 2/2";
    const SPELL: &str = "stand-in (0) Spell";

    fn board(field: Value, hand: Value) -> Scenario {
        scenario(json!({
            "p1": { "mana": 10, "field": field, "hand": hand, "library": crate::filler(4) },
            "p2": { "hand": [FILLER], "library": crate::filler(4) },
        }))
    }

    fn in_hand(s: &Scenario, def: &str) -> CardInstance {
        must(s.hand(P1).into_iter().find(|card| card.def_id == def), "the card in hand")
    }

    /// R3542001, R767000: the kept script before #7619 evolves its pick, twice under its Aura (S+ #92's kept
    /// Evolve gains 2 Jade a run).
    #[test]
    fn r3542001_r767000_the_kept_script_before_7619_evolves_its_pick_twice() {
        use crate::scripts::stinkyscape_plus::c092_crystalline_chiton as chiton;
        crate::under_kept_all(
            vec![(ID, super::script_before_7619()), (chiton::ID, chiton::script_before_7619())],
            || {
                let mut s = board(json!([chiton::ID]), json!([ID]));
                let pick = s.unit_at(P1, 1);
                s.play(ID, json!({ "zone": 2, "targets": pick::instance(&pick) }));
                assert_eq!(s.state().players.p1.jade, Some(4));
                assert_eq!(s.card(&pick).evolved, Some(true));
            },
        );
    }

    /// R7619002: its own Cry lands under its Aura: +2/+2 twice, +4/+4 thrice.
    #[test]
    fn r7619002_its_cry_lands_under_its_own_aura() {
        for (radiant, gain) in [(false, 4), (true, 12)] {
            let mut s = board(json!([]), json!([card_spec(ID, radiant), TARGET]));
            let target = in_hand(&s, TARGET);
            s.play(ID, json!({ "zone": 1, "targets": pick::instance(&target) }));
            assert_eq!(
                s.card(&target).buffs,
                AttackHealth { attack: gain, health: gain },
                "radiant {radiant}"
            );
        }
    }

    /// R7619002: another card's hand buff (S+ #100 Plesiosize) is doubled while it stands.
    #[test]
    fn r7619002_another_cards_hand_buff_is_doubled() {
        let mut s = board(json!([ID]), json!([PLESIOSIZE, TARGET]));
        let target = in_hand(&s, TARGET);
        s.play(PLESIOSIZE, pick::targets(pick::instance(&target)));
        let printed = crate::card_def(PLESIOSIZE).params.as_ref().expect("params")[0].base;
        assert_eq!(s.card(&target).buffs, AttackHealth { attack: printed * 2, health: printed * 2 });
    }

    /// R7619002, R820: two of them double, never quadruple.
    #[test]
    fn r7619002_the_highest_holds_never_the_sum() {
        let mut s = board(json!([ID, ID]), json!([PLESIOSIZE, TARGET]));
        let target = in_hand(&s, TARGET);
        s.play(PLESIOSIZE, pick::targets(pick::instance(&target)));
        let printed = crate::card_def(PLESIOSIZE).params.as_ref().expect("params")[0].base;
        assert_eq!(s.card(&target).buffs.attack, printed * 2);
    }

    /// R7619002: a buff on the field is no hand buff, and a loss in hand is not multiplied.
    #[test]
    fn r7619002_only_gains_on_cards_in_hand() {
        let mut s = board(json!([ID, TARGET]), json!([SPELL]));
        let on_field = s.unit_at(P1, 2);
        run_as(
            &mut s,
            buff(json_as(json!({
                "target": { "of": "instance", "instanceId": on_field.id },
                "attack": 1,
                "health": 1,
            }))),
            P1,
        );
        assert_eq!(s.card(&on_field).buffs, AttackHealth { attack: 1, health: 1 });
        let mut s = board(json!([ID]), json!([TARGET]));
        let target = in_hand(&s, TARGET);
        run_as(
            &mut s,
            buff(json_as(json!({
                "target": { "of": "instance", "instanceId": target.id },
                "attack": -1,
                "health": 2,
            }))),
            P1,
        );
        assert_eq!(s.card(&target).buffs, AttackHealth { attack: -1, health: 4 });
    }

    /// R7619002: an opponent's High Evolutionary doubles nothing in your hand.
    #[test]
    fn r7619002_only_its_own_sides_hand() {
        let mut s = scenario(json!({
            "p1": { "mana": 10, "hand": [PLESIOSIZE, TARGET], "library": crate::filler(4) },
            "p2": { "field": [ID], "hand": [FILLER], "library": crate::filler(4) },
        }));
        let target = in_hand(&s, TARGET);
        s.play(PLESIOSIZE, pick::targets(pick::instance(&target)));
        let printed = crate::card_def(PLESIOSIZE).params.as_ref().expect("params")[0].base;
        assert_eq!(s.card(&target).buffs.attack, printed);
    }

    #[test]
    fn with_no_unit_in_hand_its_cry_offers_nothing() {
        let mut s = board(json!([]), json!([ID, SPELL]));
        s.play(ID, json!({ "zone": 1 }));
        assert_no_prompt(&s);
        s.expect_stats(ID, json!({ "attack": 7, "health": 7 }));
    }
}
