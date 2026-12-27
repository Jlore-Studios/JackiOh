//! SPEC §8.14 FvH #29 Book of Legends (R60, R5382004, R8341006, R9686000, R767000).
//! S #124's add of `cards` (R386) from the Acclaimed tag: any type, tokens left out (§5.1, so M #49.1 is not
//! in it), from the sets that ship (R380), one cast's draws different while `UNIQUE_RANDOM_DRAWS` holds
//! (R3563000). Both faces add Radiant cards. A full hand burns the rest (§2.4).
//! Since #9686 each card added is Bound for `bind` turns (R9686000). `script_before_9686` keeps the `overload`
//! enchantment the base face's cards carried, paid as each is played (R8341006), `script_before_balance_vi`
//! neither.

use jackioh_engine::prelude::*;
use jackioh_engine::wire::Enchantment;

pub const ID: &str = "felinorsvshumans-029";

fn acclaimed() -> CatalogQueryArgs {
    json_as(json!({ "tags": ["Acclaimed"] }))
}

/// What each card added carries.
#[derive(Clone, Copy)]
enum Rider {
    Nothing,
    Overload,
    Bind,
}

fn book(rider: Rider) -> Script {
    Script {
        cry: Some(hook(move |ctx| {
            let enchantments = match rider {
                Rider::Nothing => None,
                Rider::Overload => Some(vec![Enchantment::Overload { amount: param(&*ctx, "overload") }]),
                Rider::Bind => Some(vec![Enchantment::Bind { turns: param(&*ctx, "bind") }]),
            };
            vec![add_random_from_catalog(AddRandomFromCatalogArgs {
                query: Some(acclaimed()),
                count: Some(param(&*ctx, "cards")),
                radiant: Some(true),
                enchantments,
                ..AddRandomFromCatalogArgs::default()
            })]
        })),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: book(Rider::Bind),
        radiant: book(Rider::Bind),
    }
}

pub fn script_before_9686() -> CardScripts {
    CardScripts {
        base: book(Rider::Overload),
        radiant: book(Rider::Nothing),
    }
}

pub fn script_before_balance_vi() -> CardScripts {
    CardScripts {
        base: book(Rider::Nothing),
        radiant: book(Rider::Nothing),
    }
}

#[cfg(test)]
mod tests {
    use super::{ID, script_before_9686, script_before_balance_vi};
    use jackioh_engine::bind::bound_turns;
    use crate::testing::*;
    use jackioh_engine::play_choices::NO_OVERLOAD_KEY;
    use jackioh_engine::wire::Enchantment;

    const OVERLOAD_1: Enchantment = Enchantment::Overload { amount: 1 };

    fn added_cards(s: &Scenario) -> Vec<CardInstance> {
        s.last_events()
            .iter()
            .filter_map(|event| match event {
                GameEvent::AddedToHand { player: P1, instance_id, .. } => Some(s.card(instance_id).clone()),
                _ => None,
            })
            .collect()
    }

    /// p1 plays a Vanilla carrying `enchantments` (and `waived`, R5382004), then the next refresh comes.
    fn mana_short_after_playing(enchantments: Vec<Enchantment>, waived: bool) -> i32 {
        let mut s = scenario(json!({
            "p1": { "hand": [VANILLA, FILLER], "library": filler(4), "mana": 10 },
            "p2": idle(),
        }));
        let vanilla = s.card(VANILLA).id.clone();
        s.card_mut(&vanilla).enchantments = Some(enchantments);
        if waived {
            s.card_mut(&vanilla).memory.insert(NO_OVERLOAD_KEY.to_string(), json!(true));
        }
        s.play(&vanilla, json!({ "zone": 1 }));
        s.end_turn().end_turn();
        let p1 = &s.state().players.p1;
        p1.mana.max - p1.mana.current
    }

    fn holding(radiant: bool, seed: &str, fillers: usize) -> Scenario {
        let mut hand = vec![json!(card_spec(ID, radiant))];
        hand.extend((0..fillers).map(|_| json!(FILLER)));
        scenario(json!({
            "seed": seed,
            "p1": { "hand": hand, "library": filler(4), "mana": 10 },
            "p2": idle(),
        }))
    }

    /// Added to p1's hand by the last step: `(def id, radiant)`.
    fn added(s: &Scenario) -> Vec<(String, bool)> {
        s.last_events()
            .iter()
            .filter_map(|event| match event {
                GameEvent::AddedToHand { player: P1, instance_id, .. } => {
                    let card = s.card(instance_id);
                    Some((card.def_id.clone(), card.radiant))
                }
                _ => None,
            })
            .collect()
    }

    fn acclaimed_card(def_id: &str) -> bool {
        let def = crate::card_def(def_id);
        def.tags.contains(&Tag::Acclaimed) && !def.is_token()
    }

    const BIND: i32 = 2;

    /// Every card it adds is Bound, and is playable on its controller's second turn after (R9686000, R9686001).
    fn binds_what_it_adds(radiant: bool, cards: usize) {
        let mut s = holding(radiant, "legends-bind", 1);
        s.play(ID, json!({}));
        let added = added_cards(&s);
        assert_eq!(added.len(), cards);
        for left in [Some(BIND), Some(BIND - 1), None] {
            for card in &added {
                assert_eq!(bound_turns(s.card(&card.id)), left, "{}", card.def_id);
            }
            crate::next_turn_of(&mut s, P1);
        }
    }

    /// R767000: the numbers it declared before #9686.
    fn before_9686<T>(run: impl FnOnce() -> T) -> T {
        crate::under_kept_as(
            ID,
            script_before_9686(),
            |def| {
                def.params = Some(json_as(json!([
                    { "key": "cards", "base": 1, "radiant": 2, "better": "up", "step": 1, "min": 1 },
                    { "key": "overload", "base": 1, "radiant": 1, "better": "down", "step": 1, "min": 1, "tunedOn": "base" },
                ])));
            },
            run,
        )
    }

    mod base {
        use super::*;

        #[test]
        fn r9686000_the_card_it_adds_is_bound_for_2_turns() {
            binds_what_it_adds(false, 1);
        }

        #[test]
        fn r60_adds_one_random_radiant_acclaimed_card_never_a_token() {
            let mut seen: IndexSet<String> = IndexSet::new();
            for n in 0..10 {
                let mut s = holding(false, &format!("legends-{n}"), 1);
                s.play(ID, json!({}));
                let added = added(&s);
                assert_eq!(added.len(), 1, "{added:?}");
                for (def_id, radiant) in nonempty(added, "the card added") {
                    assert!(acclaimed_card(&def_id), "{def_id} is an Acclaimed card");
                    assert_ne!(def_id, "meditative-049-1");
                    assert!(radiant, "{def_id}");
                    seen.insert(def_id);
                }
            }
            assert!(seen.len() > 1, "{seen:?}");
        }

        #[test]
        fn r8341006_r767000_the_card_it_added_before_9686_carries_overload_1() {
            before_9686(|| {
                let mut s = holding(false, "legends-overload", 1);
                s.play(ID, json!({}));
                let added = added_cards(&s);
                assert_eq!(added.len(), 1);
                assert_eq!(added[0].enchantments, Some(vec![OVERLOAD_1]));
            });
        }

        #[test]
        fn r8341006_a_card_with_overload_1_takes_a_mana_off_its_players_next_refresh_when_played() {
            assert_eq!(mana_short_after_playing(vec![OVERLOAD_1], false), 1);
            assert_eq!(mana_short_after_playing(vec![Enchantment::Overload { amount: 1 }, Enchantment::Overload { amount: 2 }], false), 3);
            assert_eq!(mana_short_after_playing(vec![], false), 0);
        }

        #[test]
        fn r8341006_r5382004_added_with_no_overload_it_pays_none() {
            assert_eq!(mana_short_after_playing(vec![OVERLOAD_1], true), 0);
        }

        #[test]
        fn r9686000_declares_bind_2_with_a_floor_of_1() {
            crate::register_all();
            let bind = crate::card_def(ID)
                .params
                .iter()
                .flatten()
                .find(|param| param.key == "bind")
                .map(|param| (param.base, param.radiant, param.min));
            assert_eq!(bind, Some((BIND, BIND, Some(1))));
        }

        #[test]
        fn r767000_before_balance_vi_the_card_it_added_had_no_overload() {
            crate::under_kept(ID, script_before_balance_vi(), || {
                let mut s = holding(false, "legends-overload", 1);
                s.play(ID, json!({}));
                let added = added_cards(&s);
                assert_eq!(added.len(), 1);
                assert_eq!(added[0].enchantments, None);
            });
        }

        #[test]
        fn r386_cards_reads_through_param() {
            let mut s = holding(false, "legends-param", 1);
            step_param(s.card_mut(ID), "cards", 1);
            s.play(ID, json!({}));
            assert_eq!(added(&s).len(), 2);
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn r9686000_the_cards_it_adds_are_bound_for_2_turns() {
            binds_what_it_adds(true, 2);
        }

        #[test]
        fn r3563000_adds_two_different_radiant_acclaimed_cards() {
            for n in 0..6 {
                let mut s = holding(true, &format!("legends-radiant-{n}"), 1);
                s.play(ID, json!({}));
                let added = added(&s);
                assert_eq!(added.len(), 2, "{added:?}");
                let different: IndexSet<&String> = added.iter().map(|(def_id, _)| def_id).collect();
                assert_eq!(different.len(), 2, "{added:?}");
                assert!(added.iter().all(|(def_id, radiant)| *radiant && acclaimed_card(def_id)), "{added:?}");
            }
        }

        #[test]
        fn s2_4_a_full_hand_burns_the_rest() {
            let mut s = holding(true, "legends-full", 9);
            s.play(ID, json!({}));
            assert_eq!(added(&s).len(), 1);
            let burned = s
                .last_events()
                .iter()
                .filter(|event| matches!(event, GameEvent::Burned { def_id, .. } if acclaimed_card(def_id)))
                .count();
            assert_eq!(burned, 1);
        }
    }
}
