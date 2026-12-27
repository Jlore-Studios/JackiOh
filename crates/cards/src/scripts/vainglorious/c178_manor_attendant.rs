//! SPEC §8.16 VG #178 Manor Attendant (R5865100, R7758000, R9652001, R9686005; §6.3, R455, R7782002, R8394000, R767000).
//! Disciple of #177 Malene (`disciple_cry`). Death: a price rule on her for the rest of the game
//! (`add_cost_rule`, R9686005), so she costs less wherever she is. `script_before_9686` prices the Malenes in
//! hand (R766) and, with one in the graveyard, taxes the opponent's Units (R9652004, R458).

use jackioh_engine::prelude::*;
use jackioh_engine::query::zone_cards;
use jackioh_engine::zones::OffFieldZone;

use crate::disciples::disciple_cry;

pub const ID: &str = "vainglorious-178";

const MALENE: &str = "vainglorious-177";

/// R9652004: each half reads its own pile, so both may apply.
fn death_before_9686(ctx: &mut EffectContext<'_>) -> Vec<Effect> {
    let malenes = |zone| -> Vec<CardInstance> {
        zone_cards(ctx.state, ctx.controller, zone)
            .iter()
            .filter(|card| identity_of(&card.def_id) == MALENE)
            .cloned()
            .collect()
    };
    let mut effects: Vec<Effect> = malenes(OffFieldZone::Hand)
        .into_iter()
        .map(|card| {
            set_cost_mod(json_as(json!({
                "target": { "of": "instance", "instanceId": card.id },
                "amount": -param(&*ctx, "discount"),
            })))
        })
        .collect();
    if !malenes(OffFieldZone::Graveyard).is_empty() {
        effects.push(add_cost_rule(json_as(json!({
            "player": "enemy",
            "rule": { "types": ["Unit"], "amount": param(&*ctx, "tax") },
            "lasts": "theirNextTurn",
        }))));
    }
    effects
}

fn death(ctx: &mut EffectContext<'_>) -> Vec<Effect> {
    vec![add_cost_rule(json_as(json!({
        "rule": { "defId": MALENE, "amount": -param(&*ctx, "discount") },
        "lasts": "never",
    })))]
}

fn face(radiant: bool, death: fn(&mut EffectContext<'_>) -> Vec<Effect>) -> Script {
    Script {
        cry: Some(disciple_cry(MALENE, radiant, |_, _| vec![])),
        death: Some(hook(death)),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: face(false, death),
        radiant: face(true, death),
    }
}

/// R767000.
pub fn script_before_9686() -> CardScripts {
    CardScripts {
        base: face(false, death_before_9686),
        radiant: face(true, death_before_9686),
    }
}

#[cfg(test)]
mod tests {
    use crate::testing::*;

    use super::{ID, MALENE, script_before_9686};

    const KILL: &str = "core-016"; // Hit Job: the removal
    const UNIT: &str = "stand-in (3) 2/2";
    const OFF: i32 = 1;
    const RADIANT_OFF: i32 = 2;

    fn board(radiant: bool, library: Value, graveyard: Value) -> Scenario {
        scenario(json!({
            "p1": { "hand": [{ "def": ID, "radiant": radiant }, KILL], "mana": 10, "library": library, "graveyard": graveyard },
            "p2": { "hand": [UNIT, MALENE], "library": filler(4) },
        }))
    }

    fn cost_of(s: &Scenario, card: &CardInstance) -> i32 {
        // R65: a discount prices a play, so a card in the deck is priced as one.
        let as_play = jackioh_engine::mana::CostOptions { as_play: Some(true) };
        jackioh_engine::mana::effective_cost(s.state(), s.card(&card.id), as_play)
    }

    fn held(s: &Scenario, player: PlayerId, def_id: &str) -> CardInstance {
        s.hand(player).into_iter().find(|card| card.def_id == def_id).expect("in hand")
    }

    fn kill_the_attendant(s: &mut Scenario) {
        let attendant = s.unit_at(P1, 1);
        s.play(KILL, pick::targets(pick::instance(&attendant)));
    }

    fn malene_in(s: &Scenario, pile: &str) -> CardInstance {
        s.pile(P1, pile).into_iter().find(|card| card.def_id == MALENE).expect("a Malene there")
    }

    /// R9686005: she costs less in hand, deck and graveyard, for good, and the opponent's never.
    fn its_death_lowers_malene_wherever_she_is(radiant: bool, off: i32) {
        let mut s = board(radiant, json!([MALENE, FILLER, FILLER, FILLER]), json!([MALENE]));
        s.play(ID, json!({}));
        let added = held(&s, P1, MALENE);
        assert_eq!(added.radiant, radiant, "its Cry adds her");
        let hers = [added.clone(), malene_in(&s, "library"), malene_in(&s, "graveyard")];
        let theirs = held(&s, P2, MALENE);
        let before: Vec<i32> = hers.iter().map(|card| cost_of(&s, card)).collect();
        let their_price = cost_of(&s, &theirs);
        kill_the_attendant(&mut s);
        for turns in 0..3 {
            for (card, printed) in hers.iter().zip(&before) {
                assert_eq!(cost_of(&s, card), printed - off, "after {turns} turns");
            }
            assert_eq!(cost_of(&s, &theirs), their_price, "not the opponent's Malene");
            assert_eq!(cost_of(&s, &held(&s, P2, UNIT)), 3, "no surcharge on enemy Units");
            s.end_turn();
        }
    }

    /// The faces as #9652 left them (R767000).
    fn before_9686<T>(run: impl FnOnce() -> T) -> T {
        crate::under_kept_as(
            ID,
            script_before_9686(),
            |def| {
                def.params = Some(json_as(json!([
                    { "key": "discount", "base": OFF, "radiant": RADIANT_OFF, "better": "up", "step": 1, "min": 1 },
                    { "key": "tax", "base": OFF, "radiant": RADIANT_OFF, "better": "up", "step": 1, "min": 1 },
                ])));
            },
            run,
        )
    }

    #[test]
    fn r9652004_an_older_games_death_lowers_malene_in_hand_and_taxes_with_one_in_the_graveyard() {
        for (radiant, by) in [(false, OFF), (true, RADIANT_OFF)] {
            before_9686(|| {
                let mut s = board(radiant, json!([MALENE, FILLER, FILLER, FILLER]), json!([MALENE]));
                s.play(ID, json!({}));
                let added = held(&s, P1, MALENE);
                let in_deck = malene_in(&s, "library");
                let (hand_price, deck_price) = (cost_of(&s, &added), cost_of(&s, &in_deck));
                kill_the_attendant(&mut s);
                assert_eq!(cost_of(&s, &added), hand_price - by);
                assert_eq!(cost_of(&s, &in_deck), deck_price, "the one in the deck keeps her price");
                s.end_turn();
                assert_eq!(cost_of(&s, &held(&s, P2, UNIT)), 3 + by, "during the opponent's next turn");
                s.end_turn();
                s.end_turn();
                assert_eq!(cost_of(&s, &held(&s, P2, UNIT)), 3, "only that turn");
            });
        }
    }

    mod base {
        use super::*;

        #[test]
        fn r8394000_its_view_always_marks_its_death() {
            let mut s = board(false, json!(filler(4)), json!([MALENE]));
            s.play(ID, json!({}));
            let view = view_for(s.state(), P2);
            assert_eq!(view.opponent.units[0].as_ref().expect("the Attendant in lane 1").has_death, Some(true));
        }

        #[test]
        fn r9652001_a_malene_in_the_deck_stays_there() {
            let mut s = board(false, json!([MALENE, FILLER, FILLER]), json!([]));
            s.play(ID, json!({}));
            assert_eq!(s.pile(P1, "library").iter().filter(|card| card.def_id == MALENE).count(), 1);
        }

        #[test]
        fn r9686005_its_death_lowers_malene_by_1_wherever_she_is() {
            its_death_lowers_malene_wherever_she_is(false, OFF);
        }

        #[test]
        fn r9686005_two_deaths_add_up_and_reach_a_malene_that_comes_later() {
            let mut s = scenario(json!({
                "p1": { "field": [ID, ID], "hand": [KILL, KILL, ID], "mana": 10, "library": filler(4) },
                "p2": { "hand": [FILLER], "library": filler(4) },
            }));
            for lane in 1..=2 {
                let attendant = s.unit_at(P1, lane);
                let kill = held(&s, P1, KILL);
                s.play(kill.id.as_str(), pick::targets(pick::instance(&attendant)));
            }
            let mine = held(&s, P1, ID);
            s.play(mine.id.as_str(), json!({}));
            let malene = held(&s, P1, MALENE);
            let printed = query_cost(&crate::card_def(MALENE));
            assert_eq!(cost_of(&s, &malene), (printed - 2 * OFF).max(0));
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn r9686005_its_death_lowers_malene_by_2_wherever_she_is() {
            its_death_lowers_malene_wherever_she_is(true, RADIANT_OFF);
        }
    }
}
