//! FvH #73 Bloodforged Crusader (SPEC §8.14 row 73; R225, R640, R923, R1839000, R5237007, R5235000, R3563000,
//! R80, R1, R1859007, R9387000, R940, R5382008, R767000).
//! Quickdraw is the tag (R225, R640). The Cry, in the text's order: one `exile` per non-Human Unit (type
//! and tags as now, granted included, R923) on its controller's field and in hand, deck and graveyard,
//! read as the Cry runs (S #163's loop; a Dormant card is not reached, R1839000), passing by a Unit on the
//! field immune to tribal hate (R9387000, R940, R5382008; before #9387 it did not, R767000); then
//! `give_units_stats` with tags Human, a never-expiring player modifier on its Human Units on the field,
//! itself and later arrivals included, which outlasts the Crusader (R5237007); then
//! `shuffle_random_from_catalog` of `humans` non-token Human Units of the sets that ship (R5235000), no
//! repeat until the pool runs out (R3563000), turned away at the deck cap (R80).

use jackioh_engine::prelude::*;

pub const ID: &str = "felinorsvshumans-073";

const PILES: [OffFieldZone; 3] = [OffFieldZone::Hand, OffFieldZone::Library, OffFieldZone::Graveyard];

fn non_human_unit(state: &GameState, card: &CardInstance) -> bool {
    card_type_of(state, card) == CardType::Unit && !tags_of(state, card).contains(&Tag::Human)
}

/// `spares_immune` false is the script before #9387 (R767000).
pub(crate) fn crusade(radiant: bool, spares_immune: bool) -> Script {
    Script {
        cry: Some(hook(move |ctx| {
            let stats = param(ctx, "stats");
            let humans = param(ctx, "humans");
            let me = ctx.controller;
            let state: &GameState = &*ctx.state;
            let mut doomed: Vec<String> = active_units_of(state, me)
                .into_iter()
                .filter(|card| non_human_unit(state, card))
                .filter(|card| {
                    !(spares_immune && tribal_hate_cannot_reach(state, card, None, Some(&[Tag::Human])))
                })
                .map(|card| card.id.clone())
                .collect();
            for pile in PILES {
                doomed.extend(
                    zone_cards(state, me, pile)
                        .into_iter()
                        .filter(|card| non_human_unit(state, card))
                        .map(|card| card.id),
                );
            }
            let mut effects: Vec<Effect> = doomed
                .iter()
                .map(|id| {
                    exile(json_as(
                        json!({ "target": { "of": "instance", "instanceId": id } }),
                    ))
                })
                .collect();
            effects.push(give_units_stats(GiveUnitsStatsArgs {
                player: None,
                attack: stats,
                health: stats,
                tags: Some(vec![Tag::Human]),
                expiry: ModifierExpiry::Never,
            }));
            effects.push(shuffle_random_from_catalog(json_as(json!({
                "query": { "type": "Unit", "tags": ["Human"] },
                "count": humans,
                "radiant": radiant,
            }))));
            effects
        })),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: crusade(false, true),
        radiant: crusade(true, true),
    }
}

// FvH #73 Bloodforged Crusader — SPEC §8.14 row 73.
#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::*;

    const HUMAN: &str = "core-008";
    const OTHER: &str = "stand-in (1) 3/3";
    const SPELL: &str = "stand-in (0) Spell";
    const KILL: &str = "core-016";
    const CATTAIL: &str = "felinorsvshumans-088";
    const BLUE_EYES: &str = "meditative-025";

    fn crusade_game(radiant: bool) -> Scenario {
        scenario(json!({
            "p1": {
                "hand": [card_spec(ID, radiant), OTHER, HUMAN, SPELL, KILL, FILLER],
                "field": [OTHER, HUMAN],
                "library": [OTHER, HUMAN],
                "graveyard": [OTHER],
                "mana": 10,
            },
            "p2": { "hand": [OTHER, FILLER], "field": [OTHER, HUMAN] },
        }))
    }

    fn others_of_p1(s: &Scenario) -> Vec<String> {
        let mut out = vec![s.unit_at(P1, 1).id];
        for pile in ["hand", "library", "graveyard"] {
            out.extend(
                s.pile(P1, pile)
                    .into_iter()
                    .filter(|card| card.def_id == OTHER)
                    .map(|card| card.id),
            );
        }
        out
    }

    fn is_human_unit(s: &Scenario, card: &CardInstance) -> bool {
        crate::card_def(&card.def_id).type_ == CardType::Unit
            && tags_of(s.state(), card).contains(&Tag::Human)
    }

    /// R923: a non-Human granted the Human tag, on the field and in the hand, is no exile, and the one on
    /// the field has the +`stats`/+`stats`.
    fn a_granted_human_tag_counts(radiant: bool, stats: i32) {
        let mut s = crusade_game(radiant);
        let on_field = s.unit_at(P1, 1).id;
        let in_hand = must(
            s.hand(P1).into_iter().find(|card| card.def_id == OTHER),
            "the hand's 3/3",
        )
        .id;
        for id in [&on_field, &in_hand] {
            s.card_mut(id).granted_tags = Some(vec![Tag::Human]);
        }
        let before = s.stats(on_field.as_str());
        s.play(ID, json!({}));
        s.expect_in_zone(on_field.as_str(), "field");
        s.expect_in_zone(in_hand.as_str(), "hand");
        let after = s.stats(on_field.as_str());
        assert_eq!(
            (after.attack, after.max_health),
            (before.attack + stats, before.max_health + stats)
        );
    }

    #[test]
    fn r923_a_granted_human_tag_counts() {
        a_granted_human_tag_counts(false, 2);
        a_granted_human_tag_counts(true, 4);
    }

    #[test]
    fn r9387000_an_immune_unit_on_your_board_stays_and_the_other_non_humans_go() {
        for immune in [CATTAIL, BLUE_EYES] {
            for radiant in [false, true] {
                let mut s = scenario(json!({
                    "p1": {
                        "hand": [card_spec(ID, radiant), FILLER],
                        "field": [immune, OTHER],
                        "mana": 10,
                    },
                }));
                let spared = s.unit_at(P1, 1).id;
                let other = s.unit_at(P1, 2).id;
                s.play(ID, json!({}));
                s.expect_in_zone(spared.as_str(), "field");
                s.expect_in_zone(other.as_str(), "exile");
            }
        }
    }

    #[test]
    fn r9387000_a_cattail_in_hand_deck_or_graveyard_is_exiled() {
        for radiant in [false, true] {
            let mut s = scenario(json!({
                "p1": {
                    "hand": [card_spec(ID, radiant), CATTAIL, FILLER],
                    "library": [CATTAIL],
                    "graveyard": [CATTAIL],
                    "mana": 10,
                },
            }));
            let cattails: Vec<String> = ["hand", "library", "graveyard"]
                .into_iter()
                .flat_map(|pile| s.pile(P1, pile))
                .filter(|card| card.def_id == CATTAIL)
                .map(|card| card.id)
                .collect();
            assert_eq!(cattails.len(), 3);
            s.play(ID, json!({}));
            for id in &cattails {
                s.expect_in_zone(id.as_str(), "exile");
            }
        }
    }

    #[test]
    fn r9387000_a_vanilla_cattail_is_exiled() {
        let mut s = scenario(json!({
            "p1": { "hand": [ID, FILLER], "field": [CATTAIL], "mana": 10 },
        }));
        let cattail = s.unit_at(P1, 1).id;
        s.card_mut(cattail.as_str()).vanilla = true;
        s.play(ID, json!({}));
        s.expect_in_zone(cattail.as_str(), "exile");
    }

    #[test]
    fn r767000_the_kept_script_exiles_an_immune_unit() {
        let kept = crate::history::bloodforged_crusader_before_9387();
        crate::under_kept(ID, kept, || {
            for radiant in [false, true] {
                let mut s = scenario(json!({
                    "p1": { "hand": [card_spec(ID, radiant), FILLER], "field": [CATTAIL], "mana": 10 },
                }));
                let cattail = s.unit_at(P1, 1).id;
                s.play(ID, json!({}));
                s.expect_in_zone(cattail.as_str(), "exile");
            }
        });
    }

    #[test]
    fn r3563000_no_shuffled_human_repeats_while_the_pool_lasts() {
        for radiant in [false, true] {
            let mut s = crusade_game(radiant);
            let held = s
                .pile(P1, "library")
                .into_iter()
                .map(|card| card.id)
                .collect::<Vec<_>>();
            s.play(ID, json!({}));
            let mut fresh: Vec<String> = s
                .pile(P1, "library")
                .into_iter()
                .filter(|card| !held.contains(&card.id))
                .map(|card| card.def_id)
                .collect();
            assert_eq!(fresh.len(), 5, "radiant {radiant}");
            fresh.sort();
            fresh.dedup();
            assert_eq!(fresh.len(), 5, "radiant {radiant}: five different Humans");
        }
    }

    mod base {
        use super::*;

        #[test]
        fn exiles_every_non_human_unit_of_yours_on_the_board_and_in_hand_deck_and_graveyard() {
            let mut s = crusade_game(false);
            let others = others_of_p1(&s);
            assert_eq!(others.len(), 4);
            s.play(ID, json!({}));
            for id in &others {
                s.expect_in_zone(id.as_str(), "exile");
            }
            assert!(
                s.hand(P1).iter().any(|card| card.def_id == SPELL),
                "a Spell is no Unit"
            );
            assert!(s.hand(P1).iter().any(|card| card.def_id == HUMAN));
        }

        #[test]
        fn the_opponents_cards_are_untouched() {
            let mut s = crusade_game(false);
            let theirs = s.unit_at(P2, 1).id;
            s.play(ID, json!({}));
            s.expect_in_zone(theirs.as_str(), "field");
            assert!(s.hand(P2).iter().any(|card| card.def_id == OTHER));
        }

        #[test]
        fn your_humans_have_2_2_itself_included_and_the_opponents_do_not() {
            let mut s = crusade_game(false);
            let mine = s.unit_at(P1, 2).id;
            let theirs = s.unit_at(P2, 2).id;
            let (before, their_before) = (s.stats(mine.as_str()), s.stats(theirs.as_str()));
            s.play(ID, json!({}));
            let after = s.stats(mine.as_str());
            assert_eq!(
                (after.attack, after.max_health),
                (before.attack + 2, before.max_health + 2)
            );
            let theirs_after = s.stats(theirs.as_str());
            assert_eq!(
                (theirs_after.attack, theirs_after.max_health),
                (their_before.attack, their_before.max_health)
            );
            let crusader = s.stats(ID);
            let printed = crate::card_def(ID);
            assert_eq!(Some(crusader.attack - 2), printed.base.attack);
        }

        #[test]
        fn a_human_arriving_later_has_it_and_it_outlasts_the_crusader() {
            let mut s = crusade_game(false);
            let standing = s.unit_at(P1, 2).id;
            s.play(ID, json!({}));
            let crusader = s.card(ID).id.clone();
            s.play(KILL, pick::targets(pick::id(&crusader)));
            s.expect_in_zone(crusader.as_str(), "graveyard");
            s.play(HUMAN, json!({}));
            let later = must(
                active_units_of(s.state(), P1)
                    .into_iter()
                    .find(|card| card.def_id == HUMAN && card.id != standing)
                    .map(|card| card.id.clone()),
                "the Human played later",
            );
            let theirs = s.stats(s.unit_at(P2, 2).id.as_str());
            let grown = s.stats(later.as_str());
            assert_eq!(
                (grown.attack, grown.max_health),
                (theirs.attack + 2, theirs.max_health + 2)
            );
        }

        #[test]
        fn shuffles_5_random_human_units_into_your_deck() {
            let mut s = crusade_game(false);
            s.play(ID, json!({}));
            let library = nonempty(s.pile(P1, "library"), "p1's deck");
            assert_eq!(library.len(), 1 + 5, "the Human it held and five more");
            for card in &library {
                assert!(is_human_unit(&s, card), "{}", card.def_id);
                assert!(!card.radiant);
            }
        }

        #[test]
        fn the_numbers_tune() {
            let mut s = crusade_game(false);
            let mine = s.unit_at(P1, 2).id;
            let before = s.stats(mine.as_str()).attack;
            set_param(s.card_mut(ID), "stats", 1);
            set_param(s.card_mut(ID), "humans", 2);
            s.play(ID, json!({}));
            assert_eq!(s.stats(mine.as_str()).attack, before + 1);
            assert_eq!(s.pile(P1, "library").len(), 1 + 2);
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn your_humans_have_4_4() {
            let mut s = crusade_game(true);
            let mine = s.unit_at(P1, 2).id;
            let before = s.stats(mine.as_str());
            s.play(ID, json!({}));
            let after = s.stats(mine.as_str());
            assert_eq!(
                (after.attack, after.max_health),
                (before.attack + 4, before.max_health + 4)
            );
        }

        #[test]
        fn exiles_every_non_human_unit_of_yours() {
            let mut s = crusade_game(true);
            let others = others_of_p1(&s);
            s.play(ID, json!({}));
            for id in nonempty(others, "p1's non-Human Units") {
                s.expect_in_zone(id.as_str(), "exile");
            }
        }

        #[test]
        fn shuffles_5_random_radiant_human_units_into_your_deck() {
            let mut s = crusade_game(true);
            s.play(ID, json!({}));
            let fresh: Vec<CardInstance> = s
                .pile(P1, "library")
                .into_iter()
                .filter(|card| card.def_id != HUMAN || card.radiant)
                .collect();
            assert_eq!(fresh.len(), 5);
            for card in &fresh {
                assert!(is_human_unit(&s, card), "{}", card.def_id);
                assert!(card.radiant);
            }
        }
    }
}
