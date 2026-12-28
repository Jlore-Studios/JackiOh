//! SPEC §8.16 VG #116 Contraption (R5865100, R7774007, R77, R352, R35, R380, R384, R5236000, R5236002,
//! R8688001).
//! Activate once a turn (R384), spending a Durability (R5236000), spent out to the graveyard (R5236002): a
//! Discover of a non-token Trap (R35's two types) printed at `trapCost` (R65), then a Choose one of VG #115
//! Scout Mine or VG #114 Scout Trap; the two are fused (R77) into one card for its controller's hand at R77's
//! fused cost (R352, R7774007). The Radiant face's fused card is Radiant.

use jackioh_engine::effects::{FuseCardsArgs, chosen_options, discover_from_catalog, fuse_cards};
use jackioh_engine::prelude::*;
use jackioh_engine::subsystems::fuse::HandPrice;

use crate::query::TRAP_TYPES;

pub const ID: &str = "vainglorious-116";

const SCOUT_TRAP: &str = "vainglorious-114";
const SCOUT_MINE: &str = "vainglorious-115";
const USES: i32 = 1;
const MINE: &str = "mine";
const TRAP: &str = "trap";

/// The resume steps: the Discover's answer, then the scout's.
const PICKED_TRAP: &str = "pickedTrap";
const PICKED_SCOUT: &str = "pickedScout";
const TRAP_KEY: &str = "trap";

fn face(radiant: bool) -> Script {
    let tinker = ActivationDecl {
        id: "tinker".to_string(),
        label: if radiant {
            "Discover a Radiant ({trapCost}) Cost Trap and fuse it with a Radiant Scout Mine or Scout Trap".to_string()
        } else {
            "Discover a ({trapCost}) Cost Trap and fuse it with a Scout Mine or Scout Trap".to_string()
        },
        uses: ActivationUses::Count(USES),
        cost: None,
        targets: Vec::new(),
        modes: Vec::new(),
        can_activate: None,
        has: None,
        run: hook(move |ctx| {
            vec![discover_from_catalog(json_as(json!({
                "step": PICKED_TRAP,
                "query": { "type": TRAP_TYPES, "cost": param(&*ctx, "trapCost") },
                "prompt": if radiant {
                    "Contraption: Discover a Radiant Trap"
                } else {
                    "Contraption: Discover a Trap"
                },
                "radiant": radiant,
                "data": {},
            })))]
        }),
    };
    Script {
        activations: vec![tinker],
        resume: IndexMap::from([
            (
                PICKED_TRAP,
                hook(|ctx| {
                    let Some(trap) = chosen_options(ctx).into_iter().next() else {
                        return vec![];
                    };
                    let mut args = json!({
                        "options": [MINE, TRAP],
                        "step": PICKED_SCOUT,
                        "prompt": "Contraption: fuse it with a Scout Mine or a Scout Trap",
                        "data": {},
                        "labels": {},
                    });
                    args["data"][TRAP_KEY] = json!(trap);
                    args["labels"][MINE] = json!("Scout Mine");
                    args["labels"][TRAP] = json!("Scout Trap");
                    vec![choose_mode(json_as(args))]
                }),
            ),
            (
                PICKED_SCOUT,
                hook(move |ctx| {
                    let Some(trap) = ctx.data.get(TRAP_KEY).and_then(Value::as_str).map(str::to_string) else {
                        return vec![];
                    };
                    let scout = match chosen_options(ctx).first().map(String::as_str) {
                        Some(MINE) => SCOUT_MINE,
                        Some(TRAP) => SCOUT_TRAP,
                        _ => return vec![],
                    };
                    vec![fuse_cards(FuseCardsArgs {
                        def_ids: Some(vec![trap, scout.to_string()]),
                        to_hand: Some(PlayerSpec::SelfSide),
                        hand_price: Some(HandPrice::Fused),
                        radiant: radiant.then_some(true),
                        ..FuseCardsArgs::default()
                    })]
                }),
            ),
        ]),
        // R8688001: the Choose one draws Scout Mine and Scout Trap as cards.
        mode_cards: vec![ModeCard::new(MINE, SCOUT_MINE), ModeCard::new(TRAP, SCOUT_TRAP)],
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
    use super::*;
    use crate::testing::*;

    fn tinkered(radiant: bool, scout: &str) -> Scenario {
        let mut s = scenario(json!({
            "p1": {
                "hand": [FILLER],
                "backrow": [{ "def": ID, "radiant": radiant, "faceUp": true }],
                "library": filler(6),
            },
            "p2": { "hand": [FILLER], "library": filler(6) },
        }));
        s.state_mut().players[P1].auto_end_turn = Some(false);
        s.activate(ID, json!({ "ability": "tinker" }));
        let offered = s.prompt_modes();
        assert!(!offered.is_empty(), "a (2) Cost Trap is offered");
        for option in &offered {
            let def = card_def(option);
            assert!(TRAP_TYPES.contains(&def.type_), "{option} is no Trap");
            assert_eq!(crate::query::query_cost(&def), 2, "{option} is not (2)");
        }
        s.answer(pick::mode(&offered[0]));
        s.answer(pick::mode(scout));
        s
    }

    /// R8688001: after the Discover, the Choose one draws Scout Mine and Scout Trap as cards.
    fn the_scout_choice_draws_cards(radiant: bool) {
        let mut s = scenario(json!({
            "p1": {
                "hand": [FILLER],
                "backrow": [{ "def": ID, "radiant": radiant, "faceUp": true }],
                "library": filler(6),
            },
            "p2": { "hand": [FILLER], "library": filler(6) },
        }));
        s.state_mut().players[P1].auto_end_turn = Some(false);
        s.activate(ID, json!({ "ability": "tinker" }));
        let offered = s.prompt_modes();
        s.answer(pick::mode(&offered[0]));
        let Some(PendingView::ForYou(prompt)) = s.view(P1).pending else {
            panic!("the scout's Choose one is open for its player");
        };
        let shown: Vec<Option<String>> = prompt.options.iter().map(|option| option.def_id.clone()).collect();
        assert_eq!(shown, vec![Some(SCOUT_MINE.to_string()), Some(SCOUT_TRAP.to_string())]);
        assert!(prompt.options.iter().all(|option| option.radiant == radiant.then_some(true)));
    }

    fn fused_in_hand(s: &Scenario) -> CardInstance {
        let made: Vec<CardInstance> = s.hand(P1).iter().filter(|card| card.def_id != FILLER).cloned().collect();
        assert_eq!(made.len(), 1, "one fused card");
        made[0].clone()
    }

    fn ingredients(s: &Scenario, card: &CardInstance) -> Vec<String> {
        jackioh_engine::subsystems::fuse::fused_ingredients(s.state(), &card.def_id).unwrap_or_default()
    }

    mod base {
        use super::*;

        #[test]
        fn r8688001_the_scout_choice_draws_scout_mine_and_scout_trap_as_cards() {
            the_scout_choice_draws_cards(false);
        }

        #[test]
        fn r7774007_r77_a_discovered_trap_fused_with_a_scout_mine_goes_to_hand() {
            let s = tinkered(false, MINE);
            let card = fused_in_hand(&s);
            assert!(ingredients(&s, &card).contains(&SCOUT_MINE.to_string()));
            assert_eq!(ingredients(&s, &card).len(), 2);
            assert!(!card.radiant);
        }

        /// R77: the (2) Trap and the (1) Scout cost 3.
        #[test]
        fn r7774007_r77_the_fused_card_costs_the_trap_and_the_scout_together() {
            let s = tinkered(false, MINE);
            let card = fused_in_hand(&s);
            assert_eq!(card.cost_override, None, "no crafted price");
            assert_eq!(jackioh_engine::mana::play_cost(s.state(), &card), 3);
        }

        #[test]
        fn r7774007_or_with_a_scout_trap_and_it_spends_a_durability() {
            let s = tinkered(false, TRAP);
            let card = fused_in_hand(&s);
            assert!(ingredients(&s, &card).contains(&SCOUT_TRAP.to_string()));
            assert_eq!(jackioh_engine::prelude::durability_left(s.state(), s.card(ID)), Some(1));
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn r8688001_the_scout_choice_draws_scout_mine_and_scout_trap_as_cards() {
            the_scout_choice_draws_cards(true);
        }

        #[test]
        fn r7774007_the_fused_card_is_radiant() {
            let s = tinkered(true, TRAP);
            let card = fused_in_hand(&s);
            assert!(card.radiant);
            assert!(ingredients(&s, &card).contains(&SCOUT_TRAP.to_string()));
        }
    }
}
