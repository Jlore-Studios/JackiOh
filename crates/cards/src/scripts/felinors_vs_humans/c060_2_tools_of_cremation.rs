//! SPEC §8.14 FvH #60.2 Tools of Cremation (R5237005, R4154202, R60, R129, R386, R70, R5700013, R3596001,
//! R767000).
//! FvH #60.1's `cardPlayed` trigger with `played_leftmost` (FV2 #60.2): a play whose card left the hand
//! from its left end, the one card of a one-card hand included; a cast or a play from no hand never counts
//! (R70). Then `cards` (R386) different graveyard cards lacking Flashback and never spent one, drawn at random as the trigger
//! resolves (R60), each `gain_keyword_for_good` Flashback, kept in every zone so its graveyard play is
//! offered (R4154202, Classic #37's shape), then one `upgrade` (R3569001). Fewer such cards: all, no draw;
//! none: nothing (R129).

use jackioh_engine::prelude::*;

pub const ID: &str = "felinorsvshumans-060-2";

fn you_played_the_leftmost(ctx: &mut EffectContext<'_>, event: &GameEvent) -> bool {
    matches!(event, GameEvent::CardPlayed { player, .. } if *player == ctx.controller)
        && played_leftmost(event)
}

/// R4154202, R60, R129: `cards` different graveyard cards of the controller's that lack Flashback, drawn
/// as the effect applies; all of them, with no draw, when they are no more than that.
fn flashback_picks(c: &mut EffectContext<'_>) -> Vec<String> {
    let count = param(&*c, "cards").max(0) as usize;
    let candidates: Vec<CardInstance> = zone_cards(&*c.state, c.controller, OffFieldZone::Graveyard)
        .into_iter()
        .filter(|card| card.flashback_spent != Some(true) && !has_flashback(&*c.state, card))
        .collect();
    if candidates.len() <= count {
        return candidates.into_iter().map(|card| card.id).collect();
    }
    c.sink.rng.shuffle(&candidates).into_iter().take(count).map(|card| card.id).collect()
}

fn flashback(instance_id: &str) -> Effect {
    gain_keyword_for_good(json_as(json!({
        "keyword": { "kind": "Flashback" },
        "instanceId": instance_id,
    })))
}

fn cremation(buff: bool) -> Script {
    Script {
        triggers: vec![
            TriggerDef::new("tools-of-cremation", &[GameEventType::CardPlayed], move |_ctx, _event| {
                vec![for_each_card(ForEachCardArgs {
                    cards: Arc::new(flashback_picks),
                    each: Arc::new(move |instance_id: &str| {
                        if !buff {
                            return flashback(instance_id);
                        }
                        let id = instance_id.to_string();
                        jackioh_engine::lazy_part("flashbackThenBuff", move |_ctx, _memo| EffectPart {
                            effects: vec![flashback(&id), upgrade(json_as(json!({ "instanceId": id })))],
                            memo: None,
                        })
                    }),
                })]
            })
            .with_when(you_played_the_leftmost),
        ],
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    // Same script on both faces: the number is catalog data.
    let base = cremation(true);
    CardScripts {
        radiant: base.clone(),
        base,
    }
}

pub fn script_before_5700() -> CardScripts {
    let base = cremation(false);
    CardScripts { radiant: base.clone(), base }
}

// FvH #60.2 Tools of Cremation — SPEC §8.14 row 60.2 (R5237005, R4154202, R60, R129, R386).
#[cfg(test)]
mod tests {
    use super::{ID, script_before_5700};
    use crate::testing::*;

    const CARDS: usize = 1;
    const RADIANT_CARDS: usize = 3;

    /// A Unit to play from the hand: it stays on the field, so the graveyard holds only what the test
    /// put there.
    const UNIT: &str = "stand-in (0) 1/1";
    const DEAD: &str = "stand-in (1) Spell";
    const DEAD_UNIT: &str = "stand-in (1) 2/2";

    fn tools_out(radiant: bool, hand: usize, graveyard: usize) -> Scenario {
        board(radiant, hand, vec![DEAD; graveyard])
    }

    fn board(radiant: bool, hand: usize, graveyard: Vec<&str>) -> Scenario {
        weapon_board(
            "fvh060-2",
            json!({
                "backrow": [{ "def": ID, "radiant": radiant }],
                "hand": vec![UNIT; hand],
                "graveyard": graveyard,
                "library": filler(4),
                "mana": 10,
            }),
            json!({}),
        )
    }

    fn with_flashback(s: &Scenario) -> usize {
        s.pile(P1, "graveyard").iter().filter(|card| has_flashback(s.state(), card)).count()
    }

    fn play_at(s: &mut Scenario, index: usize) {
        let card = s.hand(P1)[index].clone();
        s.play(card, json!({}));
    }

    fn given_and_buffed(radiant: bool) -> (Vec<String>, Vec<String>) {
        let mut s = board(radiant, 3, vec![DEAD_UNIT; 5]);
        play_at(&mut s, 0);
        let mut given: Vec<String> = s
            .pile(P1, "graveyard")
            .iter()
            .filter(|card| has_flashback(s.state(), card))
            .map(|card| card.id.clone())
            .collect();
        let mut buffed: Vec<String> = collect_events!(s.last_events(), GameEvent::Upgraded { instance_id, .. } => instance_id.clone());
        given.sort();
        buffed.sort();
        (given, buffed)
    }

    /// Spirit Lash: a graveyard card printing Flashback already.
    const LASH: &str = "meditativeplus-005";

    /// R4154202: beside a card printing Flashback, the leftmost play gives it to the one Unit lacking it, and
    /// only that one is buffed.
    fn a_card_holding_flashback_is_passed_by(radiant: bool) {
        let mut s = board(radiant, 2, vec![LASH, LASH, LASH, DEAD_UNIT, LASH, LASH]);
        let dead = must(
            s.pile(P1, "graveyard")
                .into_iter()
                .find(|card| card.def_id == DEAD_UNIT),
            "the Unit",
        )
        .id;
        play_at(&mut s, 0);
        assert!(has_flashback(s.state(), s.card(&dead)), "radiant {radiant}");
        let buffed: Vec<String> =
            collect_events!(s.last_events(), GameEvent::Upgraded { instance_id, .. } => instance_id.clone());
        assert_eq!(buffed, [dead], "radiant {radiant}: only the one that lacked it");
    }

    #[test]
    fn r4154202_a_card_already_holding_flashback_is_passed_by() {
        a_card_holding_flashback_is_passed_by(false);
        a_card_holding_flashback_is_passed_by(true);
    }

    #[test]
    fn a_card_that_spent_its_flashback_is_passed_by() {
        let mut s = board(true, 2, vec![LASH, DEAD_UNIT]);
        let graveyard = &mut s.state_mut().players[P1].graveyard;
        let spent = must(graveyard.iter_mut().find(|card| card.def_id == LASH), "the Lash");
        spent.flashback_spent = Some(true);
        let dead = must(s.pile(P1, "graveyard").into_iter().find(|card| card.def_id == DEAD_UNIT), "the Unit").id;
        play_at(&mut s, 0);
        let granted: Vec<String> = collect_events!(
            s.last_events(),
            GameEvent::KeywordGranted { instance_id, .. } => instance_id.clone()
        );
        assert_eq!(granted, [dead]);
    }

    /// R70: p1's turn draws Hinder, which casts itself on draw from no hand place.
    fn a_cast_never_counts(radiant: bool) {
        let mut s = weapon_board(
            "fvh060-2-cast",
            json!({
                "backrow": [{ "def": ID, "radiant": radiant }],
                "hand": [UNIT],
                "graveyard": [DEAD, DEAD],
                "library": [HINDER, FILLER, FILLER, FILLER],
            }),
            json!({ "hand": [UNIT, FILLER], "library": filler(4) }),
        );
        next_turn_of(&mut s, P1);
        s.expect_in_zone(HINDER, "graveyard");
        assert_eq!(with_flashback(&s), 0, "radiant {radiant}");
    }

    #[test]
    fn r70_a_card_cast_on_draw_never_counts() {
        a_cast_never_counts(false);
        a_cast_never_counts(true);
    }

    #[test]
    fn r5700013_each_card_given_flashback_is_buffed_once() {
        for (radiant, count) in [(false, CARDS), (true, RADIANT_CARDS)] {
            let (given, buffed) = given_and_buffed(radiant);
            assert_eq!(given.len(), count, "radiant {radiant}");
            assert_eq!(buffed, given, "radiant {radiant}");
        }
    }

    #[test]
    fn r5700013_r767000_before_5700_it_buffed_nothing() {
        crate::under_kept(ID, script_before_5700(), || {
            let (given, buffed) = given_and_buffed(true);
            assert_eq!((given.len(), buffed.len()), (RADIANT_CARDS, 0));
        });
    }

    mod base {
        use super::*;

        #[test]
        fn r5237005_playing_the_leftmost_card_gives_1_random_graveyard_card_flashback() {
            let mut s = tools_out(false, 3, 4);
            play_at(&mut s, 0);
            assert_eq!(with_flashback(&s), CARDS);
        }

        #[test]
        fn r5237005_playing_the_rightmost_card_of_several_gives_nothing() {
            let mut s = tools_out(false, 3, 4);
            play_at(&mut s, 2);
            assert_eq!(with_flashback(&s), 0);
        }

        #[test]
        fn r5237005_the_one_card_of_a_one_card_hand_is_the_leftmost() {
            let mut s = tools_out(false, 1, 2);
            play_at(&mut s, 0);
            assert_eq!(with_flashback(&s), CARDS);
        }

        #[test]
        fn r4154202_the_flashback_offers_the_card_from_the_graveyard() {
            let mut s = tools_out(false, 2, 1);
            play_at(&mut s, 0);
            let dead = must(s.pile(P1, "graveyard").first().cloned(), "the graveyard card");
            assert!(has_flashback(s.state(), &dead));
            assert!(s.can_play(&dead));
        }

        #[test]
        fn r129_an_empty_graveyard_gives_nothing() {
            let mut s = tools_out(false, 2, 0);
            play_at(&mut s, 0);
            assert_eq!(with_flashback(&s), 0);
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn r60_playing_the_leftmost_card_gives_3_different_random_graveyard_cards_flashback() {
            let mut s = tools_out(true, 3, 5);
            play_at(&mut s, 0);
            assert_eq!(with_flashback(&s), RADIANT_CARDS);
        }

        #[test]
        fn r129_with_fewer_cards_lacking_flashback_every_one_gains_it() {
            let mut s = tools_out(true, 3, 2);
            play_at(&mut s, 0);
            for card in nonempty(s.pile(P1, "graveyard"), "p1's graveyard cards") {
                assert!(has_flashback(s.state(), &card));
            }
        }

        #[test]
        fn r4154202_the_flashback_offers_the_card_from_the_graveyard() {
            let mut s = tools_out(true, 2, 1);
            play_at(&mut s, 0);
            let dead = must(s.pile(P1, "graveyard").first().cloned(), "the graveyard card");
            assert!(has_flashback(s.state(), &dead));
            assert!(s.can_play(&dead));
        }

        #[test]
        fn r5237005_playing_a_middle_card_gives_nothing() {
            let mut s = tools_out(true, 3, 5);
            play_at(&mut s, 1);
            assert_eq!(with_flashback(&s), 0);
        }
    }
}
