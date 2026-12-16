//! SPEC §8.16 VG #102 Jamazon Jrime (R5865100, R62, R127, R169, R380, R382, R458).
//! A `never`-expiry start-of-turn modifier on its caster (`for_rest_of_game`, C+ #52's, R458): at each start
//! of their turn from the next, before the draw (R62), `delayed` adds one random non-token card carrying the Item tag, of any type, Rare or Epic from
//! the pool's sets (R380, R382), its price set to (0) (`costOverride`); Radiant: made Radiant. The entry has no `self`
//! (R127), so the face is carried in the closure; its badge is the face as the running catalog prints it
//! (`def_of`, R169).
//! The Radiant face adds one now too, as the Spell resolves.

use jackioh_engine::effects::{add_random_from_catalog, for_rest_of_game};
use jackioh_engine::prelude::*;

pub const ID: &str = "vainglorious-102";

fn delivery(radiant: bool) -> Effect {
    add_random_from_catalog(json_as(json!({
        "query": { "tags": ["Item"], "rarity": ["Rare", "Epic"] },
        "count": 1,
        "radiant": radiant,
        "costOverride": 0,
    })))
}

fn face(radiant: bool, now: bool) -> Script {
    Script {
        cry: Some(hook(move |ctx| {
            let face = if radiant { FaceKind::Radiant } else { FaceKind::Base };
            let label = fill_params(def_of(Some(&*ctx.state), ID), face, None);
            let mut effects = Vec::new();
            if now {
                effects.push(delivery(radiant));
            }
            effects.push(for_rest_of_game(json_as(json!({ "step": "jamazon-jrime", "label": label }))));
            effects
        })),
        delayed: Some(hook(move |_ctx| vec![delivery(radiant)])),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: face(false, false),
        radiant: face(true, true),
    }
}

#[cfg(test)]
mod tests {
    use super::ID;
    use crate::testing::*;
    use jackioh_engine::SetName;

    fn signed(radiant: bool, seed: &str) -> Scenario {
        scenario(json!({
            "seed": seed,
            "p1": { "hand": [card_spec(ID, radiant), FILLER], "library": filler(8), "mana": 10 },
            "p2": { "hand": [FILLER], "library": filler(8) },
        }))
    }

    /// The cards p1's hand holds that are not the fillers.
    fn delivered(s: &Scenario) -> Vec<CardInstance> {
        s.hand(P1).into_iter().filter(|card| card.def_id != FILLER).collect()
    }

    fn holds(s: &Scenario, card: &CardInstance, radiant: bool) {
        let def = card_def(&card.def_id);
        assert!(def.tags.contains(&Tag::Item) && matches!(def.rarity, Rarity::Rare | Rarity::Epic), "{}", def.id);
        assert!(!def.token, "{}", def.id);
        assert_eq!(card.radiant, radiant, "{}", def.id);
        assert_eq!(effective_cost(s.state(), card, Default::default()), 0, "{}", def.id);
    }

    /// Its badge is public to both seats, in the face's own words, and it never expires.
    fn leaves_a_badge(radiant: bool) {
        let mut s = signed(radiant, "jamazon-jrime-badge");
        s.play(ID, json!({}));
        let mods: Vec<&PlayerModifier> = s
            .state()
            .players
            .p1
            .mods
            .iter()
            .filter(|m| matches!(m.kind, ModifierKind::StartOfTurnEffect { .. }))
            .collect();
        assert_eq!(mods.len(), 1);
        assert_eq!(mods[0].expiry, ModifierExpiry::Never);
        let face = if radiant { FaceKind::Radiant } else { FaceKind::Base };
        let label = fill_params(&card_def(ID), face, None);
        let theirs: Vec<String> = s.view(P2).opponent.modifiers.iter().map(|m| m.label.clone()).collect();
        assert_eq!(theirs, vec![label]);
    }

    /// R62: one card at each start of its caster's turn, before the draw, and none at the opponent's.
    fn each_turn(radiant: bool, now: usize) {
        let _held = preview_sets(&[SetName::Vainglorious]);
        let mut s = signed(radiant, "jamazon-jrime-turns");
        s.play(ID, json!({}));
        assert_eq!(delivered(&s).len(), now, "now");
        for turn in 1..=3 {
            s.end_turn();
            assert_eq!(delivered(&s).len(), now + turn - 1, "none at the opponent's turn");
            s.end_turn();
            let cards = delivered(&s);
            assert_eq!(cards.len(), now + turn);
            for card in &cards {
                holds(&s, card, radiant);
            }
            let events = s.last_events();
            let added = events
                .iter()
                .rposition(|event| matches!(event, GameEvent::AddedToHand { player: P1, def_id, .. } if def_id != FILLER))
                .unwrap_or(usize::MAX);
            let drawn = events
                .iter()
                .rposition(|event| matches!(event, GameEvent::Drawn { .. }))
                .unwrap_or(0);
            assert!(added < drawn, "added before the draw");
        }
    }

    mod base {
        use super::*;

        #[test]
        fn r458_it_leaves_a_rest_of_game_badge() {
            leaves_a_badge(false);
        }

        #[test]
        fn r62_it_adds_a_free_rare_or_epic_item_at_each_start_of_its_casters_turn_from_the_next() {
            each_turn(false, 0);
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn r458_it_leaves_a_rest_of_game_badge() {
            leaves_a_badge(true);
        }

        #[test]
        fn r62_it_adds_a_free_radiant_card_now_and_at_each_start_of_its_casters_turn() {
            each_turn(true, 1);
        }
    }
}
