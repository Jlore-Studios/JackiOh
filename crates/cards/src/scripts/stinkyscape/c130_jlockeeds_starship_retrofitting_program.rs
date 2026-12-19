//! Stinkyscape #130 Jlockeed's Starship Retrofitting Program (SPEC §8.10 row 130; §2.4, R65, R78, R278, R380, R387, R824000, R1420, R1852000, R1878003).
//! The pool is the non-token Jlockeed cards but this one, from the shipped sets. The card is given
//! Starship Piece as it reaches the hand (the `addRandomFromCatalog` keywords rider), kept until it leaves
//! the field, so played as a Unit its death fuses a copy into a Dormant Starship; a Spell never dies, so
//! fuses nothing. Radiant: Radiant and costs `discount` less, never below (0). Issue #8389 narrowed the pool
//! to the Jlockeed Units; `script_before_balance_vg_i` keeps every Jlockeed card for replays (R767000).

use jackioh_engine::prelude::*;

pub const ID: &str = "stinkyscape-130";

fn retrofit(radiant: bool, units_only: bool) -> Script {
    Script {
        cry: Some(hook(move |ctx| {
            let pool = if units_only {
                crate::query::jlockeed_units()
            } else {
                crate::query::jlockeed_cards()
            };
            let mut args = AddRandomFromCatalogArgs {
                query: Some(pool),
                keywords: Some(vec![Keyword::StarshipPiece]),
                ..AddRandomFromCatalogArgs::default()
            };
            if radiant {
                args.radiant = Some(true);
                args.cost_mod = Some(-param(&*ctx, "discount"));
            }
            vec![add_random_from_catalog(args)]
        })),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: retrofit(false, true),
        radiant: retrofit(true, true),
    }
}

/// R767000: before Vainglorious Balance Changes I (issue #8389), any Jlockeed card.
pub fn script_before_balance_vg_i() -> CardScripts {
    CardScripts {
        base: retrofit(false, false),
        radiant: retrofit(true, false),
    }
}

#[cfg(test)]
mod tests {
    use crate::testing::*;

    const PROGRAM: &str = "stinkyscape-130";

    fn holding(radiant: bool, seed: &str, fillers: usize) -> Scenario {
        let mut hand = vec![json!(card_spec(PROGRAM, radiant)), json!(HIT_JOB)];
        hand.extend((0..fillers).map(|_| json!(FILLER)));
        scenario(json!({
            "seed": seed,
            "p1": { "hand": hand, "library": filler(6), "mana": 10 },
            "p2": { "hand": [FILLER], "library": filler(6) },
        }))
    }

    fn added(s: &Scenario) -> Option<CardInstance> {
        s.last_events().iter().find_map(|event| match event {
            GameEvent::AddedToHand { player: P1, instance_id, .. } => Some(s.card(instance_id).clone()),
            _ => None,
        })
    }

    /// The Tribute a card prints as a play cost (R1221), 0 for none: a Unit with one cannot be played from
    /// an empty field (S+ #21 prints Tribute 4).
    fn tribute_cost(def_id: &str) -> i32 {
        registered_entry(def_id)
            .and_then(|entry| entry.base.static_flags.as_ref())
            .and_then(|flags| flags.tribute)
            .unwrap_or(0)
    }

    #[test]
    fn r278_r387_r1878003_adds_a_random_jlockeed_card_but_this_one_with_starship_piece() {
        for i in 0..16 {
            let mut s = holding(false, &format!("retrofit-{i}"), 1);
            s.play(PROGRAM, json!({}));
            let card = added(&s).expect("a Jlockeed card");
            assert!(crate::card_def(&card.def_id).tags.contains(&Tag::Jlockeed), "{}", card.def_id);
            assert_ne!(card.def_id, PROGRAM);
            assert!(!crate::card_def(&card.def_id).is_token());
            // Issue #8389: a Jlockeed Unit, never a Spell or a Field Spell.
            assert_eq!(crate::card_def(&card.def_id).type_, CardType::Unit, "{}", card.def_id);
            assert_eq!(card.granted_keywords, vec![Keyword::StarshipPiece], "{}", card.def_id);
            assert!(!card.radiant);
        }
    }

    #[test]
    fn r1878003_r1852000_played_as_a_unit_it_is_a_starship_piece_and_its_death_fuses_it_into_the_dormant_starship() {
        // A Unit it can play into zone 1 as it is offered, with a Tribute-free field, that Hit Job can then
        // target and still afford (R380: the roll is found, not pinned).
        let offered_play = |s: &Scenario, id: &str| {
            s.plays_of(id).into_iter().find(|play| {
                matches!(
                    play,
                    ActionBody::Play { zone: Some(ZoneChoice { row: Row::Units, lane: 1, player: None }), targets: None, modes: None, .. }
                )
            })
        };
        let seed = seed_where("retrofit-unit", |seed| {
            let mut s = holding(false, seed, 1);
            s.play(PROGRAM, json!({}));
            let Some(card) = added(&s) else {
                return false;
            };
            let def = crate::card_def(&card.def_id);
            if def.type_ != CardType::Unit || tribute_cost(&card.def_id) != 0 {
                return false;
            }
            let Some(play) = offered_play(&s, card.id.as_str()) else {
                return false;
            };
            s.act(play, P1, "the Jlockeed Unit");
            s.can_play(HIT_JOB) && pick::instance_ids(&s.play_targets(HIT_JOB)).contains(&card.id)
        });
        let mut s = holding(false, &seed, 1);
        s.play(PROGRAM, json!({}));
        let card = added(&s).expect("a Jlockeed Unit");
        let play = offered_play(&s, card.id.as_str()).expect("offered into zone 1");
        s.act(play, P1, "the Jlockeed Unit");
        let unit = s.unit(P1, 1).expect("the Unit").id;
        assert_eq!(unit, card.id);
        assert!(has_keyword(&s.stats(unit.as_str()).keywords, KeywordKind::StarshipPiece));
        s.play(HIT_JOB, json!({ "targets": [{ "pick": "instance", "instanceId": unit }] }));
        let ship = dormant_starship_of(s.state(), P1).expect("a Dormant Starship").clone();
        let pieces: Vec<String> = starship_pieces_of(&ship).into_iter().map(|piece| piece.def_id).collect();
        assert_eq!(pieces, vec![card.def_id]);
    }

    #[test]
    fn s2_4_a_full_hand_burns_it() {
        let mut s = holding(false, "retrofit-full", 9);
        s.play(PROGRAM, json!({}));
        assert!(added(&s).is_none());
        let burned = s
            .last_events()
            .iter()
            .filter(|event| matches!(event, GameEvent::Burned { .. }))
            .count();
        assert_eq!(burned, 1);
    }

    #[test]
    fn radiant_the_card_is_radiant_and_costs_1_less() {
        for i in 0..8 {
            let mut s = holding(true, &format!("retrofit-radiant-{i}"), 1);
            s.play(PROGRAM, json!({}));
            let card = added(&s).expect("a Jlockeed card");
            assert!(card.radiant);
            assert_eq!(card.cost_mod, -1);
            assert_eq!(card.granted_keywords, vec![Keyword::StarshipPiece]);
            let printed = query_cost(&crate::card_def(&card.def_id));
            assert_eq!(effective_cost(s.state(), &card, Default::default()), (printed - 1).max(0));
        }
    }

    #[test]
    fn radiant_r824000_the_discount_reads_through_param() {
        let mut s = holding(true, "retrofit-discount", 1);
        step_param(s.card_mut(PROGRAM), "discount", 1);
        s.play(PROGRAM, json!({}));
        assert_eq!(added(&s).expect("a Jlockeed card").cost_mod, -2);
    }
}
