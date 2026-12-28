//! SPEC §8.14 FvH #82 The Last Meow (R1, R63, R1136000, R1837000, R3539002, R5238009, R5260000, R5482000, R767000,
//! R5888002, R5720001, R5382000, R6510008, R9455000, R9652009,
//! R9988001).
//! Terminus is a family tag (R1837000). In order: `exile_hand` and `exile_board` of its caster (R3539002);
//! `fill_board` with FvH #82.1, every unit zone, a Locked one included (R1136000), Radiant on Radiant, no Cry
//! (R1); then `watch_deaths` on Felinor (R5238009), run after each Felinor death's state check, so a dying
//! Shrinking Felinor's own Death has summoned its smaller self first. R5260000: when the dead card was a
//! Shrinking Felinor its caster controlled as it died and the caster then controls none, the caster loses
//! (`win_game` for the opponent); a body lost another way (bounce, steal, exile) loses nothing. R5482000:
//! a cost hook adds `surcharge` per Felinor (`tags_of`) in its owner's deck, and on the base face hand,
//! wherever it is played from, as C+ #64's discount is read (R63, R65). `script_before_5482` is kept
//! (R767000): it had no surcharge. R5888002: the fill's Felinors are weakened, each with base stats of the
//! declared `felinor` (a stat override, as M #94's own summon has), so their Deaths shrink from there;
//! `script_before_5888` keeps the printed 9/9 and 18/18 bodies (R767000). R5720001: a deck card counts as its
//! owner knows it (`known_as`, R311, R312), so the cost shows nothing of the deck its owner cannot see;
//! `script_kept_5720` read every deck card as it is (R767000). R6510008: it fills with FvH #82.1, and the
//! last-one watch counts it and M #94 alike, by the definition the death names, as a dead token is nowhere;
//! `script_before_9117` looked the dead card up (R767000). R9652009: a Created Meow (`is_created`) pays no
//! `surcharge`; `script_before_9652` charged it. The loss's win names it on `gameOver` (R7053001).

use jackioh_engine::prelude::*;

pub const ID: &str = "felinorsvshumans-082";

const SHRINKING_FELINOR: &str = "meditative-094";
/// R6510008: FvH #82.1, the fill's token.
const WEAKENED: &str = super::c082_1_weakened_shrinking_felinor::ID;

/// A Shrinking Felinor of either definition: the fill's token or M #94 (R6510008).
fn shrinking(card: &CardInstance) -> bool {
    identity_of(&card.def_id) == SHRINKING_FELINOR || identity_of(&card.def_id) == WEAKENED
}

const ONE_DIED: &str = "oneDied";
/// R169: the watch's badge.
const WATCH_LABEL: &str = "When the last Shrinking Felinor dies, you lose the game";

/// R5260000: after a Felinor's death, whether it was the holder's last Shrinking Felinor. The death names it,
/// as a dead token is gone (R6510008); a kept script's watch asks for no name and looks it up (R767000).
fn the_last_one_died(ctx: &mut EffectContext<'_>) -> Vec<Effect> {
    let holder = ctx.data.get(DEATH_WATCH_HOLDER_KEY).and_then(Value::as_str);
    if holder != Some(ctx.controller.as_str()) {
        return vec![];
    }
    let dead = match ctx.data.get(DEATH_WATCH_DEF_KEY) {
        Some(named) => named == SHRINKING_FELINOR || named == WEAKENED,
        None => ctx
            .data
            .get("instanceId")
            .and_then(Value::as_str)
            .and_then(|id| find_instance(ctx.state, id))
            .is_some_and(shrinking),
    };
    if !dead {
        return vec![];
    }
    if units_on_field_of(ctx.state, ctx.controller)
        .iter()
        .any(|unit| shrinking(unit))
    {
        return vec![];
    }
    vec![win_game(json_as(json!({ "player": "enemy" })))]
}

/// R5482000: printed cost plus `surcharge` per Felinor in its owner's deck and, when `hand`, hand; a deck
/// card read as its owner knows it (`known`, R5720001) or, before #5720, as it is.
fn meow_cost(hand: bool, known: bool) -> CostHook {
    cost_hook(move |CostArgs { state, instance }| {
        // The printed cost of the version the game folds under (R767000).
        let printed = query_cost(def_of(Some(state), ID));
        let at = &instance.zone;
        let for_play = matches!(at, Zone::Hand { .. })
            || (matches!(at, Zone::Graveyard { .. }) && playable_from_graveyard(state, instance));
        if !for_play {
            return printed;
        }
        let surcharge = param(
            &HookArgs {
                state,
                self_: instance,
                radiant: instance.radiant,
            },
            "surcharge",
        );
        let owner = at.player();
        let is_felinor = |card: &CardInstance| tags_of(state, card).contains(&Tag::Felinor);
        let in_deck = zone_cards(state, owner, OffFieldZone::Library)
            .iter()
            .filter(|card| {
                if !known {
                    return is_felinor(card);
                }
                // R5720001: what its owner was shown of it (R311); never shown, it counts nothing (R312).
                card.known_as.as_ref().is_some_and(|shown| {
                    find_def(Some(state), &shown.def_id).is_some_and(|def| def.tags.contains(&Tag::Felinor))
                })
            })
            .count();
        let in_hand = if hand {
            zone_cards(state, owner, OffFieldZone::Hand)
                .iter()
                .filter(|card| is_felinor(card))
                .count()
        } else {
            0
        };
        printed + surcharge * (in_deck + in_hand) as i32
    })
}

fn last_meow(radiant: bool, known: bool, weakened: bool, token: bool, named: bool) -> Script {
    Script {
        // R5482000: the base face counts the hand and the deck, the Radiant face the deck alone.
        cost: Some(meow_cost(!radiant, known)),
        ..meow_cry(radiant, weakened, token, named)
    }
}

/// The Meow's Cry; `weakened` (R5888002) fills the board with Shrinking Felinors of the declared `felinor`
/// base stats, and without it (before #5888) with printed ones; `token`: FvH #82.1, and `named`: its watch
/// asks for the dead card's definition (R6510008).
fn meow_cry(radiant: bool, weakened: bool, token: bool, named: bool) -> Script {
    Script {
        cry: Some(hook(move |ctx| {
            let def_id = if token { WEAKENED } else { SHRINKING_FELINOR };
            let mut fill = json!({ "defId": def_id, "radiant": radiant });
            if weakened {
                let stats = param(&*ctx, "felinor");
                fill["statsOverride"] = json!({ "attack": stats, "health": stats });
            }
            vec![
                exile_hand(json_as(json!({}))),
                exile_board(json_as(json!({}))),
                fill_board(json_as(fill)),
                watch_deaths(WatchDeathsArgs {
                    tag: Tag::Felinor,
                    step: ONE_DIED.to_string(),
                    label: WATCH_LABEL.to_string(),
                    hook: None,
                    data: named.then(|| IndexMap::from([(DEATH_WATCH_DEF_KEY.to_string(), Value::Null)])),
                }),
            ]
        })),
        resume: IndexMap::from([(ONE_DIED, hook(the_last_one_died))]),
        ..Script::default()
    }
}

/// R9652009: `meow` at its printed cost while it is Created.
fn created_pays_no_surcharge(mut meow: Script) -> Script {
    let surcharged = meow.cost.take();
    meow.cost = Some(cost_hook(move |args: CostArgs<'_>| match &surcharged {
        Some(cost) if !is_created(args.instance) => cost(args),
        _ => query_cost(def_of(Some(args.state), ID)),
    }));
    meow
}

pub fn script() -> CardScripts {
    let CardScripts { base, radiant } = script_before_9652();
    CardScripts {
        base: created_pays_no_surcharge(base),
        radiant: created_pays_no_surcharge(radiant),
    }
}

/// R767000, R9652009: before #9652 a Created Meow paid the surcharge too.
pub fn script_before_9652() -> CardScripts {
    CardScripts {
        base: last_meow(false, true, true, true, true),
        radiant: last_meow(true, true, true, true, true),
    }
}

/// R767000, R6510008: before #9117 a dead token, which is nowhere, never counted as the last one.
pub fn script_before_9117() -> CardScripts {
    CardScripts {
        base: last_meow(false, true, true, true, false),
        radiant: last_meow(true, true, true, true, false),
    }
}

/// R767000, R6510008: as before #6510.
pub fn script_before_6510() -> CardScripts {
    CardScripts {
        base: last_meow(false, true, true, false, false),
        radiant: last_meow(true, true, true, false, false),
    }
}

/// R767000, R5720001: before #5720 every deck card counted as it is, seen by its owner or not.
pub fn script_kept_5720() -> CardScripts {
    CardScripts {
        base: last_meow(false, false, true, false, false),
        radiant: last_meow(true, false, true, false, false),
    }
}

/// R767000: before #5888 the fill's Shrinking Felinors had their printed stats (R5888002).
pub fn script_before_5888() -> CardScripts {
    CardScripts {
        base: last_meow(false, false, false, false, false),
        radiant: last_meow(true, false, false, false, false),
    }
}

/// R767000: the Meow cost its printed (4) anywhere before #5482; `KEPT_SCRIPTS` folds those replays under it.
pub fn script_before_5482() -> CardScripts {
    CardScripts {
        base: meow_cry(false, false, false, false),
        radiant: meow_cry(true, false, false, false),
    }
}

#[cfg(test)]
mod tests {
    use super::{ID, SHRINKING_FELINOR, WEAKENED, script_before_9652, script_kept_5720};
    use crate::testing::*;

    const PLAGUE_NUKE: &str = "classic-043";
    const HARMONY_SPIRIT: &str = "meditativeplus-021";
    const SILENCE: &str = "classicplus-009";
    const HIT_JOB: &str = "core-016";
    const MIND_CONTROL: &str = "core-049";
    const UNIT: &str = "stand-in (1) 1/1";
    const FIELD: &str = "stand-in (1) Field Spell";
    const SPARE: &str = "stand-in (9) Spell";
    /// R5482000: a Felinor, for the surcharge to count.
    const FELINOR: &str = "core-t-felinor";

    fn meowed(radiant: bool, p2_hand: Value) -> Scenario {
        let mut s = weapon_board(
            "fvh082",
            json!({
                "hand": [card_spec(ID, radiant), SPARE, SPARE],
                "field": [UNIT],
                "backrow": [FIELD],
                "library": filler(6),
                "mana": 10,
            }),
            json!({ "hand": p2_hand, "library": filler(6), "mana": 10 }),
        );
        s.play(ID, json!({}));
        s
    }

    fn board(s: &Scenario) -> Vec<Option<(String, bool)>> {
        (1..=5)
            .map(|lane| s.unit(P1, lane).map(|card| (card.def_id, card.radiant)))
            .collect()
    }

    /// R6510008: the fill.
    fn filled(radiant: bool) -> Vec<Option<(String, bool)>> {
        vec![Some((WEAKENED.to_string(), radiant)); 5]
    }

    /// What a fill's deaths leave: M #94s, the base face (R1).
    fn shrunk() -> Vec<Option<(String, bool)>> {
        vec![Some((SHRINKING_FELINOR.to_string(), false)); 5]
    }

    fn nuke_and_pass(s: &mut Scenario) {
        s.play(PLAGUE_NUKE, json!({}));
        s.end_turn().end_turn();
    }

    fn exiles_your_hand_and_board(radiant: bool) {
        let mut s = meowed(radiant, json!([]));
        assert!(s.hand(P1).is_empty());
        let mut exiled = def_ids(&s.pile(P1, "exile"));
        exiled.sort();
        let mut expected = vec![FIELD, SPARE, SPARE, UNIT];
        expected.sort_unstable();
        assert_eq!(exiled, expected);
        assert!(s.backrow(P1, 1).is_none());
        assert_eq!(board(&s), filled(radiant));
        s.expect_in_zone(ID, "graveyard");
    }

    /// R5888002: every Felinor of the fill stands at `stats`/`stats`.
    fn expect_fill_stats(s: &mut Scenario, stats: i32) {
        for lane in 1..=5 {
            s.expect_stats(s.unit_at(P1, lane), json!({ "attack": stats, "health": stats }));
        }
    }

    #[test]
    fn r5888002_the_kept_script_fills_with_the_printed_9_9s_and_18_18s() {
        for (radiant, stats) in [(false, 9), (true, 18)] {
            let mut s = crate::under_kept(ID, super::script_before_5888(), || meowed(radiant, json!([])));
            expect_fill_stats(&mut s, stats);
            assert_eq!(board(&s), vec![Some((SHRINKING_FELINOR.to_string(), radiant)); 5]);
        }
    }

    #[test]
    fn r767000_r6510008_the_script_kept_before_6510_fills_with_m_94_and_still_loses_on_the_last() {
        crate::under_kept(ID, super::script_before_6510(), || {
            let mut s = meowed(false, json!([PLAGUE_NUKE, PLAGUE_NUKE, PLAGUE_NUKE]));
            assert_eq!(board(&s), shrunk());
            expect_fill_stats(&mut s, 8);
            s.end_turn();
            nuke_and_pass(&mut s);
            nuke_and_pass(&mut s);
            assert!(s.state().result.is_none());
            s.play(PLAGUE_NUKE, json!({}));
            let result = must(s.state().result, "the game is over");
            assert_eq!(result.winner, Winner::P2);
        });
    }

    /// p2's turn, with the mana for its whole hand.
    fn turn_to_p2(s: &mut Scenario) {
        s.end_turn();
        s.state_mut().players[P2].mana.current = 10;
    }

    /// R6510008: p2's Harmony Spirit makes the fill 3/3s, too small to leave a body, then its nuke kills all.
    fn harmonized_then_nuked(radiant: bool) -> Scenario {
        let mut s = meowed(radiant, json!([HARMONY_SPIRIT, PLAGUE_NUKE]));
        turn_to_p2(&mut s);
        s.play(HARMONY_SPIRIT, json!({}));
        assert_eq!(board(&s), filled(radiant));
        expect_fill_stats(&mut s, 3);
        assert!(s.state().result.is_none());
        s.play(PLAGUE_NUKE, json!({}));
        assert_eq!(board(&s), vec![None; 5]);
        s
    }

    /// Takes p1's Units in `lanes` off the board with no death.
    fn clear(s: &mut Scenario, lanes: std::ops::RangeInclusive<usize>) {
        for lane in lanes {
            s.state_mut().players[P1].units[lane - 1] = None;
        }
    }

    #[test]
    fn r5260000_r6510008_you_lose_when_harmony_spirit_s_3_3_tokens_all_die() {
        for radiant in [false, true] {
            let s = harmonized_then_nuked(radiant);
            let result = must(s.state().result, "the game is over");
            assert_eq!(result.winner, Winner::P2, "radiant {radiant}");
            assert_eq!(result.reason, GameOverReason::WonByEffect);
        }
    }

    #[test]
    fn r767000_r6510008_the_script_kept_before_9117_plays_on_when_the_last_to_die_is_a_token() {
        for radiant in [false, true] {
            let s = crate::under_kept(ID, super::script_before_9117(), || harmonized_then_nuked(radiant));
            assert!(s.state().result.is_none(), "radiant {radiant}");
        }
    }

    #[test]
    fn r5260000_r6510008_you_lose_when_the_last_token_dies_silenced() {
        let mut s = meowed(false, json!([SILENCE, PLAGUE_NUKE]));
        clear(&mut s, 2..=5);
        s.end_turn();
        let last = s.unit_at(P1, 1);
        s.play(SILENCE, json!({ "targets": pick::id(&last.id) }));
        assert!(s.card(&last).vanilla);
        assert!(s.state().result.is_none());
        s.play(PLAGUE_NUKE, json!({}));
        assert_eq!(board(&s), vec![None; 5]);
        assert_eq!(must(s.state().result, "the game is over").winner, Winner::P2);
    }

    #[test]
    fn r5260000_r6510008_a_token_that_dies_while_another_shrinking_felinor_stands_loses_nothing() {
        let mut s = meowed(false, json!([SILENCE, HIT_JOB]));
        clear(&mut s, 3..=5);
        s.end_turn();
        let silenced = s.unit_at(P1, 1);
        s.play(SILENCE, json!({ "targets": pick::id(&silenced.id) }));
        s.play(HIT_JOB, json!({ "targets": pick::id(&silenced.id) }));
        assert!(s.unit(P1, 1).is_none(), "the silenced token left no body");
        assert_eq!(s.unit_at(P1, 2).def_id, WEAKENED);
        assert!(s.state().result.is_none());
    }

    #[test]
    fn r5260000_r6510008_a_stolen_token_that_dies_on_the_other_side_loses_its_caster_nothing() {
        let mut s = meowed(false, json!([MIND_CONTROL, SILENCE, HIT_JOB]));
        clear(&mut s, 2..=5);
        turn_to_p2(&mut s);
        let token = s.unit_at(P1, 1);
        s.play(MIND_CONTROL, json!({ "targets": pick::id(&token.id) }));
        assert_eq!(board(&s), vec![None; 5], "the caster has no Shrinking Felinor left");
        assert_eq!(s.unit_at(P2, 1).id, token.id);
        s.play(SILENCE, json!({ "targets": pick::id(&token.id) }));
        s.play(HIT_JOB, json!({ "targets": pick::id(&token.id) }));
        assert!(s.unit(P2, 1).is_none());
        assert!(s.state().result.is_none());
    }

    mod base {
        use super::*;

        #[test]
        fn r5888002_the_fill_is_weakened_to_8_8s() {
            expect_fill_stats(&mut meowed(false, json!([])), 8);
        }

        #[test]
        fn r3539002_r6510008_exiles_your_hand_and_board_and_fills_your_board_with_weakened_felinors() {
            exiles_your_hand_and_board(false);
        }

        #[test]
        fn r5260000_r6510008_a_weakened_felinor_whose_death_summons_a_smaller_m_94_loses_nothing() {
            let mut s = meowed(false, json!([PLAGUE_NUKE]));
            s.end_turn();
            s.play(PLAGUE_NUKE, json!({}));
            assert!(s.state().result.is_none());
            assert_eq!(board(&s), shrunk());
            // R5888002: 8/8s shrink to 5/5s.
            for lane in 1..=5 {
                s.expect_stats(s.unit_at(P1, lane), json!({ "attack": 5, "health": 5 }));
            }
        }

        #[test]
        fn r5260000_you_lose_once_the_last_shrinking_felinor_dies() {
            let mut s = meowed(false, json!([PLAGUE_NUKE, PLAGUE_NUKE, PLAGUE_NUKE]));
            s.end_turn();
            // 8/8s to 5/5s, then 5/5s to 2/2s (R5888002): each death summons the next, so the game goes on.
            nuke_and_pass(&mut s);
            nuke_and_pass(&mut s);
            assert!(s.state().result.is_none());
            assert_eq!(board(&s), shrunk());
            // The 2/2s summon nothing: the last one's death loses p1 the game.
            s.play(PLAGUE_NUKE, json!({}));
            let result = must(s.state().result, "the game is over");
            assert_eq!(result.winner, Winner::P2);
        }

        /// R7053001: the last `gameOver`'s `wonBy`.
        fn won_by(events: &[GameEvent]) -> Option<String> {
            events.iter().rev().find_map(|event| match event {
                GameEvent::GameOver { won_by, .. } => Some(won_by.clone()),
                _ => None,
            })?
        }

        #[test]
        fn r7053001_its_win_names_it() {
            let mut s = meowed(false, json!([PLAGUE_NUKE, PLAGUE_NUKE, PLAGUE_NUKE]));
            s.end_turn();
            nuke_and_pass(&mut s);
            nuke_and_pass(&mut s);
            assert!(s.state().result.is_none());
            s.play(PLAGUE_NUKE, json!({}));
            let result = must(s.state().result, "the game is over");
            assert_eq!(result.winner, Winner::P2);
            assert_eq!(result.reason, GameOverReason::WonByEffect);
            assert_eq!(won_by(s.events()).as_deref(), Some(ID), "the opponent's win names the Meow");
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn r5888002_the_radiant_fill_is_weakened_to_13_13s() {
            expect_fill_stats(&mut meowed(true, json!([])), 13);
        }

        #[test]
        fn r3539002_r6510008_fills_your_board_with_radiant_weakened_felinors() {
            exiles_your_hand_and_board(true);
        }

        #[test]
        fn r5260000_the_radiant_felinors_shrink_and_the_game_goes_on() {
            let mut s = meowed(true, json!([PLAGUE_NUKE]));
            s.end_turn();
            s.play(PLAGUE_NUKE, json!({}));
            assert!(s.state().result.is_none());
            // R5888002: 13/13s shrink to M #94's base 10/10s.
            for lane in 1..=5 {
                assert_eq!(s.unit_at(P1, lane).def_id, SHRINKING_FELINOR);
                s.expect_stats(s.unit_at(P1, lane), json!({ "attack": 10, "health": 10 }));
            }
        }

        #[test]
        fn r5260000_you_lose_once_the_last_of_the_radiant_fill_s_chain_dies() {
            let mut s = meowed(
                true,
                json!([PLAGUE_NUKE, PLAGUE_NUKE, PLAGUE_NUKE, PLAGUE_NUKE, PLAGUE_NUKE]),
            );
            s.end_turn();
            // 13/13s to 10/10s, 7/7s, 4/4s and 1/1s (R5888002): each death summons the next.
            for _ in 0..4 {
                nuke_and_pass(&mut s);
            }
            assert!(s.state().result.is_none());
            assert_eq!(board(&s), shrunk());
            // The 1/1s summon nothing: the last one's death loses p1 the game.
            s.play(PLAGUE_NUKE, json!({}));
            let result = must(s.state().result, "the game is over");
            assert_eq!(result.winner, Winner::P2);
        }
    }

    /// R5482000: p1 holds the Meow, two Felinors and a non-Felinor; its deck three Felinors and two others.
    fn among_felinors(radiant: bool) -> Scenario {
        scenario(json!({
            "p1": {
                "hand": [card_spec(ID, radiant), FELINOR, FELINOR, SPARE],
                "library": [FELINOR, SPARE, FELINOR, SPARE, FELINOR],
                "mana": 10,
            },
        }))
    }

    fn meow_cost(s: &Scenario) -> i32 {
        let card = s
            .hand(P1)
            .into_iter()
            .find(|held| held.def_id == ID)
            .unwrap_or_else(|| panic!("the Meow in p1's hand"));
        effective_cost(s.state(), &card, Default::default())
    }

    mod surcharge {
        use super::*;

        #[test]
        fn r5482000_the_base_meow_costs_1_more_for_each_felinor_in_your_hand_and_deck() {
            assert_eq!(meow_cost(&among_felinors(false)), 5 + 2 + 3);
        }

        #[test]
        fn r5482000_the_radiant_meow_costs_1_more_for_each_felinor_in_your_deck_alone() {
            assert_eq!(meow_cost(&among_felinors(true)), 5 + 3);
        }

        #[test]
        fn r5482000_with_no_felinor_in_hand_or_deck_the_meow_costs_its_printed_5() {
            for radiant in [false, true] {
                let s = scenario(json!({
                    "p1": { "hand": [card_spec(ID, radiant), SPARE], "library": filler(3) },
                }));
                assert_eq!(meow_cost(&s), 5, "radiant {radiant}");
            }
        }

        fn created_among_felinors(radiant: bool) -> Scenario {
            let mut s = among_felinors(radiant);
            let id = s.card(ID).id.clone();
            jackioh_engine::state::find_instance_mut(s.state_mut(), &id).expect("the Meow").created = Some(true);
            s
        }

        #[test]
        fn r9652009_a_created_meow_costs_its_printed_5_whatever_felinors_you_hold() {
            for radiant in [false, true] {
                assert_eq!(meow_cost(&created_among_felinors(radiant)), 5, "radiant {radiant}");
            }
        }

        #[test]
        fn r767000_r9652009_the_script_kept_before_9652_charges_a_created_meow() {
            crate::under_kept(ID, script_before_9652(), || {
                assert_eq!(meow_cost(&created_among_felinors(false)), 5 + 2 + 3);
            });
        }

        #[test]
        fn r5482000_a_meow_dearer_than_your_mana_cannot_be_played() {
            let mut s = among_felinors(false);
            s.state_mut().players[P1].mana.current = 9;
            assert!(!s.can_play(ID), "10 mana asked, 9 held");
            s.state_mut().players[P1].mana.current = 10;
            assert!(s.can_play(ID), "10 mana asked, 10 held");
        }

        /// p1's first deck Felinor never shown to it (R312, a dealt deck's or a stolen library's).
        fn one_felinor_unseen(radiant: bool) -> Scenario {
            let mut s = among_felinors(radiant);
            let unseen = s.state_mut().players[P1]
                .library
                .iter_mut()
                .find(|card| card.def_id == FELINOR)
                .expect("a deck Felinor");
            unseen.known_as = None;
            s
        }

        #[test]
        fn r5720001_a_deck_felinor_its_owner_was_never_shown_adds_nothing_on_either_face() {
            assert_eq!(meow_cost(&one_felinor_unseen(false)), 5 + 2 + 2);
            assert_eq!(meow_cost(&one_felinor_unseen(true)), 5 + 2);
        }

        #[test]
        fn r5720001_a_deck_card_counts_as_its_owner_was_shown_it() {
            let mut s = among_felinors(true);
            // A Felinor its owner was shown as a non-Felinor (a change inside the library, R311).
            let changed = s.state_mut().players[P1]
                .library
                .iter_mut()
                .find(|card| card.def_id == FELINOR)
                .expect("a deck Felinor");
            changed.known_as = Some(jackioh_engine::state::KnownAs {
                def_id: "core-005".to_string(),
                radiant: false,
            });
            assert_eq!(meow_cost(&s), 5 + 2);
        }

        /// R767000: the script kept for #5720 counts every deck Felinor, seen or not.
        #[test]
        fn r767000_the_script_kept_for_5720_counts_an_unseen_deck_felinor() {
            crate::under_kept(ID, script_kept_5720(), || {
                assert_eq!(meow_cost(&one_felinor_unseen(false)), 5 + 2 + 3);
            });
        }
    }

    #[test]
    fn r9455000_the_last_shrinking_felinor_dying_fused_loses_the_game() {
        for fused in [false, true] {
            let mut s = meowed(false, json!([SILENCE, HIT_JOB]));
            clear(&mut s, 2..=5);
            s.end_turn();
            let last = s.unit_at(P1, 1);
            if fused {
                s.fuse_in(&last, MENACE);
            }
            // Silenced, so its Death leaves no smaller one.
            s.play(SILENCE, json!({ "targets": pick::id(&last.id) }));
            assert!(s.state().result.is_none());
            s.play(HIT_JOB, json!({ "targets": pick::id(&last.id) }));
            let result = must(s.state().result, "the game is over");
            assert_eq!(result.winner, Winner::P2, "fused: {fused}");
        }
    }

    /// A Felinor a deck may hold.
    const DECK_FELINOR: &str = "core-043";

    /// An All Random game's log: p1, dealt a deck with the Meow and one Felinor, plays the Meow for its
    /// printed cost while the Felinor waits unseen in its deck, then concedes. `None`: `seed` deals no such turn.
    fn unseen_meow_game(seed: &str, decks: &(Vec<String>, Vec<String>)) -> Option<Vec<Action>> {
        let mut state = begin_game(&create_game(&CreateGameOptions {
            seed: seed.to_string(),
            decks: decks.clone(),
            dealt: Some(vec![P1, P2]),
            ..CreateGameOptions::default()
        }))
        .state;
        let mut log: Vec<Action> = Vec::new();
        for _ in 0..60 {
            let player = seat_to_act(&state)?;
            let holds = |cards: &[CardInstance], id: &str| cards.iter().any(|card| card.def_id == id);
            let side = &state.players[player];
            let legal = legal_actions(&state, player);
            let meow = legal
                .iter()
                .find(|body| {
                    matches!(body, ActionBody::Play { instance_id, .. }
                    if side.hand.iter().any(|card| card.id == *instance_id && card.def_id == ID))
                })
                .filter(|_| holds(&side.library, DECK_FELINOR))
                .cloned();
            let played = meow.is_some();
            let body = match meow {
                Some(play) => play,
                None if state.mulligan.is_some() => ActionBody::Mulligan {
                    keep: side.hand.iter().map(|card| card.id.clone()).collect(),
                },
                None => ActionBody::EndTurn,
            };
            for (body, last) in [(body, false), (ActionBody::Concede, true)] {
                if last && !played {
                    break;
                }
                let action = Action::new(body, player, format!("meow-{}", log.len()));
                let result = reduce(&state, &action);
                if result.error.is_some() {
                    return None;
                }
                log.push(action);
                state = result.state;
            }
            if played {
                return Some(log);
            }
        }
        None
    }

    /// `DECK_SIZE` cards for each seat: Core Units, and in p1's the Meow and the Felinor.
    fn meow_decks() -> (Vec<String>, Vec<String>) {
        let size = usize::try_from(DECK_SIZE).expect("a deck size");
        let units: Vec<String> = crate::CATALOG
            .values()
            .filter(|def| def.set == SetName::Core && def.type_ == CardType::Unit && !def.token)
            .filter(|def| !def.tags.contains(&Tag::Felinor))
            .map(|def| def.id.clone())
            .take(size)
            .collect();
        let mut p1 = vec![ID.to_string(), DECK_FELINOR.to_string()];
        p1.extend(units.iter().take(size - 2).cloned());
        (p1, units)
    }

    /// R9988001: the summary starts from the dealt seats, or its fold charges for the unseen Felinor,
    /// refuses the Meow and lists no play.
    #[test]
    fn r9988001_a_dealt_decks_meow_is_in_the_games_summary() {
        crate::register_all();
        let decks = meow_decks();
        let (seed, log) = (0..200)
            .map(|n| format!("r9988001-{n}"))
            .find_map(|seed| unseen_meow_game(&seed, &decks).map(|log| (seed, log)))
            .expect("some seed deals the turn");
        let args = FoldArgs {
            seed,
            decks,
            log,
            dealt: Some(vec![P1, P2]),
            ..FoldArgs::default()
        };
        assert_eq!(fold(&args).errors, vec![]);
        let summary = summarize_game(&args).expect("a finished game");
        assert_eq!(summary.seats.p1.played, [ID]);

        // PREMISE: a fold told of no dealt seat refuses the play.
        let built = FoldArgs { dealt: None, ..args };
        assert_eq!(fold(&built).errors.len(), 1);
    }
}
