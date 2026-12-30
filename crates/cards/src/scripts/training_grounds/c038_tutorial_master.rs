//! SPEC §8.11 TG #38 Tutorial Master (R1420, R2194000; §2.4, R60, R65, R387, R767000, R2194001).
//! S #45's add, as a Death alone since #10343 (`script_before_10343` as a Cry too, R767000). The pool names the set (R2194001): its non-token cards but this one
//! (R387), one match-rng draw per card, no repeat until the pool runs out (R3563000), each at its own price; a full hand burns the
//! rest (§2.4). `cards` is the Death's. `script_v0_5_11o`
//! is kept for replays through v0.5.11r, when each card cost `discount` less, a `costMod` flooring at (0)
//! (R65, R767000).
//! Its 4/10 body with Taunt, since issue #5691, is catalog data (R5691005).

use jackioh_engine::prelude::*;

pub const ID: &str = "traininggrounds-038";

/// `discounted` is v0.5.11r's: each card added cost the declared `discount` less (R65).
/// `cry`: the add as its Cry too, until #10343.
fn master(radiant: bool, cry: bool, discounted: bool) -> Script {
    let add = hook(move |ctx| {
        let mut args = json!({
            "query": { "set": "Training Grounds" },
            "count": param(&*ctx, "cards"),
            "radiant": radiant,
        });
        if discounted {
            args["costMod"] = json!(-param(&*ctx, "discount"));
        }
        vec![add_random_from_catalog(json_as(args))]
    });
    Script {
        cry: cry.then(|| add.clone()),
        death: Some(add),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: master(false, false, false),
        radiant: master(true, false, false),
    }
}

/// R767000: before #10343, a Cry and a Death.
pub fn script_before_10343() -> CardScripts {
    CardScripts {
        base: master(false, true, false),
        radiant: master(true, true, false),
    }
}

/// R767000: kept for replays through v0.5.11r, when the cards it added cost `discount` (1) less;
/// `KEPT_SCRIPTS` folds them under it.
pub fn script_v0_5_11o() -> CardScripts {
    CardScripts {
        base: master(false, true, true),
        radiant: master(true, true, true),
    }
}

#[cfg(test)]
mod tests {
    use super::{ID, script_before_10343, script_v0_5_11o};
    use crate::testing::*;

    const ADDED: usize = 5;

    fn game(radiant: bool, seed: &str) -> Scenario {
        crate::scenario(json!({
            "seed": seed,
            "p1": {
                "hand": [card_spec(ID, radiant), HIT_JOB, FILLER],
                "library": crate::filler(4),
                "mana": 30,
            },
            "p2": idle(),
        }))
    }

    /// The cards the last step added to p1's hand.
    fn added(s: &Scenario) -> Vec<CardInstance> {
        s.last_events()
            .iter()
            .filter_map(|event| match event {
                GameEvent::AddedToHand { player, instance_id, .. } if *player == P1 => Some(instance_id.clone()),
                _ => None,
            })
            .map(|id| s.card(id.as_str()).clone())
            .collect()
    }

    fn play_master(s: &mut Scenario) -> Vec<CardInstance> {
        s.play(ID, json!({ "zone": 1 }));
        added(s)
    }

    fn kill_master(s: &mut Scenario) -> Vec<CardInstance> {
        let me = s.unit_at(P1, 1).id;
        s.play(HIT_JOB, json!({ "targets": [{ "pick": "instance", "instanceId": me }] }));
        s.expect_in_zone(me.as_str(), "graveyard");
        added(s)
    }

    /// R2194001, R387: a non-token Training Grounds card, never this one, of the face asked, at its own price.
    fn from_the_pool(card: &CardInstance, radiant: bool) {
        let def = catalog::def_of(None, &card.def_id);
        assert_eq!(def.set, SetName::TrainingGrounds, "{}", card.def_id);
        assert!(!def.token, "{}", card.def_id);
        assert_ne!(card.def_id, ID);
        assert_eq!(card.radiant, radiant);
        assert_eq!(card.cost_mod, 0);
    }

    /// p1's hand as p1 sees it: (instance, cost).
    fn hand_costs(s: &Scenario) -> Vec<(String, i32)> {
        let HandView::Cards(hand) = s.view(P1).you.hand else {
            panic!("your own hand is shown card by card");
        };
        hand.iter().map(|view| (view.instance_id.clone(), view.cost)).collect()
    }

    mod base {
        use super::*;

        #[test]
        fn r2194001_its_play_adds_nothing_and_its_death_adds_5_training_grounds_cards_never_itself() {
            let mut s = game(false, "tutorial-master");
            assert!(play_master(&mut s).is_empty(), "no Cry since issue #10343");
            let cards = kill_master(&mut s);
            assert_eq!(cards.len(), ADDED);
            cards.iter().for_each(|card| from_the_pool(card, false));
        }

        #[test]
        fn r767000_the_script_kept_before_issue_10343_adds_on_its_cry_and_its_death() {
            crate::under_kept(ID, script_before_10343(), || {
                let mut s = game(false, "tutorial-master");
                for cards in [play_master(&mut s), kill_master(&mut s)] {
                    assert_eq!(cards.len(), ADDED, "the count is catalog data");
                    cards.iter().for_each(|card| from_the_pool(card, false));
                }
            });
        }

        #[test]
        fn r60_r387_repeats_are_allowed_and_it_never_adds_itself() {
            for n in 0..64 {
                let mut s = game(false, &format!("tutorial-master-{n}"));
                play_master(&mut s);
                let cards = kill_master(&mut s);
                cards.iter().for_each(|card| from_the_pool(card, false));
                let mut defs: Vec<&str> = cards.iter().map(|card| card.def_id.as_str()).collect();
                defs.sort_unstable();
                if defs.windows(2).any(|pair| pair[0] == pair[1]) {
                    return;
                }
            }
            panic!("no seed drew a repeat");
        }

        #[test]
        fn r65_no_card_it_adds_costs_less() {
            let mut s = game(false, "tutorial-master-price");
            play_master(&mut s);
            let cards = kill_master(&mut s);
            assert_eq!(cards.len(), ADDED);
            let costs = hand_costs(&s);
            for card in &cards {
                let printed = printed_cost(s.state(), card);
                assert_eq!(card.cost_mod, 0, "{}", card.def_id);
                assert!(costs.contains(&(card.id.clone(), printed)), "{} {costs:?}", card.def_id);
            }
        }

        #[test]
        fn cards_reads_through_param_and_the_discount_is_no_longer_declared() {
            crate::register_all();
            let declared: Vec<String> = crate::card_def(ID)
                .params
                .iter()
                .flatten()
                .map(|param| param.key.clone())
                .collect();
            assert_eq!(declared, vec!["cards".to_string()]);
            let mut s = game(false, "tutorial-master");
            let me = s.card(ID).id.clone();
            assert_eq!(crate::upgrade_number(&mut s, &me, "cards"), 6);
            play_master(&mut s);
            let cards = kill_master(&mut s);
            assert_eq!(cards.len(), 6);
            assert!(cards.iter().all(|card| card.cost_mod == 0));
        }

        #[test]
        fn the_death_is_printed_with_its_count_on_both_faces() {
            crate::register_all();
            let def = crate::card_def(ID);
            for (face, radiant) in [(&def.base, false), (&def.radiant, true)] {
                let which = if radiant { "random Radiant Training Grounds" } else { "random Training Grounds" };
                // Taunt since issue #5691 (R5691005).
                let expected = format!(
                    "Taunt\nDeath: Add {{cards|{which} card|{which} cards}} to your hand."
                );
                assert_eq!(face.text, expected, "radiant {radiant}");
            }
        }

        /// R767000: through v0.5.11r each card it added cost `discount` (1) less, on the Cry and on the Death.
        #[test]
        fn r767000_the_script_kept_for_v0_5_11o_adds_each_card_1_less_on_the_cry_and_the_death() {
            let old = |def: &mut CardDef| {
                let declared: Vec<Param> = serde_json::from_value(json!([{
                    "key": "discount", "base": 1, "radiant": 1, "better": "up", "step": 1, "min": 1
                }]))
                .expect("v0.5.11r's discount");
                def.params.get_or_insert_with(Vec::new).extend(declared);
            };
            crate::under_kept_as(ID, script_v0_5_11o(), old, || {
                let mut s = game(false, "tutorial-master");
                let mut cards = play_master(&mut s);
                cards.extend(kill_master(&mut s));
                assert_eq!(cards.len(), 2 * ADDED);
                assert!(cards.iter().all(|card| card.cost_mod == -1));
            });
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn r2194001_r5691005_it_is_6_16_and_its_death_adds_radiant_cards() {
            let mut s = game(true, "tutorial-master");
            play_master(&mut s);
            let me = s.unit_at(P1, 1);
            s.expect_stats(&me, json!({ "attack": 6, "maxHealth": 16 }));
            let cards = kill_master(&mut s);
            assert_eq!(cards.len(), ADDED);
            cards.iter().for_each(|card| from_the_pool(card, true));
        }
    }
}
