//! SPEC §8.13 IA #120 Eternal Return (R8853000, R4577000, R7239000).
//! Every `played_this_game` entry (R4589000) but this cast's own, the newest with its id
//! (R4589002), is shuffled in with `shuffleInto`'s `costMod` of `discount`, a fresh copy on the
//! face played (R4577002), up to the library cap (R80, R316); then the draw (§2.4). The discount is
//! R65's floor: never below (0).
//! R8973000: each copy keeps the numbers its play logged.
//! R9023000: in hand, how many it would shuffle in: every logged play, its own not yet among them.

use jackioh_engine::prelude::*;

pub const ID: &str = "infiniteassault-120";

const DRAW: i32 = 3;
/// R767000, R7239000.
const RADIANT_DRAW: i32 = 4;

fn eternal_return(draws: i32, every_own: bool) -> Script {
    Script {
        cry: Some(hook(move |ctx| {
            let discount = param(&*ctx, "discount");
            let mut played = played_this_game(&*ctx.state, ctx.controller);
            // "But itself" is this cast, the newest entry with its id: an earlier one stays in.
            if let Some(own) = played.iter().rposition(|record| identity_of(&record.def_id) == ID) {
                played.remove(own);
            }
            if every_own {
                // The kept script (before #5874): every Eternal Return left out.
                played.retain(|record| identity_of(&record.def_id) != ID);
            }
            let mut effects: Vec<Effect> = played
                .into_iter()
                .map(|record| {
                    shuffle_into(json_as(json!({
                        "defId": record.def_id,
                        "count": 1,
                        "player": "self",
                        "radiant": record.radiant,
                        "copiedStamp": record.stamped,
                        "costMod": -discount,
                    })))
                })
                .collect();
            effects.push(draw(json_as(json!({ "count": param_or(&*ctx, "draw", draws) }))));
            effects
        })),
        preview: Some(preview()),
        ..Script::default()
    }
}

fn preview() -> PreviewHook {
    condition_hook(|ctx: ConditionContext<'_>| -> Vec<PreviewValue> {
        if ctx.zone != ConditionZone::Hand {
            return vec![];
        }
        let played = played_this_game(ctx.state, ctx.controller);
        vec![count_preview("every card you've played this game", count_of(played.len()))]
    })
}

fn faces(every_own: bool) -> CardScripts {
    CardScripts {
        base: eternal_return(DRAW, every_own),
        radiant: eternal_return(RADIANT_DRAW, every_own),
    }
}

pub fn script() -> CardScripts {
    faces(false)
}

/// R767000: `KEPT_SCRIPTS` folds replays from before #5874 (every Eternal Return left out) under it.
pub fn script_kept_5874() -> CardScripts {
    faces(true)
}

#[cfg(test)]
mod tests {
    use super::ID;
    use crate::testing::*;

    const SPELL: &str = "stand-in (0) Spell";
    const FILLER: &str = "stand-in (0) Spell";

    /// p1 casts two Spells, then Eternal Return, with IA #97 in the library to keep the log.
    fn returned(radiant: bool) -> Scenario {
        let mut s = scenario(json!({
            "p1": {
                "hand": [SPELL, SPELL, card_spec(ID, radiant)],
                "library": ["infiniteassault-097", FILLER, FILLER, FILLER, FILLER],
                "mana": 10,
            },
            "p2": { "hand": [FILLER], "library": crate::filler(4) },
        }));
        s.play(SPELL, json!({}));
        s.play(SPELL, json!({}));
        s.play(ID, json!({}));
        s
    }

    /// The shuffled copies: the played Spells, told from the library's fillers by their discount,
    /// in the library or already drawn by the draws after the shuffle.
    fn shuffled(s: &Scenario) -> Vec<CardInstance> {
        s.pile(P1, "library")
            .into_iter()
            .chain(s.hand(P1))
            .filter(|card| card.def_id == SPELL && card.cost_mod != 0)
            .collect()
    }

    mod base {
        use super::*;

        #[test]
        fn r4589002_shuffles_played_cards_cheaper() {
            let s = returned(false);
            let copies = shuffled(&s);
            assert_eq!(copies.len(), 2, "both Spells, never itself");
            for copy in nonempty(copies, "the copies") {
                assert_eq!(copy.cost_mod, -1, "they cost (1) less");
            }
            assert!(
                s.pile(P1, "library").iter().all(|card| card.def_id != ID),
                "never itself"
            );
            assert_eq!(s.hand(P1).len(), 3, "spent, then drew three");
        }

        #[test]
        fn r4589002_an_earlier_eternal_return_is_a_logged_play_shuffled_back() {
            let mut s = scenario(json!({
                "p1": {
                    "hand": [SPELL, ID, ID],
                    "library": ["infiniteassault-097", FILLER, FILLER, FILLER, FILLER, FILLER, FILLER, FILLER],
                    "mana": 10,
                },
                "p2": { "hand": [FILLER], "library": crate::filler(4) },
            }));
            s.play(SPELL, json!({}));
            s.play(ID, json!({}));
            s.play(ID, json!({}));
            let returned: Vec<CardInstance> = s
                .pile(P1, "library")
                .into_iter()
                .chain(s.hand(P1))
                .filter(|card| card.def_id == ID)
                .collect();
            assert_eq!(returned.len(), 1, "the first cast is shuffled back, only the second is itself");
            assert_eq!(returned[0].cost_mod, -1, "it costs (1) less too");
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn r4589002_radiant_shuffles_cheaper_and_draws_six() {
            let s = returned(true);
            let copies = shuffled(&s);
            assert_eq!(copies.len(), 2, "both Spells, never itself");
            for copy in nonempty(copies, "the copies") {
                assert_eq!(copy.cost_mod, -2, "they cost (2) less");
            }
            assert!(
                s.pile(P1, "library").iter().all(|card| card.def_id != ID),
                "never itself"
            );
            assert_eq!(s.hand(P1).len(), 6, "spent, then drew six");
        }
    }

    #[test]
    fn r7239000_a_buffed_eternal_return_draws_four() {
        let mut s = scenario(json!({
            "p1": {
                "hand": [SPELL, SPELL, { "def": ID }],
                "library": ["infiniteassault-097", FILLER, FILLER, FILLER, FILLER],
                "mana": 10,
            },
            "p2": { "hand": [FILLER], "library": crate::filler(4) },
        }));
        step_param(s.card_mut(ID), "draw", 1);
        s.play(SPELL, json!({}));
        s.play(SPELL, json!({}));
        s.play(ID, json!({}));
        assert_eq!(s.hand(P1).len(), 4);
    }

    #[test]
    fn r9023000_in_hand_it_counts_the_plays_it_then_shuffles_in_an_earlier_one_among_them() {
        let shown = |n: usize| format!("every card you've played this game {{{n}}}");
        // A full hand burns some of what the draw takes.
        let cheaper = |s: &Scenario| {
            let piles = ["library", "graveyard"].into_iter().flat_map(|pile| s.pile(P1, pile));
            piles.chain(s.hand(P1)).filter(|card| card.cost_mod != 0).count()
        };
        for radiant in [false, true] {
            let mut s = scenario(json!({
                "p1": {
                    "hand": [SPELL, card_spec(ID, radiant), card_spec(ID, radiant)],
                    "library": vec![FILLER; 12],
                    "mana": 10,
                },
                "p2": { "hand": [FILLER], "library": crate::filler(4) },
            }));
            assert_eq!(braced_in_hand(&s, P1, ID), shown(0));
            s.play(SPELL, json!({}));
            for played in [1, 2] {
                assert_eq!(braced_in_hand(&s, P1, ID), shown(played));
                let before = cheaper(&s);
                s.play(ID, json!({}));
                assert_eq!(cheaper(&s) - before, played, "radiant {radiant}");
            }
        }
    }

    #[test]
    fn r8973000_the_cards_shuffled_in_keep_their_numbers() {
        crate::register_all();
        for radiant in [false, true] {
            let mut s = scenario(json!({
                "p1": {
                    "hand": [crate::JOLT, card_spec(ID, radiant)],
                    "library": ["infiniteassault-097", FILLER, FILLER, FILLER, FILLER],
                    "mana": 10,
                },
                "p2": { "hand": [FILLER], "library": crate::filler(4) },
            }));
            let jolt = crate::numbered_jolt(&mut s, crate::JOLT);
            s.play(&jolt, pick::targets(pick::hero(P2)));
            s.play(ID, json!({}));
            let copy = s
                .pile(P1, "library")
                .into_iter()
                .chain(s.hand(P1))
                .find(|card| card.def_id == crate::JOLT)
                .expect("shuffled in");
            crate::expect_numbers(&copy, Some(4));
        }
    }
}
