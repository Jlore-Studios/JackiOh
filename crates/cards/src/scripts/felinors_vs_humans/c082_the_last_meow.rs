//! SPEC §8.14 FvH #82 The Last Meow (R1, R63, R1136000, R1837000, R3539002, R5238009, R5260000, R5482000, R767000).
//! Terminus is a family tag (R1837000). In order: `exile_hand` and `exile_board` of its caster (R3539002);
//! `fill_board` with M #94, every unit zone, a Locked one included (R1136000), Radiant on Radiant, no Cry
//! (R1); then `watch_deaths` on Felinor (R5238009), run after each Felinor death's state check, so a dying
//! Shrinking Felinor's own Death has summoned its smaller self first. R5260000: when the dead card was a
//! Shrinking Felinor its caster controlled as it died and the caster then controls none, the caster loses
//! (`win_game` for the opponent); a body lost another way (bounce, steal, exile) loses nothing. R5482000:
//! a cost hook adds `surcharge` per Felinor (`tags_of`) in its owner's deck, and on the base face hand,
//! wherever it is played from, as C+ #64's discount is read (R63, R65). R5720001: a deck card counts as its
//! owner knows it (`known_as`, R311, R312), so the cost shows nothing of the deck its owner cannot see.
//! Kept (R767000): `script_before_5482` had no surcharge; `script_kept_5720` read every deck card as it is.

use jackioh_engine::prelude::*;

pub const ID: &str = "felinorsvshumans-082";

const SHRINKING_FELINOR: &str = "meditative-094";

const ONE_DIED: &str = "oneDied";
/// R169: the watch's badge.
const WATCH_LABEL: &str = "When the last Shrinking Felinor dies, you lose the game";

/// R5260000: after a Felinor's death, whether it was the holder's last Shrinking Felinor.
fn the_last_one_died(ctx: &mut EffectContext<'_>) -> Vec<Effect> {
    let holder = ctx.data.get(DEATH_WATCH_HOLDER_KEY).and_then(Value::as_str);
    if holder != Some(ctx.controller.as_str()) {
        return vec![];
    }
    let dead = ctx
        .data
        .get("instanceId")
        .and_then(Value::as_str)
        .and_then(|id| find_instance(ctx.state, id));
    if !dead.is_some_and(|card| card.def_id == SHRINKING_FELINOR) {
        return vec![];
    }
    if units_on_field_of(ctx.state, ctx.controller).iter().any(|unit| unit.def_id == SHRINKING_FELINOR) {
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

fn last_meow(radiant: bool, known: bool) -> Script {
    Script {
        // R5482000: the base face counts the hand and the deck, the Radiant face the deck alone.
        cost: Some(meow_cost(!radiant, known)),
        ..meow_before_5482(radiant)
    }
}

/// The Meow's text before #5482.
fn meow_before_5482(radiant: bool) -> Script {
    Script {
        cry: Some(hook(move |_ctx| {
            vec![
                exile_hand(json_as(json!({}))),
                exile_board(json_as(json!({}))),
                fill_board(json_as(json!({ "defId": SHRINKING_FELINOR, "radiant": radiant }))),
                watch_deaths(WatchDeathsArgs {
                    tag: Tag::Felinor,
                    step: ONE_DIED.to_string(),
                    label: WATCH_LABEL.to_string(),
                    hook: None,
                    data: None,
                }),
            ]
        })),
        resume: IndexMap::from([(ONE_DIED, hook(the_last_one_died))]),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: last_meow(false, true),
        radiant: last_meow(true, true),
    }
}

/// R767000, R5720001: before #5720 every deck card counted as it is, seen by its owner or not.
pub fn script_kept_5720() -> CardScripts {
    CardScripts {
        base: last_meow(false, false),
        radiant: last_meow(true, false),
    }
}

/// R767000: the Meow cost its printed (4) anywhere before #5482; `KEPT_SCRIPTS` folds those replays under it.
pub fn script_before_5482() -> CardScripts {
    CardScripts {
        base: meow_before_5482(false),
        radiant: meow_before_5482(true),
    }
}

#[cfg(test)]
mod tests {
    use super::{ID, SHRINKING_FELINOR, script_kept_5720};
    use jackioh_engine::testkit::*;

    use crate::{def_ids, filler, scenario, weapon_board};

    const P1: PlayerId = PlayerId::P1;

    const PLAGUE_NUKE: &str = "classic-043"; // Plague Nuke
    const UNIT: &str = "stand-in (1) 1/1";
    const FIELD: &str = "stand-in (1) Field Spell";
    const SPARE: &str = "stand-in (9) Spell";
    /// R5482000: a Felinor, for the surcharge to count.
    const FELINOR: &str = "core-t-felinor"; // Felinor Token

    fn meowed(radiant: bool, p2_hand: Value) -> Scenario {
        let mut s = weapon_board(
            "fvh082",
            json!({
                "hand": [{ "def": ID, "radiant": radiant }, SPARE, SPARE],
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
        (1..=5).map(|lane| s.unit(P1, lane).map(|card| (card.def_id, card.radiant))).collect()
    }

    fn filled(radiant: bool) -> Vec<Option<(String, bool)>> {
        vec![Some((SHRINKING_FELINOR.to_string(), radiant)); 5]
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

    mod base {
        use super::*;

        #[test]
        fn r3539002_exiles_your_hand_and_board_and_fills_your_board_with_shrinking_felinors() {
            exiles_your_hand_and_board(false);
        }

        #[test]
        fn r5260000_a_shrinking_felinor_whose_death_summons_its_smaller_self_loses_nothing() {
            let mut s = meowed(false, json!([PLAGUE_NUKE]));
            s.end_turn();
            s.play(PLAGUE_NUKE, json!({}));
            assert!(s.state().result.is_none());
            assert_eq!(board(&s), filled(false));
            for lane in 1..=5 {
                s.expect_stats(s.unit_at(P1, lane), json!({ "attack": 6, "health": 6 }));
            }
        }

        #[test]
        fn r5260000_you_lose_once_the_last_shrinking_felinor_dies() {
            let mut s = meowed(false, json!([PLAGUE_NUKE, PLAGUE_NUKE, PLAGUE_NUKE]));
            s.end_turn();
            // 9/9s to 6/6s, then 6/6s to 3/3s: each death summons the next, so the game goes on.
            nuke_and_pass(&mut s);
            nuke_and_pass(&mut s);
            assert!(s.state().result.is_none());
            assert_eq!(board(&s), filled(false));
            // The 3/3s summon nothing: the last one's death loses p1 the game.
            s.play(PLAGUE_NUKE, json!({}));
            let result = must(s.state().result, "the game is over");
            assert_eq!(result.winner, Winner::P2);
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn r3539002_fills_your_board_with_radiant_shrinking_felinors() {
            exiles_your_hand_and_board(true);
        }

        #[test]
        fn r5260000_the_radiant_felinors_shrink_and_the_game_goes_on() {
            let mut s = meowed(true, json!([PLAGUE_NUKE]));
            s.end_turn();
            s.play(PLAGUE_NUKE, json!({}));
            assert!(s.state().result.is_none());
            for lane in 1..=5 {
                assert_eq!(s.unit_at(P1, lane).def_id, SHRINKING_FELINOR);
            }
        }
    }

    /// R5482000: p1 holds the Meow, two Felinors and a non-Felinor; its deck three Felinors and two others.
    fn among_felinors(radiant: bool) -> Scenario {
        scenario(json!({
            "p1": {
                "hand": [{ "def": ID, "radiant": radiant }, FELINOR, FELINOR, SPARE],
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
            assert_eq!(meow_cost(&among_felinors(false)), 4 + 2 + 3);
        }

        #[test]
        fn r5482000_the_radiant_meow_costs_1_more_for_each_felinor_in_your_deck_alone() {
            assert_eq!(meow_cost(&among_felinors(true)), 4 + 3);
        }

        #[test]
        fn r5482000_with_no_felinor_in_hand_or_deck_the_meow_costs_its_printed_4() {
            for radiant in [false, true] {
                let s = scenario(json!({
                    "p1": { "hand": [{ "def": ID, "radiant": radiant }, SPARE], "library": filler(3) },
                }));
                assert_eq!(meow_cost(&s), 4, "radiant {radiant}");
            }
        }

        #[test]
        fn r5482000_a_meow_dearer_than_your_mana_cannot_be_played() {
            let mut s = among_felinors(false);
            s.state_mut().players[P1].mana.current = 8;
            assert!(!s.can_play(ID), "9 mana asked, 8 held");
            s.state_mut().players[P1].mana.current = 9;
            assert!(s.can_play(ID), "9 mana asked, 9 held");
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
            assert_eq!(meow_cost(&one_felinor_unseen(false)), 4 + 2 + 2);
            assert_eq!(meow_cost(&one_felinor_unseen(true)), 4 + 2);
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
            changed.known_as = Some(jackioh_engine::state::KnownAs { def_id: "core-005".to_string(), radiant: false });
            assert_eq!(meow_cost(&s), 4 + 2);
        }

        /// R767000: the script kept for #5720 counts every deck Felinor, seen or not.
        #[test]
        fn r767000_the_script_kept_for_5720_counts_an_unseen_deck_felinor() {
            crate::under_kept(ID, script_kept_5720(), || {
                assert_eq!(meow_cost(&one_felinor_unseen(false)), 4 + 2 + 3);
            });
        }
    }
}
