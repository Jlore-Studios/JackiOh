//! S #139 Wormhole (SPEC §8.10 row 139; R448, R1850004, R1875007).
//! Set face-down, it answers in §10.5 step 3a's announce window an opponent's Spell whose chosen targets
//! (one at least) are all that player's own side (`query::beneficial_on_own_side`, R1850004; R1875007: no
//! chosen target is not one). The Spell is countered into Wormhole's controller's hand, its owner becoming
//! them (`counter_play`, R448), and cast by them (R70) with `friendsOnly`: every target pick, also those
//! its text asks for, is its caster's own hero or a card they control, a declaration with none passed
//! (R90), each pick drawn (R5710000). Radiant: `set_radiant` before the cast. Fused into a card in a unit
//! zone that is no trap there, its text never fires (R2226000, R1884003). R10123000 (REVIEW A3.6): kept by a Fuse (C+ #74),
//! its text answers a card once a turn; `script_before_10123` is for replays (R767000).

use jackioh_engine::effects::{cast, counter_play, set_radiant};
use jackioh_engine::prelude::*;
use jackioh_engine::query::beneficial_on_own_side;

use crate::scripts::stinkyscape::c023_warp_disruptor::{remember_answered, unanswered};

pub const ID: &str = "stinkyscape-139";

fn answers(ctx: &EffectContext<'_>, event: &GameEvent, once: bool) -> bool {
    let spell = beneficial_on_own_side(&*ctx.state, event);
    matches!(event, GameEvent::CardAnnounced { player, .. } if *player != ctx.controller)
        && (if once { unanswered(ctx, spell) } else { spell }).is_some()
}

fn wormhole(radiant: bool, once: bool) -> Script {
    let steal = TriggerDef::new("wormhole", &[GameEventType::CardAnnounced], move |ctx, event| {
        let Some(spell) = beneficial_on_own_side(&*ctx.state, event) else {
            return Vec::new();
        };
        let card = json!({ "of": "instance", "instanceId": spell });
        let mut effects = Vec::new();
        if once {
            effects.push(remember_answered(ctx, &spell));
        }
        effects.push(counter_play(json_as(json!({ "to": "thief", "target": card.clone() }))));
        if radiant {
            effects.push(set_radiant(json_as(json!({ "instanceId": spell }))));
        }
        effects.push(cast(json_as(json!({ "target": card, "friendsOnly": true }))));
        effects
    })
    .with_when(move |ctx, event| answers(ctx, event, once));
    Script {
        triggers: vec![steal],
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts { base: wormhole(false, true), radiant: wormhole(true, true) }
}

/// R767000, R10123000: it answered every announce of a card.
pub fn script_before_10123() -> CardScripts {
    CardScripts { base: wormhole(false, false), radiant: wormhole(true, false) }
}

#[cfg(test)]
mod tests {
    use crate::testing::*;

    use super::ID;

    const GREASER: &str = "stand-in (2) 7/7 R21/21";
    const BOOK: &str = "classicplus-057"; // Book of Stats: a Spell, +attack/+health on a Unit
    const BUFF: i32 = 5;
    const RADIANT_BUFF: i32 = 10;

    fn trapped(radiant: bool) -> Scenario {
        let mut s = crate::scenario(json!({
            "seed": "wormhole",
            "p1": {
                "hand": [BOOK, FILLER],
                "field": [{ "def": VANILLA, "lane": 1 }],
                "library": crate::filler(6),
                "mana": 10,
            },
            "p2": {
                "hand": [FILLER],
                "field": [{ "def": VANILLA, "lane": 1 }, { "def": GREASER, "lane": 2 }],
                "backrow": [{ "def": ID, "radiant": radiant, "lane": 1 }],
                "library": crate::filler(6),
            },
        }));
        for player in [P1, P2] {
            s.state_mut().players[player].auto_end_turn = Some(false);
        }
        s
    }

    // Whether any trap fired in the last step (a bool), unlike Scenario::last_count.
    fn fired(s: &Scenario) -> bool {
        s.last_events().iter().any(|event| event.event_type() == GameEventType::TrapFired)
    }

    /// R5710000: how many of `ids` gained `buff` Attack since `before`.
    fn buffed(s: &Scenario, ids: &[String], before: &[i32], buff: i32) -> usize {
        ids.iter()
            .zip(before)
            .filter(|(id, attack)| s.stats(id.as_str()).attack == **attack + buff)
            .count()
    }

    fn book_in_graveyard_of(s: &Scenario, player: PlayerId) -> Option<CardInstance> {
        s.pile(player, "graveyard").into_iter().find(|card| card.def_id == BOOK)
    }

    mod base {
        use super::*;

        #[test]
        fn r1875007_r5710000_an_enemy_spell_on_its_own_unit_is_countered_and_cast_by_its_controller_at_random_on_its_own()
         {
            let mut s = trapped(false);
            let mine = s.unit_at(P1, 1);
            let theirs = [s.unit_at(P2, 1).id, s.unit_at(P2, 2).id];
            let attack_before: Vec<i32> = theirs.iter().map(|id| s.stats(id.as_str()).attack).collect();
            s.play(BOOK, json!({ "targets": pick::instance(&mine) }));
            assert!(fired(&s));
            // R5710000: the pick is drawn, `friendsOnly` keeping it on p2's Units.
            assert!(s.state().pending.is_none(), "p2 is not asked on p1's turn");
            assert_eq!(buffed(&s, &theirs, &attack_before, BUFF), 1);
            s.expect_stats(&mine, json!({ "attack": 4, "health": 4 }));
            let book = book_in_graveyard_of(&s, P2).expect("the Book lands in p2's graveyard");
            assert_eq!((book.owner, book.radiant), (P2, false));
            assert!(book_in_graveyard_of(&s, P1).is_none());
            s.expect_in_zone(ID, "graveyard");
        }

        #[test]
        fn r1875007_a_spell_aimed_at_its_controllers_unit_or_at_nothing_leaves_it_set() {
            let mut s = trapped(false);
            let theirs = s.unit_at(P2, 2);
            s.play(BOOK, json!({ "targets": pick::instance(&theirs) }));
            assert!(!fired(&s));
            s.expect_stats(&theirs, json!({ "attack": 7 + BUFF }));
            s.play(FILLER, json!({}));
            assert!(!fired(&s));
            assert_eq!(s.backrow(P2, 1).map(|card| card.def_id), Some(ID.to_string()));
        }
    }

    /// R102, R1884003, R2226000: Wormhole's text fused onto a Unit never fires in a unit zone: its
    /// controller's own Spell at their own Unit resolves, and so does the opponent's, which R1884003 countered.
    #[test]
    fn r1884003_r2226000_fused_onto_a_unit_it_answers_no_spell_from_its_unit_zone() {
        use jackioh_engine::prelude::*;
        let mut s = crate::scenario(json!({
            "seed": "wormhole-fused",
            "active": "p2",
            "p1": {
                "hand": [BOOK],
                "field": [{ "def": VANILLA, "lane": 1 }],
                "library": crate::filler(6),
                "mana": 10,
            },
            "p2": { "hand": [BOOK], "library": crate::filler(6), "mana": 10 },
        }));
        for player in [P1, P2] {
            s.state_mut().players[player].auto_end_turn = Some(false);
        }
        // A Vanilla and a Wormhole fused into p2's hand, as Craft a Card fuses (R77).
        let mut events: Vec<GameEvent> = vec![];
        let mut rng = Rng::new(&s.state().seed, s.state().rng_cursor);
        let fused = {
            let state = s.state_mut();
            let ingredients: Vec<CardInstance> = [VANILLA, ID]
                .iter()
                .map(|def_id| new_instance(&mut *state, def_id, P2, Zone::Gone { player: P2 }))
                .collect();
            let mut sink = EngineSink::new(state, &mut events, &mut rng);
            subsystems::fuse(
                &mut sink,
                subsystems::FuseArgs {
                    ingredients,
                    to_hand: Some(P2),
                    ..subsystems::FuseArgs::default()
                },
            )
        }
        .expect("the fused card");
        s.state_mut().rng_cursor = rng.cursor();
        s.play(&fused.id, json!({ "zone": 1 }));
        let fused = s.unit_at(P2, 1);

        let countered = |s: &Scenario| {
            s.last_events()
                .iter()
                .any(|event| event.event_type() == GameEventType::Countered)
        };
        s.play(BOOK, json!({ "targets": pick::instance(&fused) }));
        assert!(!countered(&s), "its controller's own Spell resolves");
        s.expect_stats(&fused, json!({ "attack": 4 + BUFF, "health": 4 + BUFF }));

        s.end_turn();
        let mine = s.unit_at(P1, 1);
        s.play(BOOK, json!({ "targets": pick::instance(&mine) }));
        assert!(!countered(&s), "the opponent's resolves too");
        assert!(s.state().pending.is_none());
        s.expect_stats(&mine, json!({ "attack": 4 + BUFF, "health": 4 + BUFF }));
    }

    mod radiant {
        use super::*;

        #[test]
        fn r1875007_it_resolves_radiant_and_lands_radiant() {
            let mut s = trapped(true);
            let mine = s.unit_at(P1, 1);
            let theirs = [s.unit_at(P2, 1).id, s.unit_at(P2, 2).id];
            let attack_before: Vec<i32> = theirs.iter().map(|id| s.stats(id.as_str()).attack).collect();
            s.play(BOOK, json!({ "targets": pick::instance(&mine) }));
            assert!(fired(&s));
            assert!(s.state().pending.is_none(), "R5710000: p2 is not asked on p1's turn");
            assert_eq!(buffed(&s, &theirs, &attack_before, RADIANT_BUFF), 1);
            let book = book_in_graveyard_of(&s, P2).expect("the Book lands in p2's graveyard");
            assert!(book.radiant);
        }
    }
}
