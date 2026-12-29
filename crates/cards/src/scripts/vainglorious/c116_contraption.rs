//! SPEC §8.16 VG #116 Contraption (R5865100, R7774007, R77, R352, R35, R380, R384, R5236000, R5236002,
//! R8688001, R10232003, R767000).
//! Activate once a turn (R384), spending a Durability (R5236000), spent out to the graveyard (R5236002): a
//! Discover of a non-token Spell printed at `spellCost` (R65), then a Choose one of VG #115 Scout Mine or VG
//! #114 Scout Trap; the two are fused (R77) into one card for its controller's hand at R77's fused cost (R352,
//! R7774007), a Trap, whose scout casts the Spell when it reveals (R10232003). The Radiant face's fused card is
//! Radiant. `script_before_10232` Discovers a Trap (R35's two types) instead.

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
const PICKED: &str = "pickedTrap";
const PICKED_SCOUT: &str = "pickedScout";
const PICKED_KEY: &str = "trap";

/// What the Discover offers: a Spell since #10232 (R10232003), a Trap before.
#[derive(Clone, Copy)]
struct Offer {
    types: &'static [CardType],
    word: &'static str,
    cost_key: &'static str,
}

const SPELLS: Offer = Offer {
    types: &[CardType::Spell],
    word: "Spell",
    cost_key: "spellCost",
};
const TRAPS: Offer = Offer {
    types: TRAP_TYPES,
    word: "Trap",
    cost_key: "trapCost",
};
/// The Cost both offers print.
const OFFER_COST: i32 = 2;

fn face(radiant: bool, offer: Offer) -> Script {
    let Offer { types, word, cost_key } = offer;
    let shine = if radiant { "Radiant " } else { "" };
    let prompt = format!("Contraption: Discover a {shine}{word}");
    let tinker = ActivationDecl {
        id: "tinker".to_string(),
        label: format!("Discover a {shine}({{{cost_key}}}) Cost {word} and fuse it with a {shine}Scout Mine or Scout Trap"),
        uses: ActivationUses::Count(USES),
        cost: None,
        targets: Vec::new(),
        modes: Vec::new(),
        can_activate: None,
        has: None,
        run: hook(move |ctx| {
            vec![discover_from_catalog(json_as(json!({
                "step": PICKED,
                "query": { "type": types, "cost": param_or(&*ctx, cost_key, OFFER_COST) },
                "prompt": prompt,
                "radiant": radiant,
                "data": {},
            })))]
        }),
    };
    Script {
        activations: vec![tinker],
        resume: IndexMap::from([
            (
                PICKED,
                hook(|ctx| {
                    let Some(picked) = chosen_options(ctx).into_iter().next() else {
                        return vec![];
                    };
                    let mut args = json!({
                        "options": [MINE, TRAP],
                        "step": PICKED_SCOUT,
                        "prompt": "Contraption: fuse it with a Scout Mine or a Scout Trap",
                        "data": {},
                        "labels": {},
                    });
                    args["data"][PICKED_KEY] = json!(picked);
                    args["labels"][MINE] = json!("Scout Mine");
                    args["labels"][TRAP] = json!("Scout Trap");
                    vec![choose_mode(json_as(args))]
                }),
            ),
            (
                PICKED_SCOUT,
                hook(move |ctx| {
                    let Some(picked) = ctx.data.get(PICKED_KEY).and_then(Value::as_str).map(str::to_string) else {
                        return vec![];
                    };
                    let scout = match chosen_options(ctx).first().map(String::as_str) {
                        Some(MINE) => SCOUT_MINE,
                        Some(TRAP) => SCOUT_TRAP,
                        _ => return vec![],
                    };
                    vec![fuse_cards(FuseCardsArgs {
                        def_ids: Some(if offer.types == TRAP_TYPES {
                            vec![picked, scout.to_string()]
                        } else {
                            // R77: with no card kept, the first one's type is the fused card's.
                            vec![scout.to_string(), picked]
                        }),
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
        base: face(false, SPELLS),
        radiant: face(true, SPELLS),
    }
}

/// R767000: before #10232, the Discover was of a Trap.
pub fn script_before_10232() -> CardScripts {
    CardScripts {
        base: face(false, TRAPS),
        radiant: face(true, TRAPS),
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
        assert!(!offered.is_empty(), "a (2) Cost Spell is offered");
        for option in &offered {
            let def = card_def(option);
            assert_eq!(def.type_, CardType::Spell, "{option} is no Spell");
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
        fn r7774007_r77_a_discovered_spell_fused_with_a_scout_mine_goes_to_hand() {
            let s = tinkered(false, MINE);
            let card = fused_in_hand(&s);
            assert!(ingredients(&s, &card).contains(&SCOUT_MINE.to_string()));
            assert_eq!(ingredients(&s, &card).len(), 2);
            assert!(!card.radiant);
        }

        /// R77: the (2) Spell and the (1) Scout cost 3.
        #[test]
        fn r7774007_r77_the_fused_card_costs_the_spell_and_the_scout_together() {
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

    const DRAWS: &str = "stand-in (2) Spell";
    const BIG: &str = "stand-in (1) 9/20";
    const FIELD: &str = "stand-in (1) Field Spell";

    /// p1 sets `scout` fused with `DRAWS`; p2 plays `trips`, its only play. The casts of the Spell, by Radiant.
    fn casts_on_reveal(radiant: bool, scout: &str, trips: &str) -> usize {
        let mut s = scenario(json!({
            "active": "p2",
            "p1": { "hand": [FILLER], "library": filler(6) },
            "p2": { "hand": [trips], "library": filler(6) },
        }));
        for player in [P1, P2] {
            s.state_mut().players[player].auto_end_turn = Some(false);
        }
        run_as(
            &mut s,
            fuse_cards(FuseCardsArgs {
                def_ids: Some(vec![scout.to_string(), DRAWS.to_string()]),
                to_hand: Some(PlayerSpec::SelfSide),
                hand_price: Some(HandPrice::Fused),
                radiant: radiant.then_some(true),
                ..FuseCardsArgs::default()
            }),
            P1,
        );
        let fused = fused_in_hand(&s);
        assert!(TRAP_TYPES.contains(&def_of(Some(s.state()), &fused.def_id).type_), "R10232003: a Trap");
        s.end_turn();
        s.state_mut().players[P1].mana.current = 10;
        s.play(fused.id.as_str(), json!({ "zone": 1 }));
        s.end_turn();
        assert!(s.backrow(P1, 1).is_some(), "it waits face-down");
        s.play(trips, json!({ "zone": 1 }));
        assert!(s.backrow(P1, 1).is_none(), "it revealed");
        s.last_events()
            .iter()
            .filter(|event| matches!(event, GameEvent::CardPlayed { def_id, .. } if def_id == DRAWS))
            .count()
    }

    #[test]
    fn r10232003_the_scout_casts_the_spell_fused_into_it_when_it_reveals() {
        for radiant in [false, true] {
            assert_eq!(casts_on_reveal(radiant, SCOUT_TRAP, BIG), 1, "radiant {radiant}: Scout Trap");
            assert_eq!(casts_on_reveal(radiant, SCOUT_MINE, FIELD), 1, "radiant {radiant}: Scout Mine");
        }
    }

    #[test]
    fn r767000_before_10232_it_discovered_a_trap() {
        crate::register_all();
        crate::under_kept(ID, script_before_10232(), || {
            let mut s = scenario(json!({
                "p1": { "hand": [FILLER], "backrow": [{ "def": ID, "faceUp": true }], "library": filler(6) },
                "p2": { "hand": [FILLER], "library": filler(6) },
            }));
            s.activate(ID, json!({ "ability": "tinker" }));
            assert!(s.prompt_modes().iter().all(|option| TRAP_TYPES.contains(&card_def(option).type_)));
        });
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
