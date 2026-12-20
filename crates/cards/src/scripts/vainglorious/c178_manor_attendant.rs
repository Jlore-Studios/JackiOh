//! SPEC §8.16 VG #178 Manor Attendant (R5865100, R7758000, R7760011, R7782002, R8394000; §6.3, R455, R458, R766).
//! Disciple of #177 Malene. Cry: with a Malene in its controller's graveyard, a price rule on the opponent's
//! Units through their next turn (`add_cost_rule`, R458). Else Malene through `addWherever` (Radiant: Radiant)
//! and the Death remembered on itself, which lowers each Malene its controller holds in hand or deck (where a
//! price lasts, R766).

use jackioh_engine::prelude::*;
use jackioh_engine::query::zone_cards;
use jackioh_engine::zones::OffFieldZone;

pub const ID: &str = "vainglorious-178";

const MALENE: &str = "vainglorious-177";
/// The surcharge on enemy Units, and the price off Malene, by face.
const AMOUNT: i32 = 1;
const RADIANT_AMOUNT: i32 = 2;
/// Memory: the Death was gained.
const DEATH_KEY: &str = "maleneDeath";

fn amount(radiant: bool) -> i32 {
    if radiant { RADIANT_AMOUNT } else { AMOUNT }
}

fn cry(ctx: &mut EffectContext<'_>, radiant: bool) -> Vec<Effect> {
    let graveyard = zone_cards(ctx.state, ctx.controller, OffFieldZone::Graveyard);
    if graveyard.iter().any(|card| card.def_id == MALENE) {
        return vec![add_cost_rule(json_as(json!({
            "player": "enemy",
            "rule": { "types": ["Unit"], "amount": param_or(&*ctx, "tax", amount(radiant)) },
            "lasts": "theirNextTurn",
        })))];
    }
    vec![
        add_wherever(AddWhereverArgs { def_id: MALENE.to_string(), radiant: radiant.then_some(true) }),
        remember(json_as(json!({ "key": DEATH_KEY, "value": true }))),
    ]
}

/// R7782002: each Malene its controller holds in hand or deck costs less, for good.
fn death(ctx: &mut EffectContext<'_>, radiant: bool) -> Vec<Effect> {
    let gained = ctx.self_.as_ref().is_some_and(|me| me.memory.get(DEATH_KEY) == Some(&Value::Bool(true)));
    if !gained {
        return vec![];
    }
    let (hand, library) = (
        zone_cards(ctx.state, ctx.controller, OffFieldZone::Hand),
        zone_cards(ctx.state, ctx.controller, OffFieldZone::Library),
    );
    let discount = param_or(&*ctx, "discount", amount(radiant));
    hand.iter()
        .chain(library.iter())
        .filter(|card| card.def_id == MALENE)
        .map(|card| {
            set_cost_mod(json_as(json!({
                "target": { "of": "instance", "instanceId": card.id },
                "amount": -discount,
            })))
        })
        .collect()
}

fn face(radiant: bool) -> Script {
    Script {
        cry: Some(hook(move |ctx| cry(ctx, radiant))),
        death: Some(hook(move |ctx| death(ctx, radiant))),
        // R8394000: its text has the Death only on the Disciple branch, which remembers it.
        death_when: Some(read_hook(|args| args.self_.memory.get(DEATH_KEY) == Some(&Value::Bool(true)))),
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
    use crate::testing::*;

    use super::{AMOUNT, ID, MALENE, RADIANT_AMOUNT};

    const KILL: &str = "core-016"; // Hit Job: the removal
    const UNIT: &str = "stand-in (3) 2/2";

    fn board(radiant: bool, graveyard: Value) -> Scenario {
        scenario(json!({
            "p1": { "hand": [{ "def": ID, "radiant": radiant }, KILL], "mana": 10, "library": filler(4), "graveyard": graveyard },
            "p2": { "hand": [UNIT], "library": filler(4) },
        }))
    }

    fn cost_of(s: &Scenario, player: PlayerId, def_id: &str) -> i32 {
        let card = s.hand(player).into_iter().find(|card| card.def_id == def_id).expect("in hand");
        jackioh_engine::mana::effective_cost(s.state(), &card, Default::default())
    }

    fn adds_malene_then_its_death_lowers_her(radiant: bool, off: i32) {
        let mut s = board(radiant, json!([]));
        s.play(ID, json!({}));
        let malene = s.hand(P1).into_iter().find(|card| card.def_id == MALENE).expect("Malene added");
        assert_eq!(malene.radiant, radiant);
        let printed = cost_of(&s, P1, MALENE);
        let attendant = s.unit_at(P1, 1);
        s.play(KILL, pick::targets(pick::instance(&attendant)));
        assert_eq!(cost_of(&s, P1, MALENE), printed - off, "its Death lowered Malene");
        assert_eq!(cost_of(&s, P2, UNIT), 3, "no surcharge on this branch");
    }

    /// Two Malenes in the deck: the Cry takes one (R7760011), and the Death lowers the one left in the deck too.
    fn its_death_lowers_a_malene_in_the_deck(radiant: bool, off: i32) {
        let mut s = scenario(json!({
            "p1": {
                "hand": [{ "def": ID, "radiant": radiant }, KILL],
                "mana": 10,
                "library": [MALENE, MALENE, FILLER, FILLER, FILLER],
            },
            "p2": { "hand": [UNIT], "library": filler(4) },
        }));
        s.play(ID, json!({}));
        let in_deck = |s: &Scenario| -> Vec<CardInstance> {
            s.pile(P1, "library").into_iter().filter(|card| card.def_id == MALENE).collect()
        };
        let left = in_deck(&s);
        assert_eq!(left.len(), 1, "the Cry took one Malene from the deck");
        assert_eq!(left[0].cost_mod, 0);
        let attendant = s.unit_at(P1, 1);
        s.play(KILL, pick::targets(pick::instance(&attendant)));
        let left = in_deck(&s);
        assert_eq!(left.len(), 1);
        assert_eq!(left[0].cost_mod, -off, "its Death lowered the Malene in the deck");
    }

    fn with_malene_in_the_graveyard_enemy_units_cost_more(radiant: bool, more: i32) {
        let mut s = board(radiant, json!([MALENE]));
        s.play(ID, json!({}));
        assert!(s.hand(P1).iter().all(|card| card.def_id != MALENE), "no Malene added");
        s.end_turn();
        assert_eq!(cost_of(&s, P2, UNIT), 3 + more, "during the opponent's next turn");
        s.end_turn();
        s.end_turn();
        assert_eq!(cost_of(&s, P2, UNIT), 3, "only that turn");
    }

    /// R8394000: the Death icon's flag, read from the opponent's view of it.
    fn shows_death(s: &Scenario) -> Option<bool> {
        view_for(s.state(), P2).opponent.units[0].as_ref().expect("the Attendant in lane 1").has_death
    }

    mod base {
        use super::*;

        #[test]
        fn r8394000_its_view_marks_a_death_only_on_the_branch_that_gained_one() {
            let mut gained = board(false, json!([]));
            gained.play(ID, json!({}));
            assert_eq!(shows_death(&gained), Some(true), "Malene was added with the Death");
            let mut none = board(false, json!([MALENE]));
            none.play(ID, json!({}));
            assert_eq!(shows_death(&none), None, "the graveyard branch gains no Death");
        }

        #[test]
        fn r7782002_adds_malene_and_its_death_lowers_her() {
            adds_malene_then_its_death_lowers_her(false, AMOUNT);
        }

        #[test]
        fn r7782002_its_death_lowers_a_malene_in_the_deck() {
            its_death_lowers_a_malene_in_the_deck(false, AMOUNT);
        }

        #[test]
        fn r7782002_with_malene_in_the_graveyard_enemy_units_cost_more_next_turn() {
            with_malene_in_the_graveyard_enemy_units_cost_more(false, AMOUNT);
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn r7782002_adds_a_radiant_malene_and_its_death_lowers_her_by_2() {
            adds_malene_then_its_death_lowers_her(true, RADIANT_AMOUNT);
        }

        #[test]
        fn r7782002_its_death_lowers_a_malene_in_the_deck_by_2() {
            its_death_lowers_a_malene_in_the_deck(true, RADIANT_AMOUNT);
        }

        #[test]
        fn r7782002_with_malene_in_the_graveyard_enemy_units_cost_2_more_next_turn() {
            with_malene_in_the_graveyard_enemy_units_cost_more(true, RADIANT_AMOUNT);
        }
    }
}
